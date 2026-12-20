//! Snow height fog when there is no veil to share its scattering grid.
use super::{HeightFog, CM_PER_UNIT, SNOW_VOLUME};
use crate::renderer::{Mat4, Vec3, ninja_fog::{VolumeApply, VolumeParams, apply_pipeline, draw_apply}};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Light {
    pub cover_uv: [f32; 4],
    pub ambient: [f32; 4],
    pub sun: [f32; 4],
    pub direction: [f32; 4],
}

pub(super) struct Haze {
    pub key: (wgpu::TextureFormat, bool),
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    view: wgpu::Buffer,
    fog: wgpu::Buffer,
    light: wgpu::Buffer,
}

impl Haze {
    pub fn new(device: &wgpu::Device, key: (wgpu::TextureFormat, bool)) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding, ty, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
        };
        let uniform = |binding, size| entry(binding, wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(size as u64),
        });
        let texture = |binding, sample_type, multisampled| entry(binding, wgpu::BindingType::Texture {
            sample_type, multisampled, view_dimension: wgpu::TextureViewDimension::D2,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA snow haze"), entries: &[
                uniform(0, size_of::<VolumeParams>()),
                texture(3, wgpu::TextureSampleType::Depth, key.1),
                uniform(4, size_of::<VolumeApply>()),
                texture(5, wgpu::TextureSampleType::Float { filterable: false }, false),
                uniform(6, size_of::<Light>()),
            ],
        });
        let pipeline = apply_pipeline(device, key.0, key.1, &layout, "snow_haze_fs", include_str!("ninja_snow_haze.wgsl"));
        let buffer = |size| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA snow haze"), size: size as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        Self {
            key, pipeline, layout, view: buffer(size_of::<VolumeParams>()),
            fog: buffer(size_of::<VolumeApply>()), light: buffer(size_of::<Light>()),
        }
    }

    pub fn prepare(&self, queue: &wgpu::Queue, height: f32, camera_y: f32, sky: [f32; 3], light: Light) {
        let fog = HeightFog::new(height).apply(camera_y, sky);
        queue.write_buffer(&self.fog, 0, bytemuck::bytes_of(&fog));
        queue.write_buffer(&self.light, 0, bytemuck::bytes_of(&light));
    }

    pub fn set_view(&self, queue: &wgpu::Queue, view_proj: Mat4, camera: Vec3) {
        let params = VolumeParams {
            unjittered_inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            view: camera.extend(SNOW_VOLUME.fog_distance_cm as f32 / CM_PER_UNIT).to_array(),
            misc: [0.0, 0.0, 0.0, SNOW_VOLUME.phase_g],
            ..VolumeParams::zeroed()
        };
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&params));
    }

    pub fn draw(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView, depth: &wgpu::TextureView, roof: &wgpu::TextureView,
    ) {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA snow haze"), layout: &self.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 4, resource: self.fog.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(roof) },
                wgpu::BindGroupEntry { binding: 6, resource: self.light.as_entire_binding() },
            ],
        });
        draw_apply(encoder, "JKA snow haze", scene, &self.pipeline, &group);
    }
}
