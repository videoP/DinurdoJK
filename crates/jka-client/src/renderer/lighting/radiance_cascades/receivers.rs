//! Adapter for matching single-sample, reverse-Z depth and octahedral normal
//! images. It never infers normals across depth edges. Invalid pixels must have
//! the existing sky-normal sentinel (2,2), including pixels overwritten by
//! model depth if the corresponding model normal has not also been rendered.
use bytemuck::{Pod,Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone,Copy,Pod,Zeroable)]
struct Params { inverse_vp: [[f32;4];4], size:[u32;2], dispatch_width:u32, stride:u32 }

pub(in crate::renderer) struct Receivers {
    pipeline: wgpu::ComputePipeline,
    buffer: wgpu::Buffer,
    size: [u32;2],
    count:u32,
    stride:u32,
    dispatch_width: u32,
}
impl Receivers {
    pub(in crate::renderer) fn new(device:&wgpu::Device,size:[u32;2],max_bytes:u64)->Result<Self,&'static str> {
        Self::new_strided(device,size,max_bytes,1)
    }
    pub(super) fn new_strided(device:&wgpu::Device,size:[u32;2],max_bytes:u64,stride:u32)->Result<Self,&'static str> {
        if stride==0 {return Err("RC receiver stride is zero");}
        let grid=size.map(|v|v.div_ceil(stride));
        let count = grid[0].checked_mul(grid[1]).filter(|&n|n>0).ok_or("RC receiver dimensions invalid")?;
        let bytes = u64::from(count)*32;
        let limits = device.limits();
        if bytes>max_bytes || bytes>limits.max_buffer_size || bytes>u64::from(limits.max_storage_buffer_binding_size) {
            return Err("RC receiver buffer exceeds budget or device limits");
        }
        let dispatch_width = count.div_ceil(64).min(limits.max_compute_workgroups_per_dimension)
            .checked_mul(64).filter(|&n|n>0).ok_or("RC receiver dispatch overflow")?;
        if count.div_ceil(dispatch_width)>limits.max_compute_workgroups_per_dimension
            || count.div_ceil(dispatch_width).checked_mul(dispatch_width).is_none() {
            return Err("RC receiver dispatch exceeds device limits");
        }
        let shader = crate::renderer::screen_slang::rc_program(device, "RC receiver reconstruct",
            crate::renderer::screen_slang::RcShader::Receivers, include_str!("receivers.wgsl").to_owned());
        Ok(Self { pipeline:super::pipeline(device,&shader,"reconstruct"),
            buffer:super::storage(device,"RC receiver positions/normals",bytes),size,count,stride,dispatch_width })
    }
    pub(super) fn buffer(&self) -> &wgpu::Buffer { &self.buffer }

    /// Both views must be from the same geometry prepass and extent. Existing
    /// AO depth and sky normal targets are compatible in format, but existing
    /// sky normals are static-only and can be stale under model pixels. Do not
    /// pair those attachments after models without fixing normal ownership.
    pub(in crate::renderer) fn record(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,
        depth:&wgpu::TextureView,normals:&wgpu::TextureView,inverse_vp:[[f32;4];4]) -> &wgpu::Buffer {
        let params=Params { inverse_vp,size:self.size,dispatch_width:self.dispatch_width,stride:self.stride };
        let uniform=device.create_buffer_init(&wgpu::util::BufferInitDescriptor {label:Some("RC receiver params"),
            contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor {label:Some("RC receiver inputs"),
            layout:&self.pipeline.get_bind_group_layout(0), entries:&[
                wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},
                wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(depth)},
                wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::TextureView(normals)},
                wgpu::BindGroupEntry{binding:3,resource:self.buffer.as_entire_binding()},
            ]});
        let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("RC receiver reconstruct"),timestamp_writes:None});
        let count=self.count;
        pass.set_pipeline(&self.pipeline); pass.set_bind_group(0,&group,&[]);
        pass.dispatch_workgroups(count.min(self.dispatch_width).div_ceil(64),count.div_ceil(self.dispatch_width),1);
        drop(pass); &self.buffer
    }
}
