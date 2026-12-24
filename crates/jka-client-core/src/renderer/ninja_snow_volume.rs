//! Standalone analytical height fog uses scene depth and the weather roof field.
//! With the veil enabled, keep the two media together for correct light transport.
//! Fluid Ninja Live Snow level volume on the UE 5.6 volumetric fog port
//! (`ninja_fog`): the level ExponentialHeightFog (MaterialSetupCS medium plus
//! the analytic fog beyond the volume) and the FVOL 200m passive snowdust
//! (SurfaceAlignedVolumes VolumetricRender_0 with MI_FVOL_PASSIVE_Blizzard).
//!
//! Host adapters, each a JKA stand-in for a UE input that does not exist:
//! * Landscape height for the snowdust's RenderTargetDI: either the BSP snow
//!   surfaces (`r_snowDrift 1`) or the weather field's top surface where it is
//!   open to the sky (`r_snowDrift 2`, only while JKA snow weather is on).
//! * The emitter owner (the stage pawn) is the camera.
//! * The height fog's level Z is the median open-sky ground of the map.
//! * SkyAtmosphere SKY_DISTANT_LUM / view-distance sky light: the skybox mean.
//!
//! The Stage 2 sim's HVOL (NinjaLive_Large_FluidSim HVolumeRender with
//! MI_HVOL_SIM_trail4_gray: the low snow blowing around the pawn) is this
//! instance's `ninja_hvol` output. It reads the Stage 2 velocity-density export
//! (`surface_deformation`, which runs the sim for snow weather on request) and
//! takes the same landscape height as the snowdust.
//!
//! JKA sand weather runs all of this as the Sand level (`SnowLevel::Sand`):
//! MI_FVOL_PASSIVE_SandStorm, MI_HVOL_SIM_trail4 (a 20 m tall box) and that
//! level's height fog.
use crate::renderer::slang_source::{slang_file, SlangSource};
use super::environment::snow::{SnowSource, spawn_snow_shell_job};
use super::ninja_fog::{
    VolumeApply, VolumeConfig, VolumeParams, VolumePipelines, VolumeTarget, VolumeView,
    encode_volume, encode_volume_apply,
};
use super::ninja_hvol as hvol;

#[path = "ninja_snow_haze.rs"]
pub mod haze;
use super::{AssetSearchPath, Mat4, Renderer, Vec2, Vec3};
use crate::scene::DirectionalSun;
use crate::surface_deformation::SNOW_SHELL_CHUNK_SIZE;
use crate::weather::slope::SlopeField;
use bytemuck::{Pod, Zeroable};
use jka_ninja::{FogImage, SnowLevel};
use std::sync::{Arc, mpsc};

/// Snow level runtime (queried): r.VolumetricFog.GridPixelSize 8, height fog
/// VolumetricFogDistance 20000, VolumetricFogScatteringDistribution .2.
const SNOW_VOLUME: VolumeConfig = VolumeConfig { grid_pixel_size: 8, fog_distance_cm: 20_000.0, phase_g: 0.2 };

const CM_PER_UNIT: f32 = 2.54;
/// User.SampleGridResolution: the landscape-sampled Grid2D.
const GRID: usize = 128;
/// User.HVOLResolution: the RenderTargetDI the material reads.
const TARGET: usize = 256;
/// User.EmitterExtents 200 m.
const EXTENT_UNITS: f32 = 20_000.0 / CM_PER_UNIT;

/// A level's ExponentialHeightFog (queried). FExponentialHeightFogSceneInfo
/// divides density and falloff by 1000. First and second fog.
struct LevelFog {
    density: [f32; 2],
    falloff: [f32; 2],
    second_height_cm: f32,
    inscattering: [f32; 3],
    max_opacity: f32,
    /// VolumetricFogAlbedo, linear.
    albedo: [f32; 3],
}
const SNOW_FOG: LevelFog = LevelFog {
    density: [0.01, 0.043],
    falloff: [0.12, 1.0],
    second_height_cm: 1000.0,
    inscattering: [0.342628, 0.460456, 0.791667],
    max_opacity: 0.7,
    albedo: [1.0; 3],
};
/// Sand level: VolumetricFogAlbedo (238, 189, 149).
const SAND_FOG: LevelFog = LevelFog {
    density: [0.02, 0.02],
    falloff: [0.04, 0.1],
    second_height_cm: 10_000.0,
    inscattering: [0.056031, 0.244989, 0.619792],
    max_opacity: 0.05,
    albedo: [0.854993, 0.508881, 0.300544],
};
/// Acid rain's vapour, drawn by the same open-sky haze pass. My own values, not a
/// level's: thicker than the snow's and low to the ground. The colour is
/// `r_acidRainColor`.
const ACID_FOG: LevelFog = LevelFog {
    density: [0.05, 0.07],
    falloff: [0.12, 0.6],
    second_height_cm: 600.0,
    inscattering: [0.0; 3],
    max_opacity: 0.6,
    albedo: [1.0; 3],
};
/// Sky and sun light on the vapour, and the far haze beyond the near range.
const ACID_AMBIENT: f32 = 0.45;
const ACID_SUN: f32 = 0.5;

/// The rain colour (as picked, display space) as linear vapour, slightly greyed so
/// it reads as mist rather than paint.
pub(super) fn acid_vapour(tint: [f32; 3]) -> Vec3 {
    let linear = Vec3::from_array(tint.map(|c| c.clamp(0.0, 1.0).powf(2.2)));
    Vec3::splat(linear.dot(Vec3::new(0.2126, 0.7152, 0.0722))).lerp(linear, 0.75)
}

fn level_fog(level: SnowLevel) -> &'static LevelFog {
    match level { SnowLevel::Snow => &SNOW_FOG, SnowLevel::Sand => &SAND_FOG }
}
/// FSceneRenderer::InitFogConstants MaxObserverHeightDifference.
const MAX_OBSERVER_HEIGHT_DIFFERENCE_CM: f32 = 65_536.0;
/// Time-driven terms (.6, .1, .02 per second) all repeat after 50 s.
const MATERIAL_TIME_PERIOD_S: f64 = 50.0;
/// Authored horizontal animation speeds (noise UV per second) steered by the
/// weather wind at strength 1: FVOL V-OffsetAnimated .6, FVOL Noise1 (0, .1),
/// HVOL Noise1OffsetAnimated (-.04, .14).
const DUST_DENSITY_PAN: f32 = 0.6;
const DUST_NOISE_PAN: f32 = 0.1;
const TRAIL_NOISE_PAN: f32 = 0.145_602_2;
/// Stage 2 DirectVelocity magnitude, sim UV units: Snow (0, .4), Sand (0, .2).
pub(in crate::renderer) fn stage2_direct_speed(level: SnowLevel) -> f32 {
    match level { SnowLevel::Snow => 0.4, SnowLevel::Sand => 0.2 }
}
/// Sand HVOL Noise1 flow phase per second, TIME * FlowSpeed .5 * .7 *
/// sqrt(Noise1Scale 3 * (1, 1, Z/max(X, Y) .4)): XY and Z.
const TRAIL_FLOW_SPEED: [f64; 2] = [0.606_217_8, 0.383_405_8];
/// MI_HVOL_SIM_trail4 Albedo: at this `r_sandCloudColor` the sand clouds keep
/// their authored colours; other values scale them.
const SAND_CLOUD_REFERENCE: [f32; 3] = crate::ui::SAND_CLOUD_COLOR_DEFAULT;

const DENSITY_IMAGE: FogImage = FogImage {
    qpath: "textures/japro/t_noisetemplate1.png",
    size: [1024, 1024, 0],
    srgb: true,
};
const NOISE_IMAGE: FogImage = FogImage {
    qpath: "textures/japro/fog/volume_noise2.dds",
    size: [128, 128, 128],
    // Same asset and colour space as Fog_Mist's VolumeNoise2 (DXGI 91).
    srgb: true,
};
/// MI_HVOL_SIM_trail4_gray AddHeightMap: T_LowResBlurredNoise_sRGB (sRGB, wrap).
const ADD_HEIGHT_IMAGE: FogImage = FogImage {
    qpath: "textures/japro/t_lowresblurrednoise_srgb.png",
    size: [64, 64, 0],
    srgb: true,
};
/// HVOL lighting cache at half the 512 x 102 x 512 voxel resolution, as
/// Fog_Mist's. The Sand box is twice as tall (20 m, 205 voxels).
fn hvol_cache_size(level: SnowLevel) -> [u32; 3] {
    match level { SnowLevel::Snow => [256, 51, 256], SnowLevel::Sand => [256, 102, 256] }
}
/// Level constants of ninja_snow_volume.wgsl and ninja_snow_hvol.wgsl.
fn level_constants_slang(level: SnowLevel) -> String {
    let [r, g, b] = level_fog(level).albedo;
    format!("static const bool SNOW_CLOUD_KEEPS_HUE = {};\nstatic const float3 SNOW_FOG_ALBEDO = float3({r:.6}, {g:.6}, {b:.6});\n{}",
        matches!(level, SnowLevel::Sand), jka_ninja::snow_volume_level_slang(level))
}

/// The same for the WGSL swirls (HVOL), with their box.
fn level_constants_wgsl(level: SnowLevel) -> String {
    let (extent, resolution, keep_hue) = match level {
        SnowLevel::Snow => ("1000.0", "102.0", false),
        SnowLevel::Sand => ("2000.0", "205.0", true),
    };
    let [r, g, b] = level_fog(level).albedo;
    format!("const SNOW_HVOL_EXTENT_Y_CM: f32 = {extent};\nconst SNOW_HVOL_RESOLUTION_Y: f32 = {resolution};\n\
        const SNOW_CLOUD_KEEPS_HUE: bool = {keep_hue};\nconst SNOW_FOG_ALBEDO: vec3<f32> = vec3<f32>({r:.6}, {g:.6}, {b:.6});\n{}",
        jka_ninja::snow_volume_level_wgsl(level))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SnowVolumeUniform {
    component: [f32; 4],
    height_grid: [f32; 4],
    time_sky: [f32; 4],
    fog_first: [f32; 4],
    fog_second: [f32; 4],
    trail: [f32; 4],
    cloud_tint: [f32; 4],
    /// The snow light's sun: linear colour, host intensity.
    light_sun: [f32; 4],
    /// The snow light's sky hue (peak 1) for the host ambient, 1.
    light_ambient: [f32; 4],
    /// Wind-steered horizontal noise offsets: FVOL density xy, FVOL noise zw.
    wind_pan: [f32; 4],
    /// HVOL noise offset xy, Sand HVOL noise flow phase zw (XY, Z).
    wind_trail: [f32; 4],
}

/// `r_snowDrift`: where the snowdust lies.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SnowDriftPlacement {
    #[default]
    Off,
    /// BSP snow surfaces, whatever the weather.
    SnowSurfaces,
    /// Any ground open to the sky while JKA snow weather is on.
    Outside,
}

impl SnowDriftPlacement {
    pub fn from_cvar(value: u8) -> Self {
        match value {
            1 => Self::SnowSurfaces,
            2 => Self::Outside,
            _ => Self::Off,
        }
    }
}

/// Snow weather light (`r_snowLightStrength`, `r_snowSunColor`, `r_snowSunScale`,
/// `r_snowSkyColor`): while JKA snow weather is on, the sun and sky blend
/// toward these. Every snow part (ground, flakes, clouds, haze) reads the
/// shifted light; with relighting on, the relit map does as well.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::renderer) struct SnowLightShift {
    pub(in crate::renderer) strength: f32,
    pub(in crate::renderer) sun_color: [f32; 3],
    pub(in crate::renderer) sun_scale: f32,
    pub(in crate::renderer) sky_color: [f32; 3],
}

fn peak_rgb(rgb: [f32; 3]) -> f32 {
    rgb.into_iter().fold(0.0f32, |a, c| a.max(c.max(0.0)))
}

/// Blends the hue of `rgb` toward `target` by `weight` and keeps its peak.
fn shift_hue(rgb: [f32; 3], target: [f32; 3], weight: f32) -> [f32; 3] {
    let (peak, target_peak) = (peak_rgb(rgb), peak_rgb(target));
    if !(target_peak > 1e-6) { return rgb; }
    let from = if peak > 1e-6 { rgb.map(|c| c.max(0.0) / peak) } else { [1.0; 3] };
    let mixed: [f32; 3] = std::array::from_fn(|i| from[i] + (target[i].max(0.0) / target_peak - from[i]) * weight);
    let mixed_peak = peak_rgb(mixed).max(1e-6);
    let scale = if peak > 1e-6 { peak } else { 1.0 };
    mixed.map(|c| c / mixed_peak * scale)
}

/// Values of `r_snowDust` and `r_snowSwirls` besides 0.
const VOLUMETRIC: u8 = 1;
const CHEAP: u8 = 2;
/// Sky light of the cheap clouds, between the volumetric swirls and sunlit snow in ffa3's yard, by eye.
const CHEAP_AMBIENT: f32 = 0.7;

#[derive(Default)]
pub(in crate::renderer) struct NinjaSnowVolumeState {
    /// Snow, or Sand while JKA sand weather is on. The fields below hold that
    /// weather's settings (`r_snow*` or `r_sand*`).
    pub(in crate::renderer) level: SnowLevel,
    pub(in crate::renderer) placement: SnowDriftPlacement,
    pub(in crate::renderer) haze: bool,
    /// `r_snowDust`: `VOLUMETRIC` is the snowdust veil (FVOL), `CHEAP` the smoke sprites.
    pub(in crate::renderer) dust: u8,
    /// `r_snowSwirls`: `VOLUMETRIC` is the low swirling snow (HVOL), `CHEAP` the ground fog.
    pub(in crate::renderer) swirls: u8,
    /// `r_snowGround`: exposed ground takes MI_Snow_Composite while snowing.
    pub(in crate::renderer) ground: bool,
    /// `r_snowGroundLight`: 0 map light, 1 overcast.
    pub(in crate::renderer) ground_light: u8,
    /// `r_snowSkyContribution` 0..1: how far overcast follows the sky light a surface gets.
    pub(in crate::renderer) sky_contribution: f32,
    /// The map's sky share is still being traced (`sync_overcast_sky`).
    pub(in crate::renderer) overcast_waiting: bool,
    /// `r_snowGroundColor`, linear RGB.
    pub(in crate::renderer) ground_color: [f32; 3],
    /// `r_snowSlopeDrift`: how far slopes push the Stage 2 sim's snow downhill.
    pub(in crate::renderer) slope_drift: f32,
    slopes: Option<Slopes>,
    /// `r_snowMelt` 0..2 (0 in sand weather).
    pub(in crate::renderer) melt: u8,
    /// Where the snow has melted, while `melt` is on and snow covers the ground.
    pub(in crate::renderer) melt_mask: Option<crate::weather::melt::MeltMask>,
    /// `r_snowCloudColor`, linear RGB: the snowdust and swirl colour.
    pub(in crate::renderer) cloud_color: [f32; 3],
    /// `r_snowLight*`: the weather light shift while it snows.
    pub(in crate::renderer) light: SnowLightShift,
    /// Wind-steered noise offsets (FVOL density xy, FVOL noise xy, HVOL xy),
    /// integrated per frame and wrapped to the textures' unit period.
    wind_pan: [f32; 6],
    wind_clock: Option<f32>,
    /// Inputs last written to the weather surface uniform for the snow ground
    /// (occlusion ready, light mode, sun, sky); 0 = nothing written.
    ground_uniform: u64,
    map: Option<Arc<SnowSource>>,
    // Outer None means the map's weather field has not finished building yet.
    haze_height: Option<Option<f32>>,
    /// `haze::OpenSky` of this map's weather field.
    open_sky: Option<haze::OpenSky>,
    analytical: Option<haze::Haze>,
    analytical_active: bool,
    veil_active: bool,
    ready: Option<Box<Gpu>>,
    failed: bool,
    /// The cheap clouds, kept only while selected; `*_active`: drawn this frame.
    smoke: Option<super::snow_clouds::Smoke>,
    smoke_failed: bool,
    smoke_active: bool,
    ground_fog: Option<super::snow_clouds::GroundFog>,
    ground_fog_active: bool,
    active: bool,
    pub(in crate::renderer) trail_active: bool,
}

/// This map's slopes, from the weather field they were asked for.
struct Slopes {
    source: Arc<crate::weather::CpuField>,
    job: Option<mpsc::Receiver<SlopeField>>,
    built: Option<Arc<SlopeField>>,
}

struct HeightBuild {
    key: (SnowDriftPlacement, Vec2),
    texels: Vec<[f32; 2]>,
}

struct Swirls {
    pipeline: hvol::Pipeline,
    params: wgpu::Buffer,
    target: Option<([u32; 2], hvol::Target)>,
    frame: u32,
}

struct Gpu {
    level: SnowLevel,
    format: wgpu::TextureFormat,
    volume: VolumePipelines,
    swirls: Option<Swirls>,
    veil_haze: bool,
    target: Option<VolumeTarget>,
    frame_number: u32,
    group: wgpu::BindGroup,
    inputs: MaterialInputs,
    /// `surface_deformation.ninja_generation()` of the bound velocity-density view.
    vd_generation: Option<u64>,
    uniform: wgpu::Buffer,
    height: wgpu::Texture,
    height_key: Option<(SnowDriftPlacement, Vec2)>,
    job: Option<mpsc::Receiver<HeightBuild>>,
}

/// Everything in the material group but the Stage 2 export, which is rebound
/// whenever the sim is recreated.
struct MaterialInputs {
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    density: wgpu::TextureView,
    height: wgpu::TextureView,
    noise: wgpu::TextureView,
    wrap: wgpu::Sampler,
    add_height: wgpu::TextureView,
    clamp: wgpu::Sampler,
    no_vd: wgpu::TextureView,
}

impl MaterialInputs {
    fn group(&self, device: &wgpu::Device, vd: Option<&wgpu::TextureView>) -> wgpu::BindGroup {
        let view = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja snow volume material"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                view(1, &self.density),
                view(2, &self.height),
                view(3, &self.noise),
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.wrap) },
                view(5, vd.unwrap_or(&self.no_vd)),
                view(6, &self.add_height),
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&self.clamp) },
            ],
        })
    }
}

impl NinjaSnowVolumeState {
    /// Whether Overcast is on and depends on the sky a surface sees.
    pub(in crate::renderer) fn overcast_uses_sky(&self) -> bool {
        self.ground_light != 0 && self.sky_contribution > 0.0
    }

    /// Overcast as the shaders read it: 0 off, else 1 + the sky contribution.
    /// Off while the sky share is traced: the coarse weather cover would show hard edges.
    pub(in crate::renderer) fn overcast(&self) -> f32 {
        if self.ground_light == 0 || self.overcast_waiting { 0.0 } else { 1.0 + self.sky_contribution.clamp(0.0, 1.0) }
    }
}

impl Renderer {
    /// Weight of the snow weather light: `r_snowLightStrength` while JKA snow
    /// weather is on. A step rather than a fade, so Baked relighting
    /// recomposes once when snow starts or stops.
    pub(in crate::renderer) fn snow_light_weight(&self) -> f32 {
        let snowing = self.weather.snow.enabled && self.weather.snow.density_scale > 0.001;
        if snowing { self.ninja_snow_volume.light.strength.clamp(0.0, 1.0) } else { 0.0 }
    }

    /// JKA snow weather paints exposed ground (`r_snowGround`). Also read by the
    /// map install, so the first world variant already has the receiver.
    pub(in crate::renderer) fn weather_snow_ground_wanted(&self) -> bool {
        jka_ninja::INCLUDED && self.ninja_snow_volume.ground
            && self.weather.snow.enabled && self.weather.snow.density_scale > 0.001
    }

    /// Clock for the snow wind's gusts and shifts (the frame clock).
    pub(in crate::renderer) fn snow_wind_seconds(&self) -> f32 {
        self.scene_time.unwrap_or_else(|| self.started.elapsed().as_secs_f32())
    }

    /// Hash input for caches keyed on the snow light (0 = no shift).
    pub(in crate::renderer) fn snow_light_key(&self) -> u64 {
        let weight = self.snow_light_weight();
        if weight <= 0.0 { return 0; }
        let light = self.ninja_snow_volume.light;
        crate::pipeline_jobs::hash_config(&(weight.to_bits(), light.sun_color.map(f32::to_bits),
            light.sun_scale.to_bits(), light.sky_color.map(f32::to_bits))).max(1)
    }

    pub(in crate::renderer) fn snow_shift_sun(&self, mut sun: DirectionalSun) -> DirectionalSun {
        let weight = self.snow_light_weight();
        if weight <= 0.0 { return sun; }
        let light = self.ninja_snow_volume.light;
        sun.color = shift_hue(sun.color, light.sun_color, weight);
        sun.intensity *= 1.0 + (light.sun_scale.max(0.0) - 1.0) * weight;
        sun
    }

    pub(in crate::renderer) fn snow_shift_sky(&self, rgb: [f32; 3]) -> [f32; 3] {
        let weight = self.snow_light_weight();
        if weight <= 0.0 { return rgb; }
        shift_hue(rgb, self.ninja_snow_volume.light.sky_color, weight)
    }

    /// The sun every snow part is lit by: the relit sun (already shifted)
    /// with relighting on, else the scene sun shifted by the snow light.
    pub(in crate::renderer) fn snow_sun(&self) -> DirectionalSun {
        if self.sun_override { self.relit_sun() } else { self.snow_shift_sun(self.active_sun()) }
    }

    /// The sky every snow part is lit by: the relighting sky resolver
    /// (`vanilla_sky_rgb`), shifted by the snow light.
    pub(in crate::renderer) fn snow_sky_rgb(&self) -> Option<[f32; 3]> {
        self.vanilla_sky_rgb().map(|rgb| self.snow_shift_sky(rgb))
    }

    /// Keeps the melt mask (`r_snowMelt`) for this map's snow, lets the lit saber
    /// blades and weapon impacts melt more of it, and binds it. Dropping it brings the snow back.
    fn update_snow_melt(&mut self, ground: bool, camera: Vec3) {
        const MAX_BLADES: usize = 16;
        const MAX_CAMERA_DISTANCE: f32 = 4096.0;
        let field = self.weather.rain.shared_field().filter(|_| ground && self.ninja_snow_volume.melt != 0).cloned();
        if let Some(field) = field {
            let mut blades: Vec<(f32, (Vec3, Vec3))> = self.cloud_foreground.iter().filter_map(|blade| {
                let (a, b) = (Vec3::from(blade.start), Vec3::from(blade.end));
                let distance = a.distance(camera);
                (a.is_finite() && b.is_finite() && distance <= MAX_CAMERA_DISTANCE).then_some((distance, (a, b)))
            }).collect();
            blades.sort_by(|a, b| a.0.total_cmp(&b.0));
            let blades: Vec<(Vec3, Vec3)> = blades.into_iter().take(MAX_BLADES).map(|(_, blade)| blade).collect();
            let seconds = self.snow_wind_seconds();
            let mask = &mut self.ninja_snow_volume.melt_mask;
            if mask.as_ref().is_none_or(|mask| !mask.is_for(&field)) {
                *mask = Some(crate::weather::melt::MeltMask::new(field));
            }
            if let Some(mask) = mask { mask.update(&self.device, &self.queue, &blades, &self.snow_impacts, seconds); }
        } else {
            self.ninja_snow_volume.melt_mask = None;
        }
        let view = self.ninja_snow_volume.melt_mask.as_ref().and_then(|mask| mask.view())
            .unwrap_or(&self.shadow_resources.snow_melt_fallback).clone();
        if self.shadow_resources.snow_melt_view != view {
            self.shadow_resources.snow_melt_view = view;
            self.rebuild_weather_surface_receiver_bind_group();
        }
    }

    pub(in crate::renderer) fn prepare_ninja_snow_volume(
        &mut self, draw_world: bool, camera_position: Vec3, player_position: Option<Vec3>,
    ) -> bool {
        let volumes = self.prepare_snow_volumes(draw_world, camera_position);
        let clouds = self.prepare_snow_clouds(draw_world, camera_position, player_position);
        self.ninja_snow_volume.active = volumes || clouds;
        self.ninja_snow_volume.active
    }

    /// The clouds of `r_snowDust 2` and `r_snowSwirls 2`, and acid rain's smoke.
    fn prepare_snow_clouds(&mut self, draw_world: bool, camera: Vec3, player: Option<Vec3>) -> bool {
        use super::snow_clouds::{CloudLight, GroundFog, Smoke};
        let snowing = self.weather.snow.enabled && self.weather.snow.density_scale > 0.001;
        let acid = (self.weather.rain.enabled && self.weather.rain.acid() && self.weather.rain.acid_fumes)
            .then(|| acid_vapour(self.weather.rain.tint));
        let state = &mut self.ninja_snow_volume;
        (state.smoke_active, state.ground_fog_active) = (false, false);
        let here = draw_world && self.world.is_some() && match state.placement {
            SnowDriftPlacement::Off => false,
            SnowDriftPlacement::SnowSurfaces => self.world.as_ref().is_some_and(|world| world.snow_shell.has_snow()),
            SnowDriftPlacement::Outside => snowing,
        };
        // Acid rain's blowing fumes are these sprites (`r_acidRainFumes`).
        let acid_here = acid.is_some() && draw_world && self.world.is_some();
        let (smoke, fog) = (acid_here || (here && state.dust == CHEAP), here && state.swirls == CHEAP);
        if !smoke { state.smoke = None; }
        if !fog { state.ground_fog = None; }
        // The client only tracks limbs while something uses them.
        jka_river::river_ninja::set_ground_fog_requested(fog);
        if !smoke && !fog { return false; }
        self.ensure_weather_occlusion();
        let Some(field) = self.weather.rain.shared_field().cloned() else { return false };

        let key = (self.scene_format(), self.msaa_samples > 1);
        let sun = self.snow_sun();
        let sky = self.snow_sky_rgb().map_or(Vec3::ONE, |rgb| {
            let peak = peak_rgb(rgb);
            if peak > 1e-6 { Vec3::from_array(rgb).max(Vec3::ZERO) / peak } else { Vec3::ONE }
        });
        // The volumetric swirls' white ambient (`light_ambient`) with the haze's sun.
        let light = CloudLight {
            ambient: sky * CHEAP_AMBIENT,
            sun: haze_sun(&sun),
            to_sun: -Vec3::from_array(sun.direction).normalize_or_zero(),
            color: Vec3::from_array(self.ninja_snow_volume.cloud_color),
        };
        let seconds = self.snow_wind_seconds();
        let smoke_light = match acid {
            Some(color) => CloudLight { ambient: Vec3::splat(CHEAP_AMBIENT), color, ..light },
            None => light,
        };
        if smoke {
            let state = &mut self.ninja_snow_volume;
            if state.smoke.as_ref().is_some_and(|smoke| smoke.key() != key) { state.smoke = None; }
            if state.smoke.is_none() && !state.smoke_failed {
                let made = AssetSearchPath::open_game(&self.base, self.detail_texture_game.as_deref())
                    .map_err(|error| error.to_string())
                    .and_then(|mut assets| Smoke::new(&self.device, &self.queue, &mut assets, key));
                match made {
                    Ok(made) => state.smoke = Some(made),
                    Err(error) => {
                        log::warn!("[SNOW] smoke sprites unavailable ({error})");
                        state.smoke_failed = true;
                    }
                }
            }
            if let Some(smoke) = &mut state.smoke {
                state.smoke_active = smoke.prepare(&self.device, &mut self.pipeline_jobs, Some(&field), camera,
                    self.weather_wind.sanitize().at(seconds), smoke_light, seconds);
            }
        }
        if fog {
            let state = &mut self.ninja_snow_volume;
            if state.ground_fog.as_ref().is_none_or(|fog| !fog.is_for(key, &field)) {
                state.ground_fog = Some(GroundFog::new(&self.device, &self.queue, key, field));
            }
            if let Some(fog) = &mut state.ground_fog {
                let actors = self.river_ninja_entities.as_deref().map(Vec::as_slice).unwrap_or(&[]);
                state.ground_fog_active = fog.prepare(&self.device, &self.queue, &mut self.pipeline_jobs,
                    player.unwrap_or(camera), actors, self.weather_wind.sanitize().at(seconds), light, seconds);
            }
        }
        self.ninja_snow_volume.smoke_active || self.ninja_snow_volume.ground_fog_active
    }

    /// Hands the Stage 2 sim this map's slopes (`r_snowSlopeDrift`, `r_sandSlopeDrift`),
    /// built once on a worker. The strength is relative to the level's own wind, as in
    /// the Snow level's Stage 1.
    pub(in crate::renderer) fn sync_snow_slope(&mut self) {
        let drift = self.ninja_snow_volume.slope_drift;
        if !(drift > 0.0) || !self.surface_deformation.runs_ninja_composite() {
            self.surface_deformation.set_ninja_slope(None);
            return;
        }
        self.ensure_weather_occlusion();
        let Some(field) = self.weather.rain.shared_field() else {
            self.surface_deformation.set_ninja_slope(None);
            return;
        };
        let slopes = &mut self.ninja_snow_volume.slopes;
        if slopes.as_ref().is_none_or(|slopes| !Arc::ptr_eq(&slopes.source, field)) {
            let (tx, rx) = mpsc::channel();
            let source = Arc::clone(field);
            spawn_snow_shell_job(move || { let _ = tx.send(SlopeField::build(&source)); });
            *slopes = Some(Slopes { source: Arc::clone(field), job: Some(rx), built: None });
        }
        let built = slopes.as_mut().and_then(|slopes| {
            match slopes.job.as_ref().map(mpsc::Receiver::try_recv) {
                Some(Ok(field)) => { slopes.built = Some(Arc::new(field)); slopes.job = None; }
                Some(Err(mpsc::TryRecvError::Disconnected)) => slopes.job = None,
                Some(Err(mpsc::TryRecvError::Empty)) | None => {}
            }
            slopes.built.clone()
        });
        let level = self.surface_deformation.weather_level();
        let strength = drift * stage2_direct_speed(level) / stage2_direct_speed(SnowLevel::Snow);
        self.surface_deformation.set_ninja_slope(built.map(|slopes| (slopes, strength)));
    }

    /// Builds this map's open-sky volume once and binds it to the fog when done.
    fn sync_open_sky(&mut self) {
        if self.ninja_snow_volume.open_sky.is_none() {
            self.ensure_weather_occlusion();
            self.ninja_snow_volume.open_sky = self.weather.rain.shared_field().cloned().map(haze::OpenSky::build);
        }
        let Some(sky) = self.ninja_snow_volume.open_sky.as_mut().filter(|sky| !sky.is_ready()) else { return };
        if sky.poll(&self.device, &self.queue) {
            self.rebuild_world_froxel_bind_group();
        }
    }

    /// Sky light in the haze: dimmer where no fog density is authored.
    fn snow_ambient_scale(&self) -> f32 {
        if self.weather.fog.snow_fog.is_some() || self.weather.fog.volumetric_density_color().3 > 0.001 { 1.0 } else { 0.28 }
    }

    fn prepare_snow_volumes(&mut self, draw_world: bool, camera_position: Vec3) -> bool {
        self.ninja_snow_volume.active = false;
        self.ninja_snow_volume.trail_active = false;
        self.ninja_snow_volume.veil_active = false;
        self.ninja_snow_volume.analytical_active = false;
        let Some(world) = self.world.as_ref().filter(|world| draw_world && world.froxel_bind_group.is_some()) else {
            return false;
        };
        let source = world.snow_shell.source.clone();
        let has_snow_surfaces = world.snow_shell.has_snow();
        let skybox = if world.primary_skybox.is_some() { world.sky_average } else { [0.0; 3] };
        // SKY_DISTANT_LUM and the host ambient follow the shared snow sky.
        let snow_sky = self.snow_sky_rgb();
        let sky = snow_sky.unwrap_or(skybox);
        let ambient = snow_sky.map_or([1.0; 3], |rgb| {
            let peak = peak_rgb(rgb);
            if peak > 1e-6 { rgb.map(|c| c.max(0.0) / peak) } else { [1.0; 3] }
        });
        let light_sun = self.snow_sun();
        let seconds = self.snow_wind_seconds();
        let acid = (self.weather.rain.enabled && self.weather.rain.acid() && self.weather.rain.acid_haze)
            .then(|| acid_vapour(self.weather.rain.tint));
        let (heading, strength) = self.weather_wind.ue_heading(seconds);
        let state = &mut self.ninja_snow_volume;
        if state.map.as_ref().is_none_or(|old| !Arc::ptr_eq(old, &source)) {
            *state = NinjaSnowVolumeState {
                level: state.level, placement: state.placement, haze: state.haze, dust: state.dust, swirls: state.swirls, ground: state.ground,
                ground_light: state.ground_light, sky_contribution: state.sky_contribution, ground_color: state.ground_color, melt: state.melt,
                slope_drift: state.slope_drift,
                cloud_color: state.cloud_color, light: state.light, ..Default::default()
            };
            state.map = Some(source.clone());
        }
        let snowing = self.weather.snow.enabled && self.weather.snow.density_scale > 0.001;
        let snow_haze = jka_ninja::INCLUDED && state.haze && snowing;
        // Snow's own haze wins if both fall at once.
        let acid = acid.filter(|_| !snow_haze);
        let placement = match state.placement {
            SnowDriftPlacement::SnowSurfaces if jka_ninja::INCLUDED && has_snow_surfaces => SnowDriftPlacement::SnowSurfaces,
            SnowDriftPlacement::Outside if jka_ninja::INCLUDED && snowing => SnowDriftPlacement::Outside,
            _ => SnowDriftPlacement::Off,
        };
        let placement = if acid.is_none() && (state.dust == VOLUMETRIC || state.swirls == VOLUMETRIC) { placement } else { SnowDriftPlacement::Off };
        let haze_wanted = snow_haze || acid.is_some();
        let failed = state.failed;
        let swirls = state.swirls == VOLUMETRIC;
        let level = state.level;
        let ground = self.weather_snow_ground_wanted();
        self.set_weather_snow_level(level);
        // The HVOL drifts on the Stage 2 sim and the snow ground reads it, so
        // it runs whatever r_footprints selects.
        self.set_weather_snow_sim((placement != SnowDriftPlacement::Off && swirls && !failed) || ground);
        // Snow ground: the composite receiver on exposed ground. Exposure is
        // the weather occlusion field the rain shelter rule uses.
        self.set_weather_snow_ground(ground);
        // The weather surface uniform carries the occlusion field and the snow
        // light inputs; snowing without rain does not refresh it per frame.
        if ground { self.ensure_weather_occlusion(); }
        self.update_snow_melt(ground, camera_position);
        let key = if ground {
            let sun = self.snow_sun();
            crate::pipeline_jobs::hash_config(&(
                self.weather.rain.occlusion_ready(),
                self.ninja_snow_volume.overcast().to_bits(),
                sun.direction.map(|v| (v * 512.0).round() as i32),
                sun.color.map(f32::to_bits),
                sun.intensity.to_bits(),
                self.snow_ground_sky_rgb8(),
                self.ninja_snow_volume.ground_color.map(f32::to_bits),
                (self.snow_light_key(), level, self.ninja_snow_volume.melt,
                    self.shadow_resources.snow_melt_view != self.shadow_resources.snow_melt_fallback),
            )).max(1)
        } else { 0 };
        if key != self.ninja_snow_volume.ground_uniform {
            self.ninja_snow_volume.ground_uniform = key;
            self.update_weather_surface_uniform();
        }
        if haze_wanted || self.weather.fog.snow_fog.is_some() { self.sync_open_sky(); }
        let state = &mut self.ninja_snow_volume;
        if placement == SnowDriftPlacement::Off && !haze_wanted {
            // The volume grid is large; keep nothing while unused.
            state.ready = None;
            return false;
        }
        if placement == SnowDriftPlacement::Outside || (haze_wanted && state.haze_height.is_none()) {
            self.ensure_weather_occlusion();
        }
        let key = (self.scene_format(), self.msaa_samples > 1);
        let field = self.weather.rain.cpu_field();
        let ambient_scale = self.snow_ambient_scale();
        let state = &mut self.ninja_snow_volume;
        if haze_wanted && state.haze_height.is_none() {
            state.haze_height = field.map(|field| field.open_ground_median());
        }
        let open_sky_ready = state.open_sky.as_ref().is_some_and(haze::OpenSky::is_ready);
        let haze_height = state.haze_height.flatten().filter(|_| haze_wanted);
        // Keep the fully lit, interleaved medium when the veil needs the grid
        // anyway. Otherwise none of the volume assets are required by haze.
        if let Some(height) = haze_height.filter(|_| open_sky_ready && (state.dust != VOLUMETRIC || placement == SnowDriftPlacement::Off || state.failed)) {
            if state.analytical.as_ref().is_none_or(|gpu| gpu.key != key) {
                state.analytical = Some(haze::Haze::new(&self.device, key));
            }
            let (sky_min, sky_inv_size) = state.open_sky.as_ref().map_or(([0.0; 4], [0.0; 4]), haze::OpenSky::params);
            let (fog, ambient, sun) = match acid {
                Some(vapour) => (
                    HeightFog::of(&ACID_FOG, height).apply(camera_position.y, (vapour * ACID_AMBIENT).to_array()),
                    vapour * ACID_AMBIENT,
                    vapour * haze_sun(&light_sun) * ACID_SUN,
                ),
                None => {
                    let albedo = Vec3::from_array(level_fog(level).albedo);
                    (
                        HeightFog::new(level, height).apply(camera_position.y, sky),
                        albedo * Vec3::from_array(ambient) * ambient_scale,
                        albedo * haze_sun(&light_sun),
                    )
                }
            };
            state.analytical.as_ref().unwrap().prepare(&self.queue, fog, haze::Light {
                sky_min, sky_inv_size, ambient: ambient.extend(0.0).to_array(),
                sun: sun.extend(0.0).to_array(),
                direction: Vec3::from_array(light_sun.direction).normalize_or_zero().extend(0.0).to_array(),
            });
            state.analytical_active = true;
        }
        if placement == SnowDriftPlacement::Off || state.failed {
            state.ready = None;
            state.active = state.analytical_active;
            return state.active;
        }
        if state.ready.as_ref().is_some_and(|gpu| gpu.level != level || (gpu.format, gpu.volume.depth_multisampled()) != key) {
            state.ready = None;
        }
        if state.ready.is_none() {
            match Gpu::new(self) {
                Ok(gpu) => self.ninja_snow_volume.ready = Some(Box::new(gpu)),
                Err(error) => {
                    log::warn!("[NINJA SNOW] snow volume unavailable ({error})");
                    self.ninja_snow_volume.failed = true;
                    self.ninja_snow_volume.active = self.ninja_snow_volume.analytical_active;
                    return self.ninja_snow_volume.active;
                }
            }
        }
        let state = &mut self.ninja_snow_volume;
        let gpu = state.ready.as_mut().expect("snow volume GPU");

        // Snowdust RenderTargetDI, rebuilt as the owner crosses a grid cell.
        if let Some(job) = &gpu.job {
            match job.try_recv() {
                Ok(build) => {
                    upload_heights(&self.queue, &gpu.height, &build.texels);
                    gpu.height_key = Some(build.key);
                    gpu.job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => gpu.job = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let snap = EXTENT_UNITS / GRID as f32;
        let focus = Vec2::new(camera_position.x, camera_position.z);
        let left = ((focus - Vec2::splat(0.5 * EXTENT_UNITS)) / snap).floor() * snap;
        let key = (placement, left);
        if placement != SnowDriftPlacement::Off && gpu.job.is_none() && gpu.height_key != Some(key) {
            match placement {
                SnowDriftPlacement::SnowSurfaces => {
                    let (tx, rx) = mpsc::channel();
                    spawn_snow_shell_job(move || {
                        let texels = render_target(&snow_surface_grid(&source, left));
                        let _ = tx.send(HeightBuild { key, texels });
                    });
                    gpu.job = Some(rx);
                }
                SnowDriftPlacement::Outside => {
                    if let Some(field) = field {
                        let texels = render_target(&open_ground_grid(field, left));
                        upload_heights(&self.queue, &gpu.height, &texels);
                        gpu.height_key = Some(key);
                    }
                }
                SnowDriftPlacement::Off => {}
            }
        }
        let (dust_on, swirls_on) = (state.dust == VOLUMETRIC, state.swirls == VOLUMETRIC);
        let drift = placement != SnowDriftPlacement::Off && (dust_on || swirls_on)
            && gpu.height_key.is_some_and(|(uploaded, _)| uploaded == placement);
        state.veil_active = drift && dust_on;
        if !state.veil_active || gpu.veil_haze != haze_height.is_some() {
            // The scattering history belongs to exactly one medium.
            gpu.target = None;
        }
        gpu.veil_haze = haze_height.is_some();

        // The Stage 2 HVOL box: the sim window, at the followed body's height
        // (the NinjaLiveComponent sits at the pawn).
        let generation = self.surface_deformation.ninja_generation();
        let sim = self.surface_deformation.ninja_composite_output().filter(|_| drift && swirls_on && gpu.swirls.is_some());
        if sim.is_some() && gpu.vd_generation != Some(generation) {
            gpu.group = gpu.inputs.group(&self.device, sim.map(|(view, ..)| view));
            gpu.vd_generation = Some(generation);
        }
        let trail = sim.map_or([0.0; 4], |(_, origin, _, height)| [origin.x, height, origin.y, 1.0]);

        // Host wind adapter: the authored horizontal pans point along the
        // weather wind and scale with its strength. A sampled offset moves the
        // pattern the other way, so each offset integrates -heading.
        let dt = state.wind_clock.replace(seconds).map_or(0.0, |last| (seconds - last).clamp(0.0, 0.25));
        for (i, speed) in [DUST_DENSITY_PAN, DUST_NOISE_PAN, TRAIL_NOISE_PAN].into_iter().enumerate() {
            for axis in 0..2 {
                let pan = &mut state.wind_pan[i * 2 + axis];
                *pan = (*pan - heading[axis] * speed * strength * dt).rem_euclid(1.0);
            }
        }
        let pans = state.wind_pan;

        let grid_origin = gpu.height_key.map_or(left, |(_, origin)| origin);
        let time = self.weather_server_time_ms.map_or(0.0, |ms| (f64::from(ms) * 0.001).rem_euclid(MATERIAL_TIME_PERIOD_S));
        let fog = haze_height.filter(|_| state.veil_active).map(|height| HeightFog::new(level, height));
        let uniform = SnowVolumeUniform {
            component: [camera_position.x, camera_position.y, camera_position.z, if drift && dust_on { 1.0 } else { 0.0 }],
            height_grid: [grid_origin.x, grid_origin.y, EXTENT_UNITS, 0.0],
            time_sky: [time as f32, sky[0], sky[1], sky[2]],
            fog_first: fog.as_ref().map_or([0.0; 4], |fog| [fog.density[0], fog.falloff[0], fog.height[0], 1.0]),
            fog_second: fog.as_ref().map_or([0.0; 4], |fog| [fog.density[1], fog.falloff[1], fog.height[1], 0.0]),
            trail,
            cloud_tint: {
                let [r, g, b] = match level {
                    SnowLevel::Snow => state.cloud_color,
                    SnowLevel::Sand => std::array::from_fn(|i| state.cloud_color[i] / SAND_CLOUD_REFERENCE[i]),
                };
                [r, g, b, 1.0]
            },
            light_sun: [light_sun.color[0], light_sun.color[1], light_sun.color[2], light_sun.intensity],
            light_ambient: [ambient[0], ambient[1], ambient[2], 1.0],
            wind_pan: [pans[0], pans[1], pans[2], pans[3]],
            wind_trail: {
                let seconds = self.weather_server_time_ms.map_or(0.0, |ms| f64::from(ms) * 0.001);
                let [flow_xy, flow_z] = TRAIL_FLOW_SPEED.map(|speed| (seconds * speed).rem_euclid(1.0) as f32);
                [pans[4], pans[5], flow_xy, flow_z]
            },
        };
        self.queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&uniform));
        if state.veil_active {
            let apply = fog.as_ref().map_or_else(VolumeApply::zeroed, |fog| fog.apply(camera_position.y, sky));
            gpu.volume.write_apply(&self.queue, apply);
        }
        state.trail_active = trail[3] > 0.5;
        if let (false, Some(swirls)) = (state.trail_active, &mut gpu.swirls) {
            swirls.target = None;
        }
        state.active = state.analytical_active || state.needs_lighting();
        state.active
    }

    pub(in crate::renderer) fn encode_ninja_snow_volume(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        unjittered_view_proj: Mat4,
        previous_unjittered_view_proj: Mat4,
        camera_history_valid: bool,
        camera_position: Vec3,
    ) {
        if !self.ninja_snow_volume.active {
            return;
        }
        if let (true, Some(haze)) = (self.ninja_snow_volume.analytical_active, &self.ninja_snow_volume.analytical) {
            haze.set_view(&self.queue, unjittered_view_proj, camera_position);
        }
        let state = &mut self.ninja_snow_volume;
        if let (true, Some(smoke)) = (state.smoke_active, &state.smoke) {
            smoke.set_view(&self.queue, unjittered_view_proj, camera_position);
        }
        if let (true, Some(fog)) = (state.ground_fog_active, &mut state.ground_fog) {
            fog.set_view(&self.queue, unjittered_view_proj, camera_position);
            fog.encode(encoder);
        }
        if !self.ninja_snow_volume.needs_lighting() { return; }
        let view = VolumeView {
            unjittered_view_proj,
            previous_unjittered_view_proj,
            camera_history_valid,
            camera_position,
            viewport: [
                self.targets._scene_texture.width().max(1),
                self.targets._scene_texture.height().max(1),
            ],
        };
        let Some(froxel_group) = self.world.as_ref().and_then(|world| world.froxel_bind_group.as_ref()) else {
            return;
        };
        let Some(gpu) = self.ninja_snow_volume.ready.as_mut() else { return };
        if let (true, Some(swirls)) = (self.ninja_snow_volume.trail_active, &mut gpu.swirls) {
            swirls.prepare(&self.device, &self.queue, &view);
        }
        if !self.ninja_snow_volume.veil_active { return; }
        encode_volume(
            &self.device,
            &self.queue,
            encoder,
            "JKA Ninja snow volume",
            &gpu.volume,
            &mut gpu.target,
            &mut gpu.frame_number,
            froxel_group,
            &gpu.group,
            &view,
        );
    }
}

impl NinjaSnowVolumeState {
    pub(in crate::renderer) fn needs_lighting(&self) -> bool {
        self.veil_active || self.trail_active
    }

    /// The haze and volumes, then the cheap clouds, onto the HDR scene.
    pub(in crate::renderer) fn encode_apply(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene_view: &wgpu::TextureView,
        scene_depth_view: &wgpu::TextureView,
        linear_depth_view: &wgpu::TextureView,
        froxel_group: Option<&wgpu::BindGroup>,
    ) {
        self.encode_volumes(device, encoder, scene_view, scene_depth_view, linear_depth_view, froxel_group);
        if let (true, Some(smoke)) = (self.smoke_active, &self.smoke) {
            smoke.draw(device, encoder, scene_view, scene_depth_view);
        }
        if let (true, Some(fog)) = (self.ground_fog_active, &self.ground_fog) {
            fog.draw(device, encoder, scene_view, scene_depth_view);
        }
    }

    /// CombineVolumetricFog with the analytic height fog, then the Stage 2 HVOL.
    fn encode_volumes(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene_view: &wgpu::TextureView,
        scene_depth_view: &wgpu::TextureView,
        linear_depth_view: &wgpu::TextureView,
        froxel_group: Option<&wgpu::BindGroup>,
    ) {
        if !self.active {
            return;
        }
        if let (true, Some(haze)) = (self.analytical_active, &self.analytical) {
            haze.draw(device, encoder, scene_view, scene_depth_view, self.open_sky.as_ref());
        }
        let Some(gpu) = self.ready.as_ref() else { return };
        if self.veil_active && !encode_volume_apply(device, encoder, "JKA Ninja snow volume", &gpu.volume, gpu.target.as_ref(),
            scene_view, scene_depth_view)
        {
            return;
        }
        if let (true, Some(lights), Some(swirls)) = (self.trail_active, froxel_group, &gpu.swirls) {
            let Some((_, target)) = &swirls.target else { return };
            swirls.pipeline.encode(device, encoder, &swirls.params, target, lights, &gpu.group, linear_depth_view, scene_view);
        }
    }
}

impl Swirls {
    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &VolumeView) {
        let size = view.viewport;
        if self.target.as_ref().is_none_or(|(old, _)| *old != size) {
            self.target = Some((size, self.pipeline.create_target(device, &self.params, size)));
        }
        let params = VolumeParams {
            unjittered_inv_view_proj: view.unjittered_view_proj.inverse().to_cols_array_2d(),
            view_proj: view.unjittered_view_proj.to_cols_array_2d(),
            view: view.camera_position.extend(0.0).to_array(),
            misc: [size[0] as f32, size[1] as f32, 0.0, 0.0],
            frame: [self.frame, hvol::DOWNSAMPLE, 0, 0],
            ..VolumeParams::zeroed()
        };
        self.frame = self.frame.wrapping_add(1);
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }
}

/// The sun's share of the haze light, before the phase function.
fn haze_sun(sun: &DirectionalSun) -> Vec3 {
    Vec3::from_array(sun.color) * (0.42 * (sun.intensity / 250.0).clamp(0.0, 2.0))
}

/// FExponentialHeightFogSceneInfo for the level, in map units.
struct HeightFog {
    medium: &'static LevelFog,
    density: [f32; 2],
    falloff: [f32; 2],
    height: [f32; 2],
}

impl HeightFog {
    fn new(level: SnowLevel, ground: f32) -> Self {
        Self::of(level_fog(level), ground)
    }

    fn of(fog: &'static LevelFog, ground: f32) -> Self {
        Self {
            medium: fog,
            density: fog.density.map(|v| v / 1000.0 * CM_PER_UNIT),
            falloff: fog.falloff.map(|v| v / 1000.0 * CM_PER_UNIT),
            height: [ground, ground + fog.second_height_cm / CM_PER_UNIT],
        }
    }

    /// FSceneRenderer::InitFogConstants and ComputeInscatteringColor.
    fn apply(&self, camera_height: f32, sky: [f32; 3]) -> VolumeApply {
        let max_observer_height = self.height[0].min(self.height[1]) + MAX_OBSERVER_HEIGHT_DIFFERENCE_CM / CM_PER_UNIT;
        let observer_height = camera_height.min(max_observer_height);
        let collapsed = |i: usize| {
            let power = (-self.falloff[i] * (observer_height - self.height[i])).clamp(-126.0 + 1.0, 127.0 - 1.0);
            self.density[i] * power.exp2()
        };
        // FogInscatteringLuminance + SkyAtmosphereAmbientContributionColorScale (1)
        // * SkyAtmosphereHeightFogContribution (1) * GetViewDistanceSkyLightColor.
        let color = std::array::from_fn::<f32, 3, _>(|i| self.medium.inscattering[i] + sky[i]);
        VolumeApply {
            grid: [0.0, 1.0, 0.0, 0.0],
            fog_parameters: [collapsed(0), self.falloff[0], max_observer_height, 0.0],
            fog_parameters2: [collapsed(1), self.falloff[1], self.density[1], self.height[1]],
            fog_parameters3: [self.density[0], self.height[0], 0.0, 0.0],
            fog_color: [color[0], color[1], color[2], 1.0 - self.medium.max_opacity],
        }
    }
}

fn upload_heights(queue: &wgpu::Queue, texture: &wgpu::Texture, texels: &[[f32; 2]]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        bytemuck::cast_slice(texels),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(TARGET as u32 * 8), rows_per_image: Some(TARGET as u32) },
        wgpu::Extent3d { width: TARGET as u32, height: TARGET as u32, depth_or_array_layers: 1 },
    );
    // Mip 3 is a conservative support bound for eight consecutive HVOL samples.
    // Rebuild with the height upload so the streamed grid and its bounds agree.
    const BLOCK: usize = 8;
    const BORDER: usize = 3;
    const SIDE: usize = TARGET / BLOCK;
    let mut bounds = [[f32::MAX, f32::MIN]; SIDE * SIDE];
    for (index, range) in bounds.iter_mut().enumerate() {
        let x = index % SIDE * BLOCK;
        let y = index / SIDE * BLOCK;
        for row in y.saturating_sub(BORDER)..(y + BLOCK + BORDER).min(TARGET) {
            let start = row * TARGET + x.saturating_sub(BORDER);
            let end = row * TARGET + (x + BLOCK + BORDER).min(TARGET);
            for &[height, weight] in &texels[start..end] {
                if weight > 0.0 {
                    range[0] = range[0].min(height);
                    range[1] = range[1].max(height);
                }
            }
        }
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 3, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        bytemuck::cast_slice(&bounds),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIDE as u32 * 8), rows_per_image: None },
        wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 },
    );
}

/// Grid2D cell centre (ExecutionIndexToUnit) in world XZ.
fn cell_centre(left: Vec2, col: usize, row: usize) -> Vec2 {
    let step = EXTENT_UNITS / GRID as f32;
    left + Vec2::new((col as f32 + 0.5) * step, (row as f32 + 0.5) * step)
}

/// Landscape sampler stand-in: highest BSP snow surface per cell.
fn snow_surface_grid(source: &SnowSource, left: Vec2) -> Vec<[f32; 2]> {
    let mut grid = vec![[0.0; 2]; GRID * GRID];
    for row in 0..GRID {
        for col in 0..GRID {
            let centre = cell_centre(left, col, row);
            let (x, z) = (centre.x, centre.y);
            let key = ((x / SNOW_SHELL_CHUNK_SIZE).floor() as i32, (z / SNOW_SHELL_CHUNK_SIZE).floor() as i32);
            let Some(tris) = source.cells.get(&key) else { continue };
            let mut best = f32::NEG_INFINITY;
            for &index in tris {
                let Some(tri) = source.triangles.get(index as usize) else { continue };
                let [a, b, c] = tri.vertices.map(|v| v.position);
                let (bx, bz) = (b[0] - a[0], b[2] - a[2]);
                let (cx, cz) = (c[0] - a[0], c[2] - a[2]);
                let det = bx * cz - cx * bz;
                if det.abs() <= 1.0e-8 {
                    continue;
                }
                let (px, pz) = (x - a[0], z - a[2]);
                let u = (px * cz - cx * pz) / det;
                let v = (bx * pz - px * bz) / det;
                if u < -0.0001 || v < -0.0001 || u + v > 1.0001 {
                    continue;
                }
                let y = a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]);
                if y.is_finite() {
                    best = best.max(y);
                }
            }
            if best.is_finite() {
                grid[row * GRID + col] = [best, 1.0];
            }
        }
    }
    grid
}

/// Landscape sampler stand-in: the weather field's top surface, covered by
/// its open-sky exposure (the rain shelter rule).
fn open_ground_grid(field: &crate::weather::CpuField, left: Vec2) -> Vec<[f32; 2]> {
    let mut grid = vec![[0.0; 2]; GRID * GRID];
    for row in 0..GRID {
        for col in 0..GRID {
            let centre = cell_centre(left, col, row);
            if let Some((height, exposure)) = field.ground_at(centre.x, centre.y) {
                grid[row * GRID + col] = [height, exposure];
            }
        }
    }
    grid
}

/// MapSimStage3_RenderTargetWrite: each RenderTargetDI texel takes the
/// previous grid sampled bilinearly at its unit position. Height is weighted
/// by the placement coverage, which is carried alongside.
fn render_target(grid: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut texels = vec![[0.0; 2]; TARGET * TARGET];
    let at = |x: i32, y: i32| grid[y.clamp(0, GRID as i32 - 1) as usize * GRID + x.clamp(0, GRID as i32 - 1) as usize];
    for row in 0..TARGET {
        for col in 0..TARGET {
            let gx = (col as f32 + 0.5) / TARGET as f32 * GRID as f32 - 0.5;
            let gy = (row as f32 + 0.5) / TARGET as f32 * GRID as f32 - 0.5;
            let (bx, by) = (gx.floor() as i32, gy.floor() as i32);
            let (fx, fy) = (gx - bx as f32, gy - by as f32);
            let mut coverage = 0.0;
            let mut weighted = 0.0;
            for (dx, dy, w) in [
                (0, 0, (1.0 - fx) * (1.0 - fy)),
                (1, 0, fx * (1.0 - fy)),
                (0, 1, (1.0 - fx) * fy),
                (1, 1, fx * fy),
            ] {
                let [height, cover] = at(bx + dx, by + dy);
                coverage += w * cover;
                weighted += w * cover * height;
            }
            if coverage > 0.0 {
                texels[row * TARGET + col] = [weighted / coverage, coverage];
            }
        }
    }
    texels
}

impl Gpu {
    fn new(renderer: &Renderer) -> Result<Self, String> {
        let device = &renderer.device;
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = Self::create(renderer);
        let validation = jka_river::river_ninja::checked_scope(validation);
        let memory = jka_river::river_ninja::checked_scope(memory);
        validation.and(memory)?;
        result
    }

    fn create(renderer: &Renderer) -> Result<Self, String> {
        let device = &renderer.device;
        let queue = &renderer.queue;
        let mut assets = AssetSearchPath::open_game(&renderer.base, renderer.detail_texture_game.as_deref())
            .map_err(|e| e.to_string())?;
        // The height fog medium needs no textures; the snowdust's are the
        // authored ones and must be present.
        let (density, noise, add_height, blue_noise) = if jka_ninja::INCLUDED {
            (
                super::ninja_fog::world_group_image_view(&mut assets, device, queue, DENSITY_IMAGE)?,
                super::ninja_fog::world_group_image_view(&mut assets, device, queue, NOISE_IMAGE)?,
                super::ninja_fog::world_group_image_view(&mut assets, device, queue, ADD_HEIGHT_IMAGE)?,
                // Host ray-march jitter, the Fog_Mist HVOL's texture.
                Some(super::ninja_fog::image_view(&mut assets, device, queue, jka_ninja::fog_mist_images().blue_noise)?),
            )
        } else {
            let flat = placeholder(device, wgpu::TextureDimension::D2);
            (flat.clone(), placeholder(device, wgpu::TextureDimension::D3), flat, None)
        };
        let height = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja snowdust RenderTargetDI height"),
            size: wgpu::Extent3d { width: TARGET as u32, height: TARGET as u32, depth_or_array_layers: 1 },
            mip_level_count: 4, // Level 0 height/coverage, level 3 conservative height bounds.
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let height_view = height.create_view(&wgpu::TextureViewDescriptor::default());
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja snow volume parameters"),
            size: std::mem::size_of::<SnowVolumeUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = |binding, view_dimension, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja snow volume material layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<SnowVolumeUniform>() as u64),
                    },
                    count: None,
                },
                texture(1, wgpu::TextureViewDimension::D2, true),
                texture(2, wgpu::TextureViewDimension::D2, false),
                texture(3, wgpu::TextureViewDimension::D3, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(5, wgpu::TextureViewDimension::D2, true),
                texture(6, wgpu::TextureViewDimension::D2, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // Material texture samplers: wrap, trilinear.
        let wrap = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ninja snow volume wrap"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // The velocity-density export: bilinear, clamped to the sim window.
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ninja snow volume clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let inputs = MaterialInputs {
            layout,
            uniform: uniform.clone(),
            density,
            height: height_view,
            noise,
            wrap,
            add_height,
            clamp,
            no_vd: placeholder(device, wgpu::TextureDimension::D2),
        };
        let group = inputs.group(device, None);
        let host = include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/froxel_fog.wgsl"));
        let level = renderer.ninja_snow_volume.level;
        let constants = level_constants_wgsl(level);
        let constants = constants.as_str();
        let scatter_source = SlangSource::new(&[
            slang_file!("passes/froxel_fog_generated"),
            &level_constants_slang(level),
            slang_file!("passes/ninja_snow_scatter"),
            jka_ninja::snow_drift_volume_slang(),
        ].join("\n"));
        let swirls = blue_noise.map(|blue_noise| {
            let source = [
                host,
                constants,
                include_str!("ninja_snow_volume.wgsl"),
                jka_ninja::snow_drift_volume_wgsl(),
                jka_ninja::snow_trail_volume_wgsl(),
                super::ninja_fog::VOLUME_COMMON_WGSL,
                include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/renderer/ninja_snow_hvol.wgsl")),
                hvol::SNOW_STAGE_WGSL,
            ]
            .join("\n");
            let cache_size = hvol_cache_size(level);
            let groups = [cache_size[0].div_ceil(8), cache_size[2].div_ceil(8), 1];
            let pipeline = hvol::Pipeline::with_cache_groups(device, &renderer.weather.fog.resources.layout,
                &inputs.layout, renderer.scene_format(), blue_noise, source, cache_size, groups);
            let params = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA snow swirl parameters"), size: size_of::<VolumeParams>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            });
            Swirls { pipeline, params, target: None, frame: 0 }
        });
        let volume = VolumePipelines::new(
            device,
            &renderer.weather.fog.resources.layout,
            &inputs.layout,
            renderer.scene_format(),
            None,
            renderer.msaa_samples > 1,
            SNOW_VOLUME,
            scatter_source,
        );
        Ok(Self {
            level,
            format: renderer.scene_format(),
            swirls,
            veil_haze: false,
            volume,
            target: None,
            frame_number: 0,
            group,
            inputs,
            vd_generation: None,
            uniform,
            height,
            height_key: None,
            job: None,
        })
    }
}

/// A 1-texel stand-in binding for builds without the private snowdust.
impl NinjaSnowVolumeState {
    /// `haze::OpenSky::params` for the fog; None while they are being built.
    pub(in crate::renderer) fn open_air(&self) -> Option<([f32; 4], [f32; 4])> {
        match &self.open_sky {
            Some(sky) => sky.is_ready().then(|| sky.params()),
            // A map with no weather field: open everywhere.
            None => Some(Default::default()),
        }
    }

    pub(in crate::renderer) fn open_sky_view(&self) -> Option<&wgpu::TextureView> {
        self.open_sky.as_ref().and_then(haze::OpenSky::view)
    }
}

fn placeholder(device: &wgpu::Device, dimension: wgpu::TextureDimension) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja snow volume unused texture"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}
