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

pub mod static_scene;
pub mod trace;
pub mod rnm_bake;
pub mod receivers;

pub mod emitters;

pub mod rigid_scene;

pub mod preview;
pub mod hybrid;
// Storage-only phase; no producer/receiver hookup yet.
#[allow(dead_code)]
pub mod cached_world;
pub mod cached_bake;
pub mod direct_input;
pub mod transport;
pub mod live_transport;

pub mod sky_bake;

pub mod forward;
