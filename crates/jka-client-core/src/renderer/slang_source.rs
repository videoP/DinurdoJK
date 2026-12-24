//! A Slang module used by several pipelines whose layouts are explicit.
//!
//! Bindings keep the numbers in the source and are matched to the pipeline's layout, so none of these
//! pipelines may use `layout: None`. A stage that does not compile is a build defect of the checked-in
//! shader: it raises a validation error, which the owner's error scope turns into "this effect is off".
use crate::slang_runtime::Stage;
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct SlangSource(Arc<str>);

impl SlangSource {
    /// `source` with the shared includes still unresolved.
    pub(crate) fn new(source: &str) -> Self {
        Self(super::screen_slang::compose(source).into())
    }

    pub(crate) fn vertex(&self, device: &wgpu::Device, entry: &str) -> wgpu::ShaderModule {
        self.stage(device, entry, Stage::Vertex)
    }

    pub(crate) fn fragment(&self, device: &wgpu::Device, entry: &str) -> wgpu::ShaderModule {
        self.stage(device, entry, Stage::Fragment)
    }

    pub(crate) fn compute(&self, device: &wgpu::Device, entry: &str) -> wgpu::ShaderModule {
        self.stage(device, entry, Stage::Compute)
    }

    /// A compute pipeline whose only bind group holds `entries`, the resources `entry` uses.
    pub(crate) fn compute_pipeline(
        &self, device: &wgpu::Device, label: &str, entry: &str, entries: &[wgpu::BindGroupLayoutEntry],
    ) -> wgpu::ComputePipeline {
        blue_water_gpu::shader_host::compute_pipeline(device, label, &self.compute(device, entry), entry, entries)
    }

    fn stage(&self, device: &wgpu::Device, entry: &str, stage: Stage) -> wgpu::ShaderModule {
        super::world::shader_input::prepare_source_numbered_stage(device, &self.0, entry, stage).unwrap_or_else(|error| {
            log::error!("[SLANG] {entry}: {error}");
            // Empty SPIR-V: an invalid module and a validation error for the caller's scope.
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(entry),
                source: wgpu::ShaderSource::SpirV(std::borrow::Cow::Borrowed(&[])),
            })
        })
    }
}

/// Fills the module slot of a descriptor whose stages come from a Slang recipe. It has no entry points, so a
/// pipeline whose Slang stages failed is a reported validation error.
pub(crate) fn no_module(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("no module"),
        source: wgpu::ShaderSource::Wgsl("".into()),
    })
}

/// A checked-in source of `shader_modules/slang` (family/name), with its shared fragments expanded.
macro_rules! slang_file {
    ($path:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/djk_slang/", $path, ".slang"))
    };
}
pub(crate) use slang_file;
