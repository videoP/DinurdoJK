//! Shared controls for dynamic-light RT receivers.
use super::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RtShadowReceiverFlags {
    flags: [u32; 4], // reserved, 0 (no visibility cache), map-light mode, ray budget
}

pub(super) struct RtReceiverResources {
    /// The world shaders still declare the visibility cache at binding 17. The
    /// pass that filled it is gone (RIS traces its candidates directly), so the
    /// flag stays 0 and this 1x1 texture only satisfies the layout.
    pub visibility_placeholder: wgpu::TextureView,
    pub flags_uniform: wgpu::Buffer,
}

impl RtReceiverResources {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            visibility_placeholder: device.create_texture(&wgpu::TextureDescriptor {
                label: Some("RT receiver visibility placeholder"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }).create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            flags_uniform: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("RT dynamic-light receiver flags"),
                contents: bytemuck::bytes_of(&RtShadowReceiverFlags::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
        }
    }
}

pub(super) fn receiver_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        uniform_entry(15, wgpu::ShaderStages::FRAGMENT),
        wgpu::BindGroupLayoutEntry {
            binding: 17,
            visibility: wgpu::ShaderStages::FRAGMENT,
            count: None,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
        },
    ]
}

impl Renderer {
    pub(super) fn prepare_rt_receiver_flags(&self) {
        // GI-only scene ownership does not imply a direct RT receiver.
        if !self.hardware_rt_active() { return; }
        let Some(rt) = self.ray_traced_shadows.as_ref() else {
            return;
        };
        let map_lights = self
            .world
            .as_ref()
            .is_some_and(|w| w.active_pipeline_variant.map_light_simulation);
        self.queue.write_buffer(
            &rt.receiver.flags_uniform,
            0,
            bytemuck::bytes_of(&RtShadowReceiverFlags {
                flags: [
                    0,
                    0,
                    u32::from(map_lights),
                    self.rt_trace_rate,
                ],
            }),
        );
    }
}
