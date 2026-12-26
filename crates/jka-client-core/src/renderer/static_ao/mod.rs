//! static ao implementation modules.
pub mod bake;
pub mod bvh;
pub mod runtime;
pub mod types;

pub mod sparse;
pub mod atlas;
pub mod atlas_gpu;

// Shared surface-bake cell topology and signal-driven refinement.
pub use jka_client_core::renderer::adaptive_density;
