//! Ponlai's light for map relighting. Upstream lights the island with three's directional light
//! (RenderStages.ts `publishLighting`: toward `sky.keyDir`, colour `sky.keyColor`, intensity 1) and
//! `scene.environment`, filtered from the sky's environment source (SkyBake.ts `filterEnvironment`).
//! The engine's relight readers take a Blue Water `EnvironmentMap` and `CelestialLight`. This fills
//! one from the displayed cube's frozen source and look, so the readers need no Ponlai path of their
//! own. The filter is the readers' own (Blue Water's three PMREM chain), not upstream's GGX levels:
//! the readers sample its CubeUV atlas layout.
use blue_water_sky::{CelestialLight, CubeUvLayout, EnvironmentMap, EnvironmentPrefilter, EnvironmentUniforms};
use glam::Vec3;
use super::ponlai::{capture::{CaptureKey, Cube}, display_state::FrozenLook, sky_bake::{ENVIRONMENT_SOURCE, SEEN_PANORAMA}};
use crate::pipeline_jobs::{hash_config, PipelineJobKey};
use crate::renderer::Renderer;

const SLANG: &str = include_str!("ponlai_relight.slang");

/// Moonlit sky fill per unit of the engine's moon intensity, in the night-fill units
/// (r_blueSkyNightSky 1 = 1). Tuned by eye.
const MOON_SKY_FILL: f64 = 0.75;

/// `PonlaiSeaHaze` (WaterMaterial__depthFull.slang), floats: the four side faces' world-to-view
/// matrices (capture.rs SEA_HAZE_FACES), their projection, then slices; grid + far; switches;
/// sigma + band push; layer + light read; ground; enabled.
pub const SEA_HAZE_PARAMS: usize = 108;

fn sea_haze_params(h: &super::ponlai::display_state::SeaHaze) -> [f32; SEA_HAZE_PARAMS] {
    use super::ponlai::capture::{FaceCamera, SEA_HAZE_FACES};
    let mut p = [0.0; SEA_HAZE_PARAMS];
    for (i, &face) in SEA_HAZE_FACES.iter().enumerate() {
        // (only the rotation is read: the composite takes directions, as upstream's `skyHaze`)
        let camera = FaceCamera::new(face, 1, Vec3::ZERO).expect("valid cube face");
        p[i * 16..i * 16 + 16].copy_from_slice(&camera.view.to_cols_array());
        if i == 0 { p[64..80].copy_from_slice(&camera.projection.to_cols_array()); }
    }
    // The light volume holds pre-exposed scene units (PreExposure.ts); the water's are the atlas's.
    let scale = crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY / (11.0 / 16.0);
    p[80..84].copy_from_slice(&h.slices);
    p[84..88].copy_from_slice(&[h.grid[0], h.grid[1], h.grid[2], h.far]);
    p[88..92].copy_from_slice(&h.switches);
    p[92..96].copy_from_slice(&[h.sigma[0], h.sigma[1], h.sigma[2], h.band_push]);
    p[96..100].copy_from_slice(&[h.layer[0], h.layer[1], h.layer[2], scale / h.pre_exposure]);
    p[100..104].copy_from_slice(&[h.ground[0], h.ground[1], h.ground[2], 0.0]);
    p[104] = 1.0;
    p
}

// SkyTrack's native key uses the selected sun tint only for luminance and
// can further desaturate it under clouds. The engine owns the direct-light
// RGB: filter the atmospheric hue by the selected RGB, then keep the existing
// peak-normalized color / independent intensity convention.
fn engine_solar_tint(native: Vec3, selected: Vec3) -> Vec3 {
    let selected = selected.max(Vec3::ZERO);
    let native = native.max(Vec3::ZERO);
    let filtered = native * selected;
    let peak = filtered.max_element();
    if peak > 1e-12 {
        return filtered / peak;
    }
    // An extinct/fully clouded native key has no usable hue. Preserve the
    // selected color instead of replacing it with white.
    let peak = selected.max_element();
    if peak > 1e-12 { selected / peak } else { Vec3::ZERO }
}

/// Ponlai's night is physical (its moon ~2.5e-6 of the sun), so its meter opens to about 2^20. The
/// engine's moon and airglow are set by eye for exposure 1: with them (`engine_share` 1) the sky's
/// exposure would turn the sea white. Between the two, a fill of `engine_share` never lands above 1.
fn water_exposure(exposure: f32, engine_share: f32) -> f32 {
    if exposure <= 1.0 { return exposure + (1.0 - exposure) * engine_share; }
    exposure / (1.0 + (exposure - 1.0) * engine_share)
}

/// A bake's environment source and seen panorama, with the read that undoes their store.
pub(in crate::renderer) struct Source<'a> {
    pub environment: &'a wgpu::TextureView,
    pub seen: &'a wgpu::TextureView,
    pub read: f32,
}

pub(in crate::renderer) struct PonlaiRelight {
    map: EnvironmentMap,
    prefilter: EnvironmentPrefilter,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    /// The seen panorama filtered the same way (r_tidewaterPonlaiReflection): the sky upstream's sea
    /// reflects (Water.ts `sky.sample`, Sky.ts `equirect`), with the fog layer the land's lacks.
    sea_map: EnvironmentMap,
    sea_prefilter: EnvironmentPrefilter,
    sea_params: wgpu::Buffer,
    /// The displayed cube whose source and look the atlas and the light hold.
    installed: Option<CaptureKey>,
    light: CelestialLight,
    /// Upstream's own key (sky.sunColor: tint x 11/16 x transmittance) in the atlas's units, for the
    /// water, which reads it beside this atlas. `light` keeps the engine's intensity for the map.
    water_light: CelestialLight,
    /// How far the water's light is the engine's night light, already at display brightness, instead
    /// of Ponlai's physical light, which needs the sky's exposure (`water_exposure`).
    water_engine_share: f32,
    /// Upstream's `shared.skyLift` for the installed look (Ponlai sea reflection band).
    water_sky_lift: f32,
    /// The installed cube's sea haze volumes and their composite's parameters (r_tidewaterPonlaiHaze).
    sea_haze: Option<(wgpu::TextureView, [f32; SEA_HAZE_PARAMS])>,
    /// The cube `sea_haze` is from, and whether the light is the live sky's (live.rs), not a cube's.
    haze_of: Option<CaptureKey>,
    live: bool,
    /// Names the installed cube for the relight caches; never 0 (0 = nothing filtered yet).
    key: u64,
}

impl PonlaiRelight {
    /// Pipeline worker only.
    fn new(device: &wgpu::Device) -> Result<Self, String> {
        // three lays the CubeUV atlas out from the equirect it filters (PMREMGenerator).
        let map = EnvironmentMap::new(device, CubeUvLayout::from_bake_width(ENVIRONMENT_SOURCE[0]));
        let prefilter = EnvironmentPrefilter::new(device, &map);
        let sea_map = EnvironmentMap::new(device, CubeUvLayout::from_bake_width(SEEN_PANORAMA[0]));
        let sea_prefilter = EnvironmentPrefilter::new(device, &sea_map);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Ponlai relight source"), entries: &[
            entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(2, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2 }),
            entry(3, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
        ]});
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Ponlai relight source"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let module = crate::renderer::world::shader_input::prepare_capsule_stage(
            device, SLANG, "main", crate::slang_runtime::Stage::Compute, &Default::default(), &[&[0, 1, 2, 3]], (8, 8, 1))?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Ponlai relight source"), layout: Some(&pl), module: &module, entry_point: Some("main"),
            compilation_options: Default::default(), cache: crate::pipeline_cache::get().as_ref(),
        });
        if let Some(e) = futures_lite::future::block_on(scope.pop()) { return Err(format!("Ponlai relight pipeline: {e}")); }
        // Around the equirect's seam in u; clamped at the poles.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ponlai relight source"), address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default()
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Ponlai relight source"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sea_params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Ponlai sea source"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Ok(Self { map, prefilter, pipeline, layout, sampler, params, sea_map, sea_prefilter, sea_params, installed: None,
            light: CelestialLight { direction: Vec3::Y, color: Vec3::ONE, intensity: 0.0, night: false },
            water_light: CelestialLight { direction: Vec3::Y, color: Vec3::ONE, intensity: 0.0, night: false }, water_engine_share: 0.0, water_sky_lift: 1.0, sea_haze: None, haze_of: None, live: false, key: 0 })
    }

    fn ready(&self) -> bool { self.installed.is_some() }

    /// The displayed cube's light. Its key names it until another cube's or a live sky's replaces it.
    fn install(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cube: &Cube, look: &FrozenLook, lighting_key: &CaptureKey) {
        self.fill(device, queue, Source { environment: &cube.environment, seen: &cube.seen, read: cube.environment_read }, look);
        self.set_sea_haze(cube, look);
        let k = lighting_key;
        self.key = hash_config(&(k.scene_digest, k.size, k.pre_exposure_bits, k.eye_bits, self.map.generation)).max(1);
        self.installed = Some(lighting_key.clone());
        self.live = false;
        rverbose!(1, "[PONLAI ENV] installed generation={} read={:.6} key_intensity={:.3}", self.map.generation, cube.environment_read, self.light.intensity);
    }

    fn set_sea_haze(&mut self, cube: &Cube, look: &FrozenLook) {
        self.sea_haze = look.sea_haze.as_ref().map(|h| (cube.haze.clone(), sea_haze_params(h)));
        self.haze_of = Some(cube.key.clone());
    }

    /// The source into level 0, the prefilter over the rest, and the key light.
    fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, source: Source<'_>, look: &FrozenLook) {
        let face = self.map.layout.face_size;
        let sea_face = self.sea_map.layout.face_size;
        let mut params = [0u8; 16];
        params[..4].copy_from_slice(&face.to_le_bytes());
        // Ponlai's atmosphere uses 11/16 normalized solar illuminance; the engine's
        // water and relight readers use 6.6 at reference daylight (255 Q3 units).
        // Undo the panorama's storage exposure, then convert once at the adapter.
        let scale = crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY / (11.0 / 16.0);
        let read = source.read * scale;
        let airglow = look.engine.map_or(0.0, |v| (v.night_sky * look.night_visibility) as f32);
        // Upstream scatters its sky from a physically scaled moon (~2.5e-6 of the sun) and
        // only its display exposure makes that visible. The map's moonlight is the engine's
        // moon, so the sky light on the map has to come from that same moon.
        let moon_fill = look.engine.map_or(0.0, |v| {
            let up = ((look.moon_dir[1] + 0.02) / 0.27).clamp(0.0, 1.0);
            (MOON_SKY_FILL * v.moon_intensity.max(0.0) * up * up * (3.0 - 2.0 * up) * look.night_visibility) as f32
        });
        let night_fill = airglow + moon_fill;
        params[4..8].copy_from_slice(&read.to_le_bytes());
        params[8..12].copy_from_slice(&night_fill.to_le_bytes());
        queue.write_buffer(&self.params, 0, &params);
        // The seen panorama: the same store and read as the source (sky_bake `panorama_read`).
        // Reflected by water, so it stays matched to the drawn sky: no moon fill.
        params[..4].copy_from_slice(&sea_face.to_le_bytes());
        params[8..12].copy_from_slice(&airglow.to_le_bytes());
        queue.write_buffer(&self.sea_params, 0, &params);
        let storage = self.map.texture.create_view(&Default::default());
        let sea_storage = self.sea_map.texture.create_view(&Default::default());
        let source_group = |label, source: &wgpu::TextureView, storage: &wgpu::TextureView, params: &wgpu::Buffer| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout: &self.layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(storage) },
            wgpu::BindGroupEntry { binding: 3, resource: params.as_entire_binding() },
        ]});
        let group = source_group("Ponlai relight source", source.environment, &storage, &self.params);
        let sea_group = source_group("Ponlai sea source", source.seen, &sea_storage, &self.sea_params);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Ponlai relight environment") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Ponlai relight environment"), timestamp_writes: None });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((3 * face).div_ceil(8), (2 * face).div_ceil(8), 1);
            self.prefilter.encode(&mut pass);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &sea_group, &[]);
            pass.dispatch_workgroups((3 * sea_face).div_ceil(8), (2 * sea_face).div_ceil(8), 1);
            self.sea_prefilter.encode(&mut pass);
        }
        self.map.generation += 1;
        self.sea_map.generation += 1;
        let v = |a: [f64; 3]| Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32);
        // As Blue Water's `choose_light` splits its key: the brightest channel is the intensity,
        // the rest the tint. The key is upstream's (sun handing off to moon), unlifted.
        let color = v(look.key_color).max(Vec3::ZERO);
        let intensity = color.max_element();
        self.light = CelestialLight {
            direction: v(look.key_dir).try_normalize().unwrap_or(Vec3::Y),
            color: if intensity > 0.0 { color / intensity } else { Vec3::ONE },
            intensity,
            night: look.key_is_moon,
        };
        if let Some(engine) = look.engine {
            let night = look.sun_dir[1] <= 0.0;
            self.light = if night {
                CelestialLight { direction:v(look.moon_dir), color:Vec3::new(0.70,0.82,1.0),
                    intensity:if look.moon_dir[1]>0.0 {engine.moon_intensity as f32}else{0.0}, night:true }
            } else {
                let tint = engine_solar_tint(v(look.key_color), v(engine.sun_color));
                CelestialLight { direction:v(look.sun_dir),color:tint,
                    intensity:engine.sun_intensity.max(0.0) as f32 / 255.0 * crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY,night:false }
            };
        }
        // The sun's own magnitude, converted to the atlas's units (`scale` above); by night the
        // engine's moon as the map takes it.
        let native = v(look.key_color).max(Vec3::ZERO);
        let peak = native.max_element();
        let engine_key = look.key_is_moon || look.sun_dir[1] <= 0.0 || peak <= 1e-12;
        self.water_light = if engine_key { self.light } else {
            CelestialLight { direction: self.light.direction, color: native / peak, intensity: peak * scale as f32, night: false }
        };
        // The airglow comes in with the night; the engine's key is whole as soon as it lights the sea.
        self.water_engine_share = if engine_key && self.light.intensity > 0.0 { 1.0 }
            else if night_fill > 0.0 { look.night_visibility.clamp(0.0, 1.0) as f32 } else { 0.0 };
        self.water_sky_lift = look.sky_lift as f32;
        let uniforms = EnvironmentUniforms::new(&self.map.layout, self.map.generation, &self.light,
            v(look.sun_dir), v(look.moon_dir), look.moon_phase as f32);
        queue.write_buffer(&self.map.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let sea_uniforms = EnvironmentUniforms::new(&self.sea_map.layout, self.sea_map.generation, &self.light,
            v(look.sun_dir), v(look.moon_dir), look.moon_phase as f32);
        queue.write_buffer(&self.sea_map.uniforms, 0, bytemuck::bytes_of(&sea_uniforms));
        queue.submit([encoder.finish()]);
    }
}

/// The renderer's Ponlai relight owner and its pipeline job.
#[derive(Default)]
pub(in crate::renderer) struct Slot {
    relight: Option<PonlaiRelight>,
    job: Option<PipelineJobKey>,
    failed: bool,
}

impl Slot {
    pub(in crate::renderer) fn clear_installed(&mut self) {
        if let Some(relight) = self.relight.as_mut() { relight.installed = None; relight.key = 0; relight.live = false; }
    }
    /// The live sky's bake lights the map in place of the shown cube, until a cube is installed again.
    pub(in crate::renderer) fn install_live(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, source: Source<'_>, look: &FrozenLook) {
        let Some(relight) = self.relight.as_mut().filter(|r| r.ready()) else { return; };
        relight.fill(device, queue, source, look);
        relight.key = hash_config(&("live", relight.map.generation)).max(1);
        relight.live = true;
    }
    fn ready(&self) -> Option<&PonlaiRelight> { self.relight.as_ref().filter(|r| r.ready()) }
    /// The filtered environment, borrowing this field alone (for callers holding other fields).
    pub(in crate::renderer) fn environment(&self) -> Option<&EnvironmentMap> { self.ready().map(|r| &r.map) }
    /// The seen panorama's environment (r_tidewaterPonlaiReflection), borrowing this field alone.
    pub(in crate::renderer) fn sea_environment(&self) -> Option<&EnvironmentMap> { self.ready().map(|r| &r.sea_map) }
    /// Its key light, likewise.
    pub(in crate::renderer) fn light(&self) -> Option<CelestialLight> { self.ready().map(|r| r.light) }
    /// The key at upstream's magnitude, in the atlas's units (Tidewater water).
    pub(in crate::renderer) fn water_light(&self) -> Option<CelestialLight> { self.ready().map(|r| r.water_light) }
    /// The exposure of the water's own light, from the sky's (`exposure`, for the atlas's units).
    pub(in crate::renderer) fn water_exposure(&self, exposure: f32) -> f32 {
        water_exposure(exposure, self.ready().map_or(0.0, |r| r.water_engine_share))
    }
    /// The installed cube's sea haze volumes and parameters (r_tidewaterPonlaiHaze).
    pub(in crate::renderer) fn sea_haze(&self) -> Option<&(wgpu::TextureView, [f32; SEA_HAZE_PARAMS])> { self.ready().and_then(|r| r.sea_haze.as_ref()) }
    /// Upstream's low-sun sky lift for the installed look (1 for none).
    pub(in crate::renderer) fn water_sky_lift(&self) -> f32 { self.ready().map_or(1.0, |r| r.water_sky_lift) }
}

impl Renderer {
    /// After the Ponlai host's tick: keep the relight environment on the displayed cube. Encodes
    /// only when the displayed cube changes.
    pub(in crate::renderer) fn tick_ponlai_relight(&mut self) {
        if self.sky_backend != 2 && !self.tornado_under_ponlai_clouds() { return; }
        let slot = &mut self.ponlai_relight;
        if slot.relight.is_none() {
            if slot.failed { return; }
            let key = PipelineJobKey::new("ponlai-relight", 0, 1);
            if slot.job.is_none() {
                let device = self.device.clone();
                self.pipeline_jobs.request(key, "Ponlai relight environment", move || PonlaiRelight::new(&device));
                slot.job = Some(key);
            }
            let result = if self.pipeline_jobs.is_failed(key) { Some(Err("Ponlai relight worker failed".to_owned())) }
                else { self.pipeline_jobs.take_ready::<Result<PonlaiRelight, String>>(key) };
            match result {
                None => return,
                Some(Ok(relight)) => { slot.relight = Some(relight); slot.job = None; }
                Some(Err(e)) => {
                    eprintln!("[PONLAI] relight environment: {e}");
                    self.pipeline_jobs.cancel_slot(key.family, key.slot);
                    slot.failed = true; slot.job = None; return;
                }
            }
        }
        let (Some(display), Some(host)) = (self.ponlai_cached_sky.as_ref(), self.ponlai_host.as_ref()) else { return; };
        let (Some(cube), Some(look)) = (display.cube(), host.displayed_look(display)) else { return; };
        let Some(relight) = self.ponlai_relight.relight.as_mut() else { return; };
        // The live sky's bakes light the map (`install_live`); the sea's haze is the last captured cube's.
        if display.live() && relight.ready() {
            if relight.haze_of.as_ref() != Some(&cube.key) { relight.set_sea_haze(cube, look); }
            return;
        }
        // Motion-only cloud captures must not restart the cached BSP lightmap
        // compositor. Freeze the lighting snapshot until actual settings change.
        let lighting_key=display.lighting_key().unwrap_or(&cube.key);
        if relight.live || relight.installed.as_ref() != Some(lighting_key) {
            relight.install(&self.device, &self.queue, cube, look, lighting_key);
        }
    }

    /// The single lighting-only source shared by BSP, vertex and GI consumers.
    pub(in crate::renderer) fn relight_environment(&self) -> Option<&EnvironmentMap> {
        if self.uses_resolved_sky_slot() { return self.relight_sky.environment(); }
        if self.sky_backend == 2 { return self.ponlai_relight.environment(); }
        self.blue_water_sky.as_ref().map(|a| a.sky.environment())
    }

    pub(in crate::renderer) fn native_relight_sky_light(&self) -> Option<CelestialLight> {
        match self.sky_backend {
            2 => self.ponlai_relight.light(),
            1 => self.blue_water_sky.as_ref().map(|a| a.sky.light()),
            _ => None,
        }
    }

    pub(in crate::renderer) fn relight_sky_light(&self) -> Option<CelestialLight> {
        if self.uses_resolved_sky_slot() { self.relight_sky.light() } else { self.native_relight_sky_light() }
    }

    pub(in crate::renderer) fn relight_environment_current(&self, key: u64) -> bool {
        if self.uses_resolved_sky_slot() { return self.relight_sky.current(key); }
        self.native_relight_environment_current(key)
    }

    pub(in crate::renderer) fn native_relight_environment_current(&self, key: u64) -> bool {
        if self.sky_backend == 2 { return self.ponlai_relight.ready().is_some_and(|r| r.key == key); }
        self.sky_backend == 1 && self.blue_water_sky.as_ref().is_some_and(|a|
            a.cached_relight_environment_key == Some(key) && a.sky.environment().generation != 0)
    }

    /// The displayed Ponlai environment's key; 0 until one is filtered.
    pub(in crate::renderer) fn ponlai_relight_key(&self) -> u64 {
        self.ponlai_relight.ready().map_or(0, |r| r.key)
    }

    /// The night key the relight readers take (`moon_light`), None by day: Blue Water's moon
    /// editor model, or Ponlai's key once it has handed off to the moon (`sky.keyIsMoon`).
    pub(in crate::renderer) fn relight_moon_light(&self) -> Option<([f32; 3], f32)> {
        if !self.blue_water_night() { return None; }
        let weather = self.relight_weather_fraction();
        if self.sky_backend == 2 {
            let moon = self.ponlai_relight.ready().filter(|r| r.light.night);
            return Some(moon.map_or(([0.0, 1.0, 0.0], 0.0), |r| (r.light.direction.to_array(), r.light.intensity * weather)));
        }
        let direction = self.blue_water_moon_toward();
        Some((
            direction.unwrap_or(Vec3::Y).to_array(),
            if direction.is_some() { self.blue_water_environment.effective_moon_intensity() * weather } else { 0.0 },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{engine_solar_tint, water_exposure};
    use glam::Vec3;

    #[test]
    fn water_exposure_leaves_engine_night_light_alone() {
        let midnight = 2f32.powf(19.76) * (11.0 / 16.0) / 6.6;
        assert_eq!(water_exposure(midnight, 0.0), midnight);
        assert!((water_exposure(midnight, 1.0) - 1.0).abs() < 1e-3);
        assert!(water_exposure(midnight, 0.01) * 0.01 <= 1.0);
        assert_eq!(water_exposure(0.5, 1.0), 1.0);
    }

    #[test]
    fn engine_solar_tint_preserves_selected_channels() {
        let sunset = Vec3::new(0.8, 0.4, 0.2);
        assert_eq!(engine_solar_tint(sunset, Vec3::ONE), Vec3::new(1.0, 0.5, 0.25));
        assert_eq!(engine_solar_tint(sunset, Vec3::X), Vec3::X);
        assert_eq!(engine_solar_tint(sunset, Vec3::Y), Vec3::Y);
        assert_eq!(engine_solar_tint(sunset, Vec3::Z), Vec3::Z);
        assert_eq!(engine_solar_tint(sunset, Vec3::new(1.0, 0.5, 0.0)), Vec3::new(1.0, 0.25, 0.0));
        assert_eq!(engine_solar_tint(Vec3::ZERO, Vec3::X), Vec3::X);
        assert_eq!(engine_solar_tint(sunset, Vec3::ZERO), Vec3::ZERO);
    }
}
