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
    let compile = HOST.get().expect("water shader compiler not installed (blue_water_gpu::shader_host::install)");
    compile(device, source, entry, stage).unwrap_or_else(|error| panic!("water shader {entry}: {error}"))
}
