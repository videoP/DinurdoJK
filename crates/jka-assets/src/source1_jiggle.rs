//! Secondary motion for procedural Source 1 jigglebones and promoted hair* GLM surfaces.
//!
//! Unlike a baked animation, these are persistent per-character spring states.
//! The Source rest rig is already rebound into JKA geometry; these *additional*
//! palette matrices deform the preserved native Source jigglebone weights.
//! StudioMDL rules use the reference-equation solver in `sdk`. Generated GLM
//! and UE springs retain the existing approximation.
#[path = "source1_jiggle_sdk.rs"]
mod sdk;
use crate::ghoul2::Matrix3x4;
use crate::source1::{
    JIGGLE_HAS_ANGLE_CONSTRAINT, JIGGLE_HAS_BASE_SPRING, JIGGLE_HAS_PITCH_CONSTRAINT,
    JIGGLE_HAS_YAW_CONSTRAINT, JIGGLE_IS_FLEXIBLE,
};
use crate::source1_rig::SourceJiggleBinding;

fn ident() -> Matrix3x4 {
    [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]]
}
fn mul(a: &Matrix3x4, b: &Matrix3x4) -> Matrix3x4 {
    let mut out = ident();
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
        out[r][3] = a[r][3] + (0..3).map(|k| a[r][k] * b[k][3]).sum::<f32>();
    }
    out
}
fn transform(m: &Matrix3x4, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r][3] + (0..3).map(|c| m[r][c] * p[c]).sum::<f32>())
}
fn rotate(m: &Matrix3x4, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| (0..3).map(|c| m[r][c] * p[c]).sum::<f32>())
}
fn pos(m: &Matrix3x4) -> [f32; 3] { [m[0][3], m[1][3], m[2][3]] }
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { std::array::from_fn(|i| a[i] - b[i]) }
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { std::array::from_fn(|i| a[i] + b[i]) }
fn scale(a: [f32; 3], s: f32) -> [f32; 3] { a.map(|c| c * s) }
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { (0..3).map(|i| a[i] * b[i]).sum() }
fn norm(a: [f32; 3]) -> f32 { dot(a, a).sqrt() }
fn unit(a: [f32; 3]) -> [f32; 3] { scale(a, 1.0 / norm(a).max(1.0e-8)) }
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// Works for rigid transforms and uniform scale (actor model scale).
fn inverse_similarity(m: &Matrix3x4) -> Matrix3x4 {
    let mut out = ident();
    let scale2 = (0..3).map(|r| m[r][0] * m[r][0]).sum::<f32>().max(1.0e-8);
    for r in 0..3 {
        for c in 0..3 { out[r][c] = m[c][r] / scale2; }
        out[r][3] = -(0..3).map(|k| out[r][k] * m[k][3]).sum::<f32>();
    }
    out
}
fn from_axis(axis: [[f32; 3]; 3], origin: [f32; 3]) -> Matrix3x4 {
    std::array::from_fn(|r| [axis[0][r], axis[1][r], axis[2][r], origin[r]])
}
/// Shortest rotation that takes the default tip direction to the solved tip.
fn rotate_between(from: [f32; 3], to: [f32; 3]) -> Matrix3x4 {
    let a = unit(from);
    let b = unit(to);
    let cosine = dot(a, b).clamp(-1.0, 1.0);
    if cosine > 1.0 - 1.0e-6 { return ident(); }
    let axis = if cosine < -1.0 + 1.0e-6 {
        unit(cross(a, if a[0].abs() < 0.8 { [1., 0., 0.] } else { [0., 1., 0.] }))
    } else { unit(cross(a, b)) };
    let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
    let mut out = ident();
    for row in 0..3 {
        for col in 0..3 {
            out[row][col] = if row == col { cosine } else { 0.0 }
                + axis[row] * axis[col] * (1.0 - cosine)
                + sine * match (row, col) {
                    (0, 1) => -axis[2], (0, 2) => axis[1],
                    (1, 0) => axis[2], (1, 2) => -axis[0],
                    (2, 0) => -axis[1], (2, 1) => axis[0], _ => 0.0,
                };
        }
    }
    out
}

// Scalp mode uses bind-space head geometry, never the maximum Z of the hair.
// The head bone selects head triangles; its origin is not the attachment point.
type ScalpTriangle = [[f32; 3]; 3];

fn scalp_triangles(glm: &crate::ghoul2::GlmModel, gla: &crate::ghoul2::GlaAnimation, head: usize) -> Vec<ScalpTriangle> {
    let on_head = |mut bone: usize| {
        for _ in 0..gla.skeleton.len() {
            if bone == head { return true; }
            let Some(b) = gla.skeleton.get(bone) else { return false; };
            let Ok(parent) = usize::try_from(b.parent) else { return false; };
            bone = parent;
        }
        false
    };
    let mut triangles = Vec::new();
    for surface in glm.lods.first().into_iter().flat_map(|lod| &lod.surfaces) {
        let Some(hierarchy) = glm.hierarchy.get(surface.surface_index) else { continue; };
        let name = hierarchy.name.to_ascii_lowercase();
        if name.starts_with("hair") || name.starts_with('*') || name.contains("_cap") { continue; }
        let head_vertices: Vec<bool> = surface.vertices.iter().map(|v| {
            v.position.iter().all(|x| x.is_finite()) && v.weights.iter().filter(|w| {
                surface.bone_references.get(w.local_bone_index).is_some_and(|&b| on_head(b))
            }).map(|w| w.weight).sum::<f32>() >= 0.6
        }).collect();
        for tri in &surface.triangles {
            let ids = tri.map(|i| i as usize);
            if ids.iter().all(|&i| head_vertices.get(i).copied().unwrap_or(false)) {
                triangles.push(ids.map(|i| surface.vertices[i].position));
            }
        }
    }
    triangles
}

fn point_triangle_distance2(p: [f32; 3], [a, b, c]: ScalpTriangle) -> f32 {
    let segment = |a, b| {
        let edge = sub(b, a);
        let t = (dot(sub(p, a), edge) / dot(edge, edge).max(1e-12)).clamp(0.0, 1.0);
        let d = sub(p, add(a, scale(edge, t)));
        dot(d, d)
    };
    let ab = sub(b, a);
    let ac = sub(c, a);
    let normal = cross(ab, ac);
    let n2 = dot(normal, normal);
    if n2 > 1e-12 {
        let h = dot(sub(p, a), normal);
        let projected = sub(p, scale(normal, h / n2));
        if [(a, b), (b, c), (c, a)].iter().all(|&(s, e)| {
            dot(cross(sub(e, s), sub(projected, s)), normal) >= 0.0
        }) { return h * h / n2; }
    }
    segment(a, b).min(segment(b, c)).min(segment(c, a))
}

struct ScalpRoots {
    anchor: [f32; 3],
    distal: [f32; 3],
    fractions: Vec<f32>,
}

fn scalp_roots(surface: &crate::ghoul2::GlmSurface, scalp: &[ScalpTriangle]) -> Option<ScalpRoots> {
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, HashMap, VecDeque};
    if scalp.is_empty() || surface.vertices.len() < 3 { return None; }
    let mut weld = HashMap::new();
    let mut points = Vec::new();
    let mut mapping = Vec::new();
    for vertex in &surface.vertices {
        let p = vertex.position;
        if !p.iter().all(|x| x.is_finite()) { return None; }
        let key = p.map(|x| (x * 1000.0).round() as i32);
        let id = *weld.entry(key).or_insert_with(|| { points.push(p); points.len() - 1 });
        mapping.push(id);
    }
    let mut edges = vec![Vec::new(); points.len()];
    for tri in &surface.triangles {
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let a = *mapping.get(a as usize)?;
            let b = *mapping.get(b as usize)?;
            if a != b {
                let length = norm(sub(points[a], points[b]));
                edges[a].push((b, length)); edges[b].push((a, length));
            }
        }
    }
    let proximity: Vec<f32> = points.iter().map(|&p| scalp.iter().map(|&tri| {
        point_triangle_distance2(p, tri)
    }).fold(f32::INFINITY, f32::min).sqrt()).collect();
    let mut visited = vec![false; points.len()];
    let mut distances = vec![f32::INFINITY; points.len()];
    let mut fractions = vec![0.0; points.len()];
    let mut root_sum = [0.0; 3];
    let mut root_count = 0usize;
    let mut distal = [0.0; 3];
    let mut longest = 0.0f32;
    for first in 0..points.len() {
        if visited[first] { continue; }
        let mut component = vec![first];
        visited[first] = true;
        let mut cursor = 0;
        while cursor < component.len() {
            let i = component[cursor]; cursor += 1;
            for &(j, _) in &edges[i] { if !visited[j] { visited[j] = true; component.push(j); } }
        }
        let seed = *component.iter().min_by(|&&a, &&b| proximity[a].total_cmp(&proximity[b]))?;
        // No plausible head attachment: preserve the original mode for this surface.
        if proximity[seed] > 4.0 { return None; }
        let band = proximity[seed] + 0.75;
        let mut queue = VecDeque::from([seed]);
        let mut heap = BinaryHeap::new();
        distances[seed] = 0.0;
        while let Some(i) = queue.pop_front() {
            root_sum = add(root_sum, points[i]); root_count += 1;
            heap.push(Reverse((0u32, i)));
            for &(j, _) in &edges[i] {
                if proximity[j] <= band && distances[j].is_infinite() {
                    distances[j] = 0.0; queue.push_back(j);
                }
            }
        }
        // Multi-source Dijkstra, registration only. Nonnegative finite f32
        // bit patterns have the same order as their numeric distances.
        while let Some(Reverse((bits, i))) = heap.pop() {
            let distance = f32::from_bits(bits);
            if distance > distances[i] { continue; }
            for &(j, length) in &edges[i] {
                let next = distance + length;
                if next < distances[j] {
                    distances[j] = next;
                    heap.push(Reverse((next.to_bits(), j)));
                }
            }
        }
        let farthest = *component.iter().max_by(|&&a, &&b| distances[a].total_cmp(&distances[b]))?;
        let reach = distances[farthest];
        if !reach.is_finite() { return None; }
        if reach > longest { longest = reach; distal = points[farthest]; }
        for i in component { fractions[i] = if reach >= 0.5 { distances[i] / reach } else { 0.0 }; }
    }
    if longest < 0.5 || root_count == 0 { return None; }
    let anchor = scale(root_sum, 1.0 / root_count as f32);
    if norm(sub(distal, anchor)) < 0.5 { return None; }
    Some(ScalpRoots { anchor, distal, fractions: mapping.into_iter().map(|i| fractions[i]).collect() })
}

/// Promote native JKA GLM `hair*` surfaces to per-player spring simulation.
/// Call only from the native GLM registration path: imported Source/UE
/// models must retain their authored jigglebones without name-based guessing.
/// This runs once at model registration, before any GPU meshes are built.
/// Existing procedural-bone influences are left untouched for safety.
/// Returns the number of newly created surface springs.
pub fn promote_named_hair_surfaces(
    glm: &mut crate::ghoul2::GlmModel,
    gla: &crate::ghoul2::GlaAnimation,
    bindings: &mut Vec<SourceJiggleBinding>,
    scalp_surfaces: &mut std::collections::HashSet<usize>,
) -> usize {
    let gla_bones = gla.skeleton.len();
    let head = gla.skeleton.iter().position(|bone| bone.name.eq_ignore_ascii_case("cranium"))
        .or_else(|| gla.skeleton.iter().position(|bone| bone.name.eq_ignore_ascii_case("head")));
    let scalp = head.map(|head| scalp_triangles(glm, gla, head)).unwrap_or_default();
    promote_named_hair_with_head(glm, gla_bones, head, bindings, &scalp, scalp_surfaces)
}

fn promote_named_hair_with_head(
    glm: &mut crate::ghoul2::GlmModel,
    gla_bones: usize,
    head: Option<usize>,
    bindings: &mut Vec<SourceJiggleBinding>,
    scalp: &[ScalpTriangle],
    scalp_surfaces: &mut std::collections::HashSet<usize>,
) -> usize {
    use crate::ghoul2::GlmWeight;
    let mut added = 0;
    for surface_index in 0..glm.hierarchy.len() {
        let name = &glm.hierarchy[surface_index].name;
        // Only a *prefix* match, not names such as `forehair` or shader names.
        if !name.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case("hair")) {
            continue;
        }
        let Some(base) = glm.lods.first().and_then(|lod| lod.surfaces.iter()
            .find(|surface| surface.surface_index == surface_index)) else { continue; };
        if base.triangles.is_empty() || base.vertices.len() < 3 {
            continue;
        }
        // All Source procedural bones are appended after the ordinary GLA.
        // Do not replace or double-simulate any authored Source hair rig.
        if glm.lods.iter().flat_map(|lod| &lod.surfaces)
            .filter(|surface| surface.surface_index == surface_index)
            .any(|surface| surface.vertices.iter().any(|vertex| vertex.weights.iter().any(|weight| {
                weight.weight > 0.0001 && surface.bone_references
                    .get(weight.local_bone_index).is_some_and(|&index| index >= gla_bones)
            }))) {
            continue;
        }
        let vertices = &base.vertices;
        if vertices.iter().any(|vertex| vertex.position.iter().any(|component| !component.is_finite())) {
            continue;
        }
        let min_z = vertices.iter().map(|vertex| vertex.position[2]).fold(f32::INFINITY, f32::min);
        let max_z = vertices.iter().map(|vertex| vertex.position[2]).fold(f32::NEG_INFINITY, f32::max);
        let height = max_z - min_z;
        // The upper band is attached to the scalp; the lower/tip geometry
        // receives a smooth motion gradient. A nearly flat hair card instead
        // uses the outside of its footprint as the free end.
        let top_band = height.max(0.0) * 0.12;
        let roots: Vec<[f32; 3]> = vertices.iter()
            .filter(|vertex| vertex.position[2] >= max_z - top_band)
            .map(|vertex| vertex.position).collect();
        let average = |points: &[[f32; 3]]| -> [f32; 3] {
            let mut sum = [0.0; 3];
            for point in points { for i in 0..3 { sum[i] += point[i]; } }
            sum.map(|v| v / points.len().max(1) as f32)
        };
        let anchor = average(&roots);
        let distal = if height > 0.5 {
            let band = height * 0.12;
            average(&vertices.iter().filter(|vertex| vertex.position[2] <= min_z + band)
                .map(|vertex| vertex.position).collect::<Vec<_>>())
        } else {
            // A horizontal hair card may have no Z range at all.
            vertices.iter().max_by(|a, b| {
                let dist2 = |p: [f32; 3]| (p[0] - anchor[0]).powi(2) + (p[1] - anchor[1]).powi(2);
                dist2(a.position).total_cmp(&dist2(b.position))
            }).map_or(anchor, |vertex| vertex.position)
        };
        // All present LODs must have valid scalp attachments, otherwise keep
        // the exact legacy behavior for the entire surface.
        let plans = if scalp.is_empty() { None } else {
            glm.lods.iter().map(|lod| {
                match lod.surfaces.iter().find(|s| s.surface_index == surface_index) {
                    Some(s) => scalp_roots(s, scalp).map(Some),
                    None => Some(None),
                }
            }).collect::<Option<Vec<_>>>()
        };
        let plan = plans.as_ref().and_then(|plans| plans.first()).and_then(Option::as_ref);
        let (anchor, distal) = plan.map_or((anchor, distal), |p| (p.anchor, p.distal));
        let span = sub(distal, anchor);
        let span_length = norm(span);
        if !span_length.is_finite() || span_length < 0.5 { continue; }
        let direction = unit(span);
        let max_distance = vertices.iter().map(|vertex| dot(sub(vertex.position, anchor), direction))
            .fold(0.0f32, f32::max);
        if plan.is_none() && max_distance < 0.5 { continue; }

        // The skull is the kinematic driver; falling back to the dominant
        // original skin bone handles otherwise valid non-humanoid models.
        let parent_gla = head.or_else(|| {
            let mut counts = vec![0.0f32; gla_bones];
            for vertex in vertices {
                for weight in &vertex.weights {
                    if let Some(&bone) = base.bone_references.get(weight.local_bone_index) {
                        if let Some(sum) = counts.get_mut(bone) { *sum += weight.weight.max(0.0); }
                    }
                }
            }
            counts.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i)
        });
        let Some(parent_gla) = parent_gla else { continue; };
        let extra_bone = gla_bones + bindings.len();
        let mut affected = false;
        for (lod_index, lod) in glm.lods.iter_mut().enumerate() {
            for surface in lod.surfaces.iter_mut().filter(|s| s.surface_index == surface_index) {
                let extra_local = surface.bone_references.len();
                surface.bone_references.push(extra_bone);
                let scalp_plan = plans.as_ref().and_then(|p| p[lod_index].as_ref());
                for (vertex_index, vertex) in surface.vertices.iter_mut().enumerate() {
                    let t = if let Some(plan) = scalp_plan {
                        // The zero-motion region is the cloth pin mask, too.
                        ((plan.fractions[vertex_index] - 0.12) / 0.80).clamp(0.0, 1.0)
                    } else {
                        let distance = dot(sub(vertex.position, anchor), direction).max(0.0);
                        let t = (distance / max_distance).clamp(0.0, 1.0);
                        ((t - 0.08) / 0.84).clamp(0.0, 1.0)
                    };
                    let motion_weight = (t * t * (3.0 - 2.0 * t)) * 0.85;
                    if motion_weight < 0.0001 { continue; }
                    // Ghoul2 has four GPU skin influences. Retain the three
                    // strongest originals, normalize them to (1 - motion),
                    // and use the fourth slot for the generated spring.
                    vertex.weights.sort_by(|a, b| b.weight.total_cmp(&a.weight));
                    vertex.weights.truncate(3);
                    let total = vertex.weights.iter().map(|weight| weight.weight).sum::<f32>();
                    if total <= 0.0001 { continue; }
                    for weight in &mut vertex.weights {
                        weight.weight = weight.weight / total * (1.0 - motion_weight);
                    }
                    vertex.weights.push(GlmWeight { local_bone_index: extra_local, weight: motion_weight });
                    affected = true;
                }
            }
        }
        if !affected {
            for lod in &mut glm.lods {
                for surface in lod.surfaces.iter_mut().filter(|s| s.surface_index == surface_index) {
                    surface.bone_references.pop();
                }
            }
            continue;
        }
        let rotate = rotate_between([0.0, 0.0, 1.0], direction);
        let mut rest_frame = rotate;
        for i in 0..3 { rest_frame[i][3] = anchor[i]; }
        bindings.push(SourceJiggleBinding {
            source_sdk_scale: None,
            name: name.clone(), parent_gla, parent_jiggle: None, rest_frame,
            length: span_length,
            parameters: crate::source1::SourceJiggleParams {
                flags: JIGGLE_IS_FLEXIBLE,
                yaw_stiffness: 28.0, pitch_stiffness: 28.0,
                yaw_damping: 7.0, pitch_damping: 7.0,
                tip_mass: 15.0,
                ..Default::default()
            },
        });
        if plans.is_some() { scalp_surfaces.insert(surface_index); }
        added += 1;
    }
    added
}

/// Body proxy for promoted hair springs, in posed model space (JKA units):
/// segment `a..b` swept by the unit sphere mapped through `basis` (columns).
/// A round capsule of radius r has `basis = r * I`.
#[derive(Clone, Copy, Debug)]
pub struct SpringCollider {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub basis: [[f32; 3]; 3],
}

/// Gap kept between a hair spring and a body proxy, model units.
const HAIR_BODY_RADIUS: f32 = 0.75;
/// Points along the spring (fraction of its length) tested against the body.
const HAIR_BODY_SAMPLES: [f32; 3] = [0.5, 0.75, 1.0];

/// A collider in world space with its inverse basis (rows of the inverse).
struct WorldCollider {
    a: [f32; 3],
    columns: [[f32; 3]; 3],
    inverse: [[f32; 3]; 3],
    local_segment: [f32; 3],
}

impl WorldCollider {
    fn new(collider: &SpringCollider, actor: &Matrix3x4) -> Option<Self> {
        let a = transform(actor, collider.a);
        let b = transform(actor, collider.b);
        let columns = collider.basis.map(|column| rotate(actor, column));
        // Rows of the inverse of the column matrix [c0 c1 c2].
        let [c0, c1, c2] = columns;
        let det = dot(c0, cross(c1, c2));
        if !det.is_finite() || det.abs() < 1.0e-9 {
            return None;
        }
        let inverse = [cross(c1, c2), cross(c2, c0), cross(c0, c1)].map(|row| scale(row, 1.0 / det));
        let apply = |v: [f32; 3]| [dot(inverse[0], v), dot(inverse[1], v), dot(inverse[2], v)];
        Some(Self { a, columns, inverse, local_segment: apply(sub(b, a)) })
    }

    /// Signed distance to the proxy surface (world units) and outward normal.
    fn surface(&self, point: [f32; 3]) -> (f32, [f32; 3]) {
        let inv = &self.inverse;
        let local = [0, 1, 2].map(|r| dot(inv[r], sub(point, self.a)));
        let segment = self.local_segment;
        let t = (dot(local, segment) / dot(segment, segment).max(1.0e-12)).clamp(0.0, 1.0);
        let center = scale(segment, t);
        let radial = sub(local, center);
        let radial = if norm(radial) > 1.0e-6 { unit(radial) } else { [0.0, 0.0, 1.0] };
        let on = add(center, radial);
        let c = &self.columns;
        let surface = add(self.a, add(add(scale(c[0], on[0]), scale(c[1], on[1])), scale(c[2], on[2])));
        // Normal = inverse-transpose * radial.
        let normal = unit(add(add(scale(inv[0], radial[0]), scale(inv[1], radial[1])), scale(inv[2], radial[2])));
        (dot(sub(point, surface), normal), normal)
    }
}

#[derive(Clone, Default)]
struct JiggleState {
    initialized: bool,
    tip: [f32; 3],
    tip_velocity: [f32; 3],
    base: [f32; 3],
    base_velocity: [f32; 3],
}

/// A simulation belongs to one visible player instance, not to its cached model.
#[derive(Clone, Default)]
pub struct SourceJiggleAnimator {
    states: Vec<JiggleState>,
    last_time_ms: Option<i32>,
    sdk: sdk::Animator,
}

impl SourceJiggleAnimator {
    pub fn reset(&mut self) { self.states.clear(); self.last_time_ms = None; self.sdk.reset(); }

    /// Update the supplemental spring-bone palette. `pose[..gla_bones]` is
    /// untouched. The `actor_axis` has the same basis/scale as the final draw;
    /// simulation happens in world space so walking and turning create inertia.
    /// `colliders` (posed model space) push springs out of the body; overlap
    /// the animated rest direction already has is kept.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        bindings: &[SourceJiggleBinding],
        gla_bones: usize,
        pose: &mut [Matrix3x4],
        actor_axis: [[f32; 3]; 3],
        actor_origin: [f32; 3],
        time_ms: i32,
        colliders: &[SpringCollider],
    ) {
        if bindings.is_empty() || pose.len() < gla_bones + bindings.len()
            || bindings.iter().any(|binding| binding.parent_gla >= gla_bones) { return; }
        if bindings.iter().all(|binding| binding.source_sdk_scale.is_some()) {
            self.states.clear();
            self.last_time_ms = None;
            self.sdk.update(bindings, gla_bones, pose, actor_axis, actor_origin, time_ms);
            return;
        }
        self.sdk.reset();
        if self.states.len() != bindings.len() {
            self.reset();
            self.states.resize_with(bindings.len(), JiggleState::default);
        }
        // A 250ms visibility gap, demo seek, or clock rewind invalidates
        // velocity history. Avoid huge impulses when a teleported player reappears.
        let delta_ms = self.last_time_ms.map_or(0, |last| time_ms - last);
        let reset = !(0..=250).contains(&delta_ms);
        if reset { self.states.iter_mut().for_each(|state| state.initialized = false); }
        self.last_time_ms = Some(time_ms);
        let dt = (delta_ms.max(0) as f32 * 0.001).min(0.1);
        let substeps = (dt / (1.0 / 120.0)).ceil().clamp(1.0, 12.0) as usize;
        let step = dt / substeps as f32;
        let actor = from_axis(actor_axis, actor_origin);
        let inverse_actor = inverse_similarity(&actor);
        let actor_scale = norm(actor_axis[0]).clamp(0.01, 100.0);
        let body = colliders.iter().filter_map(|c| WorldCollider::new(c, &actor)).collect::<Vec<_>>();
        let gap = HAIR_BODY_RADIUS * actor_scale;
        let mut goals = Vec::with_capacity(bindings.len());
        let mut simulated = Vec::with_capacity(bindings.len());
        for (index, binding) in bindings.iter().enumerate() {
            let animated_goal = mul(&actor, &mul(&pose[binding.parent_gla], &binding.rest_frame));
            let mut goal = animated_goal;
            // A ponytail's second spring inherits its first spring's physical
            // rotation, *not* just the head animation. Preserve intermediate
            // static Source rest offsets with the baked rest frames.
            if let Some(parent) = binding.parent_jiggle.filter(|&p| p < index) {
                // The child starts from an unmodified animated frame. Its parent
                // delta must include the entire ancestor chain, not just the
                // parent's own local spring rotation.
                let delta = mul(&simulated[parent], &inverse_similarity(&goals[parent]));
                goal = mul(&delta, &goal);
            }
            let anchor = pos(&goal);
            let length = (binding.length * actor_scale).max(0.001);
            let target_tip = transform(&goal, [0., 0., binding.length]);
            let state = &mut self.states[index];
            if !state.initialized || norm(sub(state.tip, target_tip)) > length * 8.0 + 50.0 {
                state.tip = target_tip;
                state.base = anchor;
                state.tip_velocity = [0.; 3];
                state.base_velocity = [0.; 3];
                state.initialized = true;
            }
            let p = &binding.parameters;
            // With no base spring, the joint is always attached to the
            // current animated pivot, even on a repeated millisecond tick.
            if p.flags & JIGGLE_HAS_BASE_SPRING == 0 {
                state.base = anchor;
                state.base_velocity = [0.; 3];
            }
            for _ in 0..substeps {
                if step == 0.0 { break; }
                // Source authored yaw/pitch spring coefficients determine the
                // restoring rates. tipMass predominantly controls gravity.
                let stiff = if p.flags & JIGGLE_IS_FLEXIBLE != 0 {
                    ((p.yaw_stiffness + p.pitch_stiffness) * 0.5).max(0.0)
                } else { 4.0 };
                let damping = if p.flags & JIGGLE_IS_FLEXIBLE != 0 {
                    ((p.yaw_damping + p.pitch_damping) * 0.5).max(0.0)
                } else { 1.0 };
                let acceleration = scale(sub(target_tip, state.tip), stiff);
                state.tip_velocity = add(state.tip_velocity, scale(acceleration, step));
                // Gravity is JKA world -Z, not camera coordinates.
                state.tip_velocity[2] -= 800.0 * (p.tip_mass / 1000.0).clamp(0.0, 2.0) * step;
                state.tip_velocity = scale(state.tip_velocity, (-damping * step).exp());
                state.tip = add(state.tip, scale(state.tip_velocity, step));
                if p.flags & JIGGLE_HAS_BASE_SPRING != 0 {
                    state.base_velocity = add(state.base_velocity,
                        scale(sub(anchor, state.base), p.base_stiffness.max(0.0) * step));
                    state.base_velocity[2] -= 800.0 * (p.base_mass / 1000.0).clamp(0.0, 2.0) * step;
                    state.base_velocity = scale(state.base_velocity, (-p.base_damping.max(0.0) * step).exp());
                    state.base = add(state.base, scale(state.base_velocity, step));
                    let inv_goal = inverse_similarity(&goal);
                    let local = transform(&inv_goal, state.base);
                    let limited = [
                        local[0].clamp(p.base_min_left.min(p.base_max_left), p.base_min_left.max(p.base_max_left)),
                        local[1].clamp(p.base_min_up.min(p.base_max_up), p.base_min_up.max(p.base_max_up)),
                        local[2].clamp(p.base_min_forward.min(p.base_max_forward), p.base_min_forward.max(p.base_max_forward)),
                    ];
                    let bounded = transform(&goal, limited);
                    if norm(sub(bounded, state.base)) > 0.0001 { state.base_velocity = [0.; 3]; }
                    state.base = bounded;
                } else {
                    state.base = anchor;
                    state.base_velocity = [0.; 3];
                }
                // Aim a rigid, fixed-length +Z segment. The Source compiled
                // flags contain cones and yaw/pitch limits in radians.
                let mut local = rotate(&inverse_similarity(&goal), sub(state.tip, state.base));
                if norm(local) < 1.0e-5 { local = [0., 0., binding.length]; }
                local = scale(unit(local), binding.length);
                if p.flags & JIGGLE_HAS_ANGLE_CONSTRAINT != 0 {
                    let max_angle = p.angle_limit.clamp(0.0, std::f32::consts::PI);
                    let angle = (local[2] / binding.length).clamp(-1.0, 1.0).acos();
                    if angle > max_angle {
                        let xy = unit([local[0], local[1], 0.]);
                        local = [xy[0] * binding.length * max_angle.sin(),
                            xy[1] * binding.length * max_angle.sin(), binding.length * max_angle.cos()];
                    }
                }
                if p.flags & (JIGGLE_HAS_PITCH_CONSTRAINT | JIGGLE_HAS_YAW_CONSTRAINT) != 0 {
                    let mut yaw = local[0].atan2(local[2]);
                    let mut pitch = (-local[1]).atan2(local[2]);
                    if p.flags & JIGGLE_HAS_YAW_CONSTRAINT != 0 {
                        yaw = yaw.clamp(p.min_yaw.min(p.max_yaw), p.min_yaw.max(p.max_yaw));
                    }
                    if p.flags & JIGGLE_HAS_PITCH_CONSTRAINT != 0 {
                        pitch = pitch.clamp(p.min_pitch.min(p.max_pitch), p.min_pitch.max(p.max_pitch));
                    }
                    local = unit([yaw.tan(), -pitch.tan(), 1.]);
                    local = scale(local, binding.length);
                }
                let bounded_tip = add(state.base, rotate(&goal, local));
                if norm(sub(bounded_tip, state.tip)) > 0.001 {
                    // Project velocity onto the constraint tangent; do not
                    // continuously accumulate outward acceleration.
                    let normal = unit(sub(bounded_tip, state.base));
                    state.tip_velocity = sub(state.tip_velocity, scale(normal, dot(state.tip_velocity, normal)));
                }
                state.tip = bounded_tip;
                if !body.is_empty() {
                    let mut tip = state.tip;
                    for collider in &body {
                        for t in HAIR_BODY_SAMPLES {
                            let point = add(state.base, scale(sub(tip, state.base), t));
                            let (distance, normal) = collider.surface(point);
                            let push = gap - distance;
                            if push <= 0.0 { continue; }
                            let rest = add(anchor, scale(sub(target_tip, anchor), t));
                            let allowed = (gap - collider.surface(rest).0).max(0.0);
                            let push = push - allowed;
                            if push <= 0.0 { continue; }
                            // Lever: moving the tip by push/t moves this sample by push.
                            tip = add(tip, scale(normal, push / t));
                            let inward = dot(state.tip_velocity, normal);
                            if inward < 0.0 {
                                state.tip_velocity = sub(state.tip_velocity, scale(normal, inward));
                            }
                        }
                    }
                    let span = sub(tip, state.base);
                    if norm(span) > 1.0e-5 {
                        state.tip = add(state.base, scale(unit(span), length));
                    }
                }
            }
            let tip_direction = sub(state.tip, state.base);
            let orientation = mul(&rotate_between(rotate(&goal, [0., 0., 1.]), tip_direction), &goal);
            let mut world = orientation;
            for r in 0..3 { world[r][3] = state.base[r]; }
            // Convert world-space bone motion into the existing JKA model's
            // baked bind coordinates, just like an ordinary skin matrix.
            pose[gla_bones + index] = mul(&inverse_actor,
                &mul(&world, &inverse_similarity(&binding.rest_frame)));
            goals.push(animated_goal);
            simulated.push(world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source1::{JIGGLE_IS_FLEXIBLE, SourceJiggleParams};

    fn params() -> SourceJiggleParams {
        // All fields are present in the actual compiled structure.
        let mut raw = [0u8; 140];
        raw[0..4].copy_from_slice(&JIGGLE_IS_FLEXIBLE.to_le_bytes());
        raw[4..8].copy_from_slice(&5.0f32.to_le_bytes());
        crate::source1::test_parse_jiggle_for_animator(&raw)
    }

    fn hair_glm(name: &str, source_weight: bool) -> crate::ghoul2::GlmModel {
        use crate::ghoul2::{GlmLod, GlmModel, GlmSurface, GlmSurfaceHierarchy, GlmVertex, GlmWeight};
        let refs = if source_weight { vec![1, 2] } else { vec![1] };
        let vertices = (0..4).map(|index| GlmVertex {
            position: [index as f32 % 2.0, 0.0, 10.0 - (index / 2) as f32 * 8.0],
            normal: [0.0, 1.0, 0.0],
            weights: vec![GlmWeight { local_bone_index: usize::from(source_weight), weight: 1.0 }],
        }).collect::<Vec<_>>();
        let lod = GlmLod { surfaces: vec![GlmSurface {
            surface_index: 0, vertices,
            texcoords: vec![[0.0, 0.0]; 4],
            triangles: vec![[0, 1, 2], [1, 3, 2]],
            bone_references: refs,
        }] };
        GlmModel {
            name: "test".into(), anim_name: "test".into(), num_bones: 2,
            hierarchy: vec![GlmSurfaceHierarchy {
                name: name.into(), flags: 0, shader: String::new(),
                parent_index: -1, children: vec![],
            }],
            lods: vec![lod.clone(), lod],
        }
    }

    #[test]
    fn scalp_roots_keep_an_upward_ponytail_attached_at_the_head() {
        let mut model = hair_glm("hair_ponytail", false);
        let surface = &mut model.lods[0].surfaces[0];
        surface.vertices[0].position = [0.0, 0.0, 0.0];
        surface.vertices[1].position = [0.0, 1.0, 0.0];
        surface.vertices[2].position = [4.0, 0.0, 6.0];
        surface.vertices[3].position = [4.0, 1.0, 6.0];
        let scalp = [[[0.0, -2.0, -2.0], [0.0, 3.0, -2.0], [0.0, 0.0, 3.0]]];
        let plan = scalp_roots(surface, &scalp).expect("valid scalp contact");
        assert_eq!(plan.anchor, [0.0, 0.5, 0.0]);
        assert_eq!(&plan.fractions[..2], &[0.0, 0.0]);
        assert!(plan.fractions[2..].iter().all(|&f| f > 0.9));
    }

    #[test]
    fn hair_prefix_is_case_insensitive_and_load_time_only() {
        let mut model = hair_glm("HaIr_Ponytail", false);
        let mut springs = Vec::new();
        assert_eq!(promote_named_hair_with_head(&mut model, 2, Some(1), &mut springs, &[], &mut Default::default()), 1);
        assert_eq!(springs[0].parent_gla, 1);
        assert_eq!(springs[0].parent_jiggle, None);
        for lod in &model.lods {
            let surface = &lod.surfaces[0];
            assert_eq!(surface.bone_references, vec![1, 2]);
            assert_eq!(surface.vertices[0].weights.len(), 1); // scalp stays bound
            let tip = &surface.vertices[2];
            assert!(tip.weights.iter().any(|w| surface.bone_references[w.local_bone_index] == 2));
            assert!((tip.weights.iter().map(|w| w.weight).sum::<f32>() - 1.0).abs() < 1e-5);
        }
        // Registering the same mesh again cannot append duplicate springs.
        assert_eq!(promote_named_hair_with_head(&mut model, 2, Some(1), &mut springs, &[], &mut Default::default()), 0);
        assert_eq!(springs.len(), 1);
    }

    #[test]
    fn unprefixed_names_and_authored_source_jiggle_weights_are_untouched() {
        for (name, authored) in [("forehair", false), ("hairstyle", true)] {
            let mut model = hair_glm(name, authored);
            let original = model.clone();
            let mut springs = Vec::new();
            assert_eq!(promote_named_hair_with_head(&mut model, 2, Some(1), &mut springs, &[], &mut Default::default()), 0);
            assert!(springs.is_empty());
            assert_eq!(model.lods[0].surfaces[0].bone_references,
                       original.lods[0].surfaces[0].bone_references);
            assert_eq!(model.lods[0].surfaces[0].vertices[2].weights,
                       original.lods[0].surfaces[0].vertices[2].weights);
        }
    }

    #[test]
    fn grandchild_inherits_entire_root_transform() {
        let bindings: Vec<_> = (0usize..3).map(|i| {
            let mut rest_frame = ident();
            rest_frame[2][3] = i as f32 * 5.0;
            SourceJiggleBinding {
                source_sdk_scale: None,
                name: format!("hair_{i}"), parent_gla: 0,
                parent_jiggle: i.checked_sub(1), rest_frame,
                parameters: params(), length: 5.0,
            }
        }).collect();
        let mut pose = vec![ident(); 4];
        let mut sim = SourceJiggleAnimator::default();
        let axis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        sim.update(&bindings, 1, &mut pose, axis, [0.; 3], 1000, &[]);
        sim.states[0].tip = [3., 0., 4.];
        // The descendants have no independent deflection. Their skinning
        // deltas must exactly match the root's complete rotation.
        sim.states[1].initialized = false;
        sim.states[2].initialized = false;
        sim.update(&bindings, 1, &mut pose, axis, [0.; 3], 1000, &[]);
        assert!(pose[1][0][2].abs() > 0.1);
        for i in 2..4 {
            for r in 0..3 { for c in 0..4 {
                assert!((pose[i][r][c] - pose[1][r][c]).abs() < 1e-4);
            }}
        }
    }

    #[test]
    fn fixed_base_follows_animated_pivot_on_same_tick() {
        let binding = SourceJiggleBinding {
            source_sdk_scale: None,
            name: "hair".into(), parent_gla: 0, parent_jiggle: None,
            rest_frame: ident(), parameters: params(), length: 5.0,
        };
        let mut pose = vec![ident(); 2];
        let mut sim = SourceJiggleAnimator::default();
        let axis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        sim.update(std::slice::from_ref(&binding), 1, &mut pose, axis, [0.; 3], 1000, &[]);
        pose[0][0][3] = 2.0;
        sim.update(&[binding], 1, &mut pose, axis, [0.; 3], 1000, &[]);
        assert!((pose[1][0][3] - 2.0).abs() < 1e-5);
    }

    #[test]
    fn animated_parent_moves_static_extra_palette_and_hair_does_not_bleed() {
        let binding = SourceJiggleBinding {
            source_sdk_scale: None,
            name: "hair".into(), parent_gla: 0, parent_jiggle: None,
            rest_frame: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 10.]],
            parameters: params(), length: 5.0,
        };
        let mut pose = vec![ident(), ident()];
        let mut sim = SourceJiggleAnimator::default();
        sim.update(&[binding.clone()], 1, &mut pose,
            [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], [0., 0., 0.], 1000, &[]);
        assert!((pose[1][2][3]).abs() < 0.001);
        pose[0][0][3] = 8.0;
        sim.update(&[binding], 1, &mut pose,
            [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], [0., 0., 0.], 1016, &[]);
        assert_eq!(pose[0][0][3], 8.0);
        // The dynamic tip must lag the animated head, not snap to it.
        assert!((pose[1][0][0] - 1.0).abs() > 0.0001 || pose[1][0][3] != 8.0);
    }
}
