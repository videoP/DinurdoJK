//! Slang stages for the crates below the client. The compiler and its cache live in the client, which
//! installs `install` once before any water object is created; these crates only name the source and the
//! entry point. `jka_river::shader_host` builds on the same hook.
//!
//! On Vulkan the Slang SPIR-V goes to the driver as it is, without Naga. Bindings keep the numbers in the
//! source and are matched to the pipeline's layout when the pipeline is created, so every pipeline needs an
//! explicit layout (`layout: None` would need Naga to reflect it). One module holds one entry point.
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
    Compute,
}

pub type Compile = fn(&wgpu::Device, &str, &str, Stage) -> Result<wgpu::ShaderModule, String>;

static HOST: OnceLock<Compile> = OnceLock::new();

/// Install the client's compiler once per process; later calls are ignored.
pub fn install(compile: Compile) {
    let _ = HOST.set(compile);
}

/// Compile `entry` of a Slang source. A failure is a build defect of the checked-in shader, as an invalid
/// WGSL module was, so it stops with the compiler's message.
pub fn module(device: &wgpu::Device, source: &str, entry: &str, stage: Stage) -> wgpu::ShaderModule {
    try_module(device, source, entry, stage).unwrap_or_else(|error| panic!("water shader {entry}: {error}"))
}

/// `module` for a source with an optional part the caller can drop.
pub fn try_module(device: &wgpu::Device, source: &str, entry: &str, stage: Stage) -> Result<wgpu::ShaderModule, String> {
    let compile = HOST.get().expect("water shader compiler not installed (blue_water_gpu::shader_host::install)");
    compile(device, source, entry, stage)
}

/// A compute pipeline whose only bind group holds `entries`: exactly the resources `entry` uses. Bind
/// groups take the layout from `get_bind_group_layout(0)`.
pub fn compute_pipeline(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::ComputePipeline {
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// Compute-stage layout entries for `compute_pipeline`.
pub mod entry {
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
    pub fn uniform(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, BufferBindingType::Uniform)
    }
    pub fn read(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, BufferBindingType::Storage { read_only: true })
    }
    pub fn write(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, BufferBindingType::Storage { read_only: false })
    }
    /// Float texture read through a filtering sampler.
    pub fn sampled(binding: u32, view: TextureViewDimension) -> BindGroupLayoutEntry {
        texture(binding, wgpu::TextureSampleType::Float { filterable: true }, view)
    }
    /// Float texture read by texel only.
    pub fn loaded(binding: u32, view: TextureViewDimension) -> BindGroupLayoutEntry {
        texture(binding, wgpu::TextureSampleType::Float { filterable: false }, view)
    }
    pub fn depth(binding: u32) -> BindGroupLayoutEntry {
        texture(binding, wgpu::TextureSampleType::Depth, TextureViewDimension::D2)
    }
    pub fn output(binding: u32, format: wgpu::TextureFormat, view_dimension: TextureViewDimension) -> BindGroupLayoutEntry {
        compute(binding, BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension })
    }
    pub fn acceleration_structure(binding: u32) -> BindGroupLayoutEntry {
        compute(binding, BindingType::AccelerationStructure { vertex_return: false })
    }
    pub fn sampler(binding: u32) -> BindGroupLayoutEntry {
        compute(binding, BindingType::Sampler(wgpu::SamplerBindingType::Filtering))
    }
}
