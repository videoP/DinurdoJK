//! Water surfaces on wgpu: the Fluid Ninja ocean's host (mesh, bindings, shader composition), lakes,
//! and the sky environment, scene copy and reflection tiles the water materials share.
//!
//! The sky atlas and reflection sources are preserved upstream files.
//! Copyright (c) 2026 Bill Yang. MIT; see vendor/blue-water-sea-and-sky/LICENSE.

// The original naval_render crate is absent from the published reference tree.
extern crate self as naval_render;
/// The shared sky environment source builds its layouts through this hook. Nothing this crate builds has a
/// Slang mapping, so its layouts come straight from the device.
pub mod native {
    pub fn bind_group_layout(device: &wgpu::Device, desc: &wgpu::BindGroupLayoutDescriptor<'_>) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(desc)
    }
}
mod bindings;
pub mod cdlod;
pub mod foam_texture;
pub mod lake_rain;
pub mod lake_ripples;
pub mod lakes;
pub mod map_environment;
pub mod ninja_surface;
pub mod reflection_tiles;
pub mod scene_copy;
pub mod shader_composer;
pub mod shader_host;
#[path = "../../../vendor/blue-water-sea-and-sky/sky/src/environment.rs"]
pub mod sky_environment;
pub mod surface_inputs;
pub mod under_mirror;
pub mod water_grade;
