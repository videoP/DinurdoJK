//! ShoreBreak's wet-glass film (main-CIxRMmyv.js `drainGlass`, `YT.update`, `$T.render`): leaving the water opens
//! a sheet that drains off the lens. One for every water: the host says how deep the eye is. Spray-hit drops are
//! not ported (no camera spray source in this renderer).
use super::OCEAN_UNITS_PER_METER;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use glam::Vec3;

const JOB: &str = "lens-drain";
/// ShoreBreak's film constants (`KT`, `YT.update`, `$T.render`), metres / seconds.
const DRAIN: f32 = 0.94;
const IMMERSED: f32 = 0.022;
const EXIT: f32 = -0.014;
const GAIN_EDGE: f32 = 0.013;
const GAIN_RANGE: f32 = 0.065;
/// An eye that moved further than this in one frame (map units) was put there: it did not surface.
const JUMP: f32 = 256.0;

struct Pipeline {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Pipeline {
    fn build(device: &wgpu::Device, format: wgpu::TextureFormat) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let compile = |entry: &str, stage| crate::renderer::prepare_slotted_slang_stage(device,
            include_str!("lens_drain.slang"), entry, stage, &Default::default(), &[&[0, 1, 2]], (1, 1, 1));
        let (vertex, fragment) = (compile("vs", Stage::Vertex)?, compile("fs", Stage::Fragment)?);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Lens drain"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(1, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Lens drain"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Lens drain"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs"),
                compilation_options: Default::default(), targets: &[Some(format.into())] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Lens drain"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { format, layout, pipeline, sampler }),
            Some(error) => Err(error.to_string()),
        }
    }
}

struct Targets { key: ((u32, u32), wgpu::TextureFormat), sharp: wgpu::TextureView, params: wgpu::Buffer }

pub struct LensDrain {
    pipeline: Option<Pipeline>,
    failed: Option<wgpu::TextureFormat>,
    enabled: bool,
    immersed: bool,
    /// Seconds since the eye left the water; infinite when there is no drain to show.
    age: f32,
    depth: f32,
    seed: f32,
    /// Where the eye was, and the last surface it was under (render height).
    eye: Option<Vec3>,
    surface: Option<f32>,
    rng: Option<jka_render_core::effects::Rng>,
    targets: Option<Targets>,
}

impl Default for LensDrain {
    fn default() -> Self {
        Self { pipeline: None, failed: None, enabled: false, immersed: false, age: f32::INFINITY, depth: 0.0, seed: 0.0,
            eye: None, surface: None, rng: None, targets: None }
    }
}

impl LensDrain {
    fn reset(&mut self) {
        self.immersed = false;
        self.age = f32::INFINITY;
        self.depth = 0.0;
        self.surface = None;
        self.targets = None;
    }

    /// Upstream's gain: ramps in as the eye clears the surface.
    fn gain(&self) -> f32 {
        let x = ((GAIN_EDGE - self.depth) / GAIN_RANGE).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    fn draining(&self) -> bool { self.age < DRAIN }

    /// Once per frame, before the frame decides whether it needs a sampleable scene: compiles, and says whether
    /// there is or will be a film to draw.
    pub fn prepare(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, enabled: bool, format: wgpu::TextureFormat) -> bool {
        self.enabled = enabled;
        if !enabled {
            self.reset();
            jobs.cancel_slot(JOB, 0);
            return false;
        }
        if self.pipeline.as_ref().is_some_and(|p| p.format != format) {
            self.pipeline = None;
            self.targets = None;
        }
        if self.pipeline.is_none() && self.failed != Some(format) {
            let key = PipelineJobKey::new(JOB, 0, hash_config(&format));
            match jobs.take_ready::<Result<Pipeline, String>>(key) {
                Some(Ok(pipeline)) => self.pipeline = Some(pipeline),
                Some(Err(error)) => {
                    self.failed = Some(format);
                    eprintln!("[WATER] lens droplets unavailable: {error}");
                }
                None if jobs.is_compiling(key) => {}
                None if jobs.is_failed(key) => self.failed = Some(format),
                None => {
                    let device = device.clone();
                    jobs.request(key, "lens droplets", move || Pipeline::build(&device, format));
                }
            }
        }
        self.pipeline.is_some() && (self.immersed || self.draining())
    }

    /// `surface`: height of the water over (or just under) the eye, None out of the water. `body`: false for a
    /// detached spectator, which has no body in the water and never wets the lens.
    pub fn update(&mut self, dt: f32, eye: Vec3, surface: Option<f32>, body: bool) {
        if !self.enabled { return; }
        let jumped = self.eye.replace(eye).is_some_and(|last| last.distance(eye) > JUMP);
        // A long hitch restarts the film (upstream: gap > 0.6 s).
        if !body || jumped || dt > 0.6 { self.reset(); }
        if !body { return; }
        if surface.is_some() { self.surface = surface; }
        // Out of the water: above the surface last seen, or beside it.
        let Some(top) = self.surface else { return };
        self.depth = (top - eye.y) / OCEAN_UNITS_PER_METER;
        if surface.is_none() { self.depth = self.depth.min(2.0 * EXIT); }
        self.age += if dt > 0.6 { 0.0 } else { dt.max(0.0) };
        // Strict thresholds with hysteresis, as upstream.
        if self.depth > IMMERSED {
            self.immersed = true;
            self.age = f32::INFINITY;
        } else if self.immersed && self.depth < EXIT {
            self.immersed = false;
            self.age = 0.0;
            let rng = self.rng.get_or_insert_with(|| jka_render_core::effects::Rng::new(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64));
            self.seed = rng.flrand(0.0, 1.0).min(1.0 - f32::EPSILON) * 73.0;
        }
        if !self.draining() { self.targets = None; }
    }

    /// Where the finished picture goes first while there is water on the lens. `light`: toward the sun, along the
    /// screen's right and up.
    pub fn source(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), format: wgpu::TextureFormat, light: [f32; 2]) -> Option<wgpu::TextureView> {
        if !self.enabled || !self.draining() || self.gain() <= 0.001 || self.pipeline.as_ref().is_none_or(|p| p.format != format) {
            self.targets = None;
            return None;
        }
        let key = ((size.0.max(1), size.1.max(1)), format);
        if self.targets.as_ref().map(|t| t.key) != Some(key) {
            self.targets = Some(Targets {
                key,
                sharp: device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Lens drain sharp"),
                    size: wgpu::Extent3d { width: key.0.0, height: key.0.1, depth_or_array_layers: 1 },
                    mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
                }).create_view(&Default::default()),
                params: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Lens drain params"), size: 32,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
                }),
            });
        }
        let targets = self.targets.as_ref()?;
        let aspect = key.0.0 as f32 / key.0.1 as f32;
        queue.write_buffer(&targets.params, 0, bytemuck::cast_slice(&[self.age, self.seed, aspect, self.gain(), light[0], light[1], 0.0, 0.0]));
        Some(targets.sharp.clone())
    }

    pub fn draw(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView) {
        let (Some(p), Some(targets)) = (&self.pipeline, &self.targets) else { return };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lens drain"), layout: &p.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: targets.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.sharp) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&p.sampler) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Lens drain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dry() -> LensDrain { LensDrain { enabled: true, ..Default::default() } }

    #[test]
    fn surfacing_starts_one_drain() {
        let mut lens = dry();
        lens.update(0.016, Vec3::ZERO, Some(80.0), true);
        assert!(lens.immersed && !lens.draining());
        lens.update(0.016, Vec3::Y * 85.0, None, true);
        assert!(lens.draining() && lens.gain() > 0.9);
        for _ in 0..60 { lens.update(0.016, Vec3::Y * 85.0, None, true); }
        assert!(!lens.draining());
    }

    #[test]
    fn a_teleport_or_a_spectator_stays_dry() {
        let mut lens = dry();
        lens.update(0.016, Vec3::ZERO, Some(80.0), true);
        lens.update(0.016, Vec3::X * 4000.0, None, true);
        assert!(!lens.draining());
        lens.update(0.016, Vec3::X * 4000.0, Some(80.0), true);
        lens.update(0.016, Vec3::new(4000.0, 90.0, 0.0), None, false);
        assert!(!lens.draining());
    }
}
