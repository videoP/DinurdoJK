//! The relit sky's light on models: the gain the map's lightmaps take from the same atlas, on six axes, and the relit
//! sun, in `DynamicEntityLightingUniform::sky_world` for the light volume (md3/ghoul2 `model_irradiance_volume_light`)
//! and read back for the light grid (`ModelSkyGain`). Where the models' light volume is relit whole
//! (model_light_probes.rs) it holds the sky, and `sky_world` keeps the relit sun alone.
use blue_water_gpu::shader_host::entry;
use glam::Vec3;
use std::sync::{Arc, atomic::{AtomicU8, Ordering}};
use crate::pipeline_jobs::{hash_config, PipelineJobKey};
use crate::renderer::models::types::ENTITY_SKY_WORLD_OFFSET;
use crate::renderer::slang_source::{slang_file, SlangSource};
use crate::renderer::Renderer;

const JOB: PipelineJobKey = PipelineJobKey::new("model-sky-light", 0, 1);
/// `sky_world`, the sky's light on six sides, and `sky_world` beside a relit volume.
const BYTES: u64 = 24 * 16;
const SKY_WORLD_BYTES: u64 = 8 * 16;
const SIDES: usize = 8;
const BESIDE_VOLUME: u64 = 16 * 16;
type Light = [[f32; 4]; 24];
const MOON_COLOR: Vec3 = Vec3::new(0.70, 0.82, 1.0);

/// `Params` in model_sky_light.slang.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    /// Texel size, widest mip, toward-light Y (-1 at night).
    atlas: [f32; 4],
    /// The sky's own sun or moon in the map's gain; strength.
    direct: [f32; 4],
    /// Toward the light, isolation.
    direction: [f32; 4],
    /// Radiance of the relit sun or moon, 1 where it replaces the map's.
    sun: [f32; 4],
    /// `sky_gain_calibration`.
    gain: [f32; 4],
    /// The relit sun where the map's own is unknown, for the relit volume (`model_open_sun`).
    open_sun: [f32; 4],
}

/// Readback of the light written last. `Copied` until that frame's commands are submitted.
enum Read { Idle, Copied, Mapping(Arc<AtomicU8>) }

struct Gpu {
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    light: wgpu::Buffer,
    readback: wgpu::Buffer,
    read: Read,
    /// `light` was written since it was last copied.
    unread: bool,
}

impl Gpu {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage, mapped_at_creation: false,
        });
        Self {
            pipeline: SlangSource::new(slang_file!("lighting/model_sky_light")).compute_pipeline(device, "model sky light", "main", &[
                entry::write(0), entry::uniform(1),
                entry::sampled(2, wgpu::TextureViewDimension::D2), entry::sampler(3),
            ]),
            params: buffer("model sky light params", std::mem::size_of::<Params>() as u64,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
            light: buffer("model sky light", BYTES,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST),
            readback: buffer("model sky light readback", BYTES, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            read: Read::Idle,
            unread: false,
        }
    }

    /// The light copied some frames ago, once it has arrived. Never waits.
    fn poll(&mut self) -> Option<Light> {
        match &self.read {
            Read::Idle => None,
            Read::Copied => {
                let state = Arc::new(AtomicU8::new(0));
                let flag = state.clone();
                self.readback.slice(..).map_async(wgpu::MapMode::Read, move |result| flag.store(if result.is_ok() { 1 } else { 2 }, Ordering::Release));
                self.read = Read::Mapping(state);
                None
            }
            Read::Mapping(state) => {
                let done = state.load(Ordering::Acquire);
                if done == 0 { return None; }
                self.read = Read::Idle;
                if done == 2 { return None; }
                let light = self.readback.slice(..).get_mapped_range().ok().map(|bytes| bytemuck::pod_read_unaligned(&bytes));
                self.readback.unmap();
                light
            }
        }
    }
}

#[derive(Default)]
pub(in crate::renderer) struct Slot {
    gpu: Option<Gpu>,
    /// What the models' light was last made of.
    written: Option<(Option<wgpu::TextureView>, u64)>,
    /// Counts those.
    made: u64,
    /// Whether the models were last given the part beside a relit volume.
    beside_volume: bool,
    /// The same light on the CPU, a few frames later.
    read: Option<Light>,
}

impl Renderer {
    /// `DynamicEntityLightingUniform::sky_world` as it was a few frames ago; None while no relit sky lights the models.
    pub(in crate::renderer) fn relit_model_sky(&self) -> Option<[[f32; 4]; 8]> {
        self.model_sky_light.read.filter(|_| self.sun_override && self.dynamic_model_renderer.sky_world_live)
            .map(|light| std::array::from_fn(|i| light[i]))
    }

    /// What goes with the light volume rain and ground debris read: `relit_model_sky`, or the part beside a relit volume.
    pub(in crate::renderer) fn relit_weather_sky(&self) -> Option<[[f32; 4]; 8]> {
        if !self.model_light_volume_live() { return self.relit_model_sky(); }
        self.model_sky_light.read.map(|light| std::array::from_fn(|i| light[16 + i]))
    }

    /// The whole relit sky's light on +X -X +Y -Y +Z -Z, a few frames ago.
    pub(in crate::renderer) fn relit_model_sky_sides(&self) -> Option<[[f32; 3]; 6]> {
        self.model_sky_light.read.filter(|_| self.sun_override && self.dynamic_model_renderer.sky_world_live)
            .map(|light| std::array::from_fn(|side| std::array::from_fn(|c| light[SIDES + side][c])))
    }

    /// The relit sky on the light grid.
    pub(in crate::renderer) fn classic_model_sky_gain(&self) -> Option<crate::scene::ModelSkyGain> {
        let light = self.relit_model_sky()?;
        let (strength, isolate) = (light[6][3].clamp(0.0, 1.0), light[7][3] > 0.5);
        // One gain for a whole model: the mean of the six sides. Steps too small to see do not relight every prop.
        let step = |v: f32| (v * 128.0).round() / 128.0;
        Some(crate::scene::ModelSkyGain {
            ambient: std::array::from_fn(|c| step(1.0 + (light[..6].iter().map(|side| side[c]).sum::<f32>() / 6.0 - 1.0) * strength)),
            sun: std::array::from_fn(|c| step(light[c][3] * strength)),
            isolate,
        })
    }

    /// Before the models draw: their light from the sky that lights the map, made again only when it changes.
    pub(in crate::renderer) fn tick_model_sky_light(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.sun_override { return; }
        let dark = self.sky_world_lighting_strength <= 0.0;
        if self.model_sky_light.gpu.is_none() {
            self.model_sky_light.gpu = self.pipeline_jobs.take_ready::<Gpu>(JOB);
            if self.model_sky_light.gpu.is_none() {
                if (dark || self.relight_environment().is_some()) && !self.pipeline_jobs.is_compiling(JOB) && !self.pipeline_jobs.is_failed(JOB) {
                    let device = self.device.clone();
                    self.pipeline_jobs.request(JOB, "model sky light", move || Gpu::new(&device));
                }
                return;
            }
        }
        if let Some(read) = self.model_sky_light.gpu.as_mut().and_then(Gpu::poll) { self.model_sky_light.read = Some(read); }
        // The sun the map is lit with (`runtime_sun_radiance`), so that models agree with it and its shadows.
        let relit = self.relit_celestial();
        let direction = (-Vec3::from_array(relit.direction)).normalize_or(Vec3::Y);
        let replaced = self.runtime_celestial_enabled() && self.world.as_ref().is_some_and(|world| !world.source_map
            && world.entity_light_grid.as_ref().is_some_and(|grid| grid.map_toward_sun().is_some()));
        let sun = if replaced {
            Vec3::from_array(relit.color) * (relit.intensity.max(0.0) / 255.0) * Vec3::from_array(self.map_grade_sun())
        } else { Vec3::ZERO };
        let open_sun = self.model_open_sun().map_or(Vec3::ZERO, |(radiance, _)|
            Vec3::from_array(radiance) * Vec3::from_array(self.map_grade_sun()));
        if dark {
            // No sky light, so no atlas to read: the relit sun beside the volume, which is ambient and lamps alone.
            let mut light: Light = [[0.0; 4]; 24];
            for side in 0..6 { (light[side], light[16 + side]) = ([1.0, 1.0, 1.0, 0.0], [1.0, 1.0, 1.0, 0.0]); }
            light[3][3] = f32::from(u8::from(replaced));
            light[7] = direction.extend(f32::from(u8::from(self.sky_world_light_isolation))).to_array();
            light[22] = (sun + open_sun).extend(1.0).to_array();
            light[23] = light[7];
            let bits: [u32; 96] = bytemuck::cast(light);
            let next = (None, hash_config(&bits.as_slice()));
            let changed = self.model_sky_light.written.as_ref() != Some(&next);
            if changed {
                let gpu = self.model_sky_light.gpu.as_ref().expect("installed above");
                self.queue.write_buffer(&gpu.light, 0, bytemuck::bytes_of(&light));
                self.model_sky_light.written = Some(next);
                self.model_sky_light.made += 1;
            }
            self.model_sky_light.read = Some(light);
            return self.give_models_sky(encoder, changed);
        }
        let Some(light) = self.relight_sky_light() else { return };
        // After sunset the moon is the key, or nothing is.
        let night = self.blue_water_night();
        let direct = match (night, light.night) {
            (true, true) => MOON_COLOR * light.intensity,
            (true, false) => Vec3::ZERO,
            (false, _) => light.radiance(),
        };
        let Some(environment) = self.relight_environment() else { return };
        let layout = environment.layout;
        let params = Params {
            atlas: [1.0 / layout.width as f32, 1.0 / layout.height as f32, layout.max_mip as f32, if night { -1.0 } else { light.direction.y }],
            direct: direct.extend(self.sky_world_lighting_strength).to_array(),
            direction: direction.extend(f32::from(u8::from(self.sky_world_light_isolation))).to_array(),
            sun: sun.extend(f32::from(u8::from(replaced))).to_array(),
            gain: self.sky_gain_calibration(),
            open_sun: open_sun.extend(0.0).to_array(),
        };
        let bits: [u32; 24] = bytemuck::cast(params);
        let next = (Some(environment.view.clone()), hash_config(&(environment.generation, bits)));
        let changed = self.model_sky_light.written.as_ref() != Some(&next);
        if changed {
            let gpu = self.model_sky_light.gpu.as_ref().expect("installed above");
            self.queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&params));
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("model sky light"),
                layout: &gpu.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: gpu.light.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: gpu.params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&environment.view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&environment.sampler) },
                ],
            });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("model sky light"), timestamp_writes: None });
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
            self.model_sky_light.written = Some(next);
            self.model_sky_light.made += 1;
            if let Some(gpu) = self.model_sky_light.gpu.as_mut() { gpu.unread = true; }
        }
        self.give_models_sky(encoder, changed);
        if let Some(gpu) = self.model_sky_light.gpu.as_mut().filter(|gpu| gpu.unread && matches!(gpu.read, Read::Idle)) {
            encoder.copy_buffer_to_buffer(&gpu.light, 0, &gpu.readback, 0, BYTES);
            (gpu.read, gpu.unread) = (Read::Copied, false);
        }
    }

    /// The volume and what goes beside it change over in one frame.
    fn give_models_sky(&mut self, encoder: &mut wgpu::CommandEncoder, changed: bool) {
        let light = self.model_sky_light.gpu.as_ref().expect("installed above").light.clone();
        let beside_volume = self.compose_model_light(encoder, &light, self.model_sky_light.made);
        if changed || !self.dynamic_model_renderer.sky_world_live || self.model_sky_light.beside_volume != beside_volume {
            encoder.copy_buffer_to_buffer(&light, if beside_volume { BESIDE_VOLUME } else { 0 },
                &self.dynamic_model_renderer.entity_lighting_buffer, ENTITY_SKY_WORLD_OFFSET, SKY_WORLD_BYTES);
            self.model_sky_light.beside_volume = beside_volume;
        }
        self.dynamic_model_renderer.sky_world_refreshed = true;
    }
}
