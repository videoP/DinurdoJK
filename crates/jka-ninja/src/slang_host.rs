//! Slang compute stages of the private implementation. The client compiles them and installs `install`
//! once before any field is created. Bindings are numbered as in the caller's explicit pipeline layout.
use std::sync::OnceLock;

pub type Compile = fn(&wgpu::Device, &str, &str) -> Result<wgpu::ShaderModule, String>;

static HOST: OnceLock<Compile> = OnceLock::new();

/// Install the client's compiler once per process; later calls are ignored.
pub fn install(compile: Compile) {
    let _ = HOST.set(compile);
}

/// The module holding compute entry `entry` of `source`.
pub fn compute(device: &wgpu::Device, source: &str, entry: &str) -> Result<wgpu::ShaderModule, String> {
    let compile = HOST.get().ok_or("Fluid Ninja shader compiler not installed (jka_ninja::slang_host::install)")?;
    compile(device, source, entry).map_err(|error| format!("{entry}: {error}"))
}
