//! Slang stages of the private implementation. The client compiles them and installs `install` once before
//! any field is created. Bindings are numbered as in the caller's explicit pipeline layout; `layout: None`
//! would need Naga to reflect the shader. One module holds one entry point.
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

/// The module holding entry `entry` of `source`.
pub fn module(device: &wgpu::Device, source: &str, entry: &str, stage: Stage) -> Result<wgpu::ShaderModule, String> {
    let compile = HOST.get().ok_or("Fluid Ninja shader compiler not installed (jka_ninja::slang_host::install)")?;
    compile(device, source, entry, stage).map_err(|error| format!("{entry}: {error}"))
}

pub fn compute(device: &wgpu::Device, source: &str, entry: &str) -> Result<wgpu::ShaderModule, String> {
    module(device, source, entry, Stage::Compute)
}

/// Pipeline layout with one bind group holding `entries`: exactly the resources the pipeline uses. Bind
/// groups take the layout from `get_bind_group_layout(0)`.
pub fn layout(device: &wgpu::Device, label: &str, entries: &[wgpu::BindGroupLayoutEntry]) -> wgpu::PipelineLayout {
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    })
}

/// A compute pipeline labelled by its entry, with `layout`'s one bind group.
pub fn compute_pipeline(
    device: &wgpu::Device,
    source: &str,
    entry: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> Result<wgpu::ComputePipeline, String> {
    Ok(device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout(device, entry, entries)),
        module: &compute(device, source, entry)?,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    }))
}

/// Layout entries visible to every stage a pass can have, for `layout` and `compute_pipeline`.
pub mod entry {
    use wgpu::{BindGroupLayoutEntry, BindingType, BufferBindingType, ShaderStages, TextureSampleType, TextureViewDimension};

    fn of(binding: u32, visibility: ShaderStages, ty: BindingType) -> BindGroupLayoutEntry {
        BindGroupLayoutEntry { binding, visibility, ty, count: None }
    }
    const READ: ShaderStages = ShaderStages::VERTEX_FRAGMENT.union(ShaderStages::COMPUTE);
    fn buffer(binding: u32, visibility: ShaderStages, ty: BufferBindingType) -> BindGroupLayoutEntry {
        of(binding, visibility, BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None })
    }
    fn texture(binding: u32, filterable: bool) -> BindGroupLayoutEntry {
        of(binding, READ, BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        })
    }
    pub fn uniform(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, READ, BufferBindingType::Uniform)
    }
    pub fn read(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, READ, BufferBindingType::Storage { read_only: true })
    }
    /// Read-write storage buffer of a compute stage.
    pub fn write(binding: u32) -> BindGroupLayoutEntry {
        buffer(binding, ShaderStages::COMPUTE, BufferBindingType::Storage { read_only: false })
    }
    /// 2D float texture read through a filtering sampler.
    pub fn sampled(binding: u32) -> BindGroupLayoutEntry {
        texture(binding, true)
    }
    /// 2D float texture read by texel only.
    pub fn loaded(binding: u32) -> BindGroupLayoutEntry {
        texture(binding, false)
    }
    pub fn sampler(binding: u32) -> BindGroupLayoutEntry {
        of(binding, READ, BindingType::Sampler(wgpu::SamplerBindingType::Filtering))
    }
    /// 2D storage image a compute stage writes.
    pub fn output(binding: u32, format: wgpu::TextureFormat) -> BindGroupLayoutEntry {
        of(binding, ShaderStages::COMPUTE, BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: TextureViewDimension::D2,
        })
    }
}
