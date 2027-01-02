//! Submission mesh.
use crate::cgame::player_presenter::{
    Arc, Ghoul2GpuBone, Ghoul2GpuMeshSource, Ghoul2GpuVertex, GlmModel, GlmSurface, HashMap,
    JiggleProfile, Matrix3x4, Vec3,
};
use crate::renderer::MeshKey;
use super::fold_shade::{deepen, gpu_points, BodyFolds};
use jka_assets::body_shape::shapes::{weld_key, SizeField};

pub(in crate::cgame::player_presenter) fn gpu_vertex_from_glm(
    surface: &GlmSurface,
    vertex_index: usize,
    jiggle_profile: Option<&JiggleProfile>,
    lod_index: usize,
) -> Result<Ghoul2GpuVertex, String> {
    let vertex = surface.vertices.get(vertex_index).ok_or_else(|| {
        format!(
            "GLM surface {} missing vertex {vertex_index}",
            surface.surface_index
        )
    })?;
    let uv = *surface.texcoords.get(vertex_index).ok_or_else(|| {
        format!(
            "GLM surface {} missing texcoord {vertex_index}",
            surface.surface_index
        )
    })?;
    if vertex.weights.is_empty() || vertex.weights.len() > 4 {
        return Err(format!(
            "GLM surface {} vertex {} has unsupported weight count {}",
            surface.surface_index,
            vertex_index,
            vertex.weights.len()
        ));
    }
    let mut bone_indices = [0u32; 4];
    let mut weights = [0.0f32; 4];
    for (weight_index, weight) in vertex.weights.iter().enumerate() {
        let skeleton_bone = *surface
            .bone_references
            .get(weight.local_bone_index)
            .ok_or_else(|| {
                format!(
                    "GLM surface {} vertex {} references missing local bone {}",
                    surface.surface_index, vertex_index, weight.local_bone_index
                )
            })?;
        bone_indices[weight_index] = u32::try_from(skeleton_bone)
            .map_err(|_| format!("GLM skeleton bone index {skeleton_bone} exceeds GPU u32"))?;
        weights[weight_index] = weight.weight;
    }
    let (jiggle_region, jiggle_weight) = jiggle_profile
        .map(|profile| profile.gpu_vertex_binding(lod_index, surface.surface_index, vertex_index))
        .unwrap_or((u32::MAX, 0.0));
    Ok(Ghoul2GpuVertex {
        position: vertex.position,
        normal: vertex.normal,
        uv,
        bone_indices,
        weights,
        weight_count: vertex.weights.len() as u32,
        jiggle_region,
        jiggle_weight,
        jiggle_slope: 0,
    })
}

pub(in crate::cgame::player_presenter) fn append_surface_indices(
    surface: &GlmSurface,
    two_sided: bool,
) -> Result<Vec<u32>, String> {
    let mut indices =
        Vec::with_capacity(surface.triangles.len() * 3 * if two_sided { 2 } else { 1 });
    for (triangle_index, triangle) in surface.triangles.iter().enumerate() {
        if triangle
            .iter()
            .any(|&index| index as usize >= surface.vertices.len())
        {
            return Err(format!(
                "GLM surface {} triangle {} has out-of-range vertex",
                surface.surface_index, triangle_index
            ));
        }
        let mut triangle = *triangle;
        triangle.swap(1, 2);
        indices.extend_from_slice(&triangle);
    }
    if two_sided {
        let front_count = indices.len();
        for triangle in 0..front_count / 3 {
            let base = triangle * 3;
            indices.extend_from_slice(&[indices[base], indices[base + 2], indices[base + 1]]);
        }
    }
    Ok(indices)
}

pub(in crate::cgame::player_presenter) fn blend_gpu_influences(
    a: &Ghoul2GpuVertex,
    b: &Ghoul2GpuVertex,
) -> ([u32; 4], [f32; 4], u32) {
    let mut combined = HashMap::<u32, f32>::new();
    for source in [a, b] {
        for index in 0..source.weight_count.min(4) as usize {
            *combined.entry(source.bone_indices[index]).or_default() += source.weights[index] * 0.5;
        }
    }
    let mut influences = combined.into_iter().collect::<Vec<_>>();
    influences.sort_by(|left, right| right.1.total_cmp(&left.1));
    influences.truncate(4);
    let total = influences
        .iter()
        .map(|(_, weight)| *weight)
        .sum::<f32>()
        .max(0.0001);
    let mut bone_indices = [0u32; 4];
    let mut weights = [0.0f32; 4];
    for (index, (bone, weight)) in influences.iter().enumerate() {
        bone_indices[index] = *bone;
        weights[index] = *weight / total;
    }
    (bone_indices, weights, influences.len().max(1) as u32)
}

pub(in crate::cgame::player_presenter) fn promoted_midpoint(
    a: &Ghoul2GpuVertex,
    b: &Ghoul2GpuVertex,
    curve: f32,
) -> Ghoul2GpuVertex {
    let pa = Vec3::from_array(a.position);
    let pb = Vec3::from_array(b.position);
    let na = Vec3::from_array(a.normal).normalize_or_zero();
    let nb = Vec3::from_array(b.normal).normalize_or_zero();
    let linear = (pa + pb) * 0.5;
    let projected_a = linear - na * (linear - pa).dot(na);
    let projected_b = linear - nb * (linear - pb).dot(nb);
    // Zero on surface boundaries and UV seams: they must remain on the source
    // edge so an adjacent unpromoted surface cannot develop a crack.
    let curved = linear.lerp((projected_a + projected_b) * 0.5, 0.75 * curve);
    let normal = (na + nb).normalize_or_zero();
    let (bone_indices, weights, weight_count) = blend_gpu_influences(a, b);
    let (jiggle_region, jiggle_weight) = match (a.jiggle_region, b.jiggle_region) {
        (ra, rb) if ra == rb => (ra, (a.jiggle_weight + b.jiggle_weight) * 0.5),
        (u32::MAX, rb) => (rb, b.jiggle_weight * 0.5),
        (ra, u32::MAX) => (ra, a.jiggle_weight * 0.5),
        (ra, _) if a.jiggle_weight >= b.jiggle_weight => (ra, a.jiggle_weight * 0.5),
        (_, rb) => (rb, b.jiggle_weight * 0.5),
    };
    let mut middle = Ghoul2GpuVertex {
        position: curved.to_array(),
        normal: if normal.length_squared() > 0.0 {
            normal.to_array()
        } else {
            a.normal
        },
        uv: [(a.uv[0] + b.uv[0]) * 0.5, (a.uv[1] + b.uv[1]) * 0.5],
        bone_indices,
        weights,
        weight_count,
        jiggle_region,
        jiggle_weight,
        jiggle_slope: 0,
    };
    middle.set_fold((a.fold() + b.fold()) * 0.5);
    middle
}

/// Split triangles whose corners carry more than `threshold` of `weights`,
/// with a guard ring so the promoted area meets its surroundings exactly.
/// `welded` maps each vertex to its position; with it a UV seam splits alike on
/// both sides instead of stopping the promotion as an open edge does.
fn subdivide_weighted(
    source_vertices: &[Ghoul2GpuVertex],
    source_indices: &[u32],
    threshold: f32,
    weights: &[f32],
    welded: Option<&[u32]>,
) -> (Vec<Ghoul2GpuVertex>, Vec<u32>) {
    let triangles = source_indices
        .chunks_exact(3)
        .map(|triangle| [triangle[0], triangle[1], triangle[2]])
        .collect::<Vec<_>>();
    let selected = triangles
        .iter()
        .map(|triangle| {
            triangle.iter().any(|&index| {
                weights.get(index as usize).is_some_and(|&weight| weight > threshold)
            })
        })
        .collect::<Vec<_>>();

    let edge_key = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    let weld = |index: u32| welded.map_or(index, |welded| welded[index as usize]);
    let weld_edge = |a: u32, b: u32| edge_key(weld(a), weld(b));
    // Users of an edge by position, and how many of them share its vertices.
    let mut edge_triangles = HashMap::<(u32, u32), Vec<usize>>::new();
    let mut index_edges = HashMap::<(u32, u32), u32>::new();
    for (triangle_index, triangle) in triangles.iter().enumerate() {
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            edge_triangles
                .entry(weld_edge(a, b))
                .or_default()
                .push(triangle_index);
            *index_edges.entry(edge_key(a, b)).or_default() += 1;
        }
    }

    // Leave one complete source-triangle band between the curved promoted core
    // and the stock mesh.  This is stronger than merely sharing a midpoint:
    // interpolated bind position + interpolated skin weights do not, in general,
    // skin to the exact midpoint of the two already-skinned source vertices.
    // Keeping the outer edge unsplit makes the promoted side and its low-res
    // neighbour use the exact same two skinned endpoints, eliminating the seam.
    let core = triangles
        .iter()
        .enumerate()
        .map(|(triangle_index, triangle)| {
            selected[triangle_index]
                && [
                    weld_edge(triangle[0], triangle[1]),
                    weld_edge(triangle[1], triangle[2]),
                    weld_edge(triangle[2], triangle[0]),
                ]
                .into_iter()
                .all(|edge| {
                    edge_triangles.get(&edge).is_some_and(|users| {
                        users.len() == 2 && users.iter().all(|&index| selected[index])
                    })
                })
        })
        .collect::<Vec<_>>();

    // Corners shared with the flat surroundings. Rounding starts one ring inside
    // them, so the promoted area does not bulge out of its rim.
    let mut rim = vec![false; source_vertices.len()];
    for (triangle, _) in triangles.iter().zip(&core).filter(|(_, core)| !**core) {
        for &index in triangle {
            rim[weld(index) as usize] = true;
        }
    }

    let mut vertices = source_vertices.to_vec();
    let mut edges = HashMap::<(u32, u32), u32>::new();
    for (&key, &sharing) in &index_edges {
        let Some(users) = edge_triangles.get(&weld_edge(key.0, key.1)) else { continue };
        // Only split an edge if it participates in the interior promoted core.
        // Edges on the outer guard-band boundary stay exactly as authored.
        if !users.iter().any(|&index| core[index]) {
            continue;
        }
        let (a, b) = key;
        let (Some(va), Some(vb)) = (
            vertices.get(a as usize).copied(),
            vertices.get(b as usize).copied(),
        ) else {
            continue;
        };
        let curve = if sharing == 2 && users.len() == 2 && users.iter().all(|&index| core[index]) {
            [a, b].iter().map(|&index| if rim[weld(index) as usize] { 0.0 } else { 0.5 }).sum()
        } else {
            0.0
        };
        let index = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
        vertices.push(promoted_midpoint(&va, &vb, curve));
        edges.insert(key, index);
    }

    let edge_mid = |a: u32, b: u32| edges.get(&edge_key(a, b)).copied();
    let mut indices = Vec::with_capacity(source_indices.len() * 2);
    for triangle in &triangles {
        let a = triangle[0];
        let b = triangle[1];
        let c = triangle[2];
        let ab = edge_mid(a, b);
        let bc = edge_mid(b, c);
        let ca = edge_mid(c, a);

        // Core triangles have all three edge midpoints and become 4 triangles.
        // The one-band guard ring is split only on the edge(s) facing the core;
        // its outside edge remains the original low-res edge exactly.
        match (ab, bc, ca) {
            (None, None, None) => indices.extend_from_slice(&[a, b, c]),
            (Some(ab), None, None) => {
                indices.extend_from_slice(&[a, ab, c, ab, b, c]);
            }
            (None, Some(bc), None) => {
                indices.extend_from_slice(&[a, b, bc, a, bc, c]);
            }
            (None, None, Some(ca)) => {
                indices.extend_from_slice(&[a, b, ca, b, c, ca]);
            }
            (Some(ab), Some(bc), None) => {
                indices.extend_from_slice(&[ab, b, bc, a, ab, bc, a, bc, c]);
            }
            (None, Some(bc), Some(ca)) => {
                indices.extend_from_slice(&[bc, c, ca, b, bc, ca, b, ca, a]);
            }
            (Some(ab), None, Some(ca)) => {
                indices.extend_from_slice(&[ca, a, ab, c, ca, ab, c, ab, b]);
            }
            (Some(ab), Some(bc), Some(ca)) => {
                indices.extend_from_slice(&[a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]);
            }
        }
    }
    (vertices, indices)
}

/// The body a model was shaped into, shared by all of its surfaces.
#[derive(Clone, Copy, Default)]
pub(in crate::cgame::player_presenter) struct BodyBake<'a> {
    /// `JiggleRemeshTuning::fingerprint`; `None` for the authored body.
    pub(in crate::cgame::player_presenter) key: Option<u64>,
    /// Breast and glute size, with the model before it was applied. New vertices
    /// sample the size shape themselves, which rounds it out.
    pub(in crate::cgame::player_presenter) size: Option<(&'a SizeField, &'a GlmModel)>,
    /// Shade for the folds the sliders made.
    pub(in crate::cgame::player_presenter) folds: Option<&'a BodyFolds>,
}

/// Promoted triangles stay within this multiple of the authored count.
const PROMOTION_BUDGET: usize = 4;
/// Units over which the wanted detail falls from full to none past the moving area.
const DETAIL_FALLOFF: f32 = 6.0;

/// Spread `weights` along the mesh so the first pass reaches past the moving
/// area and the density steps down gradually.
fn spread_detail(vertices: &[Ghoul2GpuVertex], indices: &[u32], weights: &[f32]) -> Vec<f32> {
    let mut edges = indices
        .chunks_exact(3)
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .map(|(a, b)| (a.min(b) as usize, a.max(b) as usize))
        .collect::<Vec<_>>();
    edges.sort_unstable();
    edges.dedup();
    let edges = edges
        .into_iter()
        .map(|(a, b)| {
            let length = Vec3::from_array(vertices[a].position).distance(Vec3::from_array(vertices[b].position));
            (a, b, length / DETAIL_FALLOFF)
        })
        .collect::<Vec<_>>();
    let mut detail = weights.to_vec();
    loop {
        let mut changed = false;
        for &(a, b, loss) in &edges {
            for (from, to) in [(a, b), (b, a)] {
                let reached = detail[from] - loss;
                if reached > detail[to] + 0.001 {
                    detail[to] = reached;
                    changed = true;
                }
            }
        }
        if !changed {
            return detail;
        }
    }
}

/// Up to two local passes where the surface jiggles or was resized. Motion
/// bindings are only interpolated, never expanded or reweighted by size.
/// The selected authored LOD also controls promotion: 2 / 1 / 0 passes.
fn promote_mesh(
    vertices: &[Ghoul2GpuVertex],
    indices: &[u32],
    lod_index: usize,
    weight: impl Fn(&Ghoul2GpuVertex) -> f32,
) -> Option<(Vec<Ghoul2GpuVertex>, Vec<u32>)> {
    // r_lodScale/r_lodbias choose this authored LOD upstream. Keep distant
    // meshes on their original topology; size and motion still apply.
    if lod_index >= 2 {
        return None;
    }
    let budget = indices.len().saturating_mul(PROMOTION_BUDGET);
    // Dense or widely selected surfaces narrow each pass to its peak.
    let split = |vertices: &[Ghoul2GpuVertex], indices: &[u32], widest: f32, weights: &[f32]| {
        std::iter::successors(Some(widest), |threshold| Some(threshold + 0.05))
            .take_while(|&threshold| threshold < 1.0)
            .map(|threshold| subdivide_weighted(vertices, indices, threshold, weights, None))
            .find(|(_, promoted)| promoted.len() <= budget)
            .filter(|(_, promoted)| promoted.len() > indices.len())
    };
    let wanted = |vertices: &[Ghoul2GpuVertex]| vertices.iter().map(&weight).collect::<Vec<_>>();
    let first = split(vertices, indices, 0.025, &spread_detail(vertices, indices, &wanted(vertices)))?;
    if lod_index == 0 {
        if let Some(second) = split(&first.0, &first.1, 0.39, &wanted(&first.0)) {
            return Some(second);
        }
    }
    Some(first)
}

/// Longest edge that still shows the glute crease, by authored LOD.
const CREASE_EDGE: [f32; 2] = [0.6, 1.2];
const CREASE_PASSES: usize = 3;
/// How much `SizeField::crease_detail` asks for the fine mesh.
const CREASE_DETAIL: f32 = 0.35;

/// The crease is narrower than a stock triangle and a glute size can use up the
/// whole `PROMOTION_BUDGET`, so it gets passes of its own, half a budget more.
fn refine_crease(
    vertices: &[Ghoul2GpuVertex],
    indices: &[u32],
    lod_index: usize,
    authored_indices: usize,
    detail: impl Fn(&Ghoul2GpuVertex) -> f32,
) -> Option<(Vec<Ghoul2GpuVertex>, Vec<u32>)> {
    let longest = *CREASE_EDGE.get(lod_index)?;
    let budget = authored_indices.saturating_mul(PROMOTION_BUDGET) * 3 / 2;
    let mut refined: Option<(Vec<Ghoul2GpuVertex>, Vec<u32>)> = None;
    for _ in 0..CREASE_PASSES {
        let (vertices, indices) = refined.as_ref().map_or((vertices, indices), |(v, i)| (v.as_slice(), i.as_slice()));
        let weights = vertices.iter().map(&detail).collect::<Vec<_>>();
        let coarse = indices.chunks_exact(3).any(|t| {
            [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].into_iter().any(|(a, b)| {
                let [a, b] = [a, b].map(|index| index as usize);
                weights[a].min(weights[b]) > CREASE_DETAIL
                    && Vec3::from_array(vertices[a].position).distance(Vec3::from_array(vertices[b].position)) > longest
            })
        });
        // A triangle wider than the whole crease has no edge inside it.
        let across = refined.is_none() && weights.iter().filter(|&&weight| weight > CREASE_DETAIL).count() < 12
            && weights.iter().any(|&weight| weight > CREASE_DETAIL);
        if !coarse && !across {
            break;
        }
        let mut positions = HashMap::<[i32; 3], u32>::new();
        let welded = vertices
            .iter()
            .enumerate()
            .map(|(index, vertex)| *positions.entry(weld_key(vertex.position)).or_insert(index as u32))
            .collect::<Vec<_>>();
        let next = subdivide_weighted(vertices, indices, CREASE_DETAIL, &weights, Some(&welded));
        if next.1.len() == indices.len() || next.1.len() > budget {
            break;
        }
        refined = Some(next);
    }
    refined
}

/// Fill in how the jiggle weight changes around each moving vertex: the average
/// over its triangles, shared by copies at one position so UV seams do not show.
/// Open edges stay flat and match the neighbouring surface.
fn write_jiggle_slopes(vertices: &mut [Ghoul2GpuVertex], front_indices: &[u32]) {
    if vertices.iter().all(|vertex| vertex.jiggle_weight <= 0.0) {
        return;
    }
    let mut groups = HashMap::<[i32; 3], u32>::new();
    let group_of = vertices
        .iter()
        .map(|vertex| {
            let next = groups.len() as u32;
            *groups.entry(weld_key(vertex.position)).or_insert(next)
        })
        .collect::<Vec<_>>();
    let mut slopes = HashMap::<(u32, u32), (Vec3, f32)>::new();
    let mut edge_users = HashMap::<(u32, u32), u32>::new();
    for triangle in front_indices.chunks_exact(3) {
        let corners = [triangle[0], triangle[1], triangle[2]].map(|index| vertices[index as usize]);
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|index| group_of[index as usize]);
        for (a, b) in [(a, b), (b, c), (c, a)] {
            if a != b {
                *edge_users.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let [pa, pb, pc] = corners.map(|corner| Vec3::from_array(corner.position));
        let (ab, ac) = (pb - pa, pc - pa);
        let normal = ab.cross(ac);
        let twice_area = normal.length();
        if twice_area < 1.0e-6 {
            continue;
        }
        for (index, corner) in corners.iter().enumerate() {
            let region = corner.jiggle_region;
            // Once per region that moves this triangle.
            if corner.jiggle_weight <= 0.0
                || corners[..index].iter().any(|other| other.jiggle_region == region && other.jiggle_weight > 0.0)
            {
                continue;
            }
            let [wa, wb, wc] =
                corners.map(|other| if other.jiggle_region == region { other.jiggle_weight } else { 0.0 });
            // The weight's gradient in the triangle's plane, times twice its area.
            let slope = (ac.cross(normal) * (wb - wa) + normal.cross(ab) * (wc - wa)) / twice_area;
            for group in [a, b, c] {
                let sum = slopes.entry((group, region)).or_default();
                sum.0 += slope;
                sum.1 += twice_area;
            }
        }
    }
    let mut open = vec![false; groups.len()];
    for ((a, b), users) in edge_users {
        if users == 1 {
            open[a as usize] = true;
            open[b as usize] = true;
        }
    }
    for (vertex, &group) in vertices.iter_mut().zip(&group_of) {
        if vertex.jiggle_weight <= 0.0 || open[group as usize] {
            continue;
        }
        if let Some((slope, area)) = slopes.get(&(group, vertex.jiggle_region)) {
            vertex.set_jiggle_slope((*slope / *area).to_array());
        }
    }
}

fn gpu_size_shares(profile: &JiggleProfile, vertex: &Ghoul2GpuVertex) -> (f32, f32) {
    let count = vertex.weight_count.min(4) as usize;
    profile.size_shares((0..count).map(|i| (vertex.bone_indices[i] as usize, vertex.weights[i])))
}

fn size_displacement(field: &SizeField, profile: &JiggleProfile, vertex: &Ghoul2GpuVertex, near: &mut Vec<(f32, u32)>) -> Vec3 {
    let (breast, glute) = gpu_size_shares(profile, vertex);
    Vec3::from_array(field.displacement(vertex.position, breast, glute, near))
}

/// Resize a promoted surface. Authored vertices take the position the whole
/// model was given, so seams between surfaces stay shut; new ones sample the
/// size shape. Normals follow the denser surface, except along open edges,
/// where they match the neighbouring surface.
fn resize_promoted_mesh(
    vertices: &mut [Ghoul2GpuVertex],
    front_indices: &[u32],
    sized: &[Ghoul2GpuVertex],
    field: &SizeField,
    profile: &JiggleProfile,
) {
    let mut groups = HashMap::<[i32; 3], u32>::new();
    let group_of = vertices
        .iter()
        .map(|vertex| {
            let next = groups.len() as u32;
            *groups.entry(weld_key(vertex.position)).or_insert(next) as usize
        })
        .collect::<Vec<_>>();
    let mut near = Vec::new();
    let after = vertices
        .iter()
        .enumerate()
        .map(|(index, vertex)| match sized.get(index) {
            Some(sized) => Vec3::from_array(sized.position),
            None => Vec3::from_array(vertex.position) + size_displacement(field, profile, vertex, &mut near),
        })
        .collect::<Vec<_>>();
    let mut fans = vec![[Vec3::ZERO; 2]; groups.len()];
    let mut edge_users = HashMap::<(usize, usize), u32>::new();
    for triangle in front_indices.chunks_exact(3) {
        let corners = [triangle[0], triangle[1], triangle[2]].map(|index| index as usize);
        let fan = |points: [Vec3; 3]| (points[1] - points[0]).cross(points[2] - points[0]);
        let old = fan(corners.map(|i| Vec3::from_array(vertices[i].position)));
        let new = fan(corners.map(|i| after[i]));
        let [a, b, c] = corners.map(|i| group_of[i]);
        for group in [a, b, c] {
            fans[group][0] += old;
            fans[group][1] += new;
        }
        for (a, b) in [(a, b), (b, c), (c, a)] {
            *edge_users.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut open = vec![false; groups.len()];
    for ((a, b), users) in edge_users {
        if users == 1 {
            open[a] = true;
            open[b] = true;
        }
    }
    for (index, vertex) in vertices.iter_mut().enumerate() {
        let group = group_of[index];
        vertex.position = after[index].to_array();
        if let Some(sized) = sized.get(index).filter(|_| open[group]) {
            vertex.normal = sized.normal;
            continue;
        }
        let [old, new] = fans[group].map(Vec3::normalize_or_zero);
        if old == Vec3::ZERO || new == Vec3::ZERO {
            continue;
        }
        // GLM winding is flipped for the renderer; follow the authored side.
        let authored = Vec3::from_array(vertex.normal);
        let normal = (authored + (new - old) * if old.dot(authored) < 0.0 { -1.0 } else { 1.0 }).normalize_or_zero();
        if normal != Vec3::ZERO {
            vertex.normal = normal.to_array();
        }
    }
}

pub(in crate::cgame::player_presenter) fn build_gpu_mesh_source(
    model_qpath: &str,
    lod_index: usize,
    surface: &GlmSurface,
    two_sided: bool,
    jiggle_profile: Option<&JiggleProfile>,
    body: BodyBake<'_>,
    scalp_hair: bool,
) -> Result<Arc<Ghoul2GpuMeshSource>, String> {
    if surface.vertices.len() != surface.texcoords.len() {
        return Err(format!(
            "GLM surface {} has {} vertices but {} texcoords",
            surface.surface_index,
            surface.vertices.len(),
            surface.texcoords.len()
        ));
    }
    let gpu_vertices = |surface: &GlmSurface| {
        let mut vertices = (0..surface.vertices.len())
            .map(|index| gpu_vertex_from_glm(surface, index, jiggle_profile, lod_index))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(shape) = body.folds.and_then(|folds| folds.shape_of(lod_index, surface.surface_index)) {
            deepen(&mut vertices, shape);
        }
        Ok::<_, String>(vertices)
    };
    let cpu_indices = append_surface_indices(surface, two_sided)?;
    let front = &cpu_indices[..surface.triangles.len() * 3];
    let mut base_vertices = gpu_vertices(surface)?;
    write_jiggle_slopes(&mut base_vertices, front);

    // Same surface before the size sliders moved it, if they did.
    let unsized_surface = body.size.and_then(|(field, glm)| {
        let before = glm
            .lods
            .get(lod_index)?
            .surfaces
            .iter()
            .find(|before| before.surface_index == surface.surface_index)?;
        before
            .vertices
            .iter()
            .zip(&surface.vertices)
            .any(|(before, after)| before.position != after.position)
            .then_some((field, before))
    });
    // The same for one that did not move itself but lies next to one that did.
    if let Some((folds, before)) = body.folds.zip(body.size).and_then(|(folds, (_, glm))| {
        let surfaces = &glm.lods.get(lod_index)?.surfaces;
        Some((folds, surfaces.iter().find(|before| before.surface_index == surface.surface_index)?))
    }) {
        let (before, after) = (gpu_points(&gpu_vertices(before)?), gpu_points(&base_vertices));
        if let Some(size) = folds.size_of(lod_index, surface.surface_index, &before, &after, None) {
            deepen(&mut base_vertices, &size);
        }
    }
    let base_vertices = Arc::new(base_vertices);
    let promoted = match jiggle_profile {
        Some(profile)
            if unsized_surface.is_some()
                || profile.gpu_supported() && profile.affects_surface(lod_index, surface.surface_index) =>
        {
            let detail = profile.remesh_detail(lod_index, surface.surface_index);
            if let Some((field, before)) = unsized_surface {
                let source = gpu_vertices(before)?;
                let near = std::cell::RefCell::new(Vec::new());
                let moved = |vertex: &Ghoul2GpuVertex| {
                    size_displacement(field, profile, vertex, &mut near.borrow_mut()).length()
                };
                let peak = source.iter().map(moved).fold(0.0f32, f32::max).max(0.05);
                let promoted = promote_mesh(&source, front, lod_index, |vertex| detail(vertex).max(moved(vertex) / peak));
                let (vertices, indices) = promoted.as_ref()
                    .map_or((source.as_slice(), front), |(v, i)| (v.as_slice(), i.as_slice()));
                let crease = refine_crease(vertices, indices, lod_index, front.len(), |vertex| {
                    field.crease_detail(vertex.position, gpu_size_shares(profile, vertex).1, &mut near.borrow_mut())
                });
                crease.or(promoted).map(|(mut vertices, indices)| {
                    let before = gpu_points(&vertices);
                    resize_promoted_mesh(&mut vertices, &indices, &base_vertices, field, profile);
                    if let Some(size) = body.folds.and_then(|folds| {
                        folds.size_of(lod_index, surface.surface_index, &before, &gpu_points(&vertices), Some(&indices))
                    }) {
                        deepen(&mut vertices, &size);
                    }
                    (vertices, indices)
                })
            } else {
                promote_mesh(&base_vertices, front, lod_index, detail)
            }
        }
        _ => None,
    };
    let sized = unsized_surface.is_some() && promoted.is_some();
    // Append mirrored triangles after promotion for the rare two-sided
    // material, so both windings share the new vertices.
    let promoted = promoted.map(|(mut vertices, mut indices)| {
        write_jiggle_slopes(&mut vertices, &indices);
        if two_sided {
            for base in (0..indices.len()).step_by(3) {
                indices.extend_from_slice(&[indices[base], indices[base + 2], indices[base + 1]]);
            }
        }
        // These live with the model asset for its whole residency.
        indices.shrink_to_fit();
        (vertices, indices)
    });

    let qpath = model_qpath.replace('\\', "/").to_ascii_lowercase();
    // The renderer keeps meshes by key: an updated download needs a new one.
    let download = jka_assets::downloaded::serial(&qpath)
        .map_or_else(String::new, |serial| format!("#download{serial}"));
    let base_key = format!(
        "{qpath}#lod{}#surface{}{}{download}",
        lod_index,
        surface.surface_index,
        if two_sided { "#twosided" } else { "" },
    );
    let base_key = if scalp_hair { format!("{base_key}#hair_scalp_v1") } else { base_key };
    let base_key = MeshKey::new(match body.key {
        Some(body) => format!("{base_key}#body_v2_{body:016x}"),
        None => base_key,
    });
    let cpu_indices = Arc::new(cpu_indices);
    let (key, vertices, indices) = match promoted {
        Some((vertices, indices)) => (
            MeshKey::new(format!("{base_key}#promoted_v5")),
            Arc::new(vertices),
            Arc::new(indices),
        ),
        None => (base_key.clone(), Arc::clone(&base_vertices), Arc::clone(&cpu_indices)),
    };
    Ok(Arc::new(Ghoul2GpuMeshSource {
        ao_groups: std::sync::OnceLock::new(),
        base_key,
        base_vertices,
        cpu_indices,
        key,
        vertices,
        indices,
        sized,
    }))
}

pub(in crate::cgame::player_presenter) fn build_lod_gpu_meshes(
    model_qpath: &str,
    glm: &GlmModel,
    surface_index: usize,
    two_sided: bool,
    jiggle_profile: Option<&JiggleProfile>,
    body: BodyBake<'_>,
    scalp_hair: bool,
) -> Result<Vec<Option<Arc<Ghoul2GpuMeshSource>>>, String> {
    glm.lods
        .iter()
        .enumerate()
        .map(|(lod_index, lod)| {
            lod.surfaces
                .iter()
                .find(|surface| surface.surface_index == surface_index)
                .map(|surface| {
                    build_gpu_mesh_source(
                        model_qpath,
                        lod_index,
                        surface,
                        two_sided,
                        jiggle_profile,
                        body,
                        scalp_hair,
                    )
                })
                .transpose()
        })
        .collect()
}

pub(in crate::cgame::player_presenter) fn gpu_bones_from_pose(
    pose: &[Matrix3x4],
) -> Arc<Vec<Ghoul2GpuBone>> {
    Arc::new(
        pose.iter()
            .map(|matrix| Ghoul2GpuBone {
                row0: matrix[0],
                row1: matrix[1],
                row2: matrix[2],
            })
            .collect(),
    )
}

/// `gpu_bones_from_pose` plus thermal vision's heat sources. AvP (1999)
/// Predator heat vision (hmodel.c `FindHeatSource_Recursion`) colours a
/// creature by each vertex's distance to the nearest section flagged
/// `section_flag_heatsource`: the chest and the head. Their posed model-space
/// pivots ride after the skeleton as one extra matrix (row0 = thoracic, row1 =
/// cranium) for the Ghoul2 prepass. Returns that matrix's index, or 0 when the
/// skeleton has neither bone (no heat source: not drawn as a warm body).
pub(in crate::cgame::player_presenter) fn gpu_bones_with_heat_sources(
    pose: &[Matrix3x4],
    gla: &jka_assets::ghoul2::GlaAnimation,
) -> (Arc<Vec<Ghoul2GpuBone>>, u32) {
    // A bone's pivot is its base-pose origin carried through its skinning matrix.
    let pivot = |name: &str| -> Option<[f32; 4]> {
        let index = jka_assets::ghoul2::Ghoul2Animator::bone_index(gla, name)?;
        let matrix = pose.get(index)?;
        let base = &gla.skeleton.get(index)?.base_pose;
        let origin = [base[0][3], base[1][3], base[2][3], 1.0];
        let row = |r: [f32; 4]| r[0] * origin[0] + r[1] * origin[1] + r[2] * origin[2] + r[3];
        Some([row(matrix[0]), row(matrix[1]), row(matrix[2]), 0.0])
    };
    let mut bones = gpu_bones_from_pose(pose);
    let (chest, head) = (pivot("thoracic"), pivot("cranium"));
    let Some(first) = chest.or(head) else {
        return (bones, 0);
    };
    let index = u32::try_from(bones.len()).unwrap_or(0);
    Arc::make_mut(&mut bones).push(Ghoul2GpuBone {
        row0: first,
        row1: head.unwrap_or(first),
        row2: first,
    });
    (bones, index)
}

/// Marker carried by errors that only mean "still loading". Presentation code
/// treats it as "skip this frame", never as a failure to report.
pub(in crate::cgame::player_presenter) const ASSET_PENDING: &str = "asset loading";

pub(in crate::cgame::player_presenter) fn is_asset_pending(error: &str) -> bool {
    error.contains(ASSET_PENDING)
}

pub(in crate::cgame::player_presenter) fn sibling_default_skin_qpath(
    model_qpath: &str,
) -> Option<String> {
    let normalized = model_qpath.replace('\\', "/");
    let slash = normalized.rfind('/')?;
    Some(format!("{}model_default.skin", &normalized[..=slash]))
}

pub(in crate::cgame::player_presenter) fn static_model_key(
    model_qpath: &str,
    custom_skin: Option<&str>,
    preview_fallback: bool,
) -> String {
    format!(
        "{}|{}|preview_fallback={}",
        model_qpath,
        custom_skin.unwrap_or(""),
        u8::from(preview_fallback),
    )
    .to_ascii_lowercase()
}

#[cfg(test)]
mod promotion_tests {
    use super::*;

    fn grid(size: usize) -> (Vec<Ghoul2GpuVertex>, Vec<u32>) {
        let vertices = (0..size * size)
            .map(|i| {
                let (x, z) = ((i % size) as f32, (i / size) as f32);
                let mut vertex: Ghoul2GpuVertex = bytemuck::Zeroable::zeroed();
                vertex.position = [x, 0.0, z];
                vertex.normal = [0.0, -1.0, 0.0];
                vertex.weights[0] = 1.0;
                vertex.weight_count = 1;
                vertex.jiggle_region = u32::MAX;
                vertex
            })
            .collect();
        let mut indices = Vec::new();
        for z in 0..size - 1 {
            for x in 0..size - 1 {
                let i = (z * size + x) as u32;
                let up = i + size as u32;
                indices.extend_from_slice(&[i, i + 1, up, i + 1, up + 1, up]);
            }
        }
        (vertices, indices)
    }

    #[test]
    fn promotion_keeps_authored_vertices_open_edges_and_the_budget() {
        let (vertices, indices) = grid(9);
        let everywhere = promote_mesh(&vertices, &indices, 0, |_| 1.0);
        let middle = |v: &Ghoul2GpuVertex| 1.0 - ((v.position[0] - 4.0).hypot(v.position[2] - 4.0) / 3.0).min(1.0);
        let local = promote_mesh(&vertices, &indices, 0, middle).unwrap();
        assert!(everywhere.is_none_or(|(_, promoted)| promoted.len() <= indices.len() * PROMOTION_BUDGET));
        assert!(local.1.len() > indices.len() && local.1.len() <= indices.len() * PROMOTION_BUDGET);
        for (before, after) in vertices.iter().zip(&local.0) {
            assert_eq!(before.position, after.position);
        }
        let border = |p: [f32; 3]| [p[0], p[2]].iter().any(|&v| v == 0.0 || v == 8.0);
        assert!(local.0[vertices.len()..].iter().all(|v| !border(v.position)));
        assert!(promote_mesh(&vertices, &indices, 2, middle).is_none());
        assert!(promote_mesh(&vertices, &indices, 0, |_| 0.0).is_none());
    }

    #[test]
    fn the_crease_is_refined_across_a_uv_seam() {
        // The grid cut in two at x = 4, as stock skins are along the spine.
        let (mut vertices, mut indices) = grid(9);
        let mut copies = HashMap::<u32, u32>::new();
        for triangle in indices.chunks_exact_mut(3) {
            if triangle.iter().any(|&i| vertices[i as usize].position[0] > 4.0) {
                for index in triangle.iter_mut().filter(|index| **index % 9 == 4 && **index < 81) {
                    *index = *copies.entry(*index).or_insert_with(|| {
                        vertices.push(vertices[*index as usize]);
                        vertices.len() as u32 - 1
                    });
                }
            }
        }
        let crease = |v: &Ghoul2GpuVertex| {
            (1.0 - ((v.position[0] - 4.0) / 2.5).powi(2)).max(0.0) * (1.0 - ((v.position[2] - 4.0) / 3.5).powi(2)).max(0.0)
        };
        let (refined, triangles) = refine_crease(&vertices, &indices, 0, indices.len(), crease).unwrap();
        assert!(triangles.len() <= indices.len() * PROMOTION_BUDGET * 3 / 2);
        let on_seam = |side: f32| {
            let mut heights = triangles.chunks_exact(3)
                .filter(|t| t.iter().any(|&i| (refined[i as usize].position[0] - 4.0) * side > 0.01))
                .flatten()
                .map(|&i| refined[i as usize].position)
                .filter(|p| p[0] == 4.0)
                .map(|p| (p[2] * 1024.0) as i32)
                .collect::<Vec<_>>();
            heights.sort_unstable();
            heights.dedup();
            heights
        };
        assert!(on_seam(1.0).len() > 9);
        assert_eq!(on_seam(-1.0), on_seam(1.0));
        assert!(refine_crease(&vertices, &indices, 2, indices.len(), crease).is_none());
    }

    #[test]
    fn fold_and_slope_share_a_word() {
        let mut vertex = grid(2).0[0];
        vertex.set_fold(0.5);
        vertex.set_jiggle_slope([0.25, -1.0, 0.5]);
        assert!((vertex.fold() - 0.5).abs() < 0.02);
        vertex.set_fold(1.0);
        assert_eq!(vertex.fold(), 1.0);
        let slope = vertex.unpacked_jiggle_slope();
        assert!(slope.iter().zip([0.25, -1.0, 0.5]).all(|(a, b)| (a - b).abs() < 0.003), "{slope:?}");
    }

    #[test]
    fn jiggle_slope_tilts_the_normal_like_the_moved_surface() {
        let (mut vertices, indices) = grid(9);
        for vertex in &mut vertices {
            vertex.jiggle_region = 0;
            vertex.jiggle_weight = 0.1 + 0.05 * vertex.position[0];
        }
        write_jiggle_slopes(&mut vertices, &indices);
        let slope = vertices[40].unpacked_jiggle_slope();
        assert!((slope[0] - 0.05).abs() < 0.002 && slope[1].abs() < 0.002 && slope[2].abs() < 0.002);
        assert_eq!(vertices[0].jiggle_slope, 0); // open edge
        // Moving along -Y by 2 * weight turns the plane y = 0 into y = -2w(x).
        let tilted = Ghoul2GpuVertex::jiggle_tilt([0.0, -1.0, 0.0], [0.0, -2.0, 0.0], slope);
        let expected = Vec3::new(-0.1, -1.0, 0.0).normalize();
        assert!(Vec3::from_array(tilted).distance(expected) < 0.005, "{tilted:?}");
    }
}

/// From the knee down. JKA and JK2 use the anatomical names, imported skeletons plain ones.
fn is_lower_leg_bone(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["tibia", "calf", "shin", "talus", "tarsal", "foot", "toe"].iter().any(|part| name.contains(part))
}

/// Approximate one skinned triangle by its strongest *combined* skinning
/// bone. Use the same residual final weight as Ghoul2 skinning. Assign once,
/// not once per influencing bone: overlapping duplicate casters would compound AO.
fn ao_triangle_bone(vertices: [&Ghoul2GpuVertex; 3]) -> Option<u32> {
    let mut totals = [(0u32, 0.0f32); 12];
    let mut used = 0usize;
    for v in vertices {
        let count = v.weight_count as usize;
        if !(1..=4).contains(&count) { return None; }
        let mut sum = 0.0f32;
        for i in 0..count {
            let w = if i + 1 == count { 1.0 - sum } else {
                sum += v.weights[i]; v.weights[i]
            };
            if !w.is_finite() || w < -1e-5 { return None; }
            if w <= 0.0 { continue; }
            let bone = v.bone_indices[i];
            if let Some(entry) = totals[..used].iter_mut().find(|entry| entry.0 == bone) {
                entry.1 += w;
            } else {
                totals[used] = (bone, w);
                used += 1;
            }
        }
    }
    // Stable tie-break independent of triangle winding or vertex order.
    totals[..used].iter().max_by(|a, b| {
        a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0))
    }).map(|entry| entry.0)
}

#[cfg(test)]
mod ao_group_tests {
    use super::*;

    fn vertex(bones: [u32; 4], weights: [f32; 4], count: u32) -> Ghoul2GpuVertex {
        let mut v: Ghoul2GpuVertex = bytemuck::Zeroable::zeroed();
        v.bone_indices = bones;
        v.weights = weights;
        v.weight_count = count;
        v
    }

    #[test]
    fn blended_triangle_uses_combined_residual_weights() {
        let a = vertex([1, 2, 0, 0], [0.6, 0.0, 0.0, 0.0], 2);
        let b = vertex([1, 2, 0, 0], [0.2, 0.0, 0.0, 0.0], 2);
        let c = vertex([3, 2, 0, 0], [0.6, 0.0, 0.0, 0.0], 2);
        assert_eq!(ao_triangle_bone([&a, &b, &c]), Some(2));
        assert_eq!(ao_triangle_bone([&c, &b, &a]), Some(2));
        assert_eq!(ao_triangle_bone([&a, &a, &a]), Some(1));
    }
}

impl Ghoul2GpuMeshSource {
    pub(in crate::cgame::player_presenter) fn ao_groups(&self, gla: &jka_assets::ghoul2::GlaAnimation) -> &Arc<Vec<crate::renderer::GlmAoGroup>> {
        self.ao_groups.get_or_init(|| {
            use std::collections::{BTreeMap, HashSet};
            let mut groups = BTreeMap::<u32, Vec<[[f32; 3]; 3]>>::new();
            let mut seen = HashSet::new();
            // cpu_indices can contain reverse-winding duplicates for two-sided materials.
            for t in self.cpu_indices.chunks_exact(3) {
                let [a,b,c] = [t[0] as usize,t[1] as usize,t[2] as usize];
                let (Some(va), Some(vb), Some(vc)) = (
                    self.base_vertices.get(a), self.base_vertices.get(b), self.base_vertices.get(c)
                ) else { continue; };
                let mut key = [a,b,c]; key.sort_unstable();
                if !seen.insert(key) { continue; }
                // Sort the indices before summing so even floating-point ties
                // cannot choose a different owner for reversed triangles.
                let Some(bone) = ao_triangle_bone(key.map(|i| &self.base_vertices[i])) else { continue; };
                let positions = [va.position, vb.position, vc.position];
                let [p,q,r] = positions.map(Vec3::from_array);
                if !p.is_finite() || !q.is_finite() || !r.is_finite()
                    || (q-p).cross(r-p).length_squared() <= 1e-12 { continue; }
                groups.entry(bone).or_default().push(crate::renderer::outward_triangle(
                    positions, [va.normal, vb.normal, vc.normal]));
            }
            Arc::new(groups.into_iter().map(|(bone, triangles)| crate::renderer::GlmAoGroup {
                bone, triangles: Arc::new(triangles),
                lower_leg: gla.skeleton.get(bone as usize).is_some_and(|bone| is_lower_leg_bone(&bone.name)),
            }).collect())
        })
    }
}
