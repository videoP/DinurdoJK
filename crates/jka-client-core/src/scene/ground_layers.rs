//! Ground a map builds from two shaders on the same triangles: an opaque one, and a blended one over it
//! (costadelsol `terrain_rock_cave` under `terrain_rock_blend`). Weather snow and sand treat the pair like
//! the stages of one material. Decided once per map load; the shaders only read the resulting flags.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::geometry::{Geometry, GroupKey};
use crate::materials::{BlendFactor, BlendFunc, StageTexture, SurfaceMaterial};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GroundLayer {
    /// All stages of this ground are in one shader.
    #[default]
    Single,
    /// Opaque shader whose light comes from the `$lightmap` stage of the shader over it.
    Base,
    /// Blended shader lying on opaque ground.
    Over,
}

type Triangle = [[i32; 3]; 3];

/// Compiled copies of a triangle keep their corners, but may start at another one.
fn triangle(corners: [[f32; 3]; 3]) -> Triangle {
    let mut key = corners.map(|p| p.map(|v| (v * 8.0).round() as i32));
    key.sort_unstable();
    key
}

fn ground(material: &SurfaceMaterial) -> bool {
    !material.hidden && !material.sky && !material.water && !material.thermal_lava && !material.acid_slime
        && !material.glass_promotion && !material.fog_volume && !material.stages.is_empty()
}

fn has_lightmap_stage(material: &SurfaceMaterial) -> bool {
    material.stages.iter().any(|stage| matches!(stage.texture, StageTexture::Lightmap))
}

fn may_lie_over(material: &SurfaceMaterial) -> bool {
    ground(material) && material.explicit && matches!(material.stages[0].texture, StageTexture::Image(_))
        && material.stages[0].blend == Some(BlendFunc { src: BlendFactor::SrcAlpha, dst: BlendFactor::OneMinusSrcAlpha })
}

/// By shader index.
pub(in crate::scene) fn ground_layers(materials: &[SurfaceMaterial], groups: &BTreeMap<GroupKey, Geometry>) -> Vec<GroundLayer> {
    let mut layers = vec![GroundLayer::Single; materials.len()];
    // Without a lightmap page the opaque shader could not light its own snow.
    let lit = |key: &GroupKey| key.lightstyle_slot == 0 && key.lightmap.is_some() && !key.vertex_lit;
    let triangles = |geometry: &Geometry| geometry.by_pvs_signature.values()
        .flat_map(|chunk| chunk.vertices.chunks_exact(3))
        .map(|v| triangle([v[0].position, v[1].position, v[2].position]))
        .collect::<Vec<_>>();
    let over: Vec<_> = groups.iter()
        .filter(|(key, _)| key.lightstyle_slot == 0 && may_lie_over(&materials[key.shader]))
        .map(|(key, geometry)| (key.shader, triangles(geometry)))
        .collect();
    if over.is_empty() { return layers; }
    let wanted = over.iter().flat_map(|(_, list)| list.iter().copied()).collect();
    let mut base = Vec::new();
    for (key, geometry) in groups {
        let material = &materials[key.shader];
        if lit(key) && ground(material) && material.stages[0].blend.is_none() {
            base.push((key.shader, triangles(geometry)));
        }
    }
    let self_lit = |shader: usize| !materials[shader].explicit || has_lightmap_stage(&materials[shader]);
    let lights = |shader: usize| has_lightmap_stage(&materials[shader]);
    for (shader, layer) in pair(&over, &base, &wanted, self_lit, lights) { layers[shader] = layer; }
    layers
}

/// A blended shader counts when every one of its triangles lies on opaque ground. An opaque shader
/// without its own light must be covered whole by shaders that light it, or it stays as authored.
fn pair(
    over: &[(usize, Vec<Triangle>)], base: &[(usize, Vec<Triangle>)], wanted: &std::collections::HashSet<Triangle>,
    self_lit: impl Fn(usize) -> bool, lights: impl Fn(usize) -> bool,
) -> Vec<(usize, GroundLayer)> {
    let mut over_at = HashMap::<Triangle, Vec<usize>>::new();
    for (shader, list) in over {
        for &t in list { over_at.entry(t).or_default().push(*shader); }
    }
    let mut base_at = HashMap::<Triangle, Vec<usize>>::new();
    for (shader, list) in base {
        for t in list.iter().filter(|t| wanted.contains(*t)) { base_at.entry(*t).or_default().push(*shader); }
    }
    let mut overs: BTreeSet<usize> = over.iter().map(|o| o.0).collect();
    let mut bases: BTreeSet<usize> = base.iter().map(|b| b.0).collect();
    // Dropping one shader can uncover another, so repeat until nothing changes.
    loop {
        let before = overs.len() + bases.len();
        for (shader, list) in base {
            if !self_lit(*shader) && !list.iter().all(|t| over_at.get(t)
                .is_some_and(|o| o.iter().any(|s| overs.contains(s) && lights(*s)))) {
                bases.remove(shader);
            }
        }
        for (shader, list) in over {
            if !list.iter().all(|t| base_at.get(t).is_some_and(|b| b.iter().any(|s| bases.contains(s)))) {
                overs.remove(shader);
            }
        }
        if overs.len() + bases.len() == before { break; }
    }
    overs.into_iter().map(|s| (s, GroundLayer::Over))
        .chain(bases.into_iter().filter(|&s| !self_lit(s)).map(|s| (s, GroundLayer::Base)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(x: f32) -> Triangle { triangle([[x, 0.0, 0.0], [x + 8.0, 0.0, 0.0], [x, 0.0, 8.0]]) }

    fn run(over: &[(usize, Vec<Triangle>)], base: &[(usize, Vec<Triangle>)], self_lit: bool) -> Vec<(usize, GroundLayer)> {
        let wanted = over.iter().flat_map(|o| o.1.iter().copied()).collect();
        pair(over, base, &wanted, |_| self_lit, |_| true)
    }

    #[test]
    fn only_a_blend_lying_wholly_on_ground_is_a_layer_of_it() {
        assert_eq!(triangle([[8.0, 0.0, 0.0], [0.0, 0.0, 8.0], [0.0; 3]]), tri(0.0));
        let ground = [(1, vec![tri(0.0), tri(16.0)])];
        let both = [(0, vec![tri(0.0), tri(16.0)])];
        assert_eq!(run(&both, &ground, false), [(0, GroundLayer::Over), (1, GroundLayer::Base)]);
        // A decal hanging partly off the ground.
        assert_eq!(run(&[(0, vec![tri(0.0), tri(99.0)])], &ground, true), []);
        // Ground only partly covered: usable when it has its own light, otherwise left as authored.
        assert_eq!(run(&[(0, vec![tri(0.0)])], &ground, true), [(0, GroundLayer::Over)]);
        assert_eq!(run(&[(0, vec![tri(0.0)])], &ground, false), []);
    }
}
