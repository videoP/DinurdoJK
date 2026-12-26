//! Render contracts and utilities used during scene preparation and gameplay.
//! Frame execution and GPU resource ownership live in jka-renderer.
pub mod controls;
pub mod draw;
pub mod photo;
pub mod pipeline_compile;
pub mod startup_jobs;
pub mod tile_probe;
#[path = "static_ao/adaptive_density.rs"]
pub mod adaptive_density;
#[path = "world/shader_compiler.rs"]
pub mod shader_input;
#[path = "models/native.rs"]
pub mod native;
mod compute_layouts;
pub mod screen_slang;
pub mod slang_source;

pub use controls::*;
pub use draw::*;
pub use photo::{PhotoOptions, PhotoProjection};
pub use shader_input::{prepare_capsule_stage as prepare_slang_stage, prepare_slotted_stage as prepare_slotted_slang_stage};
pub use startup_jobs::both;
pub use tile_probe::{constrain as tile_probe_constrain, scissor as tile_probe_scissor, scissor_surface as tile_probe_scissor_surface};
