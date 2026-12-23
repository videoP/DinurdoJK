//! diagnostics implementation modules.
pub mod debug_geometry;
pub(in crate::renderer) mod gi_reference;
pub mod inspector;
pub mod memory;
pub mod profiling;
pub mod perf_capture;

pub mod shader_complexity;
pub mod sky_sweep;
pub mod shitter_sweep;
pub mod tile_cost;
pub mod vram;
