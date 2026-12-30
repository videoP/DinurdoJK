//! Values the passes of one frame share.
use crate::renderer::lighting::local_shadows::ClipFrustum;
use crate::renderer::{Camera, Mat4};

/// Fixed once the camera is latched and world preparation starts. The world
/// pass may still change its own `ocean_owners` later; the passes before it use
/// this one.
#[derive(Clone, Copy)]
pub(super) struct PassView<'a> {
    pub camera: &'a Camera,
    pub area_mask: Option<&'a [u8; 32]>,
    pub view_proj: Mat4,
    /// Planes of `view_proj`.
    pub frustum: &'a ClipFrustum,
    pub size: [u32; 2],
    pub force_sight_on: bool,
    pub ocean_owners: crate::ocean::OceanSlotMask,
    /// `competitive_probe` bits.
    pub probe_mask: u32,
    pub skip_legacy_world_effects: bool,
    pub collision_world_only: bool,
    pub no_world: bool,
    pub capture_api_calls: bool,
}

impl PassView<'_> {
    pub fn aabb_visible(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        self.frustum.intersects_aabb(min, max)
    }
}
