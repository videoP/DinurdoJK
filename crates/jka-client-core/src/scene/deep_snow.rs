//! Deep snow (`q3map_dinurdoSnowDepth <units>` on a snow material): the drawn snow stands that
//! high over the ground the map was built with. Collision keeps the map's own ground, so movement and
//! the protocol see nothing of it and bodies stand in the snow up to its depth.
//!
//! The raise happens once, in the world mesh. What lies open at its rim rests at the slope
//! snow holds: wobble-fx's `holds()` (see `renderer/deep_snow/LICENSE-wobble-fx.txt`), the same limit its slumping
//! pass leaves the sides of a track at. Positions here are native JKA (Z up), noise in metres.
use jka_assets::bsp::{Bsp, Mesh, Vertex, MATERIAL_MASK, MATERIAL_SNOW};
use jka_assets::shader::Shader;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const UNITS_PER_METER: f32 = 39.370_08;
/// Deeper snow than this hides a standing player.
const MAX_DEPTH: f32 = 96.0;
/// The steepest ground that holds deep snow (upward part of its normal).
const MIN_UP: f32 = 0.5;
const CELL: f32 = 64.0;
/// How finely the rim is looked at.
const RIM_STEP: f32 = 4.0;
/// Shortest edge the slopes are cut into, and how far a straight edge may miss them.
const MIN_EDGE: f32 = 12.0;
const MAX_ERROR: f32 = 1.0;
const CONTENTS_SOLID: u32 = 0x0000_0001;

static ENABLED: AtomicBool = AtomicBool::new(true);
/// `r_deepSnow`, read when a map is prepared.
pub fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }
pub fn set_enabled(on: bool) { ENABLED.store(on, Ordering::Relaxed); }

/// How much of each part of the snow's look, 0 off.
pub struct Strength(AtomicU32);
impl Strength {
    pub const MAX: f32 = 2.0;
    pub fn get(&self) -> f32 { f32::from_bits(self.0.load(Ordering::Relaxed)) }
    pub fn set(&self, value: f32) { if value.is_finite() { self.0.store(value.clamp(0.0, Self::MAX).to_bits(), Ordering::Relaxed); } }
}
/// `r_deepSnowDrifts`, read when a map is prepared; `r_snowGlow` and `r_snowGlints`, read each frame.
pub static DRIFTS: Strength = Strength(AtomicU32::new(1.0_f32.to_bits()));
pub static GLOW: Strength = Strength(AtomicU32::new(1.0_f32.to_bits()));
pub static GLINTS: Strength = Strength(AtomicU32::new(1.0_f32.to_bits()));

/// What the renderer needs besides the raised world mesh.
#[derive(Default)]
pub struct DeepSnow {
    /// By BSP shader: the snow's depth, 0 without any.
    pub depths: Vec<f32>,
    /// By BSP shader: not snow itself, so its snow is there only while it snows.
    pub weather: Vec<bool>,
    /// The ground under each raised vertex: its height and normal, by raised position. Render space (Y up).
    pub ground: HashMap<[u32; 3], (f32, P3)>,
    /// How strong the drifts are.
    pub drifts: f32,
    /// By BSP surface: how far its bounds grew.
    pub raised: HashMap<usize, f32>,
}

pub type P3 = [f32; 3];
fn sub(a: P3, b: P3) -> P3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: P3, b: P3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: P3, b: P3) -> P3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn lerp3(a: P3, b: P3, t: f32) -> P3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn cell(x: f32, y: f32) -> (i32, i32) { ((x / CELL).floor() as i32, (y / CELL).floor() as i32) }

/// Things by the 64-unit squares their bounds touch.
struct Grid(HashMap<(i32, i32), Vec<u32>>);
impl Grid {
    fn new() -> Self { Self(HashMap::new()) }
    fn add(&mut self, id: u32, min: [f32; 2], max: [f32; 2]) {
        let (a, b) = (cell(min[0], min[1]), cell(max[0], max[1]));
        for x in a.0..=b.0 { for y in a.1..=b.1 { self.0.entry((x, y)).or_default().push(id); } }
    }
    fn at(&self, x: f32, y: f32) -> &[u32] { self.0.get(&cell(x, y)).map_or(&[], Vec::as_slice) }
}

// ---- wobble-fx noise.mjs, bit for bit: `scramble` is Chris Wellons' lowbias32 (public domain),
// `wave` Ken Perlin's gradient noise.
fn scramble(mut x: u32) -> u32 {
    x ^= x >> 16; x = x.wrapping_mul(0x7feb_352d); x ^= x >> 15; x = x.wrapping_mul(0x846c_a68b); x ^ (x >> 16)
}
fn wave(p: [f32; 2]) -> f32 {
    let base = p.map(f32::floor);
    let f = [p[0] - base[0], p[1] - base[1]];
    let blend = f.map(|f| f * f * f * (f * (f * 6.0 - 15.0) + 10.0));
    let corner = |i: i32| {
        let step = [i & 1, i >> 1];
        let seed = scramble(((base[0] as i32 + step[0]) as u32)
            .wrapping_add(scramble(((base[1] as i32 + step[1]) as u32).wrapping_add(0x9e37_79b9))));
        let random = (scramble(seed.wrapping_add(0x9e37_79b9)) >> 8) as f32 / 16_777_216.0;
        let (sin, cos) = (std::f32::consts::TAU * random).sin_cos();
        cos * (f[0] - step[0] as f32) + sin * (f[1] - step[1] as f32)
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    1.5 * mix(mix(corner(0), corner(1), blend[0]), mix(corner(2), corner(3), blend[0]), blend[1])
}
fn layered(mut p: [f32; 2], count: u32) -> f32 {
    let (mut sum, mut share) = (0.0, 0.5);
    for _ in 0..count {
        sum += share * wave(p);
        // GLSL `mat2(1.62, 1.18, -1.18, 1.62) * p`: columns first.
        p = [1.62 * p[0] - 1.18 * p[1] + 17.3, 1.18 * p[0] + 1.62 * p[1] + 17.3];
        share *= 0.5;
    }
    sum
}
/// tracks.mjs `holds`: how steep the snow stands here. Takes render-space metres, as the track passes do.
fn holds(p: P3) -> f32 {
    let p = [p[0] / UNITS_PER_METER, -p[1] / UNITS_PER_METER];
    let t = ((layered([p[0] * 3.5 + 9.0, p[1] * 3.5 + 9.0], 4) + 0.4) / 0.8).clamp(0.0, 1.0);
    0.8 + 0.55 * (t * t * (3.0 - 2.0 * t))
}

/// How much a drift may add to or take from the snow's depth.
const DRIFT_MOST: f32 = 0.6;
/// drifts.mjs: the wind, `leaning` and the two larger shapes of `driftHeight`, in metres. Its smaller ones are in
/// passes/deep_snow.slang. Left out: what it has around trees, and the banks it places by hand.
fn drift(p: P3) -> f32 {
    const WIND: [f32; 2] = [0.93, 0.37];
    let p = [p[0] / UNITS_PER_METER, -p[1] / UNITS_PER_METER];
    let leaning = |size: f32, lean: f32, seed: f32| {
        let q = [(p[0] * WIND[0] + p[1] * WIND[1]) / size * 0.72 + seed, (p[1] * WIND[0] - p[0] * WIND[1]) / size + seed];
        let height = layered(q, 2);
        layered([q[0] - lean * height, q[1]], 2)
    };
    // As far from its clearing as open ground is, the wind has been at work nearly everywhere.
    let t = ((layered([p[0] * 0.19 + 40.0, p[1] * 0.19 + 40.0], 2) + 0.6) / 0.6).clamp(0.0, 1.0);
    0.62 * leaning(6.4, 0.55, 0.0) + 0.17 * leaning(2.3, 0.6, 20.0) * (0.4 + 0.6 * t * t * (3.0 - 2.0 * t))
}

struct Triangle { p: [P3; 3], depth: f32, weather: bool }
impl Triangle {
    /// Height of its plane over `x, y`, where that lies on it.
    fn height(&self, x: f32, y: f32) -> Option<f32> {
        let [a, b, c] = self.p;
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < 1e-4 { return None; }
        let v = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
        let w = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
        (v >= -1e-3 && w >= -1e-3 && v + w <= 1.002).then(|| a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w)
    }
}

/// A piece of the rim and how high the snow may lie there; `snow`: on snow that deep, with its own drifts.
#[derive(Clone, Copy)]
struct Rim { a: P3, b: P3, level: f32, snow: bool }

/// How high the snow lies: its depth, less where its rim cannot hold it.
struct Snow { rims: Vec<Rim>, grid: Grid, drifts: f32 }
impl Snow {
    fn height(&self, p: P3, depth: f32) -> f32 {
        // Upstream's snow is about a metre deep where its drifts are this tall: less snow, lower drifts.
        let drifted = if self.drifts > 0.0 { 1.0 + (drift(p) * self.drifts).clamp(-DRIFT_MOST, DRIFT_MOST) } else { 1.0 };
        let depth = depth * drifted;
        let near = self.grid.at(p[0], p[1]);
        if near.is_empty() { return depth; }
        let mut slope = None;
        near.iter().fold(depth, |height, &id| {
            let Rim { a, b, level, snow } = self.rims[id as usize];
            let level = if snow { level * drifted } else { level };
            if level >= height { return height; }
            let (way, to) = (sub(b, a), sub(p, a));
            let t = (dot(to, way) / dot(way, way).max(1e-9)).clamp(0.0, 1.0);
            let d = sub(to, way.map(|v| v * t));
            let far = dot(d, d).sqrt();
            // `holds` never falls under 0.8.
            if level + 0.8 * far >= height { return height; }
            height.min(level + *slope.get_or_insert_with(|| holds(p)) * far)
        })
    }

    /// Whether a straight line from `a` to `b` misses the snow's shape. Depends on nothing but the
    /// two ends, so triangles that share an edge cut it alike.
    fn bends(&self, a: P3, b: P3, depth: f32) -> bool {
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        let way = sub(b, a);
        let length = dot(way, way).sqrt();
        if length <= MIN_EDGE { return false; }
        let (from, to) = (self.height(a, depth), self.height(b, depth));
        let steps = (length / RIM_STEP).ceil() as u32;
        (1..steps).any(|i| {
            let p = lerp3(a, b, i as f32 / steps as f32);
            // Away from the rims there are only the drifts, which are wide.
            if i % 4 != 0 && self.grid.at(p[0], p[1]).is_empty() { return false; }
            let t = i as f32 / steps as f32;
            (self.height(p, depth) - (from + (to - from) * t)).abs() > MAX_ERROR
        })
    }

    /// The normal of the snow over ground with `normal`.
    fn normal(&self, p: P3, normal: P3, depth: f32) -> P3 {
        const REACH: f32 = 2.0;
        let up = normal[2].max(0.1);
        let ground = [-normal[0] / up, -normal[1] / up];
        let at = |dx: f32, dy: f32| self.height([p[0] + dx, p[1] + dy, p[2] + ground[0] * dx + ground[1] * dy], depth);
        // Both sides of the spot lie on the snow; past the rim the height climbs again.
        let slope = [at(REACH, 0.0) - at(-REACH, 0.0), at(0.0, REACH) - at(0.0, -REACH)].map(|v| v / (2.0 * REACH));
        let n = [-(ground[0] + slope[0]), -(ground[1] + slope[1]), 1.0];
        let length = dot(n, n).sqrt();
        n.map(|v| v / length)
    }
}

/// The map's solid brushes, to ask what stands beside the snow.
struct Solids<'a> { bsp: &'a Bsp, grid: Grid }
impl<'a> Solids<'a> {
    fn new(bsp: &'a Bsp) -> Self {
        let mut grid = Grid::new();
        for id in bsp.models.first().map_or(0..0, |world| world.brushes.clone()) {
            let Some(brush) = bsp.brushes.get(id) else { continue };
            if bsp.shaders.get(brush.shader).is_none_or(|shader| shader.contents & CONTENTS_SOLID == 0) { continue; }
            let (mut min, mut max) = ([f32::NEG_INFINITY; 2], [f32::INFINITY; 2]);
            for plane in bsp.brush_sides[brush.sides.clone()].iter().filter_map(|side| bsp.planes.get(side.plane)) {
                for axis in 0..2 {
                    if plane.normal[axis] > 0.999 { max[axis] = max[axis].min(plane.distance); }
                    if plane.normal[axis] < -0.999 { min[axis] = min[axis].max(-plane.distance); }
                }
            }
            if min.iter().chain(&max).all(|v| v.is_finite() && v.abs() < 200_000.0) { grid.add(id as u32, min, max); }
        }
        Self { bsp, grid }
    }
    fn solid(&self, p: P3) -> bool {
        self.grid.at(p[0], p[1]).iter().any(|&id| {
            let brush = &self.bsp.brushes[id as usize];
            self.bsp.brush_sides[brush.sides.clone()].iter().filter_map(|side| self.bsp.planes.get(side.plane))
                .all(|plane| dot(plane.normal, p) <= plane.distance + 0.01)
        })
    }
    /// How high something solid stands over `p`, up to `depth`.
    fn wall(&self, p: P3, depth: f32) -> f32 {
        let mut height = 0.0;
        while height < depth && self.solid([p[0], p[1], p[2] + height + 1.0]) { height += 2.0; }
        height.min(depth)
    }
}

/// By BSP shader: the depth, and whether only falling snow brings it.
pub(in crate::scene) fn depths(bsp: &Bsp, library: &BTreeMap<String, Shader>) -> Vec<(f32, bool)> {
    bsp.shaders.iter().map(|shader| {
        let name = String::from_utf8_lossy(&shader.name).to_ascii_lowercase();
        let Some(definition) = jka_assets::shader::find_shader(library, &name) else { return (0.0, false) };
        let snow = shader.surface_flags & MATERIAL_MASK == MATERIAL_SNOW
            || definition.material_name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case("snow"));
        (definition.snow_depth.map_or(0.0, |depth| depth.min(MAX_DEPTH)), !snow)
    }).collect()
}

/// Raise the map's deep snow. None without any.
pub(in crate::scene) fn raise(bsp: &Bsp, mesh: &mut Mesh, library: &BTreeMap<String, Shader>, drifts: f32) -> Option<DeepSnow> {
    let (depths, weather): (Vec<f32>, Vec<bool>) = depths(bsp, library).into_iter().unzip();
    if depths.iter().all(|&depth| depth <= 0.0) { return None; }
    let started = std::time::Instant::now();
    let facing_up = |p: &[P3; 3]| {
        // BSP triangles wind clockwise; snow lies on either reading, the vertex normal tells which way is up.
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let length = dot(n, n).sqrt();
        length > 1e-4 && n[2].abs() / length >= MIN_UP
    };
    let raised_triangle = |mesh: &Mesh, indices: &[u32]| {
        let v: [Vertex; 3] = std::array::from_fn(|i| mesh.vertices[indices[i] as usize]);
        let p = v.map(|v| v.position);
        (facing_up(&p) && v.iter().all(|v| v.normal[2] > 0.0)).then_some((v, p))
    };
    let mut triangles = Vec::new();
    for batch in mesh.batches.iter().filter(|batch| depths[batch.shader] > 0.0) {
        for indices in mesh.indices[batch.indices.clone()].as_chunks::<3>().0 {
            if let Some((_, p)) = raised_triangle(mesh, indices) { triangles.push(Triangle { p, depth: depths[batch.shader], weather: weather[batch.shader] }); }
        }
    }
    let snow = rims(bsp, &triangles, drifts);

    let mut out = DeepSnow { depths, weather, drifts, ..Default::default() };
    let mut surfaces = HashSet::new();
    for id in 0..mesh.batches.len() {
        let (surface, shader, range) = { let b = &mesh.batches[id]; (b.surface, b.shader, b.indices.clone()) };
        let depth = out.depths[shader];
        if depth <= 0.0 { continue; }
        let old = mesh.indices[range].to_vec();
        let start = mesh.indices.len();
        let mut pending = Vec::new();
        for indices in old.as_chunks::<3>().0 {
            match raised_triangle(mesh, indices) { Some((v, _)) => pending.push(v), None => mesh.indices.extend_from_slice(indices) }
        }
        let mut done: Vec<[Vertex; 3]> = Vec::new();
        for level in 0.. {
            if pending.is_empty() { break; }
            let cut = pending.par_iter().map(|&v| {
                let mut next: Vec<[Vertex; 3]> = Vec::new();
                let mid = |a: usize, b: usize| (level < 12 && snow.bends(v[a].position, v[b].position, depth)).then(|| midpoint(&v[a], &v[b]));
                let [a, b, c] = v;
                let cuts = (mid(0, 1), mid(1, 2), mid(2, 0));
                let mut add = |t: [Vertex; 3]| next.push(t);
                match cuts {
                    (None, None, None) => {}
                    (Some(ab), None, None) => { add([a, ab, c]); add([ab, b, c]); }
                    (None, Some(bc), None) => { add([a, b, bc]); add([a, bc, c]); }
                    (None, None, Some(ca)) => { add([a, b, ca]); add([ca, b, c]); }
                    (Some(ab), Some(bc), None) => { add([ab, b, bc]); add([a, ab, c]); add([ab, bc, c]); }
                    (None, Some(bc), Some(ca)) => { add([ca, bc, c]); add([a, b, ca]); add([b, bc, ca]); }
                    (Some(ab), None, Some(ca)) => { add([a, ab, ca]); add([ab, b, ca]); add([b, c, ca]); }
                    (Some(ab), Some(bc), Some(ca)) => { add([a, ab, ca]); add([ab, b, bc]); add([ca, bc, c]); add([ab, bc, ca]); }
                }
                (v, next)
            }).collect::<Vec<_>>();
            pending.clear();
            for (v, next) in cut { if next.is_empty() { done.push(v); } else { pending.extend(next); } }
        }
        // Six triangles share a corner; its height and normal are worked out once.
        let corner = |v: &Vertex| (v.position.map(f32::to_bits), v.normal.map(f32::to_bits));
        let mut first = HashMap::new();
        let mut corners: Vec<(P3, P3)> = Vec::new();
        for v in done.iter().flatten() { first.entry(corner(v)).or_insert_with(|| { corners.push((v.position, v.normal)); corners.len() - 1 }); }
        let shapes: Vec<(f32, P3)> = corners.par_iter().map(|&(p, normal)| (snow.height(p, depth), snow.normal(p, normal, depth))).collect();
        for v in done.iter().flatten() {
            let (height, normal) = shapes[first[&corner(v)]];
            let mut lifted = *v;
            lifted.normal = normal;
            lifted.position[2] += height;
            out.ground.insert(super::render_position(lifted.position).map(f32::to_bits), (v.position[2], super::render_position(v.normal)));
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices.push(lifted);
        }
        mesh.batches[id].indices = start..mesh.indices.len();
        let grown = out.raised.entry(surface).or_insert(0.0);
        *grown = grown.max(depth * tallest(drifts));
        surfaces.insert(surface);
    }
    // Curves are plain triangles now: their grids no longer describe them.
    mesh.patches.retain(|patch| !surfaces.contains(&patch.surface));
    eprintln!("[DEEP SNOW] {} triangles raised into {} vertices, {} rim pieces, {:.1} ms", triangles.len(),
        out.ground.len(), snow.rims.len(), started.elapsed().as_secs_f64() * 1000.0);
    Some(out)
}

fn tallest(drifts: f32) -> f32 { if drifts > 0.0 { 1.0 + DRIFT_MOST } else { 1.0 } }

/// Where the snow ends, and how high it may lie there: as high as what it leans on.
fn rims(bsp: &Bsp, triangles: &[Triangle], drifts: f32) -> Snow {
    let mut ground = Grid::new();
    for (id, t) in triangles.iter().enumerate() {
        let fold = |axis: usize, f: fn(f32, f32) -> f32| f(f(t.p[0][axis], t.p[1][axis]), t.p[2][axis]);
        ground.add(id as u32, [fold(0, f32::min) - 1.0, fold(1, f32::min) - 1.0], [fold(0, f32::max) + 1.0, fold(1, f32::max) + 1.0]);
    }
    // An edge two triangles of one depth share exactly is no rim.
    let key = |p: P3| p.map(|v| (v * 16.0).round() as i32);
    let mut shared = HashMap::<_, u32>::new();
    let name = |t: &Triangle, i: usize| {
        let (a, b) = (key(t.p[i]), key(t.p[(i + 1) % 3]));
        (a.min(b), a.max(b), t.depth.to_bits(), t.weather)
    };
    for t in triangles { for i in 0..3 { *shared.entry(name(t, i)).or_default() += 1; } }
    let solids = Solids::new(bsp);
    let mut rims: Vec<Rim> = Vec::new();
    for (id, t) in triangles.iter().enumerate() {
        for i in 0..3 {
            if shared[&name(t, i)] > 1 { continue; }
            let (a, b, c) = (t.p[i], t.p[(i + 1) % 3], t.p[(i + 2) % 3]);
            let way = sub(b, a);
            let flat = way[0].hypot(way[1]);
            if flat < 1e-3 { continue; }
            // Away from the third corner.
            let mut out = [way[1] / flat, -way[0] / flat];
            if out[0] * (c[0] - a[0]) + out[1] * (c[1] - a[1]) > 0.0 { out = out.map(|v| -v); }
            let steps = (flat / RIM_STEP).ceil().max(1.0) as u32;
            let mut open: Option<Rim> = None;
            for step in 0..steps {
                let (from, to) = (lerp3(a, b, step as f32 / steps as f32), lerp3(a, b, (step + 1) as f32 / steps as f32));
                let m = lerp3(from, to, 0.5);
                let beside = |far: f32| [m[0] + out[0] * far, m[1] + out[1] * far];
                let q = beside(0.25);
                // Lasting snow cannot lean on snow that comes and goes.
                let next = ground.at(q[0], q[1]).iter().filter(|&&other| other != id as u32 && (t.weather || !triangles[other as usize].weather))
                    .filter_map(|&other| {
                        let other = &triangles[other as usize];
                        other.height(q[0], q[1]).filter(|z| (z - m[2]).abs() < 4.0).map(|_| other.depth)
                    }).fold(None, |deepest: Option<f32>, d| Some(deepest.map_or(d, |v| v.max(d))));
                let snow = next.is_some();
                let full = if snow { t.depth } else { t.depth * tallest(drifts) };
                let level = next.unwrap_or_else(|| { let q = beside(1.0); solids.wall([q[0], q[1], m[2]], full) });
                if level >= full { rims.extend(open.take()); continue; }
                match &mut open {
                    Some(rim) if rim.level == level && rim.snow == snow => rim.b = to,
                    _ => { rims.extend(open.take()); open = Some(Rim { a: from, b: to, level, snow }); }
                }
            }
            rims.extend(open);
        }
    }
    let mut grid = Grid::new();
    // `holds` never falls under 0.8.
    let reach = triangles.iter().map(|t| t.depth).fold(0.0, f32::max) * tallest(drifts) / 0.8 + 4.0;
    for (id, rim) in rims.iter().enumerate() {
        grid.add(id as u32, [rim.a[0].min(rim.b[0]) - reach, rim.a[1].min(rim.b[1]) - reach],
            [rim.a[0].max(rim.b[0]) + reach, rim.a[1].max(rim.b[1]) + reach]);
    }
    Snow { rims, grid, drifts }
}

fn midpoint(a: &Vertex, b: &Vertex) -> Vertex {
    let n = lerp3(a.normal, b.normal, 0.5);
    let length = dot(n, n).sqrt().max(1e-6);
    Vertex {
        // The same sum from either end, so that neighbours meet exactly.
        position: std::array::from_fn(|i| (a.position[i] + b.position[i]) * 0.5),
        texcoord: std::array::from_fn(|i| (a.texcoord[i] + b.texcoord[i]) * 0.5),
        lightmap_uv: std::array::from_fn(|s| std::array::from_fn(|i| (a.lightmap_uv[s][i] + b.lightmap_uv[s][i]) * 0.5)),
        normal: n.map(|v| v / length),
        color: std::array::from_fn(|s| std::array::from_fn(|i| ((u16::from(a.color[s][i]) + u16::from(b.color[s][i])) / 2) as u8)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_slopes_to_an_open_rim_and_keeps_its_depth_away_from_it() {
        let rims = vec![Rim { a: [0.0, 0.0, 0.0], b: [512.0, 0.0, 0.0], level: 0.0, snow: false }];
        let mut grid = Grid::new();
        grid.add(0, [-64.0, -64.0], [576.0, 64.0]);
        let snow = Snow { rims, grid, drifts: 0.0 };
        assert_eq!(snow.height([256.0, 0.0, 0.0], 24.0), 0.0);
        let near = snow.height([256.0, 10.0, 0.0], 24.0);
        assert!((8.0..=13.5).contains(&near), "{near}");
        assert_eq!(snow.height([256.0, 200.0, 0.0], 24.0), 24.0);
        assert!(snow.bends([256.0, 0.0, 0.0], [256.0, 200.0, 0.0], 24.0));
        assert!(!snow.bends([256.0, 100.0, 0.0], [256.0, 200.0, 0.0], 24.0));
    }
}
