//! River shaders are Slang, compiled by the client through `blue_water_gpu::shader_host`; this crate only
//! names the source and the entry point.
//!
//! On Vulkan the Slang SPIR-V goes to the driver as it is, without Naga. Bindings keep the numbers in the
//! source and are matched to the pipeline's layout when the pipeline is created, so every river pipeline
//! needs an explicit layout (`layout: None` would need Naga to reflect it). One module holds one entry point.
pub use blue_water_gpu::shader_host::Stage;
pub(crate) use blue_water_gpu::shader_host::entry;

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
    blue_water_gpu::shader_host::compute_pipeline(device, entry, &compute(device, source, entry), entry, entries)
}
