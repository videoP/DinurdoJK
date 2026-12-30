//! `r_waterCausticsNoise`: Tidewater's two caustic maps drawn as moving cell noise, one full-screen
//! draw each, instead of a grid refracted through the waves. For the Tidewater ocean and for the
//! waters without it (renderer/lighting/water_caustics.rs). The numbers are fitted to the maps the
//! waves give at 5.5 m/s of wind: brightness, line spacing, and how fast they move.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Plane {
    cells: [f32; 4],
    lines: [f32; 4],
    more: [f32; 4],
}

/// `CausticNoise` (caustic_noise.slang).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    planes: [Plane; 2],
    phase: [f32; 4],
    drift: [f32; 4],
    texel: [f32; 4],
}

/// Per map (fine, broad) its focal depths: 1.2 and 4 m, 3 and 9 m.
const PLANES: [[Plane; 2]; 2] = [
    [
        Plane { cells: [30.0, 48.0, 5.0, 0.005], lines: [0.243, 2.167, 0.074, 0.689], more: [0.116, 1.358, 1.0, 0.0] },
        Plane { cells: [16.0, 26.0, 4.0, 0.007], lines: [0.007, 3.096, 0.077, 0.911], more: [0.071, 0.954, 3.0, 0.0] },
    ],
    [
        Plane { cells: [18.0, 29.0, 3.0, 0.008], lines: [0.509, 0.685, 0.255, 0.226], more: [0.088, 1.082, 5.0, 0.0] },
        Plane { cells: [16.0, 26.0, 3.0, 0.008], lines: [0.260, 2.080, 0.081, 0.658], more: [0.140, 0.970, 7.0, 0.0] },
    ],
];
const SIZE: [f32; 2] = [512.0, 256.0];
/// Metres.
const TILE: [f64; 2] = [7.1, 33.3];
/// Radians a second.
const RATE: [f64; 2] = [4.0, 2.0];
/// Metres a second, downwind.
const DRIFT: [f64; 2] = [0.7, 1.9];

pub struct CausticNoise {
    pipeline: wgpu::RenderPipeline,
    maps: [(wgpu::Buffer, wgpu::BindGroup); 2],
}

impl CausticNoise {
    pub fn new(device: &wgpu::Device) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let compile = |entry: &str, stage| crate::renderer::prepare_slotted_slang_stage(device,
            include_str!("caustic_noise.slang"), entry, stage, &Default::default(), &[&[0]], (1, 1, 1));
        let (vertex, fragment) = (compile("vs", Stage::Vertex)?, compile("fs", Stage::Fragment)?);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Water caustics noise"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Water caustics noise"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Water caustics noise"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs"),
                compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba16Float.into())] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let maps = std::array::from_fn(|_| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Water caustics noise"), size: std::mem::size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Water caustics noise"), layout: &layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
            });
            (buffer, group)
        });
        match futures_lite::future::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(Self { pipeline, maps }),
        }
    }

    /// Level 0 of the fine and the broad map at `seconds`. `wind`: where it blows, renderer (x, z).
    pub fn encode(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, targets: [&wgpu::TextureView; 2],
        seconds: f64, wind: [f32; 2]) {
        let [x, z] = wind.map(f64::from);
        for (scale, (buffer, group)) in self.maps.iter().enumerate() {
            let moved = |x: f64, z: f64| [x, z].map(|v| (v * DRIFT[scale] * seconds / TILE[scale]).rem_euclid(1.0) as f32);
            let phase = |rate: f64| (seconds * rate * RATE[scale]).rem_euclid(10.0 * std::f64::consts::PI) as f32;
            // The faint net runs slower and 30 degrees off, so that the two never repeat together.
            let ([ax, az], [bx, bz]) = (moved(x, z), moved(0.7 * x - 0.4 * z, 0.4 * x + 0.7 * z));
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&Uniform {
                planes: PLANES[scale],
                phase: [phase(1.0), phase(1.2), 0.0, 0.0],
                drift: [ax, az, bx, bz],
                texel: [1.0 / SIZE[scale], 0.0, 0.0, 0.0],
            }));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(["Water caustics noise fine", "Water caustics noise broad"][scale]),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: targets[scale], depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
