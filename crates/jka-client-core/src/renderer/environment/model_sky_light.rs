//! The relit sky's light on models (md3/ghoul2 `sky_world_model_gain`): a six-axis ambient cube of the atlas that lights
//! the map, and the direct key, in `DynamicEntityLightingUniform::sky_world`.
use blue_water_gpu::shader_host::entry;
use glam::Vec3;
use crate::pipeline_jobs::{hash_config, PipelineJobKey};
use crate::renderer::models::types::ENTITY_SKY_WORLD_OFFSET;
use crate::renderer::slang_source::{slang_file, SlangSource};
use crate::renderer::Renderer;

const JOB: PipelineJobKey = PipelineJobKey::new("model-sky-light", 0, 1);
const BYTES: u64 = 128;
const MOON_COLOR: Vec3 = Vec3::new(0.70, 0.82, 1.0);

/// `Params` in model_sky_light.slang.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    /// Texel size, widest mip.
    atlas: [f32; 4],
    /// Radiance, strength.
    direct: [f32; 4],
    /// Toward the light, isolation.
    direction: [f32; 4],
}

struct Gpu {
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    light: wgpu::Buffer,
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
            light: buffer("model sky light", BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC),
        }
    }
}

#[derive(Default)]
pub(in crate::renderer) struct Slot {
    gpu: Option<Gpu>,
    /// What the models' light was last made of.
    written: Option<(wgpu::TextureView, u64)>,
}

impl Renderer {
    /// Before the models draw: their light from the sky that lights the map, made again only when it changes.
    pub(in crate::renderer) fn tick_model_sky_light(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.sun_override || self.sky_world_lighting_strength <= 0.0 { return; }
        if self.model_sky_light.gpu.is_none() {
            self.model_sky_light.gpu = self.pipeline_jobs.take_ready::<Gpu>(JOB);
            if self.model_sky_light.gpu.is_none() {
                if self.relight_environment().is_some() && !self.pipeline_jobs.is_compiling(JOB) && !self.pipeline_jobs.is_failed(JOB) {
                    let device = self.device.clone();
                    self.pipeline_jobs.request(JOB, "model sky light", move || Gpu::new(&device));
                }
                return;
            }
        }
        let Some(light) = self.relight_sky_light() else { return };
        // After sunset the moon is the key, or nothing is.
        let (direction, direct) = match (self.blue_water_night(), light.night) {
            (true, true) => (light.direction, MOON_COLOR * light.intensity),
            (true, false) => (Vec3::Y, Vec3::ZERO),
            (false, _) => (light.direction, light.radiance()),
        };
        // Models fade with daylight whenever calibration is on (r_skyWorldGainMode).
        let elevation = if self.blue_water_night() { -1.0 } else { direction.y };
        let day = ((elevation + 0.10) / 0.30).clamp(0.0, 1.0);
        let fade = if self.sky_world_gain_mode == 0 { 1.0 } else { 1.0 - day * day * (3.0 - 2.0 * day) };
        let Some(environment) = self.relight_environment() else { return };
        let layout = environment.layout;
        let params = Params {
            atlas: [1.0 / layout.width as f32, 1.0 / layout.height as f32, layout.max_mip as f32, 0.0],
            direct: (direct * 0.2).extend(self.sky_world_lighting_strength * fade).to_array(),
            direction: direction.extend(f32::from(u8::from(self.sky_world_light_isolation))).to_array(),
        };
        let bits: [u32; 12] = bytemuck::cast(params);
        let next = (environment.view.clone(), hash_config(&(environment.generation, bits)));
        if !self.dynamic_model_renderer.sky_world_live || self.model_sky_light.written.as_ref() != Some(&next) {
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
            encoder.copy_buffer_to_buffer(&gpu.light, 0, &self.dynamic_model_renderer.entity_lighting_buffer, ENTITY_SKY_WORLD_OFFSET, BYTES);
            self.model_sky_light.written = Some(next);
        }
        self.dynamic_model_renderer.sky_world_refreshed = true;
    }
}
