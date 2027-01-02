//! Measured body shapes behind the Profile sliders.
//!
//! `customization/body/shapes.bin` is baked by `scripts/bake_body_shapes.py`
//! from two open human models:
//! - Vitruvian (Sean Buckley, Olaf Delgado-Friedrichs; CC0): fat, muscle,
//!   waist, hips, shoulders, ribs, limbs, male glutes, young age, joints and skin weights.
//! - Antonia Polygon (Olaf Delgado-Friedrichs and contributors; CC-BY 3.0):
//!   breasts, female glutes, thighs, old age and face.
//!
//! The round belly is authored in the bake script.
//!
//! Only *displacements* are carried over. The game model keeps its own surface,
//! topology, texture coordinates and weights.
use super::{cross, dot, normalize, sub, BodyShapeParams};
use crate::ghoul2::{GlmLod, GlmModel};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

pub const RUNTIME_SHAPES: &str = "customization/body/shapes.bin";
const RUNTIME_FACE: &str = "customization/body/face.bin";
const MAX_BYTES: usize = 8 * 1024 * 1024;
pub(super) const SEGMENTS: usize = 14;
/// Segment order in the file: torso, head, then arm, forearm, hand, thigh,
/// calf and foot for the left (+X) side, then the right.
const FOREARMS: [usize; 2] = [3, 9];
/// Displacement columns of a body point, in file order.
const COLUMNS: usize = 20;
/// Column values are stored in hundredths of a millimetre.
const STEP: f32 = 1e-5;
/// Slider keys of one size patch. Zero (no displacement) is implied.
const SIZE_KEYS: usize = 4;
/// Metres per JKA unit; the size patches keep this scale on every model.
const METRES_PER_UNIT: f32 = 0.027;
/// Donor points further away than this never move a vertex (JKA units).
const SIZE_REACH: f32 = 10.0 * 0.0143 / METRES_PER_UNIT;
const SIZE_NEIGHBOURS: usize = 10;
const TISSUE_NEIGHBOURS: usize = 12;

static SHAPES: OnceLock<Shapes> = OnceLock::new();
static ASSETS: Mutex<Option<crate::pk3::AssetSearchPath>> = Mutex::new(None);

/// Supply the presenter's VFS. The data is only read when a body is first shaped,
/// then shared by every presenter.
pub fn configure_assets(assets: &crate::pk3::AssetSearchPath) {
    if SHAPES.get().is_none() {
        if let Ok(mut source) = ASSETS.lock() {
            if source.is_none() {
                *source = Some(assets.fork());
            }
        }
    }
}

pub(super) fn shapes() -> Result<&'static Shapes, String> {
    if let Some(shapes) = SHAPES.get() {
        return Ok(shapes);
    }
    let mut source = ASSETS.lock().map_err(|_| "body shape asset reader poisoned")?;
    if let Some(shapes) = SHAPES.get() {
        return Ok(shapes);
    }
    #[cfg(test)]
    if source.is_none() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        *source = Some(crate::pk3::AssetSearchPath::open(&root).map_err(|e| e.to_string())?);
    }
    let assets = source.as_mut().ok_or("body shape assets are not configured")?;
    let bytes = assets
        .read(RUNTIME_SHAPES, MAX_BYTES)
        .map_err(|e| format!("{RUNTIME_SHAPES}: {e}"))?
        .ok_or_else(|| format!("missing {RUNTIME_SHAPES}; update dinurdo-assets"))?
        .bytes;
    let mut shapes = Shapes::parse(&bytes)?;
    // Face data is optional. A missing or outdated grid cannot break body shaping.
    match assets.read(RUNTIME_FACE, FaceGrid::BYTES) {
        Ok(Some(file)) => match FaceGrid::parse(&file.bytes) {
            Ok(grid) => shapes.face = Some(grid),
            Err(error) => eprintln!("{RUNTIME_FACE}: {error}"),
        },
        Ok(None) => {}
        Err(error) => eprintln!("{RUNTIME_FACE}: {error}"),
    }
    let _ = SHAPES.set(shapes);
    *source = None;
    SHAPES.get().ok_or_else(|| "body shape initialization failed".into())
}

struct BodyPoint {
    position: [f32; 3],
    weights: [f32; 3],
    moves: [[i16; 3]; COLUMNS],
    segments: [usize; 3],
}
struct Body {
    segments: [[[f32; 3]; 2]; SEGMENTS],
    points: Vec<BodyPoint>,
}
struct Patch {
    landmark: [f32; 3],
    half_width: f32,
    keys: [f32; SIZE_KEYS],
    points: Vec<([f32; 3], [[f32; 3]; SIZE_KEYS])>,
}
pub(super) struct Shapes {
    female: Body,
    male: Body,
    female_breast: Patch,
    /// Droop at -1, round and lifted up to 1.
    female_breast_shape: Patch,
    female_glute: Patch,
    male_glute: Patch,
    pub(super) face: Option<FaceGrid>,
}

/// One half of Antonia's face sampled every 2 mm. Columns run from the
/// midline outwards, rows from 60 mm below the lips to 116 mm above.
pub(super) struct FaceGrid(Vec<[[i16; 3]; 8]>);

impl FaceGrid {
    const WIDTH: usize = 41;
    const HEIGHT: usize = 89;
    const BYTES: usize = 8 + Self::WIDTH * Self::HEIGHT * 8 * 3 * 2;

    fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != Self::BYTES || !bytes.starts_with(b"JKFACE01") {
            return Err("invalid face grid".into());
        }
        let mut r = Reader(&bytes[8..]);
        let mut grid = vec![[[0i16; 3]; 8]; Self::WIDTH * Self::HEIGHT];
        for value in grid.iter_mut().flatten().flatten() {
            *value = i16::from_le_bytes(r.take()?);
        }
        Ok(Self(grid))
    }

    /// Coordinates and result are in donor millimetres. Interpolate before
    /// the body rig scales the head. No clothing or body smoothing here.
    pub(super) fn sample(&self, x: f32, z: f32, weights: &[f32; 8]) -> [f32; 3] {
        let (u, v) = (x.abs() * 0.5, (z + 60.0) * 0.5);
        if !(0.0..(Self::WIDTH - 1) as f32).contains(&u)
            || !(0.0..(Self::HEIGHT - 1) as f32).contains(&v)
        {
            return [0.0; 3];
        }
        let index = v as usize * Self::WIDTH + u as usize;
        let (a, b) = (u.fract(), v.fract());
        let mut sum = [0.0; 3];
        for (i, t) in [
            (index, (1.0 - a) * (1.0 - b)),
            (index + 1, a * (1.0 - b)),
            (index + Self::WIDTH, (1.0 - a) * b),
            (index + Self::WIDTH + 1, a * b),
        ] {
            for (delta, &weight) in self.0[i].iter().zip(weights) {
                if weight != 0.0 {
                    sum = add(sum, mul(delta.map(f32::from), t * weight));
                }
            }
        }
        sum[0] *= x.signum();
        mul(sum, STEP * 1000.0)
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self.0.split_first_chunk::<N>().ok_or("truncated body shapes")?;
        self.0 = rest;
        Ok(*head)
    }
    fn floats<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut out = [0.0; N];
        for value in &mut out {
            *value = f32::from_le_bytes(self.take()?);
            if !value.is_finite() {
                return Err("non-finite body shape value".into());
            }
        }
        Ok(out)
    }
    fn count(&mut self) -> Result<usize, String> {
        match u32::from_le_bytes(self.take()?) as usize {
            count @ 1..=65_536 => Ok(count),
            _ => Err("invalid body shape count".into()),
        }
    }
    fn body(&mut self, columns: usize) -> Result<Body, String> {
        let mut segments = [[[0.0; 3]; 2]; SEGMENTS];
        for segment in &mut segments {
            *segment = [self.floats()?, self.floats()?];
            if length(sub(segment[1], segment[0])) < 1e-3 {
                return Err("empty body shape segment".into());
            }
        }
        let points = (0..self.count()?)
            .map(|_| {
                let point = BodyPoint {
                    position: self.floats()?,
                    weights: self.floats()?,
                    moves: {
                        let mut moves = [[0; 3]; COLUMNS];
                        for value in moves[..columns].iter_mut().flatten() {
                            *value = i16::from_le_bytes(self.take()?);
                        }
                        moves
                    },
                    segments: self.take::<4>().map(|s| [s[0], s[1], s[2]].map(usize::from))?,
                };
                if point.segments.iter().any(|&s| s >= SEGMENTS) {
                    return Err("invalid body shape segment".into());
                }
                Ok(point)
            })
            .collect::<Result<_, String>>()?;
        Ok(Body { segments, points })
    }
    fn patch(&mut self) -> Result<Patch, String> {
        let landmark = self.floats()?;
        let [half_width] = self.floats()?;
        let keys: [f32; SIZE_KEYS] = self.floats()?;
        if landmark[0] <= 0.0 || keys[0] >= 0.0 || keys[1] <= 0.0 || keys.windows(2).any(|k| k[0] >= k[1]) {
            return Err("invalid body size patch".into());
        }
        let points = (0..self.count()?)
            .map(|_| {
                let position = self.floats()?;
                let mut deltas = [[0.0; 3]; SIZE_KEYS];
                for delta in &mut deltas {
                    *delta = self.floats()?;
                }
                Ok((position, deltas))
            })
            .collect::<Result<_, String>>()?;
        Ok(Patch { landmark, half_width, keys, points })
    }
}
impl Shapes {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let columns = match &r.take::<8>()? {
            b"JKSHAPE4" => COLUMNS,
            b"JKSHAPE3" => 14,
            // The previous pack still supports every original slider. Its
            // missing young contour stays zero, leaving the joint scaling.
            b"JKSHAPE2" => 13,
            _ => return Err("unsupported body shape format".into()),
        };
        let shapes = Self {
            female: r.body(columns)?,
            male: r.body(columns)?,
            female_breast: r.patch()?,
            female_breast_shape: r.patch()?,
            female_glute: r.patch()?,
            male_glute: r.patch()?,
            face: None,
        };
        if !r.0.is_empty() || shapes.female_glute.half_width <= 0.0 || shapes.male_glute.half_width <= 0.0 {
            return Err("invalid body shape payload".into());
        }
        Ok(shapes)
    }
}

pub(super) fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + b[k])
}
pub(super) fn mul(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|v| v * s)
}
fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
/// Shared key for seam vertices, which are stored once per surface.
pub fn weld_key(position: [f32; 3]) -> [i32; 3] {
    position.map(|v| (v * 256.0).round() as i32)
}

/// Balanced kd-tree over a fixed point set.
struct Nearest {
    /// Points in tree order with their original index. Each range splits at its middle.
    nodes: Vec<([f32; 3], u32)>,
}
impl Nearest {
    fn new(points: impl Iterator<Item = [f32; 3]>) -> Self {
        fn split(nodes: &mut [([f32; 3], u32)], axis: usize) {
            if nodes.len() < 2 {
                return;
            }
            let middle = nodes.len() / 2;
            nodes.select_nth_unstable_by(middle, |a, b| a.0[axis].total_cmp(&b.0[axis]));
            let (low, high) = nodes.split_at_mut(middle);
            split(low, (axis + 1) % 3);
            split(&mut high[1..], (axis + 1) % 3);
        }
        let mut nodes: Vec<_> = points.zip(0u32..).collect();
        split(&mut nodes, 0);
        Self { nodes }
    }
    /// The `count` nearest points within `reach` as (squared distance, index), closest first.
    fn query(&self, at: [f32; 3], count: usize, reach: f32, out: &mut Vec<(f32, u32)>) {
        fn visit(
            nodes: &[([f32; 3], u32)],
            axis: usize,
            at: [f32; 3],
            count: usize,
            limit: &mut f32,
            out: &mut Vec<(f32, u32)>,
        ) {
            if nodes.is_empty() {
                return;
            }
            let middle = nodes.len() / 2;
            let (point, index) = nodes[middle];
            let offset = sub(at, point);
            let distance = dot(offset, offset);
            if distance < *limit {
                let slot = out.partition_point(|entry| entry.0 <= distance);
                if out.len() == count {
                    out.pop();
                }
                out.insert(slot.min(out.len()), (distance, index));
                if out.len() == count {
                    *limit = limit.min(out[count - 1].0);
                }
            }
            let (near, far) = if offset[axis] < 0.0 {
                (&nodes[..middle], &nodes[middle + 1..])
            } else {
                (&nodes[middle + 1..], &nodes[..middle])
            };
            visit(near, (axis + 1) % 3, at, count, limit, out);
            if offset[axis] * offset[axis] < *limit {
                visit(far, (axis + 1) % 3, at, count, limit, out);
            }
        }
        out.clear();
        visit(&self.nodes, 0, at, count, &mut (reach * reach), out);
    }
}

// -------------------------------------------------------------- whole body --

/// How much of each displacement column the sliders ask for.
fn column_shares(params: BodyShapeParams) -> [f32; COLUMNS] {
    let both = |value: f32| {
        let value = (value - 0.5) * 2.0;
        ((-value).max(0.0), value.max(0.0))
    };
    let (soft, strong) = both(params.muscle);
    let (thin, fat) = both(params.weight);
    // Extra fat hides part of the muscle definition.
    let fat = fat * (1.0 - 0.2 * strong);
    // A fat body already carries part of the belly.
    let belly = params.belly * 3.0;
    let room = 1.0 - 0.3 * fat;
    let key = |k: f32| (1.0 - (belly - k).abs()).max(0.0) * room;
    let (waist_narrow, waist_wide) = both(params.waist);
    let (hips_narrow, hips_wide) = both(params.hips);
    let (thighs_thin, thighs_thick) = both(params.thighs);
    // The young contour is stored at adult size, then shrunk with the rig.
    // Use torso length to compensate for that shrinkage at intermediate ages.
    let young = params.young_share();
    let contour = young * 0.2936 / ((1.0 - young) + young * 0.2936);
    // Mirror one-sided width and girth morphs below the authored midpoint.
    let signed = |value: f32| 2.0 * value - 1.0;
    [
        fat, thin, strong - 0.5 * soft, key(1.0), key(2.0), key(3.0), waist_narrow, waist_wide, hips_narrow,
        hips_wide, thighs_thin, thighs_thick, params.elder(), contour,
        signed(params.shoulders), signed(params.torso), signed(params.arms),
        signed(params.hands), signed(params.calves), signed(params.feet),
    ]
}

/// Rotation taking direction `from` to direction `to`.
fn turn(from: [f32; 3], to: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    let (a, b) = (normalize(from), normalize(to));
    let cosine = dot(a, b);
    if cosine < -0.999 {
        return v; // Opposite limbs cannot happen on a usable humanoid bind pose.
    }
    let axis = cross(a, b);
    let first = cross(axis, v);
    let second = cross(axis, first);
    std::array::from_fn(|k| v[k] + first[k] + second[k] / (1.0 + cosine))
}

/// Joints of one model in file segment order: start, and the end joint of every
/// segment that has one (head, hands and feet do not).
pub(super) type Joints = [([f32; 3], Option<[f32; 3]>); SEGMENTS];

/// One donor body placed on a model's joints, with its displacement for one
/// combination of the sliders.
pub(super) struct Tissue {
    /// Trunk with legs and head, left arm, right arm. Hanging arms never pick up
    /// hip or waist movement.
    groups: [(Nearest, Vec<[f32; 3]>); 3],
}

fn arm_group(segment: usize) -> usize {
    match segment {
        2..=4 => 1,
        8..=10 => 2,
        _ => 0,
    }
}

impl Tissue {
    /// Whether any slider moves skin; height alone only moves joints.
    pub(super) fn needed(params: BodyShapeParams) -> bool {
        column_shares(params) != [0.0; COLUMNS]
    }

    pub(super) fn new(female: bool, joints: &Joints, params: BodyShapeParams) -> Result<Self, String> {
        let shapes = shapes()?;
        let body = if female { &shapes.female } else { &shapes.male };
        let (hip, neck) = (joints[0].0, joints[0].1.ok_or("body shape torso has no end")?);
        let torso = body.segments[0];
        let size = length(sub(neck, hip)) / length(sub(torso[1], torso[0]));
        // Per segment: donor direction, target direction, scale along it.
        let frames: Vec<_> = body
            .segments
            .iter()
            .zip(joints)
            .map(|(&[a, b], &(ta, tb))| {
                let from = sub(b, a);
                let to = tb.map_or(from, |tb| sub(tb, ta));
                (from, to, tb.map_or(size, |_| length(to) / length(from)))
            })
            .collect();
        let rotation = |segment: usize| {
            // A hand keeps its forearm's turn.
            let source = if FOREARMS.contains(&(segment.wrapping_sub(1))) { segment - 1 } else { segment };
            (frames[source].0, frames[source].1)
        };
        let shares = column_shares(params);
        let mut groups: [(Vec<[f32; 3]>, Vec<[f32; 3]>); 3] = Default::default();
        for point in &body.points {
            let local: [f32; 3] = std::array::from_fn(|k| {
                shares.iter().zip(&point.moves).map(|(share, moved)| share * f32::from(moved[k])).sum::<f32>() * STEP
            });
            let (mut position, mut delta) = ([0.0; 3], [0.0; 3]);
            for (&segment, &share) in point.segments.iter().zip(&point.weights) {
                if share <= 0.0 {
                    continue;
                }
                let (from, to) = rotation(segment);
                let axis = normalize(frames[segment].0);
                let offset = sub(point.position, body.segments[segment][0]);
                let stretched = add(
                    mul(offset, size),
                    mul(axis, dot(offset, axis) * (frames[segment].2 - size)),
                );
                position = add(position, mul(add(joints[segment].0, turn(from, to, stretched)), share));
                delta = add(delta, mul(turn(from, to, local), share * size));
            }
            let group = &mut groups[arm_group(point.segments[0])];
            group.0.push(position);
            group.1.push(delta);
        }
        Ok(Self { groups: groups.map(|(points, deltas)| (Nearest::new(points.into_iter()), deltas)) })
    }

    fn sample(&self, group: usize, at: [f32; 3], near: &mut Vec<(f32, u32)>) -> [f32; 3] {
        let (tree, deltas) = &self.groups[group];
        tree.query(at, TISSUE_NEIGHBOURS, f32::INFINITY, near);
        let (mut sum, mut total) = ([0.0; 3], 0.0);
        for &(distance, index) in near.iter() {
            let weight = 1.0 / distance.max(0.15 * 0.15);
            sum = add(sum, mul(deltas[index as usize], weight));
            total += weight;
        }
        if total > 0.0 { mul(sum, 1.0 / total) } else { sum }
    }

    /// Displacement of every welded position of one LOD.
    pub(super) fn displace(&self, mesh: &WeldedMesh) -> Vec<[f32; 3]> {
        let mut near = Vec::new();
        let mut field: Vec<_> = mesh
            .positions
            .iter()
            .zip(&mesh.groups)
            .map(|(&position, &group)| self.sample(group, position, &mut near))
            .collect();
        for _ in 0..2 {
            let around = mesh.neighbour_mean(&field);
            for (value, mean) in field.iter_mut().zip(around) {
                if let Some(mean) = mean {
                    *value = mul(add(*value, mean), 0.5);
                }
            }
        }
        mesh.settle(field)
    }
}

/// One LOD with seam vertices shared, across every surface.
pub(super) struct WeldedMesh {
    pub(super) positions: Vec<[f32; 3]>,
    /// Per surface, the welded id of each vertex.
    pub(super) ids: Vec<Vec<u32>>,
    /// Arm group of each position, see [`Tissue::groups`].
    groups: Vec<usize>,
    /// Mostly head: hair, teeth and eyes keep to the face, they are not clothing.
    pub(super) head: Vec<bool>,
    edges: Vec<[u32; 2]>,
    /// Inner and outer faces of the same cloth.
    linings: Vec<[u32; 2]>,
    /// Extra passes that spread layer corrections on dense meshes.
    spread: usize,
    layers: Vec<LayerLink>,
}

/// A point just above or below another piece of clothing. `a` and `b` are the
/// ends of an edge whose middle is meant, or the same vertex twice.
struct LayerLink {
    a: u32,
    b: u32,
    triangle: [u32; 3],
    at: [f32; 3],
    height: f32,
    /// -1 when the triangle winds away from its authored normals.
    sign: f32,
}

/// Barycentric weights of the point on a triangle nearest to `p`.
fn closest_on_triangle(p: [f32; 3], corners: [[f32; 3]; 3]) -> [f32; 3] {
    let [a, b, c] = corners;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let normal = cross(ab, ac);
    let area = dot(normal, normal);
    if area > 1e-12 {
        let v = dot(cross(ap, ac), normal) / area;
        let w = dot(cross(ab, ap), normal) / area;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return [1.0 - v - w, v, w];
        }
    }
    let mut best = (f32::INFINITY, [1.0, 0.0, 0.0]);
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let edge = sub(corners[j], corners[i]);
        let t = (dot(sub(p, corners[i]), edge) / dot(edge, edge).max(1e-12)).clamp(0.0, 1.0);
        let gap = sub(p, add(corners[i], mul(edge, t)));
        if dot(gap, gap) < best.0 {
            let mut weights = [0.0; 3];
            weights[i] = 1.0 - t;
            weights[j] = t;
            best = (dot(gap, gap), weights);
        }
    }
    best.1
}
fn weighted(points: &[[f32; 3]], triangle: [u32; 3], at: [f32; 3]) -> [f32; 3] {
    (0..3).fold([0.0; 3], |sum, k| add(sum, mul(points[triangle[k] as usize], at[k])))
}

impl WeldedMesh {
    /// `part` names what a skeleton bone belongs to (1 left arm, 2 right arm,
    /// 3 head, else 0).
    /// `visible` tells which surfaces take part in clothing layers.
    pub(super) fn new(
        lod: &GlmLod,
        part: impl Fn(usize) -> usize,
        visible: impl Fn(usize) -> bool,
    ) -> Result<Self, String> {
        let mut known = HashMap::<[i32; 3], u32>::new();
        let mut positions = Vec::<[f32; 3]>::new();
        let mut shares = Vec::<[f32; 4]>::new();
        let mut normals = Vec::<[f32; 3]>::new();
        let mut ids = Vec::with_capacity(lod.surfaces.len());
        for surface in &lod.surfaces {
            let mut own = Vec::with_capacity(surface.vertices.len());
            for vertex in &surface.vertices {
                let id = *known.entry(weld_key(vertex.position)).or_insert_with(|| {
                    positions.push(vertex.position);
                    shares.push([0.0; 4]);
                    normals.push([0.0; 3]);
                    positions.len() as u32 - 1
                });
                for weight in &vertex.weights {
                    if let Some(&bone) = surface.bone_references.get(weight.local_bone_index) {
                        shares[id as usize][part(bone)] += weight.weight;
                    }
                }
                normals[id as usize] = add(normals[id as usize], vertex.normal);
                own.push(id);
            }
            ids.push(own);
        }
        let groups = shares
            .iter()
            .map(|share| {
                let trunk = share[0] + share[3];
                if share[1] > trunk && share[1] >= share[2] {
                    1
                } else if share[2] > trunk {
                    2
                } else {
                    0
                }
            })
            .collect();
        let head = shares.iter().map(|share| share[3] > share[0] + share[1] + share[2]).collect();
        let mut edges = Vec::new();
        let mut layered = Vec::new();
        for (surface, own) in lod.surfaces.iter().zip(&ids) {
            let shown = visible(surface.surface_index);
            for face in &surface.triangles {
                if face.iter().any(|&i| i as usize >= own.len()) {
                    return Err("invalid body shape triangle".into());
                }
                let triangle = face.map(|i| own[i as usize]);
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let (a, b) = (triangle[a], triangle[b]);
                    if a != b {
                        edges.push([a.min(b), a.max(b)]);
                    }
                }
                if shown {
                    layered.push(triangle);
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        let mut mesh =
            Self { positions, ids, groups, head, edges, linings: Vec::new(), spread: 0, layers: Vec::new() };
        mesh.layers = mesh.find_layers(&layered, &normals);
        if !mesh.layers.is_empty() {
            // Corrections spread about this far however dense the mesh is.
            const SPREAD: f32 = 1.5;
            let mut lengths: Vec<f32> = mesh.edges.iter()
                .map(|e| length(sub(mesh.positions[e[0] as usize], mesh.positions[e[1] as usize])))
                .collect();
            let middle = lengths.len() / 2;
            let edge = *lengths.select_nth_unstable_by(middle, f32::total_cmp).1;
            mesh.spread = ((SPREAD / edge.max(0.1)).powi(2) as usize).min(16);
            if mesh.spread > 0 {
                mesh.linings = mesh.find_linings(&normals);
            }
        }
        Ok(mesh)
    }

    /// Vertices facing apart with cloth between them, closest pairs only.
    fn find_linings(&self, normals: &[[f32; 3]]) -> Vec<[u32; 2]> {
        const THICKNESS: f32 = 0.5;
        let tree = Nearest::new(self.positions.iter().copied());
        let mut near = Vec::new();
        let mut linings = Vec::new();
        for (a, &position) in self.positions.iter().enumerate() {
            let normal = normalize(normals[a]);
            tree.query(position, 12, THICKNESS, &mut near);
            let back = near.iter().find(|&&(_, b)| {
                let behind = sub(self.positions[b as usize], position);
                let other = normalize(normals[b as usize]);
                dot(normal, other) < -0.5 && dot(behind, normal) <= 0.0 && dot(behind, other) >= 0.0
            });
            if let Some(&(_, b)) = back.filter(|&&(_, b)| b as usize != a) {
                linings.push([b.min(a as u32), b.max(a as u32)]);
            }
        }
        linings.sort_unstable();
        linings.dedup();
        linings
    }

    fn neighbour_mean(&self, field: &[[f32; 3]]) -> Vec<Option<[f32; 3]>> {
        self.mean_over(field, self.edges.iter())
    }

    fn mean_over<'a>(&self, field: &[[f32; 3]], edges: impl Iterator<Item = &'a [u32; 2]>) -> Vec<Option<[f32; 3]>> {
        let mut sum = vec![([0.0; 3], 0.0f32); field.len()];
        for &[a, b] in edges {
            for (to, from) in [(a, b), (b, a)] {
                let entry = &mut sum[to as usize];
                entry.0 = add(entry.0, field[from as usize]);
                entry.1 += 1.0;
            }
        }
        sum.into_iter().map(|(sum, count)| (count > 0.0).then(|| mul(sum, 1.0 / count))).collect()
    }

    /// Where separate pieces of clothing lie within one unit of each other.
    fn find_layers(&self, triangles: &[[u32; 3]], normals: &[[f32; 3]]) -> Vec<LayerLink> {
        const REACH: f32 = 1.0;
        let corners = |t: [u32; 3]| t.map(|i| self.positions[i as usize]);
        // Connected pieces.
        let mut parent: Vec<u32> = (0..self.positions.len() as u32).collect();
        fn root(parent: &mut [u32], mut i: u32) -> u32 {
            while parent[i as usize] != i {
                parent[i as usize] = parent[parent[i as usize] as usize];
                i = parent[i as usize];
            }
            i
        }
        let mut samples = Vec::new();
        let mut used = vec![false; self.positions.len()];
        for triangle in triangles {
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                parent[ra.max(rb) as usize] = ra.min(rb);
                if !std::mem::replace(&mut used[a as usize], true) {
                    samples.push([a, a]);
                }
                if a != b {
                    samples.push([a.min(b), a.max(b)]);
                }
            }
        }
        let pieces: Vec<u32> = (0..parent.len() as u32).map(|i| root(&mut parent, i)).collect();
        if triangles.iter().all(|t| pieces[t[0] as usize] == pieces[triangles[0][0] as usize]) {
            return Vec::new();
        }
        samples.sort_unstable();
        samples.dedup();
        // Outward triangle normals; model formats disagree about winding.
        let facing: Vec<_> = triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = corners(t);
                let normal = normalize(cross(sub(b, a), sub(c, a)));
                let authored = t.iter().fold([0.0; 3], |sum, &i| add(sum, normals[i as usize]));
                let sign = if dot(normal, authored) < 0.0 { -1.0 } else { 1.0 };
                (mul(normal, sign), sign)
            })
            .collect();
        let middle = |t: [u32; 3]| weighted(&self.positions, t, [1.0 / 3.0; 3]);
        let radius = triangles.iter().fold(0.0f32, |r, &t| {
            corners(t).iter().fold(r, |r, &p| r.max(length(sub(p, middle(t)))))
        });
        let tree = Nearest::new(triangles.iter().map(|&t| middle(t)));
        let mut near = Vec::new();
        let mut best = Vec::<(u32, f32, usize, [f32; 3], [f32; 3])>::new();
        let mut links = Vec::new();
        for [a, b] in samples {
            let (pa, pb) = (self.positions[a as usize], self.positions[b as usize]);
            if a != b && length(sub(pa, pb)) <= 0.8 {
                continue;
            }
            let point = mul(add(pa, pb), 0.5);
            let normal = normalize(add(normalize(normals[a as usize]), normalize(normals[b as usize])));
            tree.query(point, 60, REACH + radius, &mut near);
            best.clear();
            for &(_, t) in &near {
                let t = t as usize;
                let piece = pieces[triangles[t][0] as usize];
                if piece == pieces[a as usize] {
                    continue;
                }
                let at = closest_on_triangle(point, corners(triangles[t]));
                let gap = sub(point, weighted(&self.positions, triangles[t], at));
                let distance = length(gap);
                if distance >= REACH {
                    continue;
                }
                match best.iter_mut().find(|entry| entry.0 == piece) {
                    Some(entry) if entry.1 <= distance => {}
                    Some(entry) => *entry = (piece, distance, t, at, gap),
                    None => best.push((piece, distance, t, at, gap)),
                }
            }
            for &(_, _, t, at, gap) in &best {
                let (outward, sign) = facing[t];
                let height = dot(gap, outward);
                let sideways = length(sub(gap, mul(outward, height)));
                if self.head[a as usize] && self.head[b as usize] && triangles[t].iter().all(|&i| self.head[i as usize]) {
                    continue;
                }
                if dot(normal, outward) > 0.3 && height.abs() > 0.005 && sideways < 0.1 + 0.35 * height.abs() {
                    links.push(LayerLink { a, b, triangle: triangles[t], at, height, sign });
                }
            }
        }
        links
    }

    /// Outer layers keep their gap and inner ones stay below. Corrections spread
    /// along each piece so belts and straps stay smooth.
    fn settle(&self, mut field: Vec<[f32; 3]>) -> Vec<[f32; 3]> {
        if self.layers.is_empty() {
            return field;
        }
        let moved: Vec<f32> = field.iter().map(|&d| length(d)).collect();
        for _ in 0..8 {
            let now: Vec<_> = self.positions.iter().zip(&field).map(|(&p, &d)| add(p, d)).collect();
            let mut push = vec![([0.0; 3], 0.0f32); field.len()];
            for link in &self.layers {
                let [a, b, c] = link.triangle.map(|i| now[i as usize]);
                let normal = mul(normalize(cross(sub(b, a), sub(c, a))), link.sign);
                let point = mul(add(now[link.a as usize], now[link.b as usize]), 0.5);
                let height = dot(sub(point, weighted(&now, link.triangle, link.at)), normal);
                let margin = (0.06 * (moved[link.a as usize] + moved[link.b as usize])).min(0.25);
                let outer = link.height >= 0.0;
                let missing = if outer {
                    (0.9 * link.height + margin - height).max(0.0)
                } else {
                    (0.9 * link.height - margin - height).min(0.0)
                };
                if missing == 0.0 {
                    continue;
                }
                let step = missing.clamp(-0.6, 0.6) * if outer { 0.9 } else { 0.35 };
                for id in [link.a, link.b] {
                    let entry = &mut push[id as usize];
                    entry.0 = add(entry.0, mul(normal, step));
                    entry.1 += 1.0;
                }
            }
            let step: Vec<_> = push.iter().map(|&(sum, count)| mul(sum, 1.0 / count.max(1.0))).collect();
            let around = self.neighbour_mean(&step);
            let mut change: Vec<_> = (0..field.len())
                .map(|i| if push[i].1 > 0.0 { step[i] } else { mul(around[i].unwrap_or_default(), 0.35) })
                .collect();
            for _ in 0..self.spread {
                let around = self.mean_over(&change, self.edges.iter().chain(&self.linings));
                for (value, mean) in change.iter_mut().zip(around) {
                    if let Some(mean) = mean {
                        *value = mul(add(*value, mean), 0.5);
                    }
                }
                // Both faces of a cloth move as one.
                for &[a, b] in &self.linings {
                    let both = mul(add(change[a as usize], change[b as usize]), 0.5);
                    change[a as usize] = both;
                    change[b as usize] = both;
                }
            }
            for (value, change) in field.iter_mut().zip(change) {
                *value = add(*value, change);
            }
        }
        field
    }
}

// ------------------------------------------------------------ breast, glute --

/// Where a model carries the feature that a size patch reshapes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeLandmarks {
    /// Distance of a breast from the middle, chest front, breast height.
    pub breast: Option<[f32; 3]>,
    /// Half the hip width, rearmost hip point, its height.
    pub glute: Option<[f32; 3]>,
}

struct SizePatch {
    tree: Nearest,
    deltas: Vec<[f32; 3]>,
}
impl SizePatch {
    fn new(patch: &Patch, spot: [f32; 3], reference_width: f32, value: f32) -> Option<Self> {
        let blend = size_blend(&patch.keys, value)?;
        if !spot.iter().all(|v| v.is_finite()) || spot[0] <= 0.0 {
            return None;
        }
        let scale = [spot[0] / reference_width, 1.0 / METRES_PER_UNIT, 1.0 / METRES_PER_UNIT];
        let place = |p: [f32; 3]| {
            [
                p[0] * scale[0],
                (p[1] - patch.landmark[1]) * scale[1] + spot[1],
                (p[2] - patch.landmark[2]) * scale[2] + spot[2],
            ]
        };
        let deltas = patch
            .points
            .iter()
            .map(|(_, deltas)| {
                let mixed = blend.iter().fold([0.0; 3], |sum, &(key, share)| add(sum, mul(deltas[key], share)));
                std::array::from_fn(|k| mixed[k] * scale[k])
            })
            .collect();
        Some(Self { tree: Nearest::new(patch.points.iter().map(|(p, _)| place(*p))), deltas })
    }

    fn sample(&self, at: [f32; 3], near: &mut Vec<(f32, u32)>) -> [f32; 3] {
        const STILL: f32 = 1e-8;
        self.tree.query(at, SIZE_NEIGHBOURS, SIZE_REACH, near);
        let delta = |index: u32| self.deltas[index as usize];
        // The patch has a still rim: what is nearest to it belongs to another part.
        if near.first().is_none_or(|&(_, index)| dot(delta(index), delta(index)) <= STILL) {
            return [0.0; 3];
        }
        let (mut sum, mut total) = ([0.0; 3], 0.0);
        for &(distance, index) in near.iter() {
            let delta = delta(index);
            if dot(delta, delta) > STILL {
                let weight = 1.0 / distance.sqrt().max(1e-3);
                sum = add(sum, mul(delta, weight));
                total += weight;
            }
        }
        mul(sum, 1.0 / total)
    }
}

/// Which baked keys a slider value mixes. Zero is the authored body.
fn size_blend(keys: &[f32; SIZE_KEYS], value: f32) -> Option<Vec<(usize, f32)>> {
    let value = value.clamp(keys[0], keys[SIZE_KEYS - 1]);
    if !value.is_finite() || value == 0.0 {
        return None;
    }
    if value < 0.0 {
        return Some(vec![(0, value / keys[0])]);
    }
    if value <= keys[1] {
        return Some(vec![(1, value / keys[1])]);
    }
    let high = (2..SIZE_KEYS).find(|&k| value <= keys[k])?;
    let t = (value - keys[high - 1]) / (keys[high] - keys[high - 1]);
    Some(vec![(high - 1, 1.0 - t), (high, t)])
}

/// A narrow groove along the rear midline. Bind-pose +Y points back.
struct GluteCrease {
    width: f32,
    rear: f32,
    height: f32,
    depth: f32,
    pinch: f32,
}

impl GluteCrease {
    fn new([half_width, rear, height]: [f32; 3], amount: f32) -> Option<Self> {
        if ![half_width, rear, height, amount].iter().all(|v| v.is_finite()) || half_width <= 0.0 || amount <= 0.0 {
            return None;
        }
        // Bound the scale in case a wide garment determines the hip landmark.
        let width = half_width.clamp(4.5, 8.0);
        let amount = amount.min(1.0);
        // Bring the sides together early, then let the slider deepen the fold.
        // Leave some space at full strength so the center stays rounded.
        let pinch = 0.84 * amount * (2.0 - amount);
        Some(Self { width, rear, height, depth: 0.23 * width * amount, pinch })
    }

    fn displacement(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        // Draw a wider band of the inner sides toward the midline than we
        // tuck forward. This carries the rounded surface into a steep fold.
        // The sideways pull is odd in x and the depth is even, so both sides
        // meet with a common tangent and neither crosses the center.
        let lateral = x / (0.5 * self.width);
        let band = (1.0 - lateral * lateral).max(0.0);
        let inward = -x * self.pinch * band.powi(3);
        let forward = -self.depth * band.powi(10);
        let vertical = (z - self.height) / (0.78 * self.width);
        let ends = (1.0 - vertical * vertical).max(0.0).powi(2);
        mul([inward, forward, 0.0], ends * self.rear_share(y))
    }

    fn rear_share(&self, y: f32) -> f32 {
        // Ease off inside an existing groove. At full strength the maximum
        // slope (1.5 * 0.23 / 0.43) stays below one, preserving layer order.
        let t = ((y - self.rear + 0.52 * self.width) / (0.43 * self.width)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Where the fold needs a fine mesh, 1 along its middle to 0 at its rim.
    fn detail(&self, [x, y, z]: [f32; 3]) -> f32 {
        let lateral = x / (0.5 * self.width);
        let vertical = (z - self.height) / (0.78 * self.width);
        (1.0 - lateral * lateral).max(0.0).powi(3) * (1.0 - vertical * vertical).max(0.0) * self.rear_share(y)
    }
}

/// Breast and glute shapes as a field over bind-pose positions. Every surface that
/// passes through it moves together, so seams, hems and belts stay closed.
#[derive(Default)]
pub struct SizeField {
    breast: Option<SizePatch>,
    breast_shape: Option<SizePatch>,
    glute: Option<SizePatch>,
    crease: Option<GluteCrease>,
}
impl SizeField {
    /// `breast_shape` is 0..1 around the authored 0.5. `None` when no slider
    /// changes this model.
    pub fn new(
        female: bool,
        landmarks: SizeLandmarks,
        breast_size: f32,
        breast_shape: f32,
        glute_size: f32,
        glute_crease: f32,
    ) -> Result<Option<Self>, String> {
        let breast_shape = (breast_shape - 0.5) * 2.0;
        let breast_spot = landmarks.breast.filter(|_| breast_size != 0.0 || breast_shape != 0.0);
        let glute_spot = landmarks.glute.filter(|_| glute_size != 0.0);
        let crease = landmarks.glute.and_then(|spot| GluteCrease::new(spot, glute_crease));
        if breast_spot.is_none() && glute_spot.is_none() {
            return Ok(crease.map(|crease| Self { crease: Some(crease), ..Self::default() }));
        }
        let shapes = shapes()?;
        let glutes = if female { &shapes.female_glute } else { &shapes.male_glute };
        let on_breast = |patch: &Patch, value| {
            breast_spot.and_then(|spot| SizePatch::new(patch, spot, patch.landmark[0], value))
        };
        let breast = on_breast(&shapes.female_breast, breast_size);
        let breast_shape = on_breast(&shapes.female_breast_shape, breast_shape);
        let glute = glute_spot.and_then(|spot| SizePatch::new(glutes, spot, glutes.half_width, glute_size));
        let any = breast.is_some() || breast_shape.is_some() || glute.is_some() || crease.is_some();
        Ok(any.then_some(Self { breast, breast_shape, glute, crease }))
    }

    /// `breast_share` and `glute_share` (0..1) say how much a vertex belongs to
    /// the chest and the hips; nearby hands have neither.
    pub fn displacement(
        &self,
        position: [f32; 3],
        breast_share: f32,
        glute_share: f32,
        near: &mut Vec<(f32, u32)>,
    ) -> [f32; 3] {
        let mut out = self.resized(position, breast_share, glute_share, near);
        if let Some(crease) = self.crease.as_ref().filter(|_| glute_share > 0.0) {
            // Pinch from the resized lateral position. Keep the rear and
            // height masks anchored to the original hip landmarks.
            let [x, y, z] = position;
            out = add(out, mul(crease.displacement([x + out[0], y, z]), glute_share));
        }
        out
    }

    /// 0..1: how much the narrow crease needs a fine mesh here.
    pub fn crease_detail(&self, position: [f32; 3], glute_share: f32, near: &mut Vec<(f32, u32)>) -> f32 {
        let Some(crease) = self.crease.as_ref().filter(|_| glute_share > 0.0) else { return 0.0 };
        let [x, y, z] = position;
        crease.detail([x + self.resized(position, 0.0, glute_share, near)[0], y, z]) * glute_share
    }

    fn resized(
        &self,
        position: [f32; 3],
        breast_share: f32,
        glute_share: f32,
        near: &mut Vec<(f32, u32)>,
    ) -> [f32; 3] {
        let mut out = [0.0; 3];
        let patches =
            [(&self.breast, breast_share), (&self.breast_shape, breast_share), (&self.glute, glute_share)];
        for (patch, share) in patches {
            if let Some(patch) = patch.as_ref().filter(|_| share > 0.0) {
                out = add(out, mul(patch.sample(position, near), share));
            }
        }
        out
    }
}

/// Add a displacement to every vertex of one LOD and turn its normals with the
/// surface. Hard edges and authored normal detail are kept.
pub(super) fn displace_lod(
    lod: &mut GlmLod,
    ids: &[Vec<u32>],
    before: &[[f32; 3]],
    field: &[[f32; 3]],
) -> Result<(), String> {
    let mut old_faces = vec![[0.0; 3]; before.len()];
    let mut new_faces = vec![[0.0; 3]; before.len()];
    let after: Vec<_> = before.iter().zip(field).map(|(&p, &d)| add(p, d)).collect();
    if after.iter().flatten().any(|v| !v.is_finite()) {
        return Err("nonfinite body shape vertex".into());
    }
    for (surface, own) in lod.surfaces.iter().zip(ids) {
        for face in &surface.triangles {
            if face.iter().any(|&i| i as usize >= own.len()) {
                return Err("invalid body shape triangle".into());
            }
            let corners = face.map(|i| own[i as usize] as usize);
            let normal = |p: &[[f32; 3]]| {
                let [a, b, c] = corners.map(|i| p[i]);
                cross(sub(b, a), sub(c, a))
            };
            let (old, new) = (normal(before), normal(&after));
            for id in corners {
                old_faces[id] = add(old_faces[id], old);
                new_faces[id] = add(new_faces[id], new);
            }
        }
    }
    for (surface, own) in lod.surfaces.iter_mut().zip(ids) {
        for (vertex, &id) in surface.vertices.iter_mut().zip(own) {
            let id = id as usize;
            if field[id] == [0.0; 3] && old_faces[id] == new_faces[id] {
                continue;
            }
            vertex.position = add(vertex.position, field[id]);
            let (old, new) = (normalize(old_faces[id]), normalize(new_faces[id]));
            if dot(old, old) > 0.0 && dot(new, new) > 0.0 {
                let sign = if dot(old, vertex.normal) < 0.0 { -1.0 } else { 1.0 };
                vertex.normal = normalize(add(vertex.normal, mul(sub(new, old), sign)));
            }
        }
    }
    Ok(())
}

/// Bake the size sliders into a model. `share` returns the chest and hip share
/// of a vertex: (surface position in the LOD, vertex index).
pub fn apply_size(
    glm: &mut GlmModel,
    field: &SizeField,
    share: impl Fn(&crate::ghoul2::GlmSurface, usize) -> (f32, f32),
) -> Result<(), String> {
    let mut near = Vec::new();
    for lod in &mut glm.lods {
        let mut known = HashMap::<[i32; 3], u32>::new();
        let mut before = Vec::new();
        let mut moves = Vec::<([f32; 3], f32)>::new();
        let mut ids = Vec::with_capacity(lod.surfaces.len());
        for surface in &lod.surfaces {
            let mut own = Vec::with_capacity(surface.vertices.len());
            for (index, vertex) in surface.vertices.iter().enumerate() {
                let id = *known.entry(weld_key(vertex.position)).or_insert_with(|| {
                    before.push(vertex.position);
                    moves.push(([0.0; 3], 0.0));
                    before.len() as u32 - 1
                });
                let (breast, glute) = share(surface, index);
                let entry = &mut moves[id as usize];
                entry.0 = add(entry.0, field.displacement(vertex.position, breast, glute, &mut near));
                entry.1 += 1.0;
                own.push(id);
            }
            ids.push(own);
        }
        // Seam vertices with different skin weights still move together.
        let moves: Vec<_> = moves.into_iter().map(|(sum, count)| mul(sum, 1.0 / count)).collect();
        displace_lod(lod, &ids, &before, &moves)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_matches_a_full_search() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as f32 / 65_536.0 * 10.0
        };
        let points: Vec<[f32; 3]> = (0..300).map(|_| [next(), next(), next()]).collect();
        let tree = Nearest::new(points.iter().copied());
        let mut near = Vec::new();
        for _ in 0..40 {
            let at = [next(), next(), next()];
            let mut all: Vec<_> = points.iter().map(|&p| dot(sub(at, p), sub(at, p))).collect();
            all.sort_by(f32::total_cmp);
            tree.query(at, 9, f32::INFINITY, &mut near);
            assert_eq!(near.iter().map(|n| n.0).collect::<Vec<_>>(), all[..9]);
            tree.query(at, 9, 1.5, &mut near);
            assert_eq!(near.len(), all.iter().take(9).filter(|&&d| d < 2.25).count());
        }
    }

    #[test]
    fn size_values_pass_through_their_keys() {
        let keys = [-2.0, 0.75, 1.5, 3.0];
        assert_eq!(size_blend(&keys, 0.0), None);
        assert_eq!(size_blend(&keys, f32::NAN), None);
        assert_eq!(size_blend(&keys, -9.0), Some(vec![(0, 1.0)]));
        assert_eq!(size_blend(&keys, 0.375), Some(vec![(1, 0.5)]));
        assert_eq!(size_blend(&keys, 2.25), Some(vec![(2, 0.5), (3, 0.5)]));
        assert_eq!(size_blend(&keys, 9.0), Some(vec![(2, 0.0), (3, 1.0)]));
    }

    #[test]
    fn belly_passes_through_its_keys_and_neutral_is_still() {
        let shares = |belly| column_shares(BodyShapeParams { belly, ..Default::default() });
        assert!(!Tissue::needed(BodyShapeParams::default()));
        assert_eq!(shares(1.0)[3..6], [0.0, 0.0, 1.0]);
        assert!((shares(0.5)[3] - 0.5).abs() < 1e-5 && (shares(0.5)[4] - 0.5).abs() < 1e-5);
        assert!((shares(0.1)[3] - 0.3).abs() < 1e-5);
    }

    #[test]
    fn age_uses_only_the_corresponding_endpoint() {
        let shares = |age| column_shares(BodyShapeParams { age, ..Default::default() });
        for (age, young) in [(0.0, 0.30), (0.25, 0.15)] {
            let weights = shares(age);
            assert_eq!(weights[12], 0.0);
            let expected = young * 0.2936 / (1.0 - young + young * 0.2936);
            assert!((weights[13] - expected).abs() < 1e-6);
        }
        assert_eq!(shares(0.5), [0.0; COLUMNS]);
        assert_eq!(shares(0.75)[12..14], [0.5, 0.0]);
        assert_eq!(shares(1.0)[12..14], [1.0, 0.0]);
        let shipped = shapes().unwrap();
        for body in [&shipped.female, &shipped.male] {
            assert!(body.points.iter().any(|p| p.moves[13] != [0; 3]));
        }
    }

    #[test]
    fn frame_and_limb_columns_are_independent_and_present() {
        let mut p = BodyShapeParams::default();
        p.shoulders = 1.0;
        p.torso = 0.0;
        p.arms = 0.75;
        p.hands = 0.25;
        p.calves = 0.625;
        p.feet = 0.375;
        let shares = column_shares(p);
        assert_eq!(shares[..14], [0.; 14]);
        assert_eq!(shares[14..], [1., -1., 0.5, -0.5, 0.25, -0.25]);
        let shipped = shapes().unwrap();
        for body in [&shipped.female, &shipped.male] {
            for col in 14..COLUMNS {
                assert!(body.points.iter().any(|p| p.moves[col] != [0; 3]));
            }
        }
    }

    #[test]
    fn shipped_face_grid_has_all_features_and_mirrors_at_the_midline() {
        let face = shapes().unwrap().face.as_ref().unwrap();
        for i in 0..8 {
            assert!(face.0.iter().any(|point| point[i] != [0; 3]));
        }
        let mut weights = [0.0; 8];
        weights[0] = 1.0;
        assert!(face.sample(0.0, 34.0, &weights)[1] < -5.0);
        weights[1] = 1.0;
        let [x, y, z] = face.sample(18.0, 28.0, &weights);
        assert!(x > 0.0);
        assert_eq!(face.sample(-18.0, 28.0, &weights), [-x, y, z]);
        assert_eq!(face.sample(0.0, 34.0, &weights)[0], 0.0);
        assert_eq!(face.sample(90.0, 0.0, &weights), [0.0; 3]);
    }

    #[test]
    fn malformed_data_is_rejected() {
        for bytes in [vec![], b"JKSHAPE1".to_vec(), b"JKSHAPE2".to_vec(), b"JKSHAPE3".to_vec(), b"JKSHAPE4".to_vec(), vec![255; 4096]] {
            assert!(Shapes::parse(&bytes).is_err());
        }
    }

    #[test]
    fn glute_crease_only_tucks_the_rear_midline() {
        let landmarks = SizeLandmarks { breast: None, glute: Some([6.0, 4.0, 36.0]) };
        let field = |amount| SizeField::new(true, landmarks, 0.0, 0.5, 0.0, amount).unwrap();
        assert!(field(0.0).is_none());
        let full = field(1.0).unwrap();
        let shift = |p, share| full.displacement(p, 0.0, share, &mut Vec::new());
        let center = [0.0, 4.0, 36.0];
        let [x, y, z] = shift(center, 1.0);
        assert!(x == 0.0 && y < -1.0 && z == 0.0);
        assert_eq!(shift(center, 0.0), [0.0; 3]);
        // At half depth the sides should already be close to the center.
        let [dx, dy, dz] = shift([0.75, 4.0, 36.0], 1.0);
        assert!((dy / y - 0.5).abs() < 0.05);
        assert!(0.75 + dx > 0.0 && 0.75 + dx < 0.3);
        assert_eq!(shift([-0.75, 4.0, 36.0], 1.0), [-dx, dy, dz]);
        let mut previous = 0.0;
        for i in 1..=30 {
            let x = i as f32 * 0.1;
            let moved = x + shift([x, 4.0, 36.0], 1.0)[0];
            assert!(moved > previous);
            previous = moved;
        }
        for p in [[0.0, -4.0, 36.0], [3.0, 4.0, 36.0], [0.0, 4.0, 41.0], [0.0, 4.0, 31.0]] {
            assert_eq!(shift(p, 1.0), [0.0; 3]);
        }
    }

    #[test]
    fn shipped_shapes_move_the_front_and_the_back() {
        let landmarks = SizeLandmarks { breast: Some([3.0, -4.0, 52.0]), glute: Some([6.0, 4.0, 36.0]) };
        let mut near = Vec::new();
        let field = SizeField::new(true, landmarks, 3.0, 0.5, 4.0, 0.0).unwrap().unwrap();
        assert!(field.displacement([3.0, -4.0, 52.0], 1.0, 1.0, &mut near)[1] < -0.5);
        assert!(field.displacement([3.0, 4.0, 36.0], 1.0, 1.0, &mut near)[1] > 0.5);
        assert_eq!(field.displacement([3.0, -4.0, 52.0], 0.0, 0.0, &mut near), [0.0; 3]);
        assert_eq!(field.displacement([0.0, 0.0, 5.0], 1.0, 1.0, &mut near), [0.0; 3]);
        let lifted = SizeField::new(true, landmarks, 0.0, 1.0, 0.0, 0.0).unwrap().unwrap();
        let droopy = SizeField::new(true, landmarks, 0.0, 0.0, 0.0, 0.0).unwrap().unwrap();
        let mut rise = |field: &SizeField| field.displacement([3.0, -4.0, 52.0], 1.0, 1.0, &mut near)[2];
        assert!(rise(&lifted) > 0.0 && rise(&droopy) < 0.0);
        // Male bodies take the same breast patch.
        let male = SizeField::new(false, landmarks, 3.0, 0.5, 0.0, 0.0).unwrap().unwrap();
        assert!(male.displacement([3.0, -4.0, 52.0], 1.0, 1.0, &mut near)[1] < -0.5);
        assert!(SizeField::new(false, landmarks, 0.0, 0.5, 2.0, 0.0).unwrap().is_some());
    }
}
