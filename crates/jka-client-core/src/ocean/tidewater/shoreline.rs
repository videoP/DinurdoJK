//! Extract a connected breaker contour from the same dry/wet BSP samples as Ninja Coast.
//! All positions after the row reversal are Tidewater XZ metres.
use super::{super::coast_bed::Source, OCEAN_UNITS_PER_METER};
use glam::Vec2;
use std::{collections::HashMap, sync::Arc, thread::JoinHandle};

// Exact full-resolution Ninja Coast capture key (7.8125 JKA units).
pub(super) const SIZE: usize = 512;
pub(super) const CELL: f32 = 100.0 / SIZE as f32;
pub(super) const LIMIT: usize = 8192;
const LANDING: f32 = -0.32;
type Edge = (i32, i32, bool);
// Matches BreakPoint in tw_breaker.slang. The last vector holds the two
// connected neighbours and the lengths of their edges in metres.
pub(super) type CoastPoint = [f32; 12];

pub(super) struct Patch {
    pub origin: [i32; 2],
    // world position, shoreward normal, exposure, wall, previous id, alongshore metres
    pub points: Vec<CoastPoint>,
    pub segments: Vec<[u32; 2]>,
    // bed, endpoint indices, projection on nearest segment
    pub cells: Vec<[f32; 4]>,
    edges: HashMap<Edge, (usize, f32)>,
}

/// Margin on the break strip for the shader's slice frame against the CPU's cell-centre distances (metres).
pub(super) const BREAK_PAD: f32 = 0.5;
/// Where ShoreBreak can break, for the CDLOD break band (`cdlod::Hooks::detail`).
/// Per 4x4-cell block, the range of its cells' signed distance from the
/// landing contour (their nearest exposed break segment, `cells[1..3]`),
/// seaward positive along the coast normal, over cells with a segment, a
/// bed at or under Swash's 2 m domain and a centre inside breakEdge's 48%.
/// `lo`/`hi` hold min/max pyramids of it for conservative node queries.
pub(super) struct BreakZone {
    pub origin: [f64; 2],
    lo: Vec<Vec<f32>>,
    hi: Vec<Vec<f32>>,
}
pub(super) const ZONE_BLOCK: usize = 4;
pub(super) const ZONE_N: usize = SIZE / ZONE_BLOCK;
/// Shoreward and seaward reach (metres from the landing contour) of a
/// breaking crest. tw_breaker.slang: the lip throws 1.087 s seaward of the
/// contour, the crest tail trails about 0.4 s behind it, and it is gone by
/// 0.23 s shoreward (s = H / BRK_HREF). ShoreBreak__Crests caps H at
/// 2 BRK_HREF sqrt(local scale) strength, so s <= 2 sqrt(scale) strength.
/// 0.75 m covers the landing point's jitter.
pub(super) fn break_reach(local_scale: f64, strength: f32) -> [f32; 2] {
    let s = 2.0 * local_scale.max(0.0).sqrt() as f32 * strength.max(0.0);
    [0.75 + 0.3 * s, 0.75 + 1.6 * s]
}
impl BreakZone {
    pub fn new(origin: [i32; 2], cells: &[[f32; 4]], points: &[CoastPoint]) -> Option<Self> {
        let n = ZONE_N;
        let mut lo = vec![f32::INFINITY; n * n];
        let mut hi = vec![f32::NEG_INFINITY; n * n];
        let mut any = false;
        for (i, c) in cells.iter().enumerate().take(SIZE * SIZE) {
            let (x, z) = ((i % SIZE) / ZONE_BLOCK, (i / SIZE) / ZONE_BLOCK);
            let q = [x, z].map(|v| ((v as f64 + 0.5) / n as f64 - 0.5).abs());
            if c[1] < 0. || c[0] < -100. || c[0] > 2.0 || q[0].max(q[1]) >= 0.48 {
                continue;
            }
            let [u, v] = [c[1], c[2]].map(|j| &points[j as usize]);
            let at = |p: &CoastPoint, k: usize| Vec2::new(p[k], p[k + 1]);
            let normal = at(u, 2).lerp(at(v, 2), c[3]).normalize_or_zero();
            let w = (Vec2::new(origin[0] as f32, origin[1] as f32) + Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) + 0.5) * CELL;
            let off = w - at(u, 0).lerp(at(v, 0), c[3]);
            let d = if off.dot(normal) > 0. { -off.length() } else { off.length() };
            let b = z * n + x;
            lo[b] = lo[b].min(d);
            hi[b] = hi[b].max(d);
            any = true;
        }
        if !any {
            return None;
        }
        let pyramid = |base: Vec<f32>, f: fn(f32, f32) -> f32| {
            let mut levels = vec![base];
            while levels.last().unwrap().len() > 1 {
                let prev = levels.last().unwrap();
                let m = (prev.len() as f64).sqrt() as usize;
                let h = m / 2;
                levels.push((0..h * h).map(|i| {
                    let (x, z) = (2 * (i % h), 2 * (i / h));
                    f(f(prev[z * m + x], prev[z * m + x + 1]), f(prev[(z + 1) * m + x], prev[(z + 1) * m + x + 1]))
                }).collect());
            }
            levels
        };
        Some(Self {
            origin: origin.map(|o| f64::from(o) * f64::from(CELL)),
            lo: pyramid(lo, f32::min),
            hi: pyramid(hi, f32::max),
        })
    }
    /// Whether a block touching [x0,x1]x[z0,z1] has a cell between `shore`
    /// metres shoreward and `sea` metres seaward of the landing contour.
    pub fn overlaps(&self, x0: f64, z0: f64, x1: f64, z1: f64, shore: f32, sea: f32) -> bool {
        let block = f64::from(CELL) * ZONE_BLOCK as f64;
        let n = ZONE_N as isize;
        let idx = |v: f64, o: f64| ((v - o) / block).floor() as isize;
        let (i0, i1) = (idx(x0, self.origin[0]), idx(x1, self.origin[0]));
        let (j0, j1) = (idx(z0, self.origin[1]), idx(z1, self.origin[1]));
        if i1 < 0 || j1 < 0 || i0 >= n || j0 >= n {
            return false;
        }
        let [i0, i1, j0, j1] = [i0, i1, j0, j1].map(|v| v.clamp(0, n - 1) as usize);
        let mut l = 0;
        // At most 9x9 samples; coarser levels overshoot the node by <= 1/8.
        while (i1 >> l) - (i0 >> l) > 8 || (j1 >> l) - (j0 >> l) > 8 {
            l += 1;
        }
        let m = ZONE_N >> l;
        let (lo, hi) = (&self.lo[l], &self.hi[l]);
        ((j0 >> l)..=(j1 >> l)).any(|j| ((i0 >> l)..=(i1 >> l)).any(|i| lo[j * m + i] <= sea && hi[j * m + i] >= -shore))
    }
}

#[derive(Default)]
pub(super) struct Coast {
    pub source: Option<Arc<Source>>,
    pool: Option<(usize, f32)>,
    pending: Option<JoinHandle<Patch>>,
    origin: Option<[i32; 2]>,
    edges: HashMap<Edge, (usize, f32)>,
}

impl Coast {
    pub fn reset(&mut self) {
        self.pool = None;
        self.origin = None;
        self.pending = None;
        self.edges.clear();
    }

    pub fn update(&mut self, slot: usize, plane: f32, eye: [f32; 2]) -> Option<Patch> {
        let source = self.source.as_ref()?;
        if self.pool != Some((slot, plane)) {
            self.pool = Some((slot, plane));
            self.pending = None;
            self.origin = None;
            self.edges.clear();
        }
        if let Some(job) = &self.pending {
            if !job.is_finished() {
                return None;
            }
            let mut patch = self.pending.take()?.join().ok()?;
            self.origin = Some(patch.origin);
            self.edges = std::mem::take(&mut patch.edges);
            return Some(patch);
        }
        // Leave the previous world-anchored window live until its successor is complete.
        let origin = eye.map(|v| (v / CELL).round() as i32 - SIZE as i32 / 2);
        if self.origin.is_some_and(|o| (0..2).all(|i| (origin[i] - o[i]).abs() < 24)) {
            return None;
        }
        let jka = [origin[0], -origin[1] - SIZE as i32];
        let bed = source.ninja_bed_window(slot, plane, CELL * OCEAN_UNITS_PER_METER, SIZE, jka)?;
        if (bed.level - plane).abs() > 0.5 {
            return None;
        }
        let old = std::mem::take(&mut self.edges);
        self.pending = std::thread::Builder::new()
            .name("tidewater-shore".into())
            .spawn(move || extract(origin, bed.heights, old))
            .ok();
        None
    }
}

fn extract(origin: [i32; 2], heights: Vec<f32>, old: HashMap<Edge, (usize, f32)>) -> Patch {
    let n = SIZE;
    let base = Vec2::new(origin[0] as f32, origin[1] as f32);
    let mut cells = Vec::with_capacity(n * n);
    for row in heights.chunks_exact(n).rev() {
        for &h in row {
            let bed = if h.is_finite() { (h / OCEAN_UNITS_PER_METER).clamp(-20., 10.) } else { -500. };
            cells.push([bed, -1., -1., 0.]);
        }
    }
    let mut edges = HashMap::new();
    let mut points = Vec::new();
    let mut segments = Vec::new();
    let mut nearest = vec![usize::MAX; n * n];
    let mut centres = Vec::new();
    let xy = |i: usize| Vec2::new((i % n) as f32, (i / n) as f32) + Vec2::splat(0.5);
    // March the submerged contour. Unknown columns are never an edge or an island.
    'rows: for y in 2..n - 3 {
        for x in 2..n - 3 {
            let i = y * n + x;
            let corners = [i, i + 1, i + n + 1, i + n];
            let h = corners.map(|j| cells[j][0]);
            if h.iter().any(|&v| v < -100.) || h.iter().all(|&v| v < LANDING) || h.iter().all(|&v| v >= LANDING) {
                continue;
            }
            if points.len() + 4 > LIMIT || segments.len() + 2 > LIMIT {
                break 'rows;
            }
            let mut hits = Vec::with_capacity(4);
            for (a, b) in [(i, i + 1), (i + 1, i + n + 1), (i + n, i + n + 1), (i, i + n)] {
                let (ha, hb) = (cells[a][0], cells[b][0]);
                if (ha < LANDING) == (hb < LANDING) {
                    continue;
                }
                let t = (LANDING - ha) / (hb - ha);
                let p = xy(a).lerp(xy(b), t);
                let key = (origin[0] + (a % n) as i32, origin[1] + (a / n) as i32, b == a + n);
                let (id, _) = *edges.entry(key).or_insert_with(|| {
                    let sample = |offset: Vec2| {
                        let q = (p + offset).floor().as_ivec2();
                        if q.x < 0 || q.y < 0 || q.x >= n as i32 || q.y >= n as i32 {
                            return -500.;
                        }
                        cells[q.y as usize * n + q.x as usize][0]
                    };
                    // Wide finite differences suppress triangle and stair-step noise.
                    let dh = |v: Vec2| {
                        let (l, r) = (sample(-v), sample(v));
                        if l < -100. || r < -100. {
                            0.
                        } else {
                            r.clamp(-1.5, 1.) - l.clamp(-1.5, 1.)
                        }
                    };
                    let g = Vec2::new(dh(Vec2::X * 2.), dh(Vec2::Y * 2.));
                    let normal = g.try_normalize().unwrap_or_else(|| (xy(b) - xy(a)) * (hb - ha).signum());
                    let wall = ((g.length() - 0.6) / 0.9).clamp(0., 1.);
                    // Require a bank behind the contour and a connected approach in front.
                    // Attenuate enclosed shallows and contours on submerged shelves.
                    let mut bank = LANDING;
                    let mut fetch = 0.;
                    for k in 1..=60 {
                        let v = sample(-normal * k as f32);
                        if v >= -0.08 || v < -100. {
                            break;
                        }
                        fetch += ((-v - 0.08) / 0.65).clamp(0., 1.);
                    }
                    for k in 1..=40 {
                        let v = sample(normal * k as f32);
                        if v < -100. {
                            break;
                        }
                        bank = bank.max(v);
                        if bank >= 0. {
                            break;
                        }
                    }
                    let exposure = (fetch / 45.0_f32).min(1.) * ((bank + 0.12) / 0.12).clamp(0., 1.);
                    let w = (base + p) * CELL;
                    let id = points.len();
                    points.push([
                        w.x,
                        w.y,
                        normal.x,
                        normal.y,
                        exposure,
                        wall,
                        old.get(&key).map_or(-1., |&(j, _)| j as f32),
                        old.get(&key).map_or(f32::NAN, |&(_, x)| x),
                        -1., -1., 0., 0.,
                    ]);
                    (id, 0.)
                });
                hits.push((id, p));
            }
            if hits.len() == 4 && (h.iter().sum::<f32>() * 0.25 >= LANDING) == (h[0] < LANDING) {
                hits.rotate_left(1);
            }
            for pair in hits.chunks_exact(2) {
                let [(a, p), (b, q)] = [pair[0], pair[1]];
                if points[a][4].max(points[b][4]) <= 0. || p.distance_squared(q) < 1e-8 {
                    continue;
                }
                nearest[i] = segments.len();
                centres.push((p + q) * 0.5);
                segments.push([a as u32, b as u32]);
            }
        }
    }
    if !segments.is_empty() {
        // ShoreBreak's peel, stutters and fingers share one continuous X.
        // Propagate signed arc length from surviving edges when the window scrolls.
        let mut links = vec![Vec::new(); points.len()];
        for &[a, b] in &segments {
            let (i, j) = (a as usize, b as usize);
            let d = Vec2::from_slice(&points[j]) - Vec2::from_slice(&points[i]);
            let ds = d.length().copysign(d.dot(Vec2::new(points[i][3], -points[i][2])));
            links[i].push((j, ds));
            links[j].push((i, -ds));
        }
        let mut stack: Vec<_> = (0..points.len()).filter(|&i| points[i][7].is_finite()).collect();
        for root in std::iter::once(0).chain(0..points.len()) {
            if points[root][7].is_nan() && stack.is_empty() {
                let p = points[root];
                points[root][7] = p[0] * p[3] - p[1] * p[2];
                stack.push(root);
            }
            while let Some(i) = stack.pop() {
                for &(j, ds) in &links[i] {
                    if points[j][7].is_nan() {
                        points[j][7] = points[i][7] + ds;
                        stack.push(j);
                    }
                }
            }
        }
        for (i, x) in edges.values_mut() {
            *x = points[*i][7];
        }
        // Smooth the landing frame along each connected beach, never across a channel.
        let mut normals: Vec<_> = points.iter().map(|p| Vec2::new(p[2], p[3])).collect();
        let mut next = normals.clone();
        for _ in 0..12 {
            for (i, adj) in links.iter().enumerate() {
                let mut sum = 2. * normals[i];
                for &(j, _) in adj {
                    sum += normals[j];
                }
                next[i] = sum.try_normalize().unwrap_or(normals[i]);
            }
            std::mem::swap(&mut normals, &mut next);
        }
        for (i, (p, n)) in points.iter_mut().zip(normals).enumerate() {
            p[2] = n.x;
            p[3] = n.y;
            // Marching squares has at most two incident segments. Follow
            // topology, since adjacent buffer entries can be on other banks.
            for (side, &(j, ds)) in links[i].iter().take(2).enumerate() {
                p[8 + side] = j as f32;
                p[10 + side] = ds.abs();
            }
        }
        // Vector distance transform, then project onto the segment so adjacent cells
        // share the two FFT histories instead of advancing independent clocks.
        for reverse in [false, true] {
            for j in 0..n * n {
                let i = if reverse { n * n - 1 - j } else { j };
                if cells[i][0] < -100. {
                    continue;
                }
                let p = xy(i);
                let mut test = |k: usize| {
                    let c = nearest[k];
                    if c != usize::MAX
                        && (nearest[i] == usize::MAX
                            || p.distance_squared(centres[c]) < p.distance_squared(centres[nearest[i]]))
                    {
                        nearest[i] = c;
                    }
                };
                if j % n > 0 {
                    test(if reverse { i + 1 } else { i - 1 });
                }
                if j >= n {
                    let k = if reverse { i + n } else { i - n };
                    test(k);
                    if i % n > 0 {
                        test(k - 1);
                    }
                    if i % n + 1 < n {
                        test(k + 1);
                    }
                }
            }
        }
        for (i, &id) in nearest.iter().enumerate() {
            if id == usize::MAX || xy(i).distance_squared(centres[id]) > (14. / CELL).powi(2) {
                continue;
            }
            let [a, b] = segments[id];
            let [u, v] = [a, b].map(|j| Vec2::from_slice(&points[j as usize][..2]));
            let t = ((base + xy(i)) * CELL - u).dot(v - u) / (v - u).length_squared().max(1e-8);
            cells[i] = [cells[i][0], a as f32, b as f32, t.clamp(0., 1.)];
        }
    }
    Patch { origin, points, segments, cells, edges }
}
