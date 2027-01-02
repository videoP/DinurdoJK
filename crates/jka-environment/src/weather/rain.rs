use crate::{
    camera::Camera,
    pipeline_jobs::{hash_config as pipeline_hash, PipelineJobKey, PipelineJobManager},
    environment_settings::{PuddleQuality, RainIntensity},
};
use super::{
    cpu_field::CpuField,
    rain_glass::RainGlassResources,
    wake::{WakeEvent, WakeTracker, WAKE_LIFETIME, WAKE_MAX_EVENTS, WAKE_RING_SPEED},
};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use jka_assets::pk3::AssetSearchPath;
use std::{
    sync::Arc,
    time::Instant,
};
use wgpu::util::DeviceExt;

pub const RAIN_MAX_PARTICLES: u32 = 32_768;
const MAX_PARTICLE_CLOUDS_COMPAT: u32 = crate::world_effects::MAX_PARTICLE_CLOUDS as u32;
pub const RAIN_COMPUTE_GROUP_SIZE: u32 = 128;
pub use jka_client_core::weather::rain::*;
// Grass reads this short range from the shared uniform: its per-blade wetness is
// only worth evaluating in the near field.
pub const RAIN_WETNESS_FADE_START: f32 = 450.0;
pub const RAIN_WETNESS_FADE_END: f32 = 1150.0;
// Ground and walls stay wet much farther out so a wet street keeps reflecting all
// the way down its length instead of turning dry a block away.
const RAIN_FILM_FADE_START: f32 = 1400.0;
const RAIN_FILM_FADE_END: f32 = 4200.0;
// Extra reflectivity of a wet film under High puddle water.
const RAIN_FILM_GLOSS_HIGH: f32 = 2.0;
// Where the puddle coat hands its environment over from the reflection probe to
// the map's skybox, as the vertical component of the mirror ray, and the largest
// share the skybox is ever allowed. See `weather_coat_sky_share` in
// weather_surface_world.wgsl for the geometry these came from; `puddle_sky` edits
// them live so the look can be judged from a screenshot instead of guessed.
pub const RAIN_SKY_BLEND_WINDOW: f32 = 0.60;
pub const RAIN_SKY_BLEND_CEILING: f32 = 0.70;
pub const RAIN_WETNESS_RISE_SECONDS: f32 = 2.5;
pub const RAIN_WETNESS_DRY_SECONDS: f32 = 12.0;
pub const RAIN_WETNESS_EPSILON: f32 = 0.002;
pub const RAIN_PUDDLE_RISE_SECONDS: f32 = 18.0;
pub const RAIN_PUDDLE_DRY_SECONDS: f32 = 42.0;
pub const RAIN_PUDDLE_EPSILON: f32 = 0.002;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

fn camera_depth_compare() -> wgpu::CompareFunction {
    wgpu::CompareFunction::GreaterEqual
}

pub(super) fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding, visibility,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

use crate::gpu_bindings::storage_buffer_entry;

fn unfilterable_texture_entry_compute(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding, visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
        }, count: None,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct WeatherSurfaceUniform {
    /// Wetness, grass fade start/end, rain-intensity response.
    pub amount_distance: [f32; 4],
    /// Puddle accumulation, ripple time, ripple strength, debug view mode.
    pub puddle: [f32; 4],
    pub occlusion_uv: [f32; 4],
    pub occlusion_size: [u32; 4],
    /// Scattered puddle amount, reflection streak strength, high-quality water,
    /// wet-film gloss.
    pub look: [f32; 4],
    /// Wet-film fade start/end in world units, then the coat's probe-to-skybox
    /// handover window and the skybox's share ceiling.
    pub film_fade: [f32; 4],
    /// Light travel direction (render space) and relative intensity (250 = 1).
    pub sun_direction: [f32; 4],
    pub sun_radiance: [f32; 4],
    /// Render-space wind X/Z in world units per second.
    pub wind: [f32; 4],
    /// Wake event count, lifetime, ring speed and the current time.
    pub wake_info: [f32; 4],
    pub wake_a: [[f32; 4]; WAKE_MAX_EVENTS],
    pub wake_b: [[f32; 4]; WAKE_MAX_EVENTS],
    /// Hue of the water on the ground (acid rain), and how much of it, else zero.
    pub water_tint: [f32; 4],
    pub snow_look: [f32; 4],
}

/// Frame environment the surface shaders need besides the rain state itself.
pub struct WeatherSurfaceEnvironment<'a> {
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_intensity: f32,
    pub wind: [f32; 2],
    /// The map has a real skybox for the water to mirror.
    pub has_sky: bool,
    /// Finish the puddle color on its receiver when SSR doesn't need a screen mask.
    pub forward_puddle_film: bool,
    pub wake: &'a [WakeEvent],
    /// Weather light while snow ground is active, else 0 (wind.z): 1 + sky contribution, plus 2 while
    /// the lightmap holds it and 4 while the relit vertex colors do.
    pub weather_light: f32,
    /// Snow ground sky color, RGB8 (0 = neutral), and in the top byte the part of the map's sun
    /// the weather takes, in 1/64 (occlusion_size.w).
    pub snow_sky_sun_cut: u32,
    /// `r_snowGroundColor` RGB8 (wind.w as an exact float integer; 0 = UE color).
    pub snow_color_rgb8: u32,
    /// `r_snowMelt` while the melt mask is bound, else 0 (occlusion_size.z bits 1/2).
    pub snow_melt: u8,
    /// Glow, glints, the sun's share of the map's light, units per metre; 0 without snow weather.
    pub snow_look: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RainParticle { position_state: [f32; 4], velocity_age: [f32; 4], misc: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RainSimUniform {
    eye: [f32; 4],
    wind: [f32; 4],
    collision_uv: [f32; 4],
    contact_grid: [f32; 4],
    impact: [f32; 4],
    counts: [u32; 4],
    /// Volume count and whether the prebaked water field is ready.
    water_info: [f32; 4],
    water_min: [[f32; 4]; RAIN_MAX_WATER_VOLUMES],
    water_max: [[f32; 4]; RAIN_MAX_WATER_VOLUMES],
    // Ponlai camera windows in world units, then wrapped wind and fall phases.
    centres: [[f32; 4]; 4],
    phases: [[f32; 4]; 4],
}
/// Outlines of the world's promoted water surfaces (`OceanMasks`), so a water
/// volume's box can have holes. Uploaded only when the world's masks change.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RainWaterMasks {
    ranges: [[f32; 4]; crate::ocean::OCEAN_MAX_SURFACES],
    bounds: [[f32; 4]; crate::ocean::OCEAN_MAX_SURFACES],
    tiles: [[u32; 4]; crate::ocean::OCEAN_MAX_SURFACES],
    triangles: [[f32; 4]; crate::ocean::OCEAN_MASK_VEC4S],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RainRenderUniform {
    color: [f32; 4],
    /// Acid tint, camera underwater, fast vertex mode, splash opacity multiplier.
    look: [f32; 4],
    /// Unit direction toward the sun and direct highlight strength.
    splash_light: [f32; 4],
    // Rain amount, pixel angle and game units per metre.
    ponlai: [f32; 4],
    veil: [f32; 4],
    /// Light grid on, its scale, encoded light values, weather light sky color.
    grid: [f32; 4],
    /// `RainSystem::relit_sky`.
    sky: [[f32; 4]; 8],
}

const RAIN_MAX_WATER_VOLUMES: usize = crate::ocean::optics::MAX_VOLUMES;

// How quickly the camera's exposure settles when it walks under or out from cover.
const CAMERA_EXPOSURE_SECONDS: f32 = 0.6;

fn rain_glass_wind_lens(
    camera: &Camera,
    weather_wind: crate::ocean::AtmosphericWind,
    frame_time: f32,
) -> [f32; 4] {
    let forward = camera.forward();
    let mut right = forward.cross(Vec3::Y).normalize_or_zero();
    if right.length_squared() <= f32::EPSILON {
        let (sin_yaw, cos_yaw) = camera.yaw.sin_cos();
        right = Vec3::new(sin_yaw, 0.0, cos_yaw);
    }
    let up = right.cross(forward).normalize_or_zero();
    let wind = weather_wind.at(frame_time);
    let wind_world = Vec3::new(wind[0], 0.0, wind[1]);
    [
        wind_world.dot(right),
        wind_world.dot(up),
        wind_world.dot(-forward),
        wind_world.length(),
    ]
}


pub struct RainGpuResources {
    pub _collision_texture: wgpu::Texture,
    pub collision_view: wgpu::TextureView,
    contact_texture: wgpu::Texture,
    contact_view: wgpu::TextureView,
    /// RG32Float cover seen from below, for water/aerial sky admission. Same XZ
    /// grid as `collision_view`; rain itself never reads it.
    pub _sky_cover_texture: wgpu::Texture,
    pub sky_cover_view: wgpu::TextureView,
    /// `RainSystem::sky_share`.
    pub sky_share_view: wgpu::TextureView,
    /// RGBA16F, two layers: air under the cover, for snowflakes blown inside.
    /// Same XZ grid as `collision_view`.
    pub air_gap_view: wgpu::TextureView,
    /// Map-space [water bottom, water top, 0, 0] field used by the optional
    /// O(1) rain/water collision A/B path. Same XZ grid as the weather field.
    pub _water_height_texture: wgpu::Texture,
    pub water_height_view: wgpu::TextureView,
    // A view of GrassRenderer's canonical GodotGrass wind texture plus a cheap
    // repeat/linear sampler. The underlying texture is owned only once by grass.
    pub wind_noise_view: wgpu::TextureView,
    pub wind_noise_sampler: wgpu::Sampler,
    pub particle_buffer: wgpu::Buffer,
    visible: wgpu::Buffer,
    draws: wgpu::Buffer,
    pub sim_uniform_buffer: wgpu::Buffer,
    pub water_mask_buffer: wgpu::Buffer,
    pub sim_layout: wgpu::BindGroupLayout,
    pub sim_bind_group: wgpu::BindGroup,
    pub sim_pipeline: wgpu::ComputePipeline,
    pub render_uniform_buffer: wgpu::Buffer,
    pub render_layout: wgpu::BindGroupLayout,
    pub render_bind_group: wgpu::BindGroup,
    pub render_pipeline_layout: wgpu::PipelineLayout,
    pub render_shader: wgpu::ShaderModule,
    /// Compiled on first use while rain is enabled (see `ensure_render_pipelines`).
    pub drop_pipeline: Option<wgpu::RenderPipeline>,
    pub splash_pipeline: Option<wgpu::RenderPipeline>,
    pub render_format: wgpu::TextureFormat,
    pub render_samples: u32,
}

pub struct RainSystem {
    pub gpu: RainGpuResources,
    // One camera tile per renderer, invalidated by map load, recenter or mover pose.
    contacts_dirty: bool,
    contact_grid: [f32; 4],
    water_faces: Arc<[[[f32; 3]; 3]]>,
    water_cells: Vec<[f32; 4]>,
    contact_cells: Vec<[f32; 4]>,
    pub occlusion: WeatherOcclusionCache,
    pub enabled: bool,
    pub intensity: RainIntensity,
    /// Runtime-only multiplier used by stacked legacy `r_we` rain clouds.
    pub density_scale: f32,
    /// Runtime-only RGB color selected by the legacy effect (acid rain).
    pub tint: [f32; 3],
    /// 1 while legacy acid rain is the falling rain, else 0.
    pub acid_strength: f32,
    /// `r_acidRainFumes`: the blowing smoke sprites in the acid colour.
    pub acid_fumes: bool,
    /// `r_we freeze`: keep rendering the current particles without advancing them.
    pub frozen: bool,
    pub surface_wetness: f32,
    pub puddle_amount: f32,
    /// `puddle_debug <mode>`: 0 off, otherwise the diagnostic view the world
    /// shaders paint instead of the lit colour (`weather_surface_debug`).
    pub puddle_debug_mode: u32,
    /// Live tuning for the coat's probe/skybox handover, defaulted from
    /// `RAIN_SKY_BLEND_WINDOW`/`_CEILING`.
    pub sky_blend_window: f32,
    pub sky_blend_ceiling: f32,
    pub puddle_quality: PuddleQuality,
    /// How readily rain collects in scattered puddles on large flat ground, 0..1.
    pub puddle_scatter: f32,
    /// User strength of the wet-weather colour grade, 0..1.
    pub wet_grade: f32,
    /// CPU copy of the weather field: camera exposure for the grade, and whether
    /// a footstep landed in water.
    cpu_field: Option<Arc<CpuField>>,
    /// The outlines last uploaded to `gpu.water_mask_buffer`.
    water_masks: Arc<crate::ocean::OceanMasks>,
    /// Promoted water volumes used to bake the optional constant-time collision field.
    water_volumes: Vec<crate::ocean::WaterVolume>,
    /// Rebuild the water field on the next prepared rain frame. Set when the map,
    /// promoted-water set, outline masks or A/B mode changes.
    pub water_field_dirty: bool,
    /// A/B: remove rain as a reason for full spatial post.
    pub fast_post: bool,
    // Process-wide A/B switch. Keep identical weather state and timing for both paths.
    pub reference_surface: bool,
    /// A/B: one texture load per drop instead of per-drop water triangle scans.
    pub water_field_enabled: bool,
    /// Early drop centre clip rejection.
    pub fast_vertex: bool,
    /// A/B: when rain is the only depth consumer, write only linear depth + hardware depth.
    pub lean_depth: bool,
    /// A/B: omit dynamic-model geometry from a rain-only linear-depth prepass.
    pub static_depth: bool,
    /// A/B: omit alpha-tested BSP from a rain-only linear-depth prepass.
    pub opaque_depth: bool,
    /// A/B: include dynamic entities in lean depth with one-target pipelines.
    pub lean_models: bool,
    /// A/B: specialized rain-only fullscreen post path.
    pub lean_post: bool,
    /// Smoothed 0..1 exposure of the camera to the rain (0 indoors).
    camera_exposure: f32,
    pub wake: WakeTracker,
    pub surface_wetness_last_time: f32,
    /// Lazily allocated on first exposed-rain frame. This is the native WGPU
    /// port of Toadstorm/RainyGlassShader's fullscreen GrabPass refraction.
    glass: Option<RainGlassResources>,
    glass_disabled: bool,
    /// Setup > Environment > Rain on lens. Separate from `enabled` so the lens
    /// can be turned off without losing the rain itself.
    pub glass_enabled: bool,
    /// Extend the glass bead pattern to steep opaque BSP surfaces.
    pub surface_beads: u8,
    pub splash_mode: u8,
    ponlai_drift: [f32; 2],
    /// `r_rainWeatherLight`: rain clouds dim the map's sun and grey its sky.
    pub weather_light: bool,
    /// Sky hue, sun cut and overcast last uploaded, None while off.
    pub weather_light_shown: Option<(u32, u32, u32)>,
    /// `r_rainLightGrid`: drops and splashes take the map's light grid.
    pub light_grid: bool,
    light_grid_ready: bool,
    /// Scale of the grid's light, and 1 where its values are display encoded.
    pub light_grid_look: [f32; 3],
    /// The relit sky as models take it (`relit_model_sky`); zeros while the map is not relit.
    pub relit_sky: [[f32; 4]; 8],
    /// `r_rainStreaks`: length of the reflection streaks on wet ground.
    pub streaks: f32,
    pub water_ripples: u8,
    pub ripple_surface: bool,
}

impl RainSystem {
    /// Share the existing map roof field with atmosphere/water; no second bake.
    pub fn sky_admission(&self) -> (wgpu::TextureView, [f32; 4]) {
        let mut uv = match &self.occlusion {
            WeatherOcclusionCache::Ready(info) => [info.min_xz[0], info.min_xz[1], info.inv_extent_xz[0], info.inv_extent_xz[1]],
            _ => [0.0; 4],
        };
        // Same-executable performance comparison. Keep the field built/bound in
        // both runs; only the shader's admission lookups and lighting gates differ.
        static TEST_OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *TEST_OFF.get_or_init(|| std::env::var("JKA_SKY_ADMISSION_TEST_OFF").as_deref() == Ok("1")) {
            uv = [0.0; 4];
        }
        (self.gpu.sky_cover_view.clone(), uv)
    }
    /// On the same coordinates, how much sky the water sees past its roofs, soft: R share * known, G known.
    pub fn sky_share(&self) -> wgpu::TextureView { self.gpu.sky_share_view.clone() }
    /// CPU copy of the map weather field, once built.
    pub fn occlusion_ready(&self) -> bool {
        matches!(self.occlusion, WeatherOcclusionCache::Ready(_))
    }
    pub fn cpu_field(&self) -> Option<&CpuField> {
        self.cpu_field.as_deref()
    }

    pub fn shared_field(&self) -> Option<&Arc<CpuField>> {
        self.cpu_field.as_ref()
    }

    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
        wind_noise_texture: &wgpu::Texture,
    ) -> Self {
        let gpu = create_rain_gpu_resources(
            device,
            queue,
            camera_layout,
            surface_format,
            sample_count,
            wind_noise_texture,
        );
        Self {
            gpu,
            contacts_dirty: true,
            contact_grid: [0.0; 4],
            water_faces: Arc::default(),
            water_cells: Vec::new(),
            contact_cells: Vec::new(),
            occlusion: WeatherOcclusionCache::Unavailable,
            enabled: false,
            intensity: RainIntensity::Rain,
            density_scale: 1.0,
            tint: [1.0; 3],
            acid_strength: 0.0,
            acid_fumes: true,
            frozen: false,
            surface_wetness: 0.0,
            puddle_amount: 0.0,
            puddle_debug_mode: 0,
            sky_blend_window: RAIN_SKY_BLEND_WINDOW,
            sky_blend_ceiling: RAIN_SKY_BLEND_CEILING,
            puddle_quality: PuddleQuality::default(),
            puddle_scatter: 0.0,
            wet_grade: 0.0,
            cpu_field: None,
            water_masks: Arc::new(crate::ocean::OceanMasks::default()),
            water_volumes: Vec::new(),
            water_field_dirty: true,
            fast_post: false,
            reference_surface: std::env::var_os("DJK_REFERENCE_RAIN_SURFACE").is_some(),
            water_field_enabled: false,
            fast_vertex: false,
            lean_depth: false,
            static_depth: false,
            opaque_depth: false,
            lean_models: false,
            lean_post: false,
            camera_exposure: 1.0,
            wake: WakeTracker::default(),
            surface_wetness_last_time: 0.0,
            glass: None,
            glass_disabled: false,
            glass_enabled: true,
            surface_beads: 0,
            splash_mode: 1,
            ponlai_drift: [0.0; 2],
            weather_light: true,
            weather_light_shown: None,
            light_grid: true,
            light_grid_ready: false,
            light_grid_look: [1.0, 0.0, 0.0],
            relit_sky: [[0.0; 4]; 8],
            streaks: 1.0,
            water_ripples: 1,
            ripple_surface: false,
        }
    }

    /// The map's light grid for the drops: ambient cube atlas, cell validity, sampler, transform.
    pub fn install_light_grid(
        &mut self,
        device: &wgpu::Device,
        grid: Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::Sampler, &wgpu::Buffer)>,
    ) {
        self.light_grid_ready = grid.is_some();
        self.gpu.render_bind_group = create_rain_render_bind_group(device, &self.gpu.render_layout,
            &self.gpu.particle_buffer, &self.gpu.render_uniform_buffer, &self.gpu.visible, grid);
    }

    /// Rain-intensity response shared by the wet film and the colour grade.
    fn intensity_response(&self) -> f32 {
        match self.intensity {
            RainIntensity::Light => 0.72,
            RainIntensity::Rain => 0.88,
            RainIntensity::Heavy => 1.0,
        }
    }

    /// How hard rain is reaching the camera itself: the rain's own intensity faded
    /// by the camera's exposure to it, so it drops off a second or two after
    /// stepping under a roof. Deliberately not `grade_amount`, which is scaled by
    /// `r_rainGrade` - a colour preference a player may turn off without meaning
    /// anything by it.
    ///
    /// This drives the Toadstorm RainyGlass lens pass and is also published in
    /// `weather_look.w` so all weather consumers share the same camera exposure.
    pub fn lens_drop_amount(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        (self.intensity_response() * self.camera_exposure).clamp(0.0, 1.0)
    }

    pub fn prepare_lens_glass(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        frame_time: f32,
        camera: &Camera,
        weather_wind: crate::ocean::AtmosphericWind,
        mut assets: Option<&mut AssetSearchPath>,
    ) {
        if self.glass_disabled {
            return;
        }
        let amount = if self.glass_enabled {
            self.lens_drop_amount()
        } else {
            0.0
        };
        // Do not allocate the two authored masks, scratch target or PSO until
        // rain actually reaches the camera at least once.
        if amount <= 0.001 && self.glass.is_none() {
            return;
        }
        if self.glass.is_none() {
            let Some(assets) = assets.as_deref_mut() else {
                self.glass_disabled = true;
                eprintln!("[JKA WEATHER] RainyGlass disabled: asset VFS unavailable");
                return;
            };
            match RainGlassResources::new(device, queue, width, height, format, assets) {
                Ok(glass) => self.glass = Some(glass),
                Err(error) => {
                    self.glass_disabled = true;
                    eprintln!("[JKA WEATHER] RainyGlass disabled: {error}");
                    return;
                }
            }
        }
        let tint = if self.acid() { [self.tint[0], self.tint[1], self.tint[2], 1.0] } else { [0.0; 4] };
        let glass = self
            .glass
            .as_mut()
            .expect("RainyGlass resources initialized");

        // Put the same instantaneous gust/veer vector used by the rain particles
        // into camera/lens space.  Do not integrate this into a UV offset: doing
        // that pans the entire authored RainyGlass image as one sheet.  The lens
        // shader instead applies these components only to each drop/rivulet's
        // local distortion/flow.
        let forward = camera.forward();
        let wind_lens = rain_glass_wind_lens(camera, weather_wind, frame_time);

        glass.prepare(
            jobs,
            device,
            queue,
            width,
            height,
            format,
            frame_time,
            amount,
            forward.y,
            wind_lens,
            tint,
        );
    }

    /// Legacy acid rain is falling; `tint` is then its colour (`r_acidRainColor`).
    pub fn acid(&self) -> bool {
        self.acid_strength > 0.001
    }

    pub fn lens_glass_active(&self) -> bool {
        self.enabled
            && self.glass_enabled
            && !self.glass_disabled
            && self.glass.as_ref().is_some_and(RainGlassResources::active)
    }

    pub fn lens_glass_source_view(&self) -> Option<&wgpu::TextureView> {
        self.lens_glass_active().then(|| {
            self.glass
                .as_ref()
                .expect("active RainyGlass resources")
                .source_view()
        })
    }

    pub fn render_lens_glass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
    ) {
        if !self.enabled || !self.glass_enabled || self.glass_disabled {
            return;
        }
        if let Some(glass) = self.glass.as_ref() {
            glass.render(encoder, output);
        }
    }

    /// How wet entities are (model_weather.wgsl). Models cannot read the weather
    /// field - they have no binding for it - so the camera's own exposure to the
    /// rain stands in for per-entity cover: right whenever the camera and the
    /// model share shelter, which is the case a player notices.
    pub fn entity_wetness(&self) -> f32 {
        (self.surface_wetness * self.intensity_response() * self.camera_exposure).clamp(0.0, 1.0)
    }

    /// How far the wet-weather colour grade is faded in: it follows the surface
    /// wetness, so it eases in as the ground darkens and out as it dries, and the
    /// camera's exposure, so it is absent indoors.
    pub fn grade_amount(&self) -> f32 {
        (self.wet_grade
            * self.surface_wetness
            * self.intensity_response()
            * self.camera_exposure)
            .clamp(0.0, 1.0)
    }

    pub fn start_map_occlusion(&mut self, job: Option<WeatherOcclusionJob>) {
        self.contacts_dirty = true;
        self.contact_grid = [0.0; 4];
        self.water_faces = job.as_ref().map(|job| Arc::clone(&job.source().rain_water)).unwrap_or_default();
        self.occlusion = job
            .map(WeatherOcclusionJob::into_cache)
            .unwrap_or(WeatherOcclusionCache::Unavailable);
        self.cpu_field = None;
        self.water_volumes.clear();
        self.water_masks = Arc::new(crate::ocean::OceanMasks::default());
        self.water_field_dirty = true;
        self.camera_exposure = 1.0;
        self.wake.clear();
        self.surface_wetness = 0.0;
        self.puddle_amount = 0.0;
        self.surface_wetness_last_time = 0.0;
    }


    pub fn rebuild_render_pipelines(
        &mut self,
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
    ) {
        // Rain is off by default; drop the stale pipelines and let
        // `ensure_render_pipelines` recompile them only while rain is enabled.
        let _ = device;
        self.gpu.render_format = surface_format;
        self.gpu.render_samples = sample_count;
        self.gpu.drop_pipeline = None;
        self.gpu.splash_pipeline = None;
    }

    /// Request the pipelines in use for another scene target. After the usual rebuild
    /// the owner finds them by their job key.
    pub fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32,
    ) {
        if !self.enabled || self.gpu.drop_pipeline.is_none() { return; }
        let gpu = &mut self.gpu;
        let current = (gpu.render_format, gpu.render_samples, gpu.drop_pipeline.take(), gpu.splash_pipeline.take());
        (gpu.render_format, gpu.render_samples) = (format, samples);
        self.ensure_render_pipelines(jobs, device);
        let gpu = &mut self.gpu;
        (gpu.render_format, gpu.render_samples, gpu.drop_pipeline, gpu.splash_pipeline) = current;
    }

    pub fn ensure_render_pipelines(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
    ) {
        let config = pipeline_hash(&(self.gpu.render_format, self.gpu.render_samples));
        if self.gpu.drop_pipeline.is_none() {
            let key = PipelineJobKey::new("rain", 0, config);
            if let Some(pipeline) = jobs.take_ready(key) {
                self.gpu.drop_pipeline = Some(pipeline);
            } else {
                let device = device.clone();
                let layout = self.gpu.render_pipeline_layout.clone();
                let shader = self.gpu.render_shader.clone();
                let format = self.gpu.render_format;
                let samples = self.gpu.render_samples;
                jobs.request(key, "rain drops", move || {
                    create_rain_drop_pipeline(&device, &layout, &shader, format, samples)
                });
            }
        }
        if self.gpu.splash_pipeline.is_none() {
            let key = PipelineJobKey::new("rain", 1, config);
            if let Some(pipeline) = jobs.take_ready(key) {
                self.gpu.splash_pipeline = Some(pipeline);
            } else {
                let device = device.clone();
                let layout = self.gpu.render_pipeline_layout.clone();
                let shader = self.gpu.render_shader.clone();
                let format = self.gpu.render_format;
                let samples = self.gpu.render_samples;
                jobs.request(key, "rain splashes", move || {
                    create_rain_splash_pipeline(&device, &layout, &shader, format, samples)
                });
            }
        }
    }

    /// The same drop population feeds the atmosphere and the lake ripple pass.
    fn particle_count(&self) -> u32 {
        let base = RAIN_MAX_PARTICLES as f32;
        let scale = if self.density_scale.is_finite() {
            self.density_scale.clamp(0.0, MAX_PARTICLE_CLOUDS_COMPAT as f32)
        } else {
            1.0
        };
        (base * scale).round().clamp(0.0, RAIN_MAX_PARTICLES as f32) as u32
    }

    fn water_ripples_active(&self) -> bool {
        self.enabled && self.ripple_surface && self.water_ripples != 0
    }

    /// The simulation buffer tail holds one fixed-density water lane per
    /// eight drops (WATER_HIT_LANE = 5 in ponlai_drops.slang).
    pub fn water_impacts(&self) -> Option<(wgpu::BufferSlice<'_>, u32)> {
        if !self.water_ripples_active() { return None; }
        let n = self.particle_count();
        let hits = n / 8 + u32::from(n % 8 > 5);
        if hits == 0 { return None; }
        let start = u64::from(RAIN_MAX_PARTICLES) * std::mem::size_of::<RainParticle>() as u64;
        Some((self.gpu.particle_buffer.slice(start..), hits))
    }

    fn splash_particle_count(&self) -> u32 {
        if self.splash_mode == 0 && !self.water_ripples_active() { return 0; }
        self.particle_count()
    }

    /// Report the same sub-cell height as rain_sim.slang for a surface trace.
    pub fn contact_at(&self, x: f32, z: f32) -> Option<(&'static str, f32)> {
        let [left, top, step, side] = self.contact_grid;
        if !self.enabled || side <= 0.0 { return None; }
        let (u, v) = ((x - left) / step, (z - top) / step);
        if !(0.0..side).contains(&u) || !(0.0..side).contains(&v) { return None; }
        let [height, nx, ny, nz] = self.contact_cells[v as usize * side as usize + u as usize];
        if height <= -1.0e19 { return None; }
        let delta = ((u.fract() - 0.5) * nx + (v.fract() - 0.5) * nz) * step;
        Some((if ny < 0.0 { "water" } else { "inline" }, height - delta / ny.abs().max(0.001)))
    }

    pub fn invalidate_contacts(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        let [x, z, step, side] = self.contact_grid;
        let span = step * side;
        self.contacts_dirty |= hi[0] >= x && lo[0] <= x + span && hi[2] >= z && lo[2] <= z + span;
    }

    pub fn update_contacts(
        &mut self,
        queue: &wgpu::Queue,
        camera: [f32; 2],
        has_models: bool,
        draw_models: impl FnOnce([f32; 2], &mut [[f32; 4]]),
    ) {
        use super::field::{CONTACT_SIDE as N, CONTACT_STEP as STEP, rasterize_rain_contact};
        if !self.enabled || (self.splash_mode == 0 && !self.water_ripples_active()) || (!has_models && self.water_faces.is_empty()) {
            self.contact_grid = [0.0; 4];
            return;
        }
        // Snapping leaves at least 704 units on every side, beyond the fade.
        let min = camera.map(|x| (x / 128.0).round() * 128.0 - 0.5 * N as f32 * STEP);
        let grid = [min[0], min[1], STEP, N as f32];
        if grid != self.contact_grid {
            self.contact_grid = grid;
            self.water_cells.clear();
            self.water_cells.resize(N * N, [WEATHER_NO_SURFACE_HEIGHT, 0.0, 0.0, 0.0]);
            for &triangle in self.water_faces.iter() {
                rasterize_rain_contact(min, &mut self.water_cells, triangle);
            }
            // Negative up component identifies water; subsequently drawn inline
            // faces replace it with a positive up component when above water.
            for cell in &mut self.water_cells { cell[2] = -cell[2]; }
        } else if !self.contacts_dirty {
            return;
        }
        self.contacts_dirty = false;
        self.contact_cells.clone_from(&self.water_cells);
        draw_models(min, &mut self.contact_cells);
        queue.write_texture(
            self.gpu.contact_texture.as_image_copy(),
            bytemuck::cast_slice(&self.contact_cells),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(N as u32 * 16),
                rows_per_image: Some(N as u32),
            },
            self.gpu.contact_texture.size(),
        );
    }

    pub fn collision_view(&self) -> &wgpu::TextureView {
        &self.gpu.collision_view
    }

    pub fn dispatch_simulation(&self, encoder: &mut wgpu::CommandEncoder) {
        if !self.enabled || self.frozen {
            return;
        }
        let count = self.particle_count();
        if count == 0 {
            return;
        }
        // Reset just the two instance counts. A frozen simulation retains its lists.
        encoder.clear_buffer(&self.gpu.draws, 4, Some(4));
        encoder.clear_buffer(&self.gpu.draws, 20, Some(4));
        let groups = count.div_ceil(RAIN_COMPUTE_GROUP_SIZE);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("JKA GPU rain simulation"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.gpu.sim_pipeline);
        pass.set_bind_group(0, &self.gpu.sim_bind_group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
    }

    pub fn render<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera_bind_group: &'a wgpu::BindGroup,
    ) {
        if !self.enabled {
            return;
        }
        let (Some(drop_pipeline), Some(splash_pipeline)) =
            (self.gpu.drop_pipeline.as_ref(), self.gpu.splash_pipeline.as_ref())
        else {
            return;
        };
        let count = self.particle_count();
        pass.set_pipeline(drop_pipeline);
        pass.set_bind_group(0, camera_bind_group, &[]);
        pass.set_bind_group(1, &self.gpu.render_bind_group, &[]);
        if count == 0 { return; }
        // Vertices 4..8 generate the veil tiles without a particle read.
        pass.draw(4..8, 0..3 * 6 * 8 * 8);
        pass.draw_indirect(&self.gpu.draws, 0);
        if self.splash_mode != 0 {
            pass.set_pipeline(splash_pipeline);
            pass.draw_indirect(&self.gpu.draws, 16);
        }
    }

    /// Advances the footstep/wake tracker. `people` are render-space sole positions
    /// of everyone who may wade. Tracking only runs while there is standing water
    /// to disturb, and only footsteps that land in it are kept.
    pub fn update_wake(&mut self, camera: Vec3, people: impl IntoIterator<Item = (u32, Vec3)>) {
        let now = self.surface_wetness_last_time;
        let Some(field) = self.cpu_field.as_ref().filter(|_| self.puddle_amount > 10.0 * RAIN_PUDDLE_EPSILON)
        else {
            self.wake.clear();
            return;
        };
        let (accumulation, scatter) = (self.puddle_amount, self.puddle_scatter);
        self.wake.update(now, camera, people, &|position: Vec3| {
            field.puddle_at(position.to_array(), accumulation, scatter)
        });
    }

    /// Splashes made since the last call, for the FX system to play.
    pub fn take_water_splashes(&mut self) -> Vec<super::wake::WaterSplash> {
        self.wake.take_splashes()
    }

    pub fn advance_surface_wetness(&mut self, frame_time: f32, camera_position: [f32; 3]) -> bool {
        let was_active = self.surface_wetness > RAIN_WETNESS_EPSILON
            || self.puddle_amount > RAIN_PUDDLE_EPSILON;
        let dt = if self.surface_wetness_last_time > 0.0 {
            (frame_time - self.surface_wetness_last_time).clamp(0.0, 0.25)
        } else {
            1.0 / 120.0
        };
        self.surface_wetness_last_time = frame_time;

        let exposure_target = self
            .cpu_field
            .as_ref()
            .map_or(1.0, |field| field.exposure_at(camera_position));
        let settle = 1.0 - (-dt / CAMERA_EXPOSURE_SECONDS).exp();
        self.camera_exposure += (exposure_target - self.camera_exposure) * settle;

        let wet_target = if self.enabled {1.0} else {0.0};
        if wet_target > self.surface_wetness {
            self.surface_wetness = (self.surface_wetness + dt / RAIN_WETNESS_RISE_SECONDS).min(wet_target);
        } else {
            self.surface_wetness = (self.surface_wetness - dt / RAIN_WETNESS_DRY_SECONDS).max(wet_target);
        }

        let puddle_target = if self.enabled {
            match self.intensity {
                RainIntensity::Light => 0.22,
                RainIntensity::Rain => 0.62,
                RainIntensity::Heavy => 1.0,
            }
        } else {
            0.0
        };
        if puddle_target > self.puddle_amount {
            self.puddle_amount = (self.puddle_amount + dt / RAIN_PUDDLE_RISE_SECONDS).min(puddle_target);
        } else {
            self.puddle_amount = (self.puddle_amount - dt / RAIN_PUDDLE_DRY_SECONDS).max(puddle_target);
        }

        if !self.enabled
            && self.surface_wetness <= RAIN_WETNESS_EPSILON
            && self.puddle_amount <= RAIN_PUDDLE_EPSILON
        {
            self.surface_wetness = 0.0;
            self.puddle_amount = 0.0;
            self.surface_wetness_last_time = 0.0;
        }
        was_active && self.surface_wetness == 0.0 && self.puddle_amount == 0.0
    }

    pub fn write_surface_uniform(
        &self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        environment: &WeatherSurfaceEnvironment,
    ) {
        let (occlusion_uv, width, height, active) = match &self.occlusion {
            WeatherOcclusionCache::Ready(info) => (
                [info.min_xz[0], info.min_xz[1], info.inv_extent_xz[0], info.inv_extent_xz[1]],
                info.width, info.height, 1,
            ),
            WeatherOcclusionCache::Pending(_) | WeatherOcclusionCache::Building(_) | WeatherOcclusionCache::Unavailable => ([0.0; 4], 0, 0, 0),
        };
        // .z: 1 field ready, 2 melt snow, 4 leave meltwater, 8 procedural beads, 16 tiled beads,
        // 32 finish puddle color in the world shader.
        // Several readers use the entire word as the field-ready check.
        let beads = if active != 0 { u32::from(self.surface_beads.min(2)) << 3 } else { 0 };
        let film = if active != 0 && environment.forward_puddle_film { 32 } else { 0 };
        let melt = match environment.snow_melt {
            _ if active == 0 => 0,
            0 => 0,
            1 => 2,
            _ => 6,
        };
        let intensity = self.intensity_response();
        let ripple_intensity = match self.intensity {
            RainIntensity::Light => 0.28,
            RainIntensity::Rain => 0.58,
            RainIntensity::Heavy => 1.0,
        };
        queue.write_buffer(
            buffer,
            0,
            bytemuck::bytes_of(&WeatherSurfaceUniform {
                amount_distance: [self.surface_wetness, RAIN_WETNESS_FADE_START, RAIN_WETNESS_FADE_END, intensity],
                puddle: [
                    self.puddle_amount,
                    self.surface_wetness_last_time,
                    if self.enabled { ripple_intensity } else { 0.0 },
                    self.puddle_debug_mode as f32,
                ],
                occlusion_uv,
                // .w: snow ground sky color RGB8 and the weather light sun cut (otherwise unused).
                occlusion_size: [width, height, active | melt | beads | film, environment.snow_sky_sun_cut],
                look: {
                    let high = self.puddle_quality.is_high();
                    [
                        self.puddle_scatter,
                        if high { self.streaks } else { 0.0 },
                        if high { 1.0 } else { 0.0 },
                        if high { RAIN_FILM_GLOSS_HIGH } else { 1.0 },
                    ]
                },
                film_fade: [
                    RAIN_FILM_FADE_START,
                    RAIN_FILM_FADE_END,
                    self.sky_blend_window,
                    self.sky_blend_ceiling,
                ],
                sun_direction: [
                    environment.sun_direction[0],
                    environment.sun_direction[1],
                    environment.sun_direction[2],
                    (environment.sun_intensity / 250.0).clamp(0.0, 4.0),
                ],
                sun_radiance: [
                    environment.sun_color[0].max(0.0),
                    environment.sun_color[1].max(0.0),
                    environment.sun_color[2].max(0.0),
                    if environment.has_sky { 1.0 } else { 0.0 },
                ],
                // .z: weather light, r_snowWeatherLight (otherwise unused).
                // .w: snow ground color RGB8, < 2^24 so exact as f32 (otherwise unused).
                wind: [environment.wind[0], environment.wind[1], environment.weather_light,
                    environment.snow_color_rgb8 as f32],
                wake_info: [
                    environment.wake.len().min(WAKE_MAX_EVENTS) as f32,
                    WAKE_LIFETIME,
                    WAKE_RING_SPEED,
                    self.surface_wetness_last_time,
                ],
                wake_a: std::array::from_fn(|i| {
                    environment.wake.get(i).map_or([0.0; 4], WakeEvent::packed_position)
                }),
                wake_b: std::array::from_fn(|i| {
                    environment.wake.get(i).map_or([0.0; 4], WakeEvent::packed_shape)
                }),
                water_tint: if self.acid() {
                    let peak = self.tint.into_iter().fold(0.001, f32::max);
                    [self.tint[0] / peak, self.tint[1] / peak, self.tint[2] / peak, 1.0]
                } else {
                    [0.0; 4]
                },
                snow_look: environment.snow_look,
            }),
        );
    }

    pub fn ensure_occlusion(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<(wgpu::TextureView, wgpu::TextureView)> {
        let cache = std::mem::replace(&mut self.occlusion, WeatherOcclusionCache::Unavailable);
        let built = match cache {
            WeatherOcclusionCache::Ready(info) => {
                self.occlusion = WeatherOcclusionCache::Ready(info);
                return None;
            }
            WeatherOcclusionCache::Unavailable => return None,
            WeatherOcclusionCache::Pending(source) => build_weather_occlusion_cpu(&source),
            WeatherOcclusionCache::Building(handle) => match handle.join() {
                Ok(result) => result,
                Err(_) => {
                    eprintln!("Weather occlusion worker panicked; weather heightfield unavailable for this map");
                    None
                }
            },
        };
        let Some(built) = built else {
            rverbose!(1, "Weather occlusion: no usable static BSP solid footprint");
            return None;
        };
        let (surface, detail, spread) = built.field.surface_layers();
        let basin_cells = surface.iter().filter(|cell| super::cpu_field::scores(**cell)[1] > 0.01).count();
        let scatter_cells = surface.iter().filter(|cell| super::cpu_field::scores(**cell)[0] > 0.05).count();
        let topography_cells = surface
            .iter()
            .filter(|cell| cell[1] > WEATHER_NO_SURFACE_HEIGHT + 1.0)
            .count();
        let (texture, view) = create_rain_height_texture(
            device,
            queue,
            "JKA map-wide weather occlusion heightfield",
            built.info.width,
            built.info.height,
            surface,
            detail,
            spread,
            &built.shelter,
        );
        let weather_height_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let rain_surface = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("BSP rain exposure and puddle distribution"),
                size: wgpu::Extent3d { width: built.info.width, height: built.info.height, depth_or_array_layers: 1 },
                mip_level_count: if built.field.has_water() { 2 } else { 1 },
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&built.rain_surface),
        ).create_view(&wgpu::TextureViewDescriptor::default());
        let empty_water = vec![
            [WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT, 0.0, 0.0];
            (built.info.width * built.info.height) as usize
        ];
        let (water_height_texture, water_height_view) = create_rain_height_texture(
            device,
            queue,
            "JKA map-wide rain water-height field",
            built.info.width,
            built.info.height,
            &empty_water,
            &[],
            &[],
            &[],
        );
        self.gpu.sim_bind_group = create_rain_sim_bind_group(
            device,
            &self.gpu.sim_layout,
            &self.gpu.particle_buffer,
            &self.gpu.sim_uniform_buffer,
            &self.gpu.water_mask_buffer,
            &view,
            &water_height_view,
            &self.gpu.contact_view,
            &self.gpu.visible,
            &self.gpu.draws,
        );
        self.gpu._collision_texture = texture;
        self.gpu.collision_view = view;
        let (sky_cover_texture, sky_cover_view) = create_sky_cover_texture(
            device, queue, built.info.width, built.info.height, &built.sky_cover,
        );
        self.gpu._sky_cover_texture = sky_cover_texture;
        self.gpu.sky_cover_view = sky_cover_view;
        self.gpu.sky_share_view = create_sky_share_texture(device, queue, built.info.width / 2, built.info.height / 2, &built.sky_share);
        self.gpu.air_gap_view = create_air_gap_texture(device, queue, built.info.width, built.info.height, &built.air_gaps);
        self.gpu._water_height_texture = water_height_texture;
        self.gpu.water_height_view = water_height_view;
        self.water_field_dirty = true;
        self.cpu_field = Some(Arc::new(built.field));
        self.occlusion = WeatherOcclusionCache::Ready(built.info);
        rverbose!(
            1,
            "Weather surface field: background CPU solve {}x{} from {} BSP brush(es), {} blocker triangle(s), {} rendered topography triangle(s); {}/{} top-visible topography texels are puddle basins, {} are large flat ground for scattered puddles; CPU {:.1} ms",
            built.info.width, built.info.height, built.brush_count, built.triangle_count,
            built.topography_triangle_count, basin_cells, topography_cells, scatter_cells, built.build_ms,
        );
        Some((weather_height_view, rain_surface))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_frame(
        &mut self,
        queue: &wgpu::Queue,
        camera: &Camera,
        frame_time: f32,
        previous_frame_time: f32,
        viewport: (u32, u32),
        weather_wind: crate::ocean::AtmosphericWind,
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
        sun_intensity: f32,
        water_boxes: &[crate::ocean::WaterVolume],
        water_masks: &Arc<crate::ocean::OceanMasks>,
        camera_underwater: bool,
    ) {
        let masks_changed = !Arc::ptr_eq(&self.water_masks, water_masks);
        let volumes_changed = self.water_volumes.as_slice() != water_boxes;
        if masks_changed {
            let mut uploaded = RainWaterMasks::zeroed();
            uploaded.ranges = water_masks.ranges;
            uploaded.bounds = water_masks.bounds;
            uploaded.tiles = water_masks.tiles;
            uploaded.triangles[..water_masks.triangles.len()].copy_from_slice(&water_masks.triangles);
            queue.write_buffer(&self.gpu.water_mask_buffer, 0, bytemuck::bytes_of(&uploaded));
            self.water_masks = Arc::clone(water_masks);
        }
        if masks_changed || volumes_changed {
            self.water_volumes.clear();
            self.water_volumes.extend_from_slice(water_boxes);
            self.water_field_dirty = true;
        }
        if self.water_field_enabled && self.water_field_dirty {
            if let WeatherOcclusionCache::Ready(info) = &self.occlusion {
                let started = Instant::now();
                let field = build_rain_water_height_field(info, water_boxes, water_masks);
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.gpu._water_height_texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&field),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(info.width * 16),
                        rows_per_image: Some(info.height),
                    },
                    wgpu::Extent3d {
                        width: info.width,
                        height: info.height,
                        depth_or_array_layers: 1,
                    },
                );
                self.water_field_dirty = false;
                rverbose!(
                    1,
                    "Rain water field: baked {}x{} for {} promoted volume(s) in {:.2} ms",
                    info.width,
                    info.height,
                    water_boxes.len(),
                    started.elapsed().as_secs_f64() * 1000.0,
                );
            }
        }
        let dt = if previous_frame_time > 0.0 {
            (frame_time - previous_frame_time).clamp(0.0, 0.05)
        } else {
            1.0 / 120.0
        };
        let (collision_uv, collision_width, collision_height) = match &self.occlusion {
            WeatherOcclusionCache::Ready(info) => (
                [info.min_xz[0], info.min_xz[1], info.inv_extent_xz[0], info.inv_extent_xz[1]],
                info.width, info.height,
            ),
            WeatherOcclusionCache::Pending(_) | WeatherOcclusionCache::Building(_) | WeatherOcclusionCache::Unavailable => ([0.0; 4], 0, 0),
        };
        let (viewport_width, viewport_height) = viewport;
        let wind = weather_wind.at(frame_time);
        let units = crate::ocean::OCEAN_UNITS_PER_METER;
        let mut centres = [[0.0; 4]; 4];
        let mut phases = [[0.0; 4]; 4];
        let pixel = 2.0 * (camera.fov_y_for_viewport(viewport_width, viewport_height) * 0.5).tan()
            / viewport_height.max(1) as f32;
        let ponlai = [self.intensity.shader_value(), pixel, units, 0.0];
        // RainDrops.ts update. All four widths divide 1260 m, so the
        // accumulated wind can wrap there without shifting any window.
        if !self.frozen {
            for (d, v) in self.ponlai_drift.iter_mut().zip(wind) {
                *d = (*d + 0.8 * v * dt / units).rem_euclid(1260.0);
            }
        }
        let eye = camera.position;
        let forward = camera.forward();
        let flat = Vec3::new(forward.x, 0.0, forward.z);
        // JK maps have no universal sea plane. Anchor the wide windows near local ground.
        let ground = self.cpu_field().and_then(|f| f.ground_at(eye.x, eye.z))
            .map_or(eye.y - units, |(y, _)| y.clamp(eye.y - 36.0 * units, eye.y));
        let reach = if forward.y < -0.02 {
            ((eye.y - ground) * flat.length() / -forward.y).min(36.0 * units)
        } else { 36.0 * units };
        let ahead = eye + flat.normalize_or_zero() * reach;
        for (i, (width, height, lead)) in [(10., 10., 4.), (30., 30., 12.), (84., 48., 36.), (36., 15., 36.)].into_iter().enumerate() {
            let centre = if i < 2 { eye + forward * (lead * units) }
                else { Vec3::new(ahead.x, ground + (height * 0.5 - 8.0) * units, ahead.z) };
            centres[i] = centre.extend(width * units).to_array();
            phases[i] = [(self.ponlai_drift[0] / width).fract(), (self.ponlai_drift[1] / width).fract(),
                frame_time.rem_euclid(10.0 * height) / (10.0 * height), height * units];
        }
        let sim = RainSimUniform {
            centres,
            phases,
            eye: camera.position.extend(frame_time).to_array(),
            wind: [wind[0], wind[1], dt, 0.0],
            collision_uv,
            contact_grid: self.contact_grid,
            impact: [
                if self.water_ripples_active() { 1.2 } else { 0.0 },
                f32::from(self.splash_mode != 0), ponlai[0], units,
            ],
            counts: [
                self.particle_count(),
                collision_width,
                collision_height,
                self.splash_particle_count(),
            ],
            water_info: [
                water_boxes.len().min(RAIN_MAX_WATER_VOLUMES) as f32,
                if self.water_field_enabled && !self.water_field_dirty { 1.0 } else { 0.0 },
                0.0, 0.0,
            ],
            // The min lanes' spare w carries each volume's outline slot + 1.
            water_min: water_volume_lanes(water_boxes, |v| {
                [v.minimum[0], v.minimum[1], v.minimum[2], v.mask_lane()]
            }),
            water_max: water_volume_lanes(water_boxes, |v| {
                [v.maximum[0], v.maximum[1], v.maximum[2], 0.0]
            }),
        };
        queue.write_buffer(&self.gpu.sim_uniform_buffer, 0, bytemuck::bytes_of(&sim));

        let sun_scale = (sun_intensity / 250.0).max(0.0).sqrt().clamp(0.28, 1.15);
        let tint = Vec3::from_array(self.tint.map(|channel| channel.clamp(0.0, 1.0)));
        let base = if (tint - Vec3::ONE).length_squared() > 0.0001 {
            tint
        } else {
            Vec3::new(0.72, 0.80, 0.90)
        };
        let sun_color = Vec3::from_array(sun_color).max(Vec3::splat(0.05));
        // Acid drops keep their own colour: sunlight would wash it out, and a dim
        // scene would hide it.
        let lit = if self.acid() {
            tint * sun_scale.max(0.6)
        } else {
            (base * 0.72 + sun_color * 0.28) * sun_scale
        };
        let to_sun = -Vec3::from_array(sun_direction).normalize_or_zero();
        let render = RainRenderUniform {
            ponlai,
            veil: Vec3::new(-0.8 * wind[0], 8.7 * units, -0.8 * wind[1]).normalize().extend(frame_time).to_array(),
            splash_light: to_sun.extend((sun_intensity / 250.0).clamp(0.0, 1.0)).to_array(),
            color: [lit.x, lit.y, lit.z, 1.0],
            look: [f32::from(self.acid()), f32::from(camera_underwater), f32::from(self.fast_vertex), 0.85],
            grid: [f32::from(self.light_grid && self.light_grid_ready), self.light_grid_look[0], self.light_grid_look[1], self.light_grid_look[2]],
            sky: self.relit_sky,
        };
        queue.write_buffer(&self.gpu.render_uniform_buffer, 0, bytemuck::bytes_of(&render));
    }
}

fn water_volume_lanes(
    boxes: &[crate::ocean::WaterVolume],
    pick: impl Fn(&crate::ocean::WaterVolume) -> [f32; 4],
) -> [[f32; 4]; RAIN_MAX_WATER_VOLUMES] {
    let mut lanes = [[0.0; 4]; RAIN_MAX_WATER_VOLUMES];
    for (lane, water) in lanes.iter_mut().zip(boxes) {
        *lane = pick(water);
    }
    lanes
}

/// Bake promoted water into the weather XZ grid. The hot rain compute path then
/// replaces an 8-volume + outline-triangle search with one textureLoad. This is
/// intentionally CPU work: promoted water changes rarely (normally only map/load
/// or an authoring edit), while rain simulation runs every rendered frame.
fn build_rain_water_height_field(
    info: &WeatherOcclusionInfo,
    water_boxes: &[crate::ocean::WaterVolume],
    water_masks: &crate::ocean::OceanMasks,
) -> Vec<[f32; 4]> {
    let mut field = vec![
        [WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT, 0.0, 0.0];
        (info.width * info.height) as usize
    ];
    if water_boxes.is_empty() || info.width == 0 || info.height == 0 {
        return field;
    }
    let extent_x = 1.0 / info.inv_extent_xz[0];
    let extent_z = 1.0 / info.inv_extent_xz[1];
    let step_x = extent_x / info.width as f32;
    let step_z = extent_z / info.height as f32;
    let clamp_range = |lo: f32, hi: f32, origin: f32, inv_extent: f32, size: u32| {
        let a = (((lo - origin) * inv_extent) * size as f32).floor() as i64;
        let b = (((hi - origin) * inv_extent) * size as f32).ceil() as i64;
        (a.clamp(0, size as i64) as u32, b.clamp(0, size as i64) as u32)
    };
    for water in water_boxes.iter().take(RAIN_MAX_WATER_VOLUMES) {
        let (x0, x1) = clamp_range(
            water.minimum[0],
            water.maximum[0],
            info.min_xz[0],
            info.inv_extent_xz[0],
            info.width,
        );
        let (z0, z1) = clamp_range(
            water.minimum[2],
            water.maximum[2],
            info.min_xz[1],
            info.inv_extent_xz[1],
            info.height,
        );
        for z in z0..z1 {
            let world_z = info.min_xz[1] + (z as f32 + 0.5) * step_z;
            for x in x0..x1 {
                let world_x = info.min_xz[0] + (x as f32 + 0.5) * step_x;
                if let Some(slot) = water.mask_slot {
                    if !water_masks.contains(usize::from(slot), [world_x, world_z]) {
                        continue;
                    }
                }
                let cell = &mut field[(z * info.width + x) as usize];
                // Rain falls top-down, so the highest overlapping promoted water
                // is the first physically relevant surface at this XZ.
                if water.maximum[1] > cell[1] {
                    *cell = [water.minimum[1], water.maximum[1], 0.0, 0.0];
                }
            }
        }
    }
    field
}

/// Two-layer cover field (R, G = lowest drawn undersides); an empty or
/// mis-sized `cover` gives a 1x1 no-cover texel (every lookup admits the sky).
fn create_sky_cover_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    cover: &[[f32; 2]],
) -> (wgpu::Texture, wgpu::TextureView) {
    let placeholder = [[super::field::SKY_COVER_NONE; 2]];
    let (width, height, cover) = if cover.len() == (width * height) as usize && width > 0 && height > 0 {
        (width, height, cover)
    } else {
        (1, 1, &placeholder[..])
    };
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA map-wide sky cover field"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(cover),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 8), rows_per_image: Some(height) },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// `RainSystem::sky_share`. Without data nothing is known, and water asks the cover field itself.
fn create_sky_share_texture(device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32, share: &[[u8; 2]]) -> wgpu::TextureView {
    let (width, height, share) = if width > 0 && height > 0 && share.len() == (width * height) as usize {
        (width, height, share)
    } else {
        (1, 1, &[[0_u8; 2]][..])
    };
    use wgpu::util::DeviceExt;
    device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
        label: Some("JKA water sky share"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(share)).create_view(&wgpu::TextureViewDescriptor::default())
}

/// Air gaps under the cover (`field::build_air_gaps`); without data, a texel that
/// calls everything below the cover solid.
fn create_air_gap_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    gaps: &[[u16; 4]],
) -> wgpu::TextureView {
    // -65504, the lowest finite half float.
    let placeholder = [[0xfbff_u16; 4]; 2];
    let (width, height, gaps) = if width > 0 && height > 0 && gaps.len() == 2 * (width * height) as usize {
        (width, height, gaps)
    } else {
        (1, 1, &placeholder[..])
    };
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 2 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA map-wide air under cover"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(gaps),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 8), rows_per_image: Some(height) },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

pub fn create_rain_height_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &'static str,
    width: u32,
    height: u32,
    data: &[[f32; 4]],
    cover_detail: &[[f32; 4]],
    spread: &[[f32; 4]],
    shelter: &[[f32; 4]],
) -> (wgpu::Texture, wgpu::TextureView) {
    let half_width = (width / 2).max(1);
    let with_detail = !cover_detail.is_empty();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: if !shelter.is_empty() { 4 } else if !spread.is_empty() { 3 } else if with_detail { 2 } else { 1 },
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let upload = |mip_level: u32, texels: &[[f32; 4]], width: u32, height: u32| {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 16),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    };
    upload(0, data, width, height);
    if with_detail {
        upload(1, cover_detail, half_width, cover_detail.len() as u32 / half_width);
    }
    if !spread.is_empty() {
        upload(2, spread, width / 4, height / 4);
    }
    if !shelter.is_empty() {
        upload(3, shelter, width / 8, height / 8);
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

pub fn create_rain_sim_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    particle_buffer: &wgpu::Buffer,
    sim_uniform_buffer: &wgpu::Buffer,
    water_mask_buffer: &wgpu::Buffer,
    collision_view: &wgpu::TextureView,
    water_height_view: &wgpu::TextureView,
    contact_view: &wgpu::TextureView,
    visible: &wgpu::Buffer,
    draws: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA GPU rain simulation bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: particle_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: sim_uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(collision_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: visible.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: draws.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: water_mask_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(water_height_view),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(contact_view),
            },
        ],
    })
}

pub(super) fn light_volume_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D3,
            multisampled: false,
        },
        count: None,
    }
}

/// Stand-ins for the light grid's bindings: one black cell.
pub(super) fn no_light_grid(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Sampler, wgpu::Buffer) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("weather without light grid"),
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let info = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("weather without light grid"),
        size: 96,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    (texture.create_view(&Default::default()), sampler, info)
}

/// Without a grid the bindings hold one black cell, which `RainRenderUniform::grid` keeps unread.
fn create_rain_render_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    particles: &wgpu::Buffer,
    uniform: &wgpu::Buffer,
    visible: &wgpu::Buffer,
    grid: Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::Sampler, &wgpu::Buffer)>,
) -> wgpu::BindGroup {
    let none;
    let (volume, cells, sampler, info) = match grid {
        Some(grid) => grid,
        None => {
            none = no_light_grid(device);
            (&none.0, &none.0, &none.1, &none.2)
        }
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA GPU rain render bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: particles.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: visible.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(volume) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(cells) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 6, resource: info.as_entire_binding() },
        ],
    })
}

fn create_rain_gpu_resources(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    camera_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
    wind_noise_texture: &wgpu::Texture,
) -> RainGpuResources {
    // A 1x1 no-surface texture keeps the compute layout valid before the first
    // rain activation. The real map-wide heightfield is allocated lazily.
    let (collision_texture, collision_view) = create_rain_height_texture(
        device,
        queue,
        "JKA rain occlusion placeholder",
        1,
        1,
        &[[WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT, 0.0, 0.0]],
        &[],
        &[],
        &[],
    );
    let (sky_cover_texture, sky_cover_view) = create_sky_cover_texture(device, queue, 1, 1, &[]);
    let air_gap_view = create_air_gap_texture(device, queue, 0, 0, &[]);
    let sky_share_view = create_sky_share_texture(device, queue, 0, 0, &[]);
    let (water_height_texture, water_height_view) = create_rain_height_texture(
        device,
        queue,
        "JKA rain water-height placeholder",
        1,
        1,
        &[[WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT, 0.0, 0.0]],
        &[],
        &[],
        &[],
    );

    // Reuse GrassRenderer's canonical 512x512 GodotGrass wind texture. Rain
    // owns only a view and sampler; there is no second Perlin/domain-warp bake.
    let wind_noise_view = wind_noise_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let wind_noise_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA shared weather wind sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    let particles = vec![
        RainParticle {
            position_state: [0.0; 4],
            velocity_age: [0.0; 4],
            misc: [0.0; 4],
        };
        (RAIN_MAX_PARTICLES + RAIN_MAX_PARTICLES / 8) as usize
    ];
    let particle_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU rain particle state"),
        contents: bytemuck::cast_slice(&particles),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
    });

    // One list for streaks and one for spray. Ripples use the particle buffer tail.
    let visible = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Rain streak and impact indices"),
        size: u64::from(RAIN_MAX_PARTICLES) * 2 * 4,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let draws = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Rain streak and impact draw commands"),
        contents: bytemuck::cast_slice(&[4u32, 0, 0, 0, 6, 0, 0, 0]),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
    });
    let sim_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU rain simulation uniform"),
        contents: bytemuck::bytes_of(&RainSimUniform::zeroed()),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let water_mask_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU rain water outlines"),
        contents: bytemuck::bytes_of(&RainWaterMasks::zeroed()),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let sim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA GPU rain simulation layout"),
        entries: &[
            storage_buffer_entry(0, false, wgpu::ShaderStages::COMPUTE),
            uniform_entry(1, wgpu::ShaderStages::COMPUTE),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            storage_buffer_entry(3, false, wgpu::ShaderStages::COMPUTE),
            storage_buffer_entry(4, false, wgpu::ShaderStages::COMPUTE),
            uniform_entry(5, wgpu::ShaderStages::COMPUTE),
            unfilterable_texture_entry_compute(6),
            unfilterable_texture_entry_compute(7),
        ],
    });
    let side = super::field::CONTACT_SIDE as u32;
    let contact_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Rain contacts on water and inline models"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        mip_level_count: 1,
        sample_count: 1,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let contact_view = contact_texture.create_view(&Default::default());
    let sim_bind_group = create_rain_sim_bind_group(
        device,
        &sim_layout,
        &particle_buffer,
        &sim_uniform_buffer,
        &water_mask_buffer,
        &collision_view,
        &water_height_view,
        &contact_view,
        &visible,
        &draws,
    );
    let sim_shader = crate::renderer::slang_source::no_module(device);
    let sim_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA GPU rain simulation pipeline layout"),
        bind_group_layouts: &[Some(&sim_layout)],
        immediate_size: 0,
    });
    let sim_pipeline = crate::renderer::screen_slang::compute(device, crate::renderer::screen_slang::ComputeShader::RainSim, &wgpu::ComputePipelineDescriptor {
        label: Some("JKA GPU rain simulation pipeline"),
        layout: Some(&sim_pipeline_layout),
        module: &sim_shader,
        entry_point: Some("cs_main"),
        compilation_options: Default::default(),
        cache: crate::pipeline_cache::get().as_ref(),
    });

    let render_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU rain render uniform"),
        contents: bytemuck::bytes_of(&RainRenderUniform::zeroed()),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let render_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA GPU rain render layout"),
        entries: &[
            storage_buffer_entry(0, true, wgpu::ShaderStages::VERTEX),
            uniform_entry(1, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
            storage_buffer_entry(2, true, wgpu::ShaderStages::VERTEX),
            light_volume_entry(3),
            light_volume_entry(4),
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            uniform_entry(6, wgpu::ShaderStages::VERTEX),
        ],
    });
    let render_bind_group = create_rain_render_bind_group(
        device, &render_layout, &particle_buffer, &render_uniform_buffer, &visible, None,
    );
    let render_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA GPU rain render pipeline layout"),
        bind_group_layouts: &[Some(camera_layout), Some(&render_layout)],
        immediate_size: 0,
    });
    let render_shader = crate::renderer::slang_source::no_module(device);

    RainGpuResources {
        contact_texture,
        contact_view,
        _collision_texture: collision_texture,
        collision_view,
        _sky_cover_texture: sky_cover_texture,
        sky_share_view,
        sky_cover_view,
        air_gap_view,
        _water_height_texture: water_height_texture,
        water_height_view,
        wind_noise_view,
        wind_noise_sampler,
        particle_buffer,
        visible,
        draws,
        sim_uniform_buffer,
        water_mask_buffer,
        sim_layout,
        sim_bind_group,
        sim_pipeline,
        render_uniform_buffer,
        render_layout,
        render_bind_group,
        render_pipeline_layout,
        render_shader,
        drop_pipeline: None,
        splash_pipeline: None,
        render_format: surface_format,
        render_samples: sample_count,
    }
}

fn rain_depth_state() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(false),
        depth_compare: Some(camera_depth_compare()),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

fn create_rain_drop_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::Rain, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA GPU rain drop pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_drop"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(rain_depth_state()),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_drop"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

fn create_rain_splash_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::Rain, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA GPU rain splash pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_splash"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(rain_depth_state()),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_splash"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_glass_wind_is_projected_into_lens_space() {
        let camera = Camera::new_with_fov([0.0; 3], 0.0, 80.0);
        let crosswind = crate::ocean::AtmosphericWind {
            speed: 180.0,
            direction: 90.0,
            gust: 0.0,
            shift: 0.0,
        };
        let cross = rain_glass_wind_lens(&camera, crosswind, 0.0);
        assert!((cross[0] - 180.0).abs() < 0.001);
        assert!(cross[1].abs() < 0.001);
        assert!(cross[2].abs() < 0.001);

        let headwind = crate::ocean::AtmosphericWind {
            speed: 180.0,
            direction: 180.0,
            gust: 0.0,
            shift: 0.0,
        };
        let head = rain_glass_wind_lens(&camera, headwind, 0.0);
        assert!(head[0].abs() < 0.001);
        assert!(head[1].abs() < 0.001);
        assert!((head[2] - 180.0).abs() < 0.001);
    }
}
