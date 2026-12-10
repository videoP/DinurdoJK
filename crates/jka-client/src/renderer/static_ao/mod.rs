//! static ao implementation modules.
pub(in crate::renderer) mod bake;
pub(in crate::renderer) mod bvh;
pub(in crate::renderer) mod runtime;
pub(in crate::renderer) mod types;

pub(in crate::renderer) mod sparse;
pub(in crate::renderer) mod atlas;
pub(in crate::renderer) mod atlas_gpu;

// Shared surface-bake cell topology and signal-driven refinement.
pub(in crate::renderer) mod adaptive_density;
