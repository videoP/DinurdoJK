//! JKA map sky lighting through Blue Water's original CubeUV layout and
//! preserved Gaussian prefilter. Atmosphere and cloud backends are separate.
use crate::shader_host::{self, Stage};
use crate::sky_environment::{self, CubeUvLayout, EnvironmentMap};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Blur {
    weights: [[f32; 4]; 5], pole_axis: [f32; 3], d_theta: f32,
    texel_size: [f32; 2], max_mip: f32, mip_int: f32,
    samples: u32, latitudinal: u32, out_size: u32, padding: u32,
    out_origin: [u32; 2], padding_tail: [u32; 2],
}

// Host uniform packing from upstream sky/src/sky.rs::blur_chain/half_blur.
// Its preserved shader performs every sample of the original Gaussian chain.
fn blur_chain(layout: &CubeUvLayout) -> Vec<Blur> {
    let phi = (1.0 + 5f32.sqrt()) / 2.0;
    let inv = phi.recip();
    let poles = [Vec3::new(-phi, inv, 0.0), Vec3::new(phi, inv, 0.0),
        Vec3::new(-inv, 0.0, phi), Vec3::new(inv, 0.0, phi),
        Vec3::new(0.0, phi, -inv), Vec3::new(0.0, phi, inv),
        Vec3::new(-1.0, 1.0, -1.0), Vec3::new(1.0, 1.0, -1.0),
        Vec3::new(-1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0)]
        .map(|pole| (pole * Vec3::new(1.0, -1.0, 1.0)).normalize());
    let levels = layout.levels();
    let mut chain = Vec::new();
    for i in 1..levels.len() {
        let sigma = (levels[i].sigma.powi(2) - levels[i - 1].sigma.powi(2)).sqrt();
        for latitudinal in [true, false] {
            let input = if latitudinal { i - 1 } else { i };
            let d_theta = std::f32::consts::PI / (2.0 * (levels[input].size - 1) as f32);
            let sigma_pixels = sigma / d_theta;
            let samples = (1 + (3.0 * sigma_pixels).floor() as usize).min(20);
            let mut weights = [0f32; 20];
            let mut sum = 0.0;
            for (sample, weight) in weights.iter_mut().enumerate() {
                let x = sample as f32 / sigma_pixels;
                *weight = (-x * x / 2.0).exp();
                if sample == 0 { sum += *weight; }
                else if sample < samples { sum += 2.0 * *weight; }
            }
            let mut packed = [[0.0; 4]; 5];
            for (sample, weight) in weights.iter().enumerate() { packed[sample / 4][sample % 4] = weight / sum; }
            chain.push(Blur {
                weights: packed, pole_axis: poles[(levels.len() - i - 1) % poles.len()].to_array(), d_theta,
                texel_size: [1.0 / layout.width as f32, 1.0 / layout.height as f32],
                max_mip: layout.max_mip as f32, mip_int: layout.max_mip as f32 - input as f32,
                samples: samples as u32, latitudinal: u32::from(latitudinal),
                out_size: levels[i].size, padding: 0, out_origin: [levels[i].x, levels[i].y], padding_tail: [0; 2],
            });
        }
    }
    chain
}

pub struct MapEnvironment {
    pub map: EnvironmentMap,
    bake: wgpu::ComputePipeline,
    blur: wgpu::ComputePipeline,
    bake_output: wgpu::BindGroup,
    blur_steps: Vec<(wgpu::BindGroup, wgpu::BindGroup, u32)>,
}

impl MapEnvironment {
    pub fn new(device: &wgpu::Device) -> Self {
        let map = EnvironmentMap::new(device, CubeUvLayout::from_max_mip(7));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let texture = |binding| entry(binding, wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
        });
        let sampler = |binding| entry(binding, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let bake_input = [texture(0), texture(1), texture(2), texture(3), texture(4), texture(5), sampler(6)];
        let blur_input = [texture(0), sampler(1), entry(2, wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None,
        })];
        let output = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water environment output"),
            entries: &[entry(0, wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly, format: sky_environment::ENVIRONMENT_FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2,
            })],
        });
        let pipeline = |source, name, input: &[wgpu::BindGroupLayoutEntry]| {
            let input = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(name), entries: input });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name), bind_group_layouts: &[Some(&input), Some(&output)], immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name), layout: Some(&layout),
                module: &shader_host::module(device, source, name, Stage::Compute), entry_point: Some(name),
                compilation_options: Default::default(), cache: None,
            })
        };
        let bake = pipeline(include_str!("map_environment.slang"), "bake", &bake_input);
        // The sky crate's port of its own prefilter (generate_blue_water.py).
        let blur = pipeline(include_str!(
            "../../jka-client-core/src/shader_modules/slang/sky_weather/bw_sky_prefilter.slang"), "blur_main", &blur_input);
        let ping = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Blue Water original sky prefilter scratch"),
            size: wgpu::Extent3d { width: map.layout.width, height: map.layout.height, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: sky_environment::ENVIRONMENT_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        }).create_view(&Default::default());
        let output_group = |layout: &wgpu::BindGroupLayout, view| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Blue Water environment output"), layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }],
        });
        let bake_output = output_group(&bake.get_bind_group_layout(1), &map.view);
        let mut blur_steps = Vec::new();
        for params in blur_chain(&map.layout) {
            let latitudinal = params.latitudinal != 0;
            let (source, destination) = if latitudinal { (&map.view, &ping) } else { (&ping, &map.view) };
            let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Blue Water original prefilter parameters"), contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let input = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Blue Water original prefilter input"), layout: &blur.get_bind_group_layout(0), entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&map.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
                ],
            });
            blur_steps.push((input, output_group(&blur.get_bind_group_layout(1), destination), params.out_size));
        }
        Self { map, bake, blur, bake_output, blur_steps }
    }

    /// Stand-in ambient for a map without a skybox, also over the last map's.
    pub fn stand_in(&self, queue: &wgpu::Queue) {
        let (width, height) = (self.map.layout.width, self.map.layout.height);
        let pixel: [u16; 4] = [0x3400, 0x3600, 0x3800, 0x3c00];
        queue.write_texture(self.map.texture.as_image_copy(), bytemuck::cast_slice(&vec![pixel; (width * height) as usize]),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 8), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 });
    }

    pub fn bake(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        faces: [&wgpu::TextureView; 6]) {
        let mut entries: Vec<_> = faces.iter().enumerate().map(|(binding, face)| wgpu::BindGroupEntry {
            binding: binding as u32, resource: wgpu::BindingResource::TextureView(face),
        }).collect();
        entries.push(wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.map.sampler) });
        let input = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA skybox environment input"), layout: &self.bake.get_bind_group_layout(0), entries: &entries,
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("JKA skybox to original CubeUV atlas"), timestamp_writes: None,
            });
            pass.set_pipeline(&self.bake);
            pass.set_bind_group(0, &input, &[]);
            pass.set_bind_group(1, &self.bake_output, &[]);
            pass.dispatch_workgroups(384u32.div_ceil(8), 256u32.div_ceil(8), 1);
        }
        for (input, output, size) in &self.blur_steps {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Original Blue Water sky prefilter"), timestamp_writes: None,
            });
            pass.set_pipeline(&self.blur);
            pass.set_bind_group(0, input, &[]);
            pass.set_bind_group(1, output, &[]);
            pass.dispatch_workgroups((3 * size).div_ceil(8), (2 * size).div_ceil(8), 1);
        }
        self.map.generation += 1;
    }
}
