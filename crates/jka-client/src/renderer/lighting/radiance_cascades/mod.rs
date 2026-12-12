//! Cached World GI (the RNM lightmap bake in rnm_bake.rs, driven by
//! cached_bake.rs) and the shared ray-query scene, tracer and helpers that
//! the realtime surfel GI methods borrow.
use crate::renderer::screen_slang::ComputeProgram;

fn storage(device: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label), size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}
fn pipeline(device: &wgpu::Device, program: &ComputeProgram, entry: &str) -> wgpu::ComputePipeline {
    program.pipeline(device, entry)
}

pub(in crate::renderer) mod static_scene;
pub(in crate::renderer) mod trace;
pub(in crate::renderer) mod rnm_bake;
pub(in crate::renderer) mod receivers;

pub(in crate::renderer) mod emitters;

pub(in crate::renderer) mod rigid_scene;

pub(in crate::renderer) mod preview;
pub(in crate::renderer) mod hybrid;
// Storage-only phase; no producer/receiver hookup yet.
#[allow(dead_code)]
pub(in crate::renderer) mod cached_world;
mod cached_bake;
mod direct_input;
mod transport;

pub(in crate::renderer) mod sky_bake;

pub(in crate::renderer) mod forward;
