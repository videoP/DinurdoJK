//! Live CSM caster-layer bookkeeping.
use crate::renderer::{Mat4, SunVisibilityMode};

/// Everything besides mover poses that decides what a live layer shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::renderer) struct LiveLayerView {
    pub(in crate::renderer) map: u64,
    pub(in crate::renderer) matrix: Mat4,
    pub(in crate::renderer) visibility: SunVisibilityMode,
    /// Inline models, BSP model surfaces, tinted glass, force sight, moving-only CSM.
    pub(in crate::renderer) switches: [bool; 5],
}

/// BSP casters of one live layer, rescanned when the view or any mover pose changes.
#[derive(Clone, Copy, Debug)]
pub(in crate::renderer) struct LiveBspCasters {
    pub(in crate::renderer) view: LiveLayerView,
    /// `WorldGpu::inline_pose_revision` of the scan.
    pub(in crate::renderer) poses: u64,
    /// Identity of the casters inside this layer and their poses; 0 = none.
    pub(in crate::renderer) signature: u64,
    /// A caster's cutout animates, so the layer cannot be kept.
    pub(in crate::renderer) animated: bool,
    pub(in crate::renderer) region: [f32; 4],
}

/// One caster more in a layer's signature. Never returns 0.
pub(in crate::renderer) fn add_caster(signature: u64, batch: usize, pose_revision: u64) -> u64 {
    [batch as u64, pose_revision].into_iter()
        .fold(signature ^ 0xcbf2_9ce4_8422_2325, |hash, value| (hash ^ value).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23))
        .max(1)
}

/// `[low x, low y, high x, high y]` in clip space; an empty region is inverted.
pub(in crate::renderer) fn region_in_layer(region: [f32; 4]) -> bool {
    region[0] <= region[2] && region[1] <= region[3]
        && region[0] <= 1.0 && region[1] <= 1.0 && region[2] >= -1.0 && region[3] >= -1.0
}

pub(in crate::renderer) fn union_region(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    if a[0] > a[2] { return b; }
    if b[0] > b[2] { return a; }
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// Live depth must be cleared once after the last caster leaves, including
/// before its first use. An already empty layer needs no further render pass.
pub(in crate::renderer) fn update_live_layer(
    initialized: &mut u32, occupied: &mut u32, layer: usize, has_casters: bool,
) -> bool {
    let bit = 1 << layer;
    let render = has_casters || *initialized & bit == 0 || *occupied & bit != 0;
    *initialized |= bit;
    *occupied = (*occupied & !bit) | if has_casters { bit } else { 0 };
    render
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caster_signature_follows_membership_and_pose() {
        let two = add_caster(add_caster(0, 4, 1), 9, 1);
        assert_eq!(two, add_caster(add_caster(0, 4, 1), 9, 1));
        assert_ne!(two, add_caster(add_caster(0, 4, 1), 9, 2));
        assert_ne!(two, add_caster(0, 4, 1));
        assert_ne!(add_caster(0, 0, 0), 0);
    }
    #[test]
    fn regions_union_and_clip() {
        let (empty, left, far) = ([1.0, 1.0, -1.0, -1.0], [-0.5, -0.5, 0.0, 0.0], [2.0, 0.0, 3.0, 1.0]);
        assert!(!region_in_layer(empty) && region_in_layer(left) && !region_in_layer(far));
        assert_eq!(union_region(empty, left), left);
        assert_eq!(union_region(left, empty), left);
        assert_eq!(union_region(left, far), [-0.5, -0.5, 3.0, 1.0]);
    }
    #[test]
    fn shadow_coverage_live_layers_clear_once_after_departure() {
        let (mut initialized, mut occupied) = (0, 0);
        for (has_casters, expected) in [(false,true),(false,false),(true,true),(true,true),(false,true),(false,false),(true,true)] {
            assert_eq!(update_live_layer(&mut initialized, &mut occupied, 2, has_casters), expected);
        }
        assert_eq!(initialized, 4);
        assert_eq!(occupied, 4);
    }
}
