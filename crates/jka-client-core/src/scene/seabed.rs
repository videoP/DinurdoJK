//! Which shaders carry the bed of the map's ocean (r_seabed). The flag is per shader, so it splits no batch;
//! the shader finds the water depth per pixel (renderer/lighting/seabed.rs).
use std::collections::BTreeMap;

use super::geometry::{Geometry, GroupKey};
use crate::{materials::SurfaceMaterial, ocean::WaterVolume};

/// Upward part of a normal that counts as ground (seabed_cover starts there).
const GROUND_UP: f32 = 0.5;

/// Loose ground a sea can lie on, by the map's own q3map_material. Untagged shaders and rock keep their texture.
fn natural_ground(surface_material: u8) -> bool {
    // short grass, long grass, dirt, sand, gravel, mud, dry leaves, green leaves
    matches!(surface_material, 5 | 6 | 7 | 8 | 9 | 17 | 19 | 20)
}

/// Whether r_seabed may paint this shader where it lies under water.
fn paintable(material: &SurfaceMaterial) -> bool {
    natural_ground(material.surface_material) && !material.hidden && !material.sky && !material.water
        && !material.thermal_lava && !material.acid_slime && !material.glass_promotion
        && !material.authored_translucent && !material.planar_reflection && !material.fog_volume
}

/// By shader index.
pub(in crate::scene) fn bed_shaders(materials: &[SurfaceMaterial], groups: &BTreeMap<GroupKey, Geometry>, water: &[WaterVolume]) -> Vec<bool> {
    let mut bed = vec![false; materials.len()];
    let sea = crate::ocean::volume::ocean_brushes(water);
    if sea.is_empty() { return bed; }
    for (key, geometry) in groups {
        if bed[key.shader] || !paintable(&materials[key.shader]) { continue; }
        bed[key.shader] = geometry.by_pvs_signature.values()
            .flat_map(|chunk| chunk.vertices.chunks_exact(3))
            .any(|corners| lies_under(corners.iter().map(|v| (v.position, v.normal)), &sea));
    }
    bed
}

/// Whether ground with these corners reaches below the surface of a brush, inside its outline.
fn lies_under(corners: impl Iterator<Item = ([f32; 3], [f32; 3])>, sea: &[WaterVolume]) -> bool {
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    let mut up = f32::NEG_INFINITY;
    for (position, normal) in corners {
        for axis in 0..3 {
            low[axis] = low[axis].min(position[axis]);
            high[axis] = high[axis].max(position[axis]);
        }
        up = up.max(normal[1]);
    }
    up > GROUND_UP && sea.iter().any(|v| {
        // The brush may stop flush with the bed: the shader allows the same 8 units.
        low[1] < v.maximum[1] && high[1] > v.minimum[1] - 8.0
            && [0, 2].iter().all(|&axis| low[axis] < v.maximum[axis] && high[axis] > v.minimum[axis])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_oceans_own_floor_is_a_seabed() {
        let sea = [WaterVolume { minimum: [0.0, -400.0, 0.0], maximum: [4000.0, 0.0, 4000.0], mask_slot: None }];
        let floor = |y: f32, normal: [f32; 3]| [[100.0, y, 100.0], [900.0, y, 100.0], [100.0, y, 900.0]]
            .into_iter().map(move |p| (p, normal));
        assert!(lies_under(floor(-400.0, [0.0, 1.0, 0.0]), &sea));
        // A beach above the water, a base under the sea floor, and a sunken ceiling.
        assert!(!lies_under(floor(20.0, [0.0, 1.0, 0.0]), &sea));
        assert!(!lies_under(floor(-900.0, [0.0, 1.0, 0.0]), &sea));
        assert!(!lies_under(floor(-200.0, [0.0, -1.0, 0.0]), &sea));
    }
}
