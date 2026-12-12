//! Finite luminous emitters (map light fixtures) for the RNM bake tracer.
//! Explicit radiance units; the legacy attenuation radius is NOT a geometry radius.
use bytemuck::{Pod, Zeroable};

/// Bounded linear scan per bake dispatch.
pub(in crate::renderer) const MAX_EMITTERS: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(in crate::renderer) struct Emitter {
    pub(super) start_radius: [f32; 4],
    pub(super) end_pad: [f32; 4],
    pub(super) radiance: [f32; 4],
    /// xyz = quad half-axis, w = half height; zero for capsule or point.
    pub(super) quad: [f32; 4],
}
