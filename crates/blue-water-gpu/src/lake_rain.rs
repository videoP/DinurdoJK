//! Water normal stamps from the GPU's rain contacts. Precompute the radial
//! response to one impulse; adding slopes in the wake atlas superposes them
//! without running a lake-wide simulation or reading particles back to the CPU.
use crate::lake_ripples::{LAYERS, SPAN};
use crate::shader_host::{self, Stage};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy)]
pub struct Rain<'a> {
    pub particles: wgpu::BufferSlice<'a>,
    pub count: u32,
    pub mode: u8,
    pub units_per_meter: f32,
}

// Radius in cells and time samples including both endpoints. Mirrors lake_rain.slang.
const N: usize = 33;
const FRAMES: usize = 73;

// Damped wave reference: Nikos Papadopoulos (4rknova), 2020, CC BY-NC-SA 3.0
// https://creativecommons.org/licenses/by-nc-sa/3.0/ . Radial finite differences
// replace the supplied demo's framebuffer stencil. Spring uses height/velocity.
fn profiles() -> Vec<[f32; 4]> {
    let mut samples = vec![[0.0; 4]; N * FRAMES];
    // Padding keeps reflections from the outer edge out of the sampled region.
    let mut wave = [0.0f32; 96];
    let mut previous = wave;
    let mut spring = wave;
    let mut velocity = wave;
    for i in 0..8 {
        wave[i] = (-0.30 * (i * i) as f32).exp();
        velocity[i] = wave[i];
    }
    for frame in 0..FRAMES {
        for i in 1..N {
            samples[frame * N + i][0] = (wave[i - 1] - wave[i + 1]) * 0.5;
            samples[frame * N + i][1] = (spring[i - 1] - spring[i + 1]) * 0.5;
        }
        // Radial Laplacian d?h/dr? + (dh/dr)/r, symmetric at the origin.
        let lap = |h: &[f32; 96], i: usize| {
            if i == 0 {
                return 4.0 * (h[1] - h[0]);
            }
            h[i - 1] + h[i + 1] - 2.0 * h[i] + (h[i + 1] - h[i - 1]) / (2.0 * i as f32)
        };
        for i in 0..95 {
            previous[i] = wave[i] + (wave[i] - previous[i]) * 0.99 + 0.16 * lap(&wave, i);
        }
        std::mem::swap(&mut previous, &mut wave);
        for _ in 0..3 {
            for i in 0..95 {
                velocity[i] =
                    velocity[i] * 0.996 + 0.32 * (0.25 * lap(&spring, i) - 0.20 * spring[i]);
            }
            for i in 0..95 {
                spring[i] = (spring[i] + velocity[i] * 0.15) * 0.996;
            }
        }
    }
    samples
}

pub(crate) struct RainPipeline {
    pipeline: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl RainPipeline {
    pub fn new(device: &wgpu::Device, write_mask: wgpu::ColorWrites) -> Self {
        const SRC: &str = include_str!("lake_rain.slang");
        let vertex = shader_host::module(device, SRC, "rain_vertex", Stage::Vertex);
        let fragment = shader_host::module(device, SRC, "rain_fragment", Stage::Fragment);
        let table = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lake wave impulse profiles"),
            contents: bytemuck::cast_slice(&profiles()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lake rain planes"),
            size: u64::from(LAYERS) * 256,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: binding == 0,
                min_binding_size: None,
            },
            count: None,
        };
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Lake rain"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BufferBindingType::Uniform,
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BufferBindingType::Storage { read_only: true },
                ),
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lake rain"),
            layout: &bindings,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &params,
                        offset: 0,
                        size: std::num::NonZeroU64::new(32),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: table.as_entire_binding(),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Lake rain"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Lake rain normals"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &vertex,
                entry_point: Some("rain_vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 48,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x4, 1=>Float32x4, 2=>Float32x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &fragment,
                entry_point: Some("rain_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: Some(wgpu::BlendState {
                        color: add,
                        alpha: add,
                    }),
                    write_mask,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            params,
            group,
        }
    }

    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        queue: &wgpu::Queue,
        layer: usize,
        origin: [f32; 2],
        plane: f32,
        rain: Rain<'_>,
    ) {
        let offset = layer as u32 * 256;
        let data = [
            origin[0],
            origin[1],
            plane,
            rain.units_per_meter,
            SPAN,
            rain.mode as f32,
            0.0,
            0.0,
        ];
        queue.write_buffer(&self.params, u64::from(offset), bytemuck::cast_slice(&data));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[offset]);
        pass.set_vertex_buffer(0, rain.particles);
        pass.draw(0..6, 0..rain.count);
    }
}
