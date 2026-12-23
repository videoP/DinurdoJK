//! HMM boundary classification and source-mesh projection onto authored faces.
//!
//! Port of Tesseract-Sauerbraten 2840c2bb src_sauerract/renderer/hmm.cpp:
//! boundarypoint/boundarykey, classifyboundary, registerboundaries,
//! triangulate, clipvertex/clipedge, projectedkey, barycentric,
//! invertibleuv, tilesurface/tileposition, classifytile, seamtransition,
//! canonicaledge and generateframes (normals only: the JKA world vertex has
//! no tangent attribute), plus the instance formulas of shared.cfg
//! hmmvertexdecl (hmmposition, hmmtexcoord, hmmnormalframe).
//!
//! JKA streaming-backend adaptations:
//! - Coordinates are DinurdoJK render space (a proper rotation of JKA space)
//!   and triangles use the renderer's [0, 2, 1] BSP winding. Emitted faces
//!   keep the source face's UV orientation exactly as upstream's swap rule.
//! - Complete tiles that upstream draws as GPU instances are recorded here and
//!   expanded by the caller with the instance shader's formulas.
//! - Upstream's per-region limits apply per BSP surface (the streamed unit).
//! - `hmmglobalscale` is applied to the stored full positions (latched at map
//!   load) instead of in the vertex shader; frames use unscaled relief, as the
//!   upstream bake does. The renderer's fade pass applies `hmmfade`.

use super::cache::SourceEntry;
use super::source::{Uv, UvNode, clipping_candidates, uvarea};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub(super) const SEAM_EDGES: u16 = 7;
pub(super) const INVALID_PROJECTION: u16 = 1 << 6;
const POLICY_SHIFT: u32 = 7;
const REGION_VERTEX_LIMIT: usize = 1 << 20;
const REGION_INDEX_LIMIT: usize = 3 << 20;
const TRIANGLE_VISIT_LIMIT: u64 = 1 << 23;
const REGION_INSTANCE_LIMIT: u64 = 1 << 20;

#[derive(Clone, Copy)]
pub struct Corner {
    pub pos: Vec3,
    pub normal: Vec3,
    pub uv: Uv,
}

#[derive(Clone)]
pub struct HmmBatch {
    pub triangles: Vec<[Corner; 3]>,
    pub source: Arc<SourceEntry>,
    pub scale: f32,
    pub bias: f32,
    pub instanceable: bool,
    pub edges: Vec<u16>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Policy {
    Continuous = 0,
    Attenuate = 1,
    Vanilla = 2,
    Region = 3,
}

type BoundaryPoint = [i64; 3];

fn boundary_point(p: Vec3) -> BoundaryPoint {
    std::array::from_fn(|k| (f64::from(p[k]) * 4096.0 + 0.5).floor() as i64)
}

fn boundary_key(a: Vec3, b: Vec3) -> [BoundaryPoint; 2] {
    let (a, b) = (boundary_point(a), boundary_point(b));
    if b < a { [b, a] } else { [a, b] }
}

#[derive(Clone, Copy)]
struct Incident {
    source: u64,
    uv: [Uv; 2],
    normal: [Vec3; 2],
    plane: Vec3,
    scale: f32,
    bias: f32,
    reversed: bool,
}

#[derive(Clone, Copy)]
struct BoundaryInfo {
    incidents: [Option<Incident>; 2],
    count: u32,
    hmm_count: u32,
    policy: Policy,
}

impl Default for BoundaryInfo {
    fn default() -> Self {
        Self { incidents: [None; 2], count: 0, hmm_count: 0, policy: Policy::Attenuate }
    }
}

fn same_normal(a: Vec3, b: Vec3) -> bool {
    a.to_array().map(f32::to_bits) == b.to_array().map(f32::to_bits)
}

fn classify_boundary(edge: &BoundaryInfo) -> Policy {
    // Upstream: a region's exposed edge must meet the authored mesh. With the
    // whole map registered at once, count 1 is an open world edge.
    if edge.count == 1 {
        return Policy::Region;
    }
    if edge.hmm_count != edge.count {
        return Policy::Vanilla;
    }
    if edge.count != 2 {
        return Policy::Attenuate;
    }
    let (Some(a), Some(b)) = (edge.incidents[0], edge.incidents[1]) else { return Policy::Attenuate };
    if a.reversed == b.reversed
        || a.source != b.source
        || a.scale != b.scale
        || a.bias != b.bias
        || !same_normal(a.normal[0], b.normal[0])
        || !same_normal(a.normal[1], b.normal[1])
        || a.plane.dot(b.plane) < 0.5
    {
        return Policy::Attenuate;
    }
    // Preserve the authored angle correction when the shared direction is stable on both faces.
    for k in 0..2 {
        let normal = a.normal[k];
        if normal.dot(a.plane) < 0.25 || normal.dot(b.plane) < 0.25 {
            return Policy::Attenuate;
        }
    }
    for k in 0..2 {
        let phase = f64::from(a.uv[0][k]) - f64::from(b.uv[0][k]);
        if phase != phase.round() || phase != f64::from(a.uv[1][k]) - f64::from(b.uv[1][k]) {
            return Policy::Attenuate;
        }
    }
    Policy::Continuous
}

/// Upstream `invertibleuv`.
fn invertible_uv(uv: &[Uv; 3]) -> bool {
    if uv.iter().any(|uv| !uv[0].is_finite() || !uv[1].is_finite() || uv[0].abs() > (1 << 20) as f32 || uv[1].abs() > (1 << 20) as f32) {
        return false;
    }
    let distance = |a: Uv, b: Uv| (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]);
    let span = distance(uv[0], uv[1]).max(distance(uv[1], uv[2]).max(distance(uv[2], uv[0])));
    uvarea(uv[0], uv[1], uv[2]).abs() > 1e-10_f64.max(f64::from(span) * 1e-7)
}

/// Upstream `registerboundaries` over every drawn world batch. `others` are
/// positions of non-HMM batches; they only count edges. Returns the number of
/// HMM edges classified for seam correction.
/// The HMM side of one registered triangle: source id, scale, bias and corners.
type HmmIncident<'a> = (u64, f32, f32, &'a [Corner; 3]);

fn register_triangle(
    boundaries: &mut HashMap<[BoundaryPoint; 2], BoundaryInfo>,
    positions: [Vec3; 3],
    hmm: Option<(HmmIncident<'_>, &mut u16)>,
) {
    let mut normal = (positions[1] - positions[0]).cross(positions[2] - positions[0]);
    let valid = normal.length_squared() > 1e-20;
    let mut active = None;
    if let Some((incident, flags)) = hmm {
        let triangle = incident.3;
        let uv = [triangle[0].uv, triangle[1].uv, triangle[2].uv];
        if valid && invertible_uv(&uv) {
            active = Some(incident);
        } else {
            *flags = INVALID_PROJECTION;
        }
    }
    if !valid {
        return;
    }
    normal /= normal.length();
    for k in 0..3 {
        let next = (k + 1) % 3;
        let (a, b) = (positions[k], positions[next]);
        let key = boundary_key(a, b);
        if key[0] == key[1] {
            continue;
        }
        let edge = boundaries.entry(key).or_default();
        if let Some((source, scale, bias, triangle)) = active {
            edge.hmm_count += 1;
            let reversed = boundary_point(b) < boundary_point(a);
            let (first, second) = if reversed { (next, k) } else { (k, next) };
            if edge.count < 2 {
                edge.incidents[edge.count as usize] = Some(Incident {
                    source,
                    uv: [triangle[first].uv, triangle[second].uv],
                    normal: [triangle[first].normal, triangle[second].normal],
                    plane: normal,
                    scale,
                    bias,
                    reversed,
                });
            }
        }
        edge.count += 1;
    }
}

pub fn register_boundaries(batches: &mut [HmmBatch], others: &[Vec<[Vec3; 3]>]) -> usize {
    let mut boundaries = HashMap::<[BoundaryPoint; 2], BoundaryInfo>::new();
    for batch in batches.iter_mut() {
        let mut edges = vec![0_u16; batch.triangles.len()];
        let (source, scale, bias) = (batch.source.id, batch.scale, batch.bias);
        for (triangle, flags) in batch.triangles.iter().zip(&mut edges) {
            let positions = [triangle[0].pos, triangle[1].pos, triangle[2].pos];
            register_triangle(&mut boundaries, positions, Some(((source, scale, bias, triangle), flags)));
        }
        batch.edges = edges;
    }
    for positions in others.iter().flatten() {
        register_triangle(&mut boundaries, *positions, None);
    }

    let mut corners = HashSet::<BoundaryPoint>::new();
    let mut seams = 0;
    for (key, edge) in &mut boundaries {
        if edge.hmm_count == 0 && edge.count != 1 {
            continue;
        }
        edge.policy = classify_boundary(edge);
        if edge.policy == Policy::Continuous {
            continue;
        }
        corners.insert(key[0]);
        corners.insert(key[1]);
        if edge.hmm_count != 0 {
            seams += 1;
        }
    }

    for batch in batches.iter_mut() {
        for (triangle, flags) in batch.triangles.iter().zip(&mut batch.edges) {
            if *flags & INVALID_PROJECTION != 0 {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (triangle[k].pos, triangle[(k + 1) % 3].pos);
                let policy = boundaries.get(&boundary_key(a, b)).map_or(Policy::Attenuate, |edge| edge.policy);
                *flags |= (policy as u16) << (POLICY_SHIFT + 2 * k as u32);
                if policy != Policy::Continuous {
                    *flags |= 1 << k;
                }
                if corners.contains(&boundary_point(a)) {
                    *flags |= 1 << (k + 3);
                }
            }
        }
    }
    seams
}

#[derive(Clone, Copy)]
struct ClipVertex {
    uv: Uv,
    height: f32,
    source: u32,
    edges: u8,
    source_edges: u8,
}

impl ClipVertex {
    fn new(uv: Uv, height: f32) -> Self {
        Self { uv, height, source: u32::MAX, edges: 0, source_edges: 0 }
    }
}

/// Upstream `clipedge`, including source-edge recovery.
fn clip_edge(polygon: &mut Vec<ClipVertex>, output: &mut Vec<ClipVertex>, a: Uv, b: Uv, winding: f32, edge: u8, source: &[ClipVertex; 3]) {
    output.clear();
    let winding = f64::from(winding);
    let mut previous = *polygon.last().expect("non-empty polygon");
    let mut previous_side = uvarea(a, b, previous.uv) * winding;
    for &current in polygon.iter() {
        let mut current = current;
        let current_side = uvarea(a, b, current.uv) * winding;
        if (previous_side < 0.0 && current_side > 0.0) || (previous_side > 0.0 && current_side < 0.0) {
            let shared = previous.source_edges & current.source_edges;
            let (mut start, mut end) = (previous, current);
            let (mut ds, mut de) = (previous_side, current_side);
            // Recover the original source mesh segment even when an earlier plane shortened it.
            if let Some(k) = (0..3).find(|k| shared & (1 << k) != 0) {
                start = source[k];
                end = source[(k + 1) % 3];
                ds = uvarea(a, b, start.uv) * winding;
                de = uvarea(a, b, end.uv) * winding;
                if ds == de {
                    start = previous;
                    end = current;
                    ds = previous_side;
                    de = current_side;
                }
            }
            if end.uv[0] < start.uv[0] || (end.uv[0] == start.uv[0] && end.uv[1] < start.uv[1]) {
                std::mem::swap(&mut start, &mut end);
                std::mem::swap(&mut ds, &mut de);
            }
            let t = (ds / (ds - de)).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| (f64::from(a) + (f64::from(b) - f64::from(a)) * t) as f32;
            output.push(ClipVertex {
                uv: [mix(start.uv[0], end.uv[0]), mix(start.uv[1], end.uv[1])],
                height: mix(start.height, end.height),
                source: u32::MAX,
                edges: (previous.edges & current.edges) | edge,
                source_edges: shared,
            });
        }
        if current_side >= 0.0 {
            if current_side == 0.0 {
                current.edges |= edge;
            }
            output.push(current);
        }
        previous = current;
        previous_side = current_side;
    }
    std::mem::swap(polygon, output);
}

fn barycentric(point: Uv, triangle: &[Uv; 3], area: f64) -> Vec3 {
    Vec3::new(
        (uvarea(triangle[1], triangle[2], point) / area) as f32,
        (uvarea(triangle[2], triangle[0], point) / area) as f32,
        (uvarea(triangle[0], triangle[1], point) / area) as f32,
    )
}

/// Clip a regular height-field cell to an authored triangle. World-space
/// overlays use XZ as the projection plane and recover the original surface
/// attributes with the same winding and barycentric convention as HMM.
#[derive(Default)]
pub struct CellClipper {
    polygon: Vec<ClipVertex>,
    scratch: Vec<ClipVertex>,
}

impl CellClipper {
    pub fn project(
        &mut self, triangle: [Uv; 3], min: Uv, max: Uv,
        mut emit: impl FnMut(Uv, Vec3),
    ) {
        let area = uvarea(triangle[0], triangle[1], triangle[2]);
        if area.abs() < 1e-8 { return; }
        let mut corners = [min, [max[0], min[1]], max, [min[0], max[1]]];
        if area < 0.0 { corners.reverse(); }
        self.polygon.clear();
        // Grid edges have no HMM source-edge tags to recover.
        self.polygon.extend(corners.map(|p| ClipVertex::new(p, 0.0)));
        let source = triangle.map(|p| ClipVertex::new(p, 0.0));
        for k in 0..3 {
            clip_edge(&mut self.polygon, &mut self.scratch, triangle[k], triangle[(k + 1) % 3],
                area.signum() as f32, 1 << k, &source);
            if self.polygon.len() < 3 { return; }
        }
        for v in &self.polygon {
            emit(v.uv, barycentric(v.uv, &triangle, area));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Coverage {
    Outside,
    Partial,
    Interior,
}

/// Upstream `classifytile`.
fn classify_tile(uv: &[Uv; 3], winding: f32, bounds: &UvNode) -> Coverage {
    for k in 0..2 {
        if uv[0][k].max(uv[1][k].max(uv[2][k])) <= bounds.lo[k] || uv[0][k].min(uv[1][k].min(uv[2][k])) >= bounds.hi[k] {
            return Coverage::Outside;
        }
    }
    let mut interior = true;
    let winding64 = f64::from(winding);
    for k in 0..3 {
        // A signed edge reaches its extrema at opposite corners of the mesh bounds.
        let (a, b) = (uv[k], uv[(k + 1) % 3]);
        let positive_x = -(b[1] - a[1]) * winding >= 0.0;
        let positive_y = (b[0] - a[0]) * winding >= 0.0;
        let closest = [if positive_x { bounds.lo[0] } else { bounds.hi[0] }, if positive_y { bounds.lo[1] } else { bounds.hi[1] }];
        let furthest = [if positive_x { bounds.hi[0] } else { bounds.lo[0] }, if positive_y { bounds.hi[1] } else { bounds.lo[1] }];
        if uvarea(a, b, furthest) * winding64 <= 0.0 {
            return Coverage::Outside;
        }
        interior &= uvarea(a, b, closest) * winding64 > 0.0;
    }
    if interior { Coverage::Interior } else { Coverage::Partial }
}

/// Upstream `seamtransition`.
struct SeamTransition {
    lengths: [f32; 3],
    altitudes: [f32; 3],
    width: f32,
    edges: u8,
    corners: u8,
}

impl SeamTransition {
    fn new(source: &[Corner; 3], normal: Vec3, flags: u16, width: f32) -> Self {
        let mut transition = Self {
            lengths: [0.0; 3],
            altitudes: [0.0; 3],
            width,
            edges: (flags & SEAM_EDGES) as u8,
            corners: ((flags >> 3) & SEAM_EDGES) as u8,
        };
        if transition.edges == 0 && transition.corners == 0 {
            return transition;
        }
        let area = normal.length();
        for k in 0..3 {
            transition.lengths[k] = source[(k + 1) % 3].pos.distance(source[(k + 2) % 3].pos);
            transition.altitudes[k] = area / transition.lengths[k];
        }
        transition
    }

    fn ramp(&self, amount: f32, length: f32) -> f32 {
        if amount <= 0.0 {
            return 0.0;
        }
        if self.width <= 0.0 {
            return 1.0;
        }
        let t = (amount * 2.0_f32.max(length / self.width)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn weight(&self, weights: Vec3) -> f32 {
        let mut result = 1.0_f32;
        for k in 0..3 {
            let (j, l) = ((k + 1) % 3, (k + 2) % 3);
            let sum = weights[j] + weights[l];
            if sum <= 0.0 {
                if self.corners & (1 << k) != 0 {
                    return 0.0;
                }
                continue;
            }
            if self.corners & (1 << k) != 0 || self.edges & (1 << j) != 0 {
                let (a, b) = (weights[j].max(0.0), weights[l].max(0.0));
                let mix = a / (a + b);
                let length = self.lengths[j] + (self.lengths[l] - self.lengths[j]) * mix;
                if self.corners & (1 << k) != 0 {
                    result = result.min(self.ramp(sum, length));
                }
                if self.edges & (1 << j) != 0 {
                    // Use perpendicular width in the strip and the same corner ramp along neighboring edges.
                    let span = length + (self.altitudes[k] - length) * (4.0 * mix * (1.0 - mix));
                    result = result.min(self.ramp(weights[k], span));
                }
            }
        }
        result
    }
}

/// Upstream `canonicaledge`: evaluate an authored-edge point from the edge's
/// canonical endpoint so both faces produce bit-identical positions.
fn canonical_edge(clipped: &ClipVertex, uv: &[Uv; 3], source: &[Corner; 3], weights: &mut Vec3, position: &mut Vec3) {
    for k in 0..3 {
        if clipped.edges & (1 << k) == 0 {
            continue;
        }
        let (mut a, mut b) = (k, (k + 1) % 3);
        if boundary_point(source[b].pos) < boundary_point(source[a].pos) {
            std::mem::swap(&mut a, &mut b);
        }
        let edge = [uv[b][0] - uv[a][0], uv[b][1] - uv[a][1]];
        let axis = if edge[0].abs() >= edge[1].abs() { 0 } else { 1 };
        let mut t = ((f64::from(clipped.uv[axis]) - f64::from(uv[a][axis])) / (f64::from(uv[b][axis]) - f64::from(uv[a][axis])))
            as f32;
        t = t.clamp(0.0, 1.0);
        if clipped.edges & (1 << ((k + 2) % 3)) != 0 {
            t = if a == k { 0.0 } else { 1.0 };
        }
        if clipped.edges & (1 << ((k + 1) % 3)) != 0 {
            t = if a == k { 1.0 } else { 0.0 };
        }
        *weights = Vec3::ZERO;
        weights[a] = 1.0 - t;
        weights[b] = t;
        *position = if t == 1.0 { source[b].pos } else { lerp(source[a].pos, source[b].pos, t) };
        return;
    }
}

fn lerp(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    Vec3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

/// Tesseract `vec::project`: remove the component along `n`.
fn project_out(v: Vec3, n: Vec3) -> Vec3 {
    v - n * v.dot(n)
}

#[derive(Clone, Copy)]
pub struct ProjectedVertex {
    /// Source triangle within the batch, for lightmap/colour interpolation.
    pub triangle: u32,
    pub weights: [f32; 3],
    pub base: Vec3,
    /// Displaced position (relief at `hmmglobalscale` applied by the caller).
    pub displacement: Vec3,
    pub base_normal: Vec3,
    pub normal: Vec3,
    pub uv: Uv,
}

/// A complete tile upstream draws as an instance.
#[derive(Clone, Copy)]
pub struct InstanceTile {
    pub triangle: u32,
    pub origin: Vec3,
    pub tangent: Vec3,
    pub bitangent: Vec3,
    pub normal: Vec3,
    /// Absolute tile (texture coordinate) and tile relative to the face's tile base.
    pub tile: Vec2,
    pub relative: Vec2,
    pub winding: f32,
    pub relative_uv: [Uv; 3],
    pub relative_area: f64,
}

#[derive(Default)]
pub struct Projected {
    pub vertices: Vec<ProjectedVertex>,
    pub indices: Vec<u32>,
    pub instances: Vec<InstanceTile>,
    /// Source triangles kept authored (upstream fallbackindices).
    pub fallback: Vec<u32>,
    pub partial_tiles: usize,
    pub visited: usize,
    pub corrected: usize,
    pub inserted: usize,
    pub seam_triangles: usize,
    pub projected_bytes: usize,
}

type ProjectedKey = ([i64; 3], [i64; 3], [i64; 2]);

fn projected_key(position: Vec3, normal: Vec3, uv: Uv) -> ProjectedKey {
    (
        std::array::from_fn(|k| (position[k] * 4096.0 + 0.5).floor() as i64),
        std::array::from_fn(|k| (normal[k] * 1_048_576.0 + 0.5).floor() as i64),
        std::array::from_fn(|k| (uv[k] * 1_048_576.0 + 0.5).floor() as i64),
    )
}

/// Per source face state shared by every tile of that face.
struct Face<'a> {
    triangle: u32,
    source: &'a [Corner; 3],
    relative_uv: [Uv; 3],
    relative_area: f64,
    origin: Vec3,
    tangent: Vec3,
    bitangent: Vec3,
    tile_base: Uv,
    normals: [Vec3; 3],
    constant_normal: bool,
    direction: Vec3,
    plane_normal: Vec3,
    transition: SeamTransition,
}

impl Face<'_> {
    fn tile_position(&self, uv: Uv) -> Vec3 {
        self.origin + self.tangent * uv[0] + self.bitangent * uv[1]
    }
}

struct Builder {
    vertices: Vec<ProjectedVertex>,
    indices: Vec<u32>,
    map: HashMap<ProjectedKey, u32>,
    tile_vertices: Vec<(u32, u32)>,
    tile: u32,
    authored_vertices: usize,
    corrected: usize,
    inserted: usize,
}

impl Builder {
    /// Upstream `projectvertex`. None when the region vertex limit is reached.
    fn project(&mut self, face: &Face, clipped: &ClipVertex, affected: bool, scale: f32, bias: f32) -> Option<u32> {
        let cached = (clipped.source != u32::MAX).then_some(clipped.source as usize);
        if let Some(index) = cached {
            let (tile, vertex) = self.tile_vertices[index];
            if tile == self.tile {
                return Some(vertex);
            }
        }
        let sample = clipped.uv;
        let mut weights = barycentric(sample, &face.relative_uv, face.relative_area);
        let mut base = face.tile_position(sample);
        if clipped.edges != 0 {
            canonical_edge(clipped, &face.relative_uv, face.source, &mut weights, &mut base);
        }
        let mut displacement_normal = face.direction;
        if !face.constant_normal {
            displacement_normal = face.normals[0] * weights.x + face.normals[1] * weights.y + face.normals[2] * weights.z;
            if displacement_normal.length_squared() > 1e-20 {
                displacement_normal /= displacement_normal.length();
            } else {
                displacement_normal = face.plane_normal;
            }
        }
        let weight = if affected { face.transition.weight(weights) } else { 1.0 };
        let displacement = (clipped.height * scale + bias) * weight;
        let position = base + displacement_normal * displacement;
        // Authored projection: the texture coordinate is the absolute source UV.
        let uv = [face.tile_base[0] + sample[0], face.tile_base[1] + sample[1]];
        let key = projected_key(base, displacement_normal, uv);
        let found = self.map.get(&key).copied();
        if let Some(index) = found {
            let existing = &self.vertices[index as usize];
            if existing.base + existing.displacement == position && existing.base == base {
                if let Some(cached) = cached {
                    self.tile_vertices[cached] = (self.tile, index);
                }
                return Some(index);
            }
        }
        if self.authored_vertices + self.vertices.len() >= REGION_VERTEX_LIMIT {
            return None;
        }
        let index = self.vertices.len() as u32;
        if let Some(cached) = cached {
            self.tile_vertices[cached] = (self.tile, index);
        }
        self.vertices.push(ProjectedVertex {
            triangle: face.triangle,
            weights: weights.to_array(),
            base,
            displacement: position - base,
            base_normal: displacement_normal,
            normal: displacement_normal,
            uv,
        });
        if found.is_none() {
            self.map.insert(key, index);
        }
        if weight < 1.0 || clipped.edges != 0 {
            self.corrected += 1;
        }
        if clipped.source == u32::MAX {
            self.inserted += 1;
        }
        Some(index)
    }
}

/// Upstream `triangulate` for one BSP batch. Err is a whole-batch failure,
/// which (as upstream) keeps the batch authored.
pub fn triangulate(batch: &HmmBatch, seam_fade: f32) -> Result<Projected, &'static str> {
    let source = &*batch.source;
    let geometry = &source.geometry;
    if batch.triangles.is_empty() || geometry.uvnodes.is_empty() {
        return Err("no source geometry");
    }
    let original_triangles = batch.triangles.len();
    let source_indices = original_triangles * 3;
    let max_indices = REGION_INDEX_LIMIT;
    let (scale, bias) = (batch.scale, batch.bias);
    let mut instances = Vec::<InstanceTile>::new();
    let mut remaining_tiles = REGION_INSTANCE_LIMIT;
    let mut fallback = Vec::<u32>::new();
    let mut builder = Builder {
        vertices: Vec::new(),
        indices: Vec::new(),
        map: HashMap::new(),
        tile_vertices: vec![(0, 0); geometry.vertices.len()],
        tile: 0,
        authored_vertices: source_indices,
        corrected: 0,
        inserted: 0,
    };
    let mut polygon = Vec::<ClipVertex>::with_capacity(6);
    let mut scratch = Vec::<ClipVertex>::with_capacity(6);
    let mut query = Vec::<u32>::new();
    let mut polygon_indices = Vec::<u32>::with_capacity(6);
    let mut remaining_visits = TRIANGLE_VISIT_LIMIT;
    let mut applied = 0_usize;
    let (mut partial_tiles, mut visited, mut seam_triangles) = (0_usize, 0_usize, 0_usize);
    let bounds = *geometry.bounds();

    for (source_index, triangle) in batch.triangles.iter().enumerate() {
        let flags = batch.edges[source_index];
        if flags & INVALID_PROJECTION != 0 {
            fallback.push(source_index as u32);
            continue;
        }
        let source_offset = source_index * 3;
        let remaining_indices = source_indices - source_offset - 3;
        let (index_start, instance_start) = (builder.indices.len(), instances.len());
        let uv = [triangle[0].uv, triangle[1].uv, triangle[2].uv];
        let area = uvarea(uv[0], uv[1], uv[2]);
        let winding: f32 = if area < 0.0 { -1.0 } else { 1.0 };
        let ab = triangle[1].pos - triangle[0].pos;
        let ac = triangle[2].pos - triangle[0].pos;
        let normal = ab.cross(ac);
        let plane_normal = normal / normal.length();
        let normals = [triangle[0].normal, triangle[1].normal, triangle[2].normal];
        let constant_normal = same_normal(normals[0], normals[1]) && same_normal(normals[0], normals[2]);
        let direction = if normals[0].length_squared() > 1e-20 { normals[0] / normals[0].length() } else { plane_normal };
        let duv = [uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]];
        let dv = [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]];
        let tangent = (ab * dv[1] - ac * duv[1]) / area as f32;
        let bitangent = (ac * duv[0] - ab * dv[0]) / area as f32;
        let tile_base = [uv[0][0].floor(), uv[0][1].floor()];
        let relative_uv: [Uv; 3] = std::array::from_fn(|k| [uv[k][0] - tile_base[0], uv[k][1] - tile_base[1]]);
        let origin = triangle[0].pos - tangent * relative_uv[0][0] - bitangent * relative_uv[0][1];
        let relative_area = uvarea(relative_uv[0], relative_uv[1], relative_uv[2]);
        if relative_area * f64::from(winding) <= 0.0 {
            return Err("degenerate tile UV");
        }
        let face = Face {
            triangle: source_index as u32,
            source: triangle,
            relative_uv,
            relative_area,
            origin,
            tangent,
            bitangent,
            tile_base,
            normals,
            constant_normal,
            direction,
            plane_normal,
            transition: SeamTransition::new(triangle, normal, flags, seam_fade),
        };

        let mesh_center = [(bounds.lo[0] + bounds.hi[0]) * 0.5, (bounds.lo[1] + bounds.hi[1]) * 0.5];
        let half_size = [bounds.hi[0] - mesh_center[0], bounds.hi[1] - mesh_center[1]];
        let seam_reach = seam_fade + half_size[0] * tangent.length() + half_size[1] * bitangent.length();
        let mut uv_min = uv[0];
        let mut uv_max = uv[0];
        for corner in &uv[1..] {
            uv_min = [uv_min[0].min(corner[0]), uv_min[1].min(corner[1])];
            uv_max = [uv_max[0].max(corner[0]), uv_max[1].max(corner[1])];
        }
        let min_x = (f64::from(uv_min[0]) - f64::from(bounds.hi[0])).ceil() as i64;
        let max_x = (f64::from(uv_max[0]) - f64::from(bounds.lo[0])).floor() as i64;
        let min_y = (f64::from(uv_min[1]) - f64::from(bounds.hi[1])).ceil() as i64;
        let max_y = (f64::from(uv_max[1]) - f64::from(bounds.lo[1])).floor() as i64;
        let tiles = ((max_x - min_x + 1).max(0) as u64).saturating_mul((max_y - min_y + 1).max(0) as u64);
        if tiles > remaining_tiles {
            return Err("tile limit");
        }
        remaining_tiles -= tiles;

        for tile_y in min_y..=max_y {
            for tile_x in min_x..=max_x {
                let tile = [tile_x as f32, tile_y as f32];
                let local_uv: [Uv; 3] = std::array::from_fn(|k| [uv[k][0] - tile[0], uv[k][1] - tile[1]]);
                let coverage = classify_tile(&local_uv, winding, &bounds);
                if coverage == Coverage::Outside {
                    continue;
                }
                let relative_tile = [tile[0] - tile_base[0], tile[1] - tile_base[1]];
                let mut affected = false;
                if flags != 0 {
                    let center = face.tile_position([relative_tile[0] + mesh_center[0], relative_tile[1] + mesh_center[1]]);
                    for k in 0..3 {
                        let (a, b) = (triangle[k].pos, triangle[(k + 1) % 3].pos);
                        if flags & (1 << k) != 0 {
                            let edge = (b - a) / (b - a).length();
                            affected |= project_out(center - a, edge).length_squared() <= seam_reach * seam_reach;
                        }
                        if flags & (1 << (k + 3)) != 0 {
                            affected |= center.distance_squared(a) <= seam_reach * seam_reach;
                        }
                    }
                }
                // A full instance cannot straddle an authored edge. A clipped neighbor could insert
                // a vertex at its intersection with the tile perimeter and evaluate distance fade there.
                if batch.instanceable && constant_normal && !affected && coverage == Coverage::Interior {
                    if instances.len() as u64 >= REGION_INSTANCE_LIMIT {
                        return Err("instance limit");
                    }
                    instances.push(InstanceTile {
                        triangle: source_index as u32,
                        origin,
                        tangent,
                        bitangent,
                        normal: direction,
                        tile: Vec2::from(tile),
                        relative: Vec2::from(relative_tile),
                        winding,
                        relative_uv,
                        relative_area,
                    });
                    continue;
                }

                partial_tiles += 1;
                clipping_candidates(geometry, source.id, &local_uv, f64::from(winding), &mut query);
                if remaining_visits < query.len() as u64 {
                    return Err("visit limit");
                }
                remaining_visits -= query.len() as u64;
                visited += query.len();
                builder.tile += 1;
                let emit = |indices: &mut Vec<u32>, fallback: usize, a: u32, b: u32, c: u32| {
                    if indices.len() + fallback * 3 + 3 + remaining_indices > max_indices {
                        return false;
                    }
                    indices.extend([a, b, c]);
                    true
                };

                for &candidate in &query {
                    let mesh_index = (candidate >> 1) as usize * 3;
                    polygon.clear();
                    for k in 0..3 {
                        let index = geometry.indices[mesh_index + k];
                        let input = &geometry.vertices[index as usize];
                        let uv = [
                            relative_tile[0] + input.repeat[0] + input.phase[0],
                            relative_tile[1] + input.repeat[1] + input.phase[1],
                        ];
                        polygon.push(ClipVertex {
                            uv,
                            height: input.height,
                            source: index,
                            edges: 0,
                            source_edges: (1 << k) | (1 << ((k + 2) % 3)),
                        });
                    }
                    let source_triangle = [polygon[0], polygon[1], polygon[2]];
                    if candidate & 1 == 0 {
                        for k in 0..3 {
                            clip_edge(&mut polygon, &mut scratch, relative_uv[k], relative_uv[(k + 1) % 3], winding, 1 << k, &source_triangle);
                            if polygon.len() < 3 {
                                break;
                            }
                        }
                    }
                    if polygon.len() < 3 {
                        continue;
                    }

                    polygon_indices.clear();
                    for clipped in &polygon {
                        let index = builder.project(&face, clipped, affected, scale, bias).ok_or("vertex limit")?;
                        polygon_indices.push(index);
                    }

                    // A fan from a boundary vertex can skip a straight run of vertices. An interior fan
                    // preserves those subdivisions on their original source mesh or authored edge.
                    let count = polygon.len();
                    let (mut interior_fan, mut nondegenerate) = (false, false);
                    for i in 1..count - 1 {
                        let clockwise = uvarea(polygon[0].uv, polygon[i].uv, polygon[i + 1].uv) < 0.0;
                        nondegenerate |= clockwise;
                        interior_fan |= !clockwise;
                    }
                    if !nondegenerate {
                        continue;
                    }
                    let mut anchor = count;
                    if affected && seam_fade > 0.0 {
                        if let Some(i) = polygon
                            .iter()
                            .position(|v| face.transition.weight(barycentric(v.uv, &relative_uv, relative_area)) < 0.01)
                        {
                            anchor = i;
                        }
                    }
                    if interior_fan || anchor < count {
                        let mut center = [0.0_f32; 2];
                        let mut height = 0.0_f32;
                        for v in &polygon {
                            center[0] += v.uv[0];
                            center[1] += v.uv[1];
                            height += v.height;
                        }
                        center = [center[0] / count as f32, center[1] / count as f32];
                        height /= count as f32;
                        if anchor < count && !interior_fan {
                            let start = polygon[anchor];
                            let offset = [center[0] - start.uv[0], center[1] - start.uv[1]];
                            let distance = (tangent * offset[0] + bitangent * offset[1]).length();
                            interior_fan = distance > seam_fade
                                && face.transition.weight(barycentric(center, &relative_uv, relative_area)) > 0.01;
                        }
                        if interior_fan {
                            let inside = (0..count).all(|i| {
                                let j = (i + 1) % count;
                                polygon_indices[i] == polygon_indices[j] || uvarea(polygon[i].uv, polygon[j].uv, center) < 0.0
                            });
                            if inside {
                                let index = builder
                                    .project(&face, &ClipVertex::new(center, height), affected, scale, bias)
                                    .ok_or("vertex limit")?;
                                let start = builder.indices.len();
                                for i in 0..count {
                                    let (mut a, mut b) = (polygon_indices[i], polygon_indices[(i + 1) % count]);
                                    if a == b {
                                        continue;
                                    }
                                    if winding > 0.0 {
                                        std::mem::swap(&mut a, &mut b);
                                    }
                                    let (start_vertex, end_vertex) = (polygon[i], polygon[(i + 1) % count]);
                                    if affected
                                        && seam_fade > 0.0
                                        && start_vertex.edges & end_vertex.edges & face.transition.edges != 0
                                    {
                                        let middle = [
                                            start_vertex.uv[0] + (end_vertex.uv[0] - start_vertex.uv[0]) * 0.5,
                                            start_vertex.uv[1] + (end_vertex.uv[1] - start_vertex.uv[1]) * 0.5,
                                        ];
                                        let delta = [center[0] - middle[0], center[1] - middle[1]];
                                        let side = [end_vertex.uv[0] - start_vertex.uv[0], end_vertex.uv[1] - start_vertex.uv[1]];
                                        let world = |v: Uv| tangent * v[0] + bitangent * v[1];
                                        let side_world = world(side);
                                        let span = project_out(world(delta), side_world / side_world.length()).length();
                                        if span > seam_fade {
                                            let t = seam_fade / (2.0 * span);
                                            let uv = [middle[0] + (center[0] - middle[0]) * t, middle[1] + (center[1] - middle[1]) * t];
                                            if uvarea(start_vertex.uv, end_vertex.uv, uv) < 0.0
                                                && uvarea(end_vertex.uv, center, uv) < 0.0
                                                && uvarea(center, start_vertex.uv, uv) < 0.0
                                            {
                                                let h = (start_vertex.height + end_vertex.height) * 0.5;
                                                let point = builder
                                                    .project(&face, &ClipVertex::new(uv, h + (height - h) * t), affected, scale, bias)
                                                    .ok_or("vertex limit")?;
                                                if !emit(&mut builder.indices, fallback.len(), a, b, point)
                                                    || !emit(&mut builder.indices, fallback.len(), b, index, point)
                                                    || !emit(&mut builder.indices, fallback.len(), index, a, point)
                                                {
                                                    return Err("index limit");
                                                }
                                                continue;
                                            }
                                        }
                                    }
                                    if !emit(&mut builder.indices, fallback.len(), a, b, index) {
                                        return Err("index limit");
                                    }
                                }
                                let triangles = (builder.indices.len() - start) / 3;
                                if triangles > count - 2 {
                                    seam_triangles += triangles - (count - 2);
                                }
                                continue;
                            }
                        }
                    }
                    for i in 1..count - 1 {
                        let (a, mut b, mut c) = (polygon_indices[0], polygon_indices[i], polygon_indices[i + 1]);
                        if a == b || b == c || c == a || uvarea(polygon[0].uv, polygon[i].uv, polygon[i + 1].uv) >= 0.0 {
                            continue;
                        }
                        if winding > 0.0 {
                            std::mem::swap(&mut b, &mut c);
                        }
                        if !emit(&mut builder.indices, fallback.len(), a, b, c) {
                            return Err("index limit");
                        }
                    }
                }
            }
        }
        if builder.indices.len() == index_start && instances.len() == instance_start {
            return Err("face produced no geometry");
        }
        applied += 1;
    }

    let projected_bytes = builder.vertices.capacity() * std::mem::size_of::<ProjectedVertex>()
        + (builder.indices.capacity() + fallback.capacity()) * 4;
    if applied == 0 {
        return Err("no projectable faces");
    }
    if builder.indices.len() + fallback.len() * 3 > max_indices {
        return Err("index limit");
    }
    generate_frames(&mut builder.vertices, &builder.indices);
    Ok(Projected {
        vertices: builder.vertices,
        indices: builder.indices,
        instances,
        fallback,
        partial_tiles,
        visited,
        corrected: builder.corrected,
        inserted: builder.inserted,
        seam_triangles,
        projected_bytes,
    })
}

/// Upstream `generateframes`, normals only. Frames use the unscaled relief.
fn generate_frames(vertices: &mut [ProjectedVertex], indices: &[u32]) {
    let mut normals = vec![Vec3::ZERO; vertices.len()];
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0] as usize, triangle[1] as usize, triangle[2] as usize];
        let position = |v: &ProjectedVertex| v.base + v.displacement;
        let normal = (position(&vertices[b]) - position(&vertices[a])).cross(position(&vertices[c]) - position(&vertices[a]));
        normals[a] += normal;
        normals[b] += normal;
        normals[c] += normal;
    }
    for (vertex, normal) in vertices.iter_mut().zip(normals) {
        // Upstream falls back to its world up axis; keep the authored direction.
        vertex.normal = if normal.length_squared() > 1e-20 { normal / normal.length() } else { vertex.base_normal };
    }
}

/// shared.cfg `hmmposition`/`hmmtexcoord`/`hmmnormalframe` for one source
/// vertex of a complete tile at full fade and `hmmglobalscale`.
pub fn instance_vertex(tile: &InstanceTile, source: &SourceEntry, index: usize, scale: f32, bias: f32, global_scale: f32) -> ProjectedVertex {
    let vertex = &source.geometry.vertices[index];
    let uv = [
        (tile.relative.x + vertex.repeat[0]) + vertex.phase[0],
        (tile.relative.y + vertex.repeat[1]) + vertex.phase[1],
    ];
    let base = tile.origin + tile.tangent * uv[0] + tile.bitangent * uv[1];
    let height = vertex.height * scale + bias;
    let slope = source.slopes[index];
    let du = tile.tangent + tile.normal * (slope[0] * scale * global_scale);
    let dv = tile.bitangent + tile.normal * (slope[1] * scale * global_scale);
    let n = du.cross(dv);
    let n = if n.dot(tile.normal) < 0.0 { -n } else { n };
    let weights = barycentric(uv, &tile.relative_uv, tile.relative_area);
    ProjectedVertex {
        triangle: tile.triangle,
        weights: weights.to_array(),
        base,
        // Unscaled like boundary vertices; the caller applies hmmglobalscale.
        displacement: tile.normal * height,
        base_normal: tile.normal,
        normal: n.normalize_or(tile.normal),
        uv: [(tile.tile.x + vertex.repeat[0]) + vertex.phase[0], (tile.tile.y + vertex.repeat[1]) + vertex.phase[1]],
    }
}
