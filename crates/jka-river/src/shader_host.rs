//! River shaders are Slang, compiled by the client through `blue_water_gpu::shader_host`; this crate only
//! names the source and the entry point.
//!
//! On Vulkan the Slang SPIR-V goes to the driver as it is, without Naga. Bindings keep the numbers in the
//! source and are matched to the pipeline's layout when the pipeline is created, so every river pipeline
//! needs an explicit layout (`layout: None` would need Naga to reflect it). One module holds one entry point.
pub use blue_water_gpu::shader_host::Stage;

/// Compile `entry` of a composed Slang source (the fragments of one module; the shared header is added
/// here). A failure is a build defect of the checked-in shader, as
/// an invalid WGSL module was, so it stops with the compiler's message.
pub(crate) fn module(device: &wgpu::Device, source: &str, entry: &str, stage: Stage) -> wgpu::ShaderModule {
    let source = format!("{}{source}", jka_water::river::SLANG_HEADER);
    blue_water_gpu::shader_host::module(device, &source, entry, stage)
}

pub(crate) fn compute(device: &wgpu::Device, source: &str, entry: &str) -> wgpu::ShaderModule {
    module(device, source, entry, Stage::Compute)
}

/// A compute pipeline whose only bind group holds `entries`: exactly the resources `entry` uses. Bind
/// groups take the layout from `get_bind_group_layout(0)`.
pub(crate) fn compute_pipeline(
    device: &wgpu::Device,
    source: &str,
    entry: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::ComputePipeline {
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(entry), entries });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        module: &compute(device, source, entry),
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// Compute-stage layout entries for `compute_pipeline`.
pub(crate) mod entry {
    use wgpu::{BindGroupLayoutEntry, BindingType, BufferBindingType, TextureViewDimension};

    fn compute(binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
        BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None }
    }
    fn buffer(binding: u32, ty: BufferBindingType) -> BindGroupLayoutEntry {
        compute(binding, BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None })
    }
    fn texture(binding: u32, sample_type: wgpu::TextureSampleType, view_dimension: TextureViewDimension) -> BindGroupLayoutEntry {
        compute(binding, BindingType::Texture { sample_type, view_dimension, multisampled: false })
    }
    pub(crate) fn uniform(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, BufferBindingType::Uniform)
    }
    pub(crate) fn read(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, BufferBindingType::Storage { read_only: true })
    }
    pub(crate) fn write(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, BufferBindingType::Storage { read_only: false })
    }
    /// Float texture read through a filtering sampler.
    pub(crate) fn sampled(binding: u32, view: TextureViewDimension) -> BindGroupLayoutEntry {
        texture(binding, wgpu::TextureSampleType::Float { filterable: true }, view)
    }
    /// Float texture read by texel only.
    pub(crate) fn loaded(binding: u32, view: TextureViewDimension) -> BindGroupLayoutEntry {
        texture(binding, wgpu::TextureSampleType::Float { filterable: false }, view)
    }
    pub(crate) fn depth(binding: u32) -> BindGroupLayoutEntry {
        texture(binding, wgpu::TextureSampleType::Depth, TextureViewDimension::D2)
    }
    pub(crate) fn output(binding: u32, format: wgpu::TextureFormat, view_dimension: TextureViewDimension) -> BindGroupLayoutEntry {
        compute(binding, BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension })
    }
    pub(crate) fn sampler(binding: u32) -> BindGroupLayoutEntry {
        compute(binding, BindingType::Sampler(wgpu::SamplerBindingType::Filtering))
    }
}
