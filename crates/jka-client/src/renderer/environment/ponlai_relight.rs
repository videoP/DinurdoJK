//! Ponlai's light for map relighting. Upstream lights the island with three's directional light
//! (RenderStages.ts `publishLighting`: toward `sky.keyDir`, colour `sky.keyColor`, intensity 1) and
//! `scene.environment`, filtered from the sky's environment source (SkyBake.ts `filterEnvironment`).
//! The engine's relight readers take a Blue Water `EnvironmentMap` and `CelestialLight`. This fills
//! one from the displayed cube's frozen source and look, so the readers need no Ponlai path of their
//! own. The filter is the readers' own (Blue Water's three PMREM chain), not upstream's GGX levels:
//! the readers sample its CubeUV atlas layout.
use blue_water_sky::{CelestialLight, CubeUvLayout, EnvironmentMap, EnvironmentPrefilter, EnvironmentUniforms};
use glam::Vec3;
use super::ponlai::{capture::{CaptureKey, Cube}, cloud_runtime::ShaderLanguage, display_state::FrozenLook, sky_bake::ENVIRONMENT_SOURCE};
use crate::pipeline_jobs::{hash_config, PipelineJobKey};
use crate::renderer::Renderer;

const SLANG: &str = include_str!("ponlai_relight.slang");
const WGSL: &str = include_str!("ponlai_relight.wgsl");

pub(in crate::renderer) struct PonlaiRelight {
    language: ShaderLanguage,
    map: EnvironmentMap,
    prefilter: EnvironmentPrefilter,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    /// The displayed cube whose source and look the atlas and the light hold.
    installed: Option<CaptureKey>,
    light: CelestialLight,
    /// Names the installed cube for the relight caches; never 0 (0 = nothing filtered yet).
    key: u64,
}

impl PonlaiRelight {
    /// Pipeline worker only.
    fn new(device: &wgpu::Device, language: ShaderLanguage) -> Result<Self, String> {
        // three lays the CubeUV atlas out from the equirect it filters (PMREMGenerator).
        let map = EnvironmentMap::new(device, CubeUvLayout::from_bake_width(ENVIRONMENT_SOURCE[0]));
        let prefilter = EnvironmentPrefilter::new(device, &map);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Ponlai relight source"), entries: &[
            entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(2, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2 }),
            entry(3, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
        ]});
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Ponlai relight source"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let module = match language {
            ShaderLanguage::Wgsl => device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("Ponlai relight source"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) }),
            ShaderLanguage::SlangExperimental => crate::renderer::world::shader_input::prepare_capsule_stage(
                device, SLANG, "main", crate::slang_runtime::Stage::Compute, &Default::default(), &[&[0, 1, 2, 3]], (8, 8, 1))?,
        };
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
        Ok(Self { language, map, prefilter, pipeline, layout, sampler, params, installed: None,
            light: CelestialLight { direction: Vec3::Y, color: Vec3::ONE, intensity: 0.0, night: false }, key: 0 })
    }

    fn ready(&self) -> bool { self.installed.is_some() }

    /// The cube's environment source into level 0, the prefilter over the rest, and the key light.
    fn install(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cube: &Cube, look: &FrozenLook, lighting_key: &CaptureKey) {
        let face = self.map.layout.face_size;
        let mut params = [0u8; 16];
        params[..4].copy_from_slice(&face.to_le_bytes());
        // Ponlai's atmosphere uses 11/16 normalized solar illuminance; the engine's
        // water and relight readers use 6.6 at reference daylight (255 Q3 units).
        // Undo the panorama's storage exposure, then convert once at the adapter.
        let scale = crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY / (11.0 / 16.0);
        let read = cube.environment_read * scale;
        let night_fill = look.engine.map_or(0.0, |v| (v.night_sky * look.night_visibility) as f32);
        params[4..8].copy_from_slice(&read.to_le_bytes());
        params[8..12].copy_from_slice(&night_fill.to_le_bytes());
        queue.write_buffer(&self.params, 0, &params);
        let storage = self.map.texture.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Ponlai relight source"), layout: &self.layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&cube.environment) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&storage) },
            wgpu::BindGroupEntry { binding: 3, resource: self.params.as_entire_binding() },
        ]});
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Ponlai relight environment") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Ponlai relight environment"), timestamp_writes: None });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((3 * face).div_ceil(8), (2 * face).div_ceil(8), 1);
            self.prefilter.encode(&mut pass);
        }
        self.map.generation += 1;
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
                CelestialLight { direction:v(look.sun_dir),color:v(engine.sun_color),
                    intensity:engine.sun_intensity.max(0.0) as f32 / 255.0 * crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY,night:false }
            };
        }
        let uniforms = EnvironmentUniforms::new(&self.map.layout, self.map.generation, &self.light,
            v(look.sun_dir), v(look.moon_dir), look.moon_phase as f32);
        queue.write_buffer(&self.map.uniforms, 0, bytemuck::bytes_of(&uniforms));
        queue.submit([encoder.finish()]);
        let k = lighting_key;
        self.key = hash_config(&(k.scene_digest, k.size, k.pre_exposure_bits, k.eye_bits, self.map.generation)).max(1);
        self.installed = Some(lighting_key.clone());
        rverbose!(1, "[PONLAI ENV] installed generation={} read={:.6} night_fill={:.3} key_intensity={:.3}", self.map.generation, read, night_fill, self.light.intensity);
    }
}

/// The renderer's Ponlai relight owner and its pipeline job.
#[derive(Default)]
pub(in crate::renderer) struct Slot {
    relight: Option<PonlaiRelight>,
    job: Option<(ShaderLanguage, PipelineJobKey)>,
    failed: Option<ShaderLanguage>,
}

impl Slot {
    pub(in crate::renderer) fn clear_installed(&mut self) {
        if let Some(relight) = self.relight.as_mut() { relight.installed = None; relight.key = 0; }
    }
    fn ready(&self) -> Option<&PonlaiRelight> { self.relight.as_ref().filter(|r| r.ready()) }
    /// The filtered environment, borrowing this field alone (for callers holding other fields).
    pub(in crate::renderer) fn environment(&self) -> Option<&EnvironmentMap> { self.ready().map(|r| &r.map) }
    /// Its key light, likewise.
    pub(in crate::renderer) fn light(&self) -> Option<CelestialLight> { self.ready().map(|r| r.light) }
}

impl Renderer {
    /// After the Ponlai host's tick: keep the relight environment on the displayed cube. Encodes
    /// only when the displayed cube changes.
    pub(in crate::renderer) fn tick_ponlai_relight(&mut self) {
        if self.sky_backend != 2 { return; }
        let language = if self.shader_input_mode == 5 { ShaderLanguage::SlangExperimental } else { ShaderLanguage::Wgsl };
        let slot = &mut self.ponlai_relight;
        if slot.relight.as_ref().is_none_or(|r| r.language != language) {
            if slot.failed == Some(language) { return; }
            let key = PipelineJobKey::new("ponlai-relight", 0, hash_config(&language));
            if slot.job.map(|(l, _)| l) != Some(language) {
                if let Some((_, old)) = slot.job.take() { self.pipeline_jobs.cancel_slot(old.family, old.slot); }
                let device = self.device.clone();
                self.pipeline_jobs.request(key, "Ponlai relight environment", move || PonlaiRelight::new(&device, language));
                slot.job = Some((language, key));
            }
            let result = if self.pipeline_jobs.is_failed(key) { Some(Err("Ponlai relight worker failed".to_owned())) }
                else { self.pipeline_jobs.take_ready::<Result<PonlaiRelight, String>>(key) };
            match result {
                None => return,
                Some(Ok(relight)) => { slot.relight = Some(relight); slot.job = None; }
                Some(Err(e)) => {
                    eprintln!("[PONLAI] relight environment: {e}");
                    self.pipeline_jobs.cancel_slot(key.family, key.slot);
                    slot.failed = Some(language); slot.job = None; return;
                }
            }
        }
        let (Some(display), Some(host)) = (self.ponlai_cached_sky.as_ref(), self.ponlai_host.as_ref()) else { return; };
        let (Some(cube), Some(look)) = (display.cube(), host.displayed_look(display)) else { return; };
        let Some(relight) = self.ponlai_relight.relight.as_mut() else { return; };
        // Motion-only cloud captures must not restart the cached BSP lightmap
        // compositor. Freeze the lighting snapshot until actual settings change.
        let lighting_key=display.lighting_key().unwrap_or(&cube.key);
        if relight.installed.as_ref() != Some(lighting_key) {
            relight.install(&self.device, &self.queue, cube, look, lighting_key);
        }
    }

    /// The environment the relight readers sample: Ponlai's while it is the sky (none until its
    /// first cube is filtered), else the Blue Water atmosphere's.
    pub(in crate::renderer) fn relight_environment(&self) -> Option<&EnvironmentMap> {
        if self.sky_backend == 2 { return self.ponlai_relight.ready().map(|r| &r.map); }
        self.blue_water_sky.as_ref().map(|a| a.sky.environment())
    }

    /// The celestial key the relight readers take with `relight_environment`.
    pub(in crate::renderer) fn relight_sky_light(&self) -> Option<CelestialLight> {
        if self.sky_backend == 2 { return self.ponlai_relight.ready().map(|r| r.light); }
        self.blue_water_sky.as_ref().map(|a| a.sky.light())
    }

    /// Whether the relight environment holds what `key` (`cached_relight_environment_key`) names.
    pub(in crate::renderer) fn relight_environment_current(&self, key: u64) -> bool {
        if self.sky_backend == 2 { return self.ponlai_relight.ready().is_some_and(|r| r.key == key); }
        self.blue_water_sky.as_ref().is_some_and(|a|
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
        if self.sky_backend == 2 {
            let moon = self.ponlai_relight.ready().filter(|r| r.light.night);
            return Some(moon.map_or(([0.0, 1.0, 0.0], 0.0), |r| (r.light.direction.to_array(), r.light.intensity)));
        }
        let direction = self.blue_water_moon_toward();
        Some((
            direction.unwrap_or(Vec3::Y).to_array(),
            if direction.is_some() { self.blue_water_environment.effective_moon_intensity() } else { 0.0 },
        ))
    }
}
