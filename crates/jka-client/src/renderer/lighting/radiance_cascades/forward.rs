//! Experimental main-camera BSP bounce receiver. Reuses the retired-candidate
//! voxel GI bind slots without changing any existing pipeline layout. These
//! one-slice images are screen-space, NOT voxel volumes. Only the explicit
//! WGSL specialized test path may bind them.
use crate::renderer::{uniforms::VoxelProbeGiUniform, world::{types::{VoxelProbeGiGpu, WorldGpu}, upload::create_world_lighting_bind_groups}};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PackParams { camera: [f32;4], size: [u32;2], _pad: [u32;2] }

pub(super) struct Forward {
    gpu: VoxelProbeGiGpu,
    pipeline: wgpu::ComputePipeline,
    size: [u32;2],
    cached_group: Option<(wgpu::BindGroup,wgpu::BindGroup)>,
}
impl Forward {
    /// Mode 2 uses screen receiver images. Modes 3 and 4 use slot 34 for
    /// the RNM lightmap bake and the surfel atlas, respectively.
    /// `probe_volume` (method 4): the surfel probe grid in the point slot,
    /// with its origin in origin_enabled.xyz and spacing in bounds_strength.x
    /// (bounds_strength.y = 2 marks it present; otherwise it is 1).
    pub(super) fn new(device: &wgpu::Device, size: [u32;2], mode: f32, atlas_layout: [u32;4], material_images: Option<(wgpu::Texture, wgpu::Texture)>, probe_volume: Option<([f32;3], f32)>, packed_probes: bool, world_contributes: bool) -> Result<Self,String> {
        // TextureViewDimension::D3 is dictated by the existing optional GI
        // group. Enforce its actual extent cap before allocation.
        let limits = device.limits();
        if size.contains(&0) || size.iter().any(|&x| x > limits.max_texture_dimension_3d)
            || size.iter().any(|&x| x.div_ceil(8) > limits.max_compute_workgroups_per_dimension)
            || u64::from(size[0])*u64::from(size[1])*16 > 64*1024*1024
            || limits.max_storage_textures_per_shader_stage < 2 {
            return Err("RC shaded receiver images exceed device limits/budget".into());
        }
        let texture = |label| device.create_texture(&wgpu::TextureDescriptor {
            label:Some(label),size:wgpu::Extent3d{width:size[0],height:size[1],depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,
            format:wgpu::TextureFormat::Rgba16Float,
            usage:wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,view_formats:&[],
        });
        let (point,area)=material_images.unwrap_or_else(|| (texture("RC diffuse irradiance image"),texture("RC camera-relative receiver image")));
        let view=|t:&wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor {dimension:Some(wgpu::TextureViewDimension::D3),..Default::default()});
        let point_view=view(&point);let area_view=view(&area);
        let params=match probe_volume {
            Some((origin,spacing)) => VoxelProbeGiUniform {origin_enabled:[origin[0],origin[1],origin[2],mode],inv_cell:atlas_layout.map(|value|value as f32),bounds_strength:[spacing,2.0,if !world_contributes {-1.0} else if packed_probes {2.0} else {1.0},1.0]},
            None => VoxelProbeGiUniform {origin_enabled:[0.0,0.0,0.0,mode],inv_cell:atlas_layout.map(|value|value as f32),bounds_strength:[size[0] as f32,size[1] as f32,if world_contributes {1.0} else {-1.0},1.0]},
        };
        let uniform_buffer=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("RC transient GI ABI"),contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM});
        let gpu=VoxelProbeGiGpu{enabled:true,_point_texture:point,point_view,_area_texture:area,area_view,uniform_buffer};
        let shader=crate::renderer::screen_slang::rc_program(device,"RC receiver pack",crate::renderer::screen_slang::RcShader::Forward,include_str!("forward.wgsl").to_owned());
        Ok(Self{gpu,pipeline:super::pipeline(device,&shader,"pack"),size,cached_group:None})
    }
    pub(super) fn pack(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,receivers:&wgpu::Buffer,irradiance:&wgpu::Buffer,camera:[f32;4]) {
        let params=PackParams{camera,size:self.size,_pad:[0;2]};
        let uniform=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("RC pack params"),contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("RC pack bindings"),layout:&self.pipeline.get_bind_group_layout(0),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},
            wgpu::BindGroupEntry{binding:1,resource:receivers.as_entire_binding()},
            wgpu::BindGroupEntry{binding:2,resource:irradiance.as_entire_binding()},
            wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(&self.gpu.point_view)},
            wgpu::BindGroupEntry{binding:4,resource:wgpu::BindingResource::TextureView(&self.gpu.area_view)},
        ]});
        let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("RC pack receiver images"),timestamp_writes:None});
        pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&group,&[]);
        pass.dispatch_workgroups(self.size[0].div_ceil(8),self.size[1].div_ceil(8),1);
    }
    /// Packed (irradiance, camera-relative receiver) images of the last pack.
    pub(super) fn images(&self) -> (&wgpu::TextureView,&wgpu::TextureView) { (&self.gpu.point_view,&self.gpu.area_view) }
    pub(super) fn bind_group(&mut self,device:&wgpu::Device,layout:&wgpu::BindGroupLayout,lean:&wgpu::BindGroupLayout,world:&WorldGpu,lighting:&wgpu::Buffer,pbr:&wgpu::Buffer)->wgpu::BindGroup {
        // The ordinary group is recreated when the map or shadow resources
        // change. Its exact identity is the dependency key for this alternate
        // group, which differs ONLY in the optional GI bindings.
        if let Some((key,group))=&self.cached_group {
            if key==&world.lighting_bind_group { return group.clone(); }
        }
        let (group,_)=create_world_lighting_bind_groups(device,layout,lean,&world.light_buffer,&world._cluster_buffer,lighting,pbr,&world.local_shadows,&world._static_light_grid,&self.gpu,&world.legacy_dlight_surface_mask_buffer,&world.static_ao_atlas,&world.cached_gi);
        self.cached_group=Some((world.lighting_bind_group.clone(),group.clone()));group
    }
}
