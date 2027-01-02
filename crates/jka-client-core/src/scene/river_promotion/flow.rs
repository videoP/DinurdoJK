//! `r_rivers 1`: the sheet of a map river that runs without a simulation. The authored faces are welded, cut fine
//! enough for waves, and given stream coordinates: metres along and across the flow their shader paints with
//! `tcMod scroll`, which bend with the river. The shader (lake_river.slang) moves everything along the first.
//! Map loading only. Render space (Y up), map units until the vertices are written.
use super::debug::{BodyDebug, Outcome};
use super::Body;
use crate::ocean::OCEAN_UNITS_PER_METER;
use crate::scene::{jka_position, render_position};
use blue_water_gpu::lakes::RiverVertex;
use jka_river::river_promotion::{FlowSheet, Plan, ID_BIT, MAX_PLANS};
use std::collections::{HashMap, HashSet};

/// Longest edge of the mesh: four to the shortest wave.
const EDGE: f32 = 32.0;
const MAX_TRIANGLES: usize = 60_000;
/// Farthest from a bank that the distance to it matters.
const BANK_REACH: f32 = 4.0 * OCEAN_UNITS_PER_METER;
/// The foam fades in from where the river comes in, and out to where it leaves, over this much of its length.
const END_REACH: f32 = 6.0 * OCEAN_UNITS_PER_METER;
/// Painted speeds past these look like standing water or a fire hose.
const SPEED: std::ops::RangeInclusive<f32> = 14.0..=160.0;
/// For water that runs downhill without paint.
const UNPAINTED_SPEED: f32 = 70.0;
/// Share of the flow that the stream coordinates may miss: past it the paint turns in circles or runs against itself.
const MAX_MISFIT: f64 = 0.35;

#[derive(Default)]
struct Sheet {
    points: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    /// Painted velocity in xz of each triangle.
    paint: Vec<Option<[f32; 2]>>,
}

fn flat(p: [f32; 3]) -> [f32; 2] { [p[0], p[2]] }
fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] { [a[0] - b[0], a[1] - b[1]] }
fn dot(a: [f32; 2], b: [f32; 2]) -> f32 { a[0] * b[0] + a[1] * b[1] }
fn cross(a: [f32; 2], b: [f32; 2]) -> f32 { a[0] * b[1] - a[1] * b[0] }
fn unit(v: [f32; 2]) -> Option<[f32; 2]> {
    let length = v[0].hypot(v[1]);
    (length > 1e-6).then(|| v.map(|c| c / length))
}

/// What lies near a point: items by the map cells their bounds touch.
struct Buckets(HashMap<[i32; 2], Vec<u32>>);
impl Buckets {
    const CELL: f32 = 256.0;
    fn cell(p: [f32; 2]) -> [i32; 2] { p.map(|v| (v / Self::CELL).floor() as i32) }
    fn new(bounds: impl Iterator<Item = ([f32; 2], [f32; 2])>) -> Self {
        let mut cells = HashMap::<_, Vec<u32>>::new();
        for (i, (low, high)) in bounds.enumerate() {
            let (low, high) = (Self::cell(low), Self::cell(high));
            for x in low[0]..=high[0] {
                for z in low[1]..=high[1] { cells.entry([x, z]).or_default().push(i as u32); }
            }
        }
        Self(cells)
    }
    fn near(&self, p: [f32; 2]) -> &[u32] { self.0.get(&Self::cell(p)).map_or(&[], Vec::as_slice) }
}

fn bounds(points: &[[f32; 2]], grow: f32) -> ([f32; 2], [f32; 2]) {
    let edge = |pick: fn(f32, f32) -> f32, from: f32, grow: f32| -> [f32; 2] {
        std::array::from_fn(|k| points.iter().map(|p| p[k]).fold(from, pick) + grow)
    };
    (edge(f32::min, f32::INFINITY, -grow), edge(f32::max, f32::NEG_INFINITY, grow))
}

impl Sheet {
    /// The body's faces as one surface. Doubled faces count once.
    fn weld(body: &Body) -> Self {
        let mut sheet = Self::default();
        let mut ids = HashMap::new();
        let mut seen = HashSet::new();
        for triangle in body.faces.iter().flat_map(|face| &face.triangles) {
            let corners = triangle.points.map(|p| {
                *ids.entry(p.map(|v| (v as f64 * 4.0).round() as i64)).or_insert_with(|| {
                    sheet.points.push(render_position(p));
                    sheet.points.len() as u32 - 1
                })
            });
            let mut key = corners;
            key.sort_unstable();
            if key[0] == key[1] || key[1] == key[2] || !seen.insert(key) { continue; }
            sheet.triangles.push(corners);
            sheet.paint.push(triangle.flow.map(|v| [v[0], -v[1]]));
        }
        sheet
    }

    fn corners(&self, triangle: [u32; 3]) -> [[f32; 3]; 3] { triangle.map(|i| self.points[i as usize]) }

    /// The outline: edges of one triangle that no other carries on from. The map compiler may leave a long edge
    /// against several short ones, which is no bank.
    fn banks(&self) -> Vec<[[f32; 2]; 2]> {
        let mut edges = HashMap::<[u32; 2], (u32, u32)>::new();
        for t in &self.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edges.entry([a.min(b), a.max(b)]).or_insert((0, t[(k + 2) % 3])).0 += 1;
            }
        }
        let nearby = Buckets::new(self.triangles.iter().map(|&t| bounds(&self.corners(t).map(flat), 4.0)));
        edges.into_iter().filter(|(_, (count, _))| *count == 1).filter_map(|([a, b], (_, apex))| {
            let [a, b, apex] = [a, b, apex].map(|i| self.points[i as usize]);
            let (from, along) = (flat(a), sub(flat(b), flat(a)));
            let side = unit([-along[1], along[0]])?;
            let out = if dot(side, sub(flat(apex), from)) > 0.0 { side.map(|c| -c) } else { side };
            let middle: [f32; 3] = std::array::from_fn(|k| (a[k] + b[k]) * 0.5);
            let past = [middle[0] + out[0] * 2.0, middle[2] + out[1] * 2.0];
            (!self.covers(&nearby, past, middle[1], 8.0)).then_some([from, flat(b)])
        }).collect()
    }

    /// The sheet lies at `p`, within `slack` of `height`. `nearby` holds its triangles.
    fn covers(&self, nearby: &Buckets, p: [f32; 2], height: f32, slack: f32) -> bool {
        nearby.near(p).iter().any(|&i| {
            let corners = self.corners(self.triangles[i as usize]);
            let low = corners.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            let high = corners.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
            let sides = [0, 1, 2].map(|k| {
                let from = flat(corners[k]);
                cross(sub(flat(corners[(k + 1) % 3]), from), sub(p, from))
            });
            (low - slack..=high + slack).contains(&height)
                && (sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0))
        })
    }

    /// The parts of the outline that the flow crosses, and how squarely (0..1): where the river comes in and runs out.
    /// Not the faces of a rock or pillar, past which the water goes on. `flow` is the heading at each of `points`.
    fn ends(&self, banks: &[[[f32; 2]; 2]], flow: &[[f32; 2]]) -> Vec<([[f32; 2]; 2], f32)> {
        let at = |p: [f32; 2]| p.map(f32::to_bits);
        let points: HashMap<_, _> = self.points.iter().enumerate().map(|(i, &p)| (at(flat(p)), i)).collect();
        let nearby = Buckets::new(self.triangles.iter().map(|&t| bounds(&self.corners(t).map(flat), 0.0)));
        banks.iter().filter_map(|&[a, b]| {
            let (i, j) = (*points.get(&at(a))?, *points.get(&at(b))?);
            let way = unit([0, 1].map(|k| flow[i][k] + flow[j][k]))?;
            let along = unit(sub(b, a))?;
            let square = ((cross(along, way).abs() - 0.5) / 0.35).clamp(0.0, 1.0);
            if square == 0.0 { return None; }
            let middle: [f32; 2] = std::array::from_fn(|k| (a[k] + b[k]) * 0.5);
            let height = (self.points[i][1] + self.points[j][1]) * 0.5;
            // Water on both sides along the flow: an obstacle.
            let goes_on = |sign: f32| (1..=32).any(|n| {
                let far = sign * 16.0 * n as f32;
                self.covers(&nearby, std::array::from_fn(|k| middle[k] + way[k] * far), height, 64.0)
            });
            (!(goes_on(1.0) && goes_on(-1.0))).then_some(([a, b], square))
        }).collect()
    }

    /// Cuts every edge longer than `edge` in half until none is left. Neighbours share the cut, so the surface stays
    /// closed. None past the triangle budget.
    fn split(&self, edge: f32) -> Option<Self> {
        let mut sheet = Self { points: self.points.clone(), triangles: self.triangles.clone(), paint: self.paint.clone() };
        loop {
            let mut middles = HashMap::<[u32; 2], u32>::new();
            let mut next = Self { points: std::mem::take(&mut sheet.points), ..Self::default() };
            for (&t, &paint) in sheet.triangles.iter().zip(&sheet.paint) {
                let cut = [0, 1, 2].map(|k| {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let (p, q) = (next.points[a as usize], next.points[b as usize]);
                    let length = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
                    (length > edge).then(|| *middles.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                        next.points.push(std::array::from_fn(|k| (p[k] + q[k]) * 0.5));
                        next.points.len() as u32 - 1
                    }))
                });
                // Turned so that the cut edges come first.
                let turn = match cut.map(|c| c.is_some()) {
                    [false, true, _] => 1,
                    [_, false, true] => 2,
                    _ => 0,
                };
                let [a, b, c] = [0, 1, 2].map(|k| t[(k + turn) % 3]);
                let parts: &[[u32; 3]] = match [0, 1, 2].map(|k| cut[(k + turn) % 3]) {
                    [Some(ab), Some(bc), Some(ca)] => &[[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]],
                    [Some(ab), Some(bc), None] => &[[ab, b, bc], [a, ab, bc], [a, bc, c]],
                    [Some(ab), None, None] => &[[a, ab, c], [ab, b, c]],
                    _ => &[[a, b, c]],
                };
                next.triangles.extend(parts);
                next.paint.extend(parts.iter().map(|_| paint));
            }
            if next.triangles.len() > MAX_TRIANGLES { return None; }
            sheet = next;
            if middles.is_empty() { return Some(sheet); }
        }
    }
}

/// What the solve needs of a triangle: its area and the gradient of each corner's weight, in xz.
#[derive(Clone, Copy, Default)]
struct Element {
    area: f32,
    weights: [[f32; 2]; 3],
}
impl Element {
    fn new(corners: [[f32; 3]; 3]) -> Self {
        let p = corners.map(flat);
        let double = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        // Slivers would only spoil the solve.
        if double.abs() < 0.5 { return Self::default(); }
        Self {
            area: double.abs() * 0.5,
            weights: std::array::from_fn(|k| {
                let across = sub(p[(k + 2) % 3], p[(k + 1) % 3]);
                [-across[1] / double, across[0] / double]
            }),
        }
    }
    fn gradient(&self, values: [f32; 3]) -> [f32; 2] {
        std::array::from_fn(|axis| (0..3).map(|k| values[k] * self.weights[k][axis]).sum())
    }
}

/// Smoothly varying flow directions at the vertices, from the paint; where nothing is painted, downhill. None for
/// level water without paint.
fn headings(sheet: &Sheet, elements: &[Element]) -> Option<Vec<[f32; 2]>> {
    let mut flow = vec![[0.0f32; 2]; sheet.points.len()];
    let painted = sheet.paint.iter().any(Option::is_some);
    for ((t, element), paint) in sheet.triangles.iter().zip(elements).zip(&sheet.paint) {
        let way = if painted { *paint } else {
            let fall = element.gradient(sheet.corners(*t).map(|p| p[1])).map(|c| -c);
            (fall[0].hypot(fall[1]) > 0.01).then_some(fall)
        };
        let Some(way) = way.and_then(unit) else { continue };
        for &i in t {
            for axis in 0..2 { flow[i as usize][axis] += way[axis] * element.area; }
        }
    }
    let total = flow.iter().fold([0.0f32; 2], |sum, v| [sum[0] + v[0], sum[1] + v[1]]);
    for v in &mut flow { *v = unit(*v).unwrap_or([0.0; 2]); }
    if flow.iter().all(|v| *v == [0.0; 2]) { return None; }
    // Spreads over unpainted parts and rounds the corners between faces.
    let mut rounds = 0;
    loop {
        let mut sum = flow.clone();
        for t in &sheet.triangles {
            for k in 0..3 {
                let (i, j) = (t[k] as usize, t[(k + 1) % 3] as usize);
                for axis in 0..2 {
                    sum[i][axis] += flow[j][axis] * 0.25;
                    sum[j][axis] += flow[i][axis] * 0.25;
                }
            }
        }
        flow = sum.into_iter().map(|v| unit(v).unwrap_or([0.0; 2])).collect();
        rounds += 1;
        if rounds >= 8 && (rounds >= 256 || flow.iter().all(|v| *v != [0.0; 2])) { break; }
    }
    let mean = unit(total).unwrap_or([1.0, 0.0]);
    for v in &mut flow { if *v == [0.0; 2] { *v = mean; } }
    Some(flow)
}

/// The values at the vertices whose gradient is closest to `wanted` in every triangle (least squares, conjugate
/// gradients from `guess`), and the share of `wanted` they miss.
fn potential(sheet: &Sheet, elements: &[Element], wanted: &[[f32; 2]], guess: Vec<f32>) -> (Vec<f32>, f64) {
    let count = sheet.points.len();
    let apply = |x: &[f64], out: &mut [f64]| {
        out.fill(0.0);
        for (t, e) in sheet.triangles.iter().zip(elements) {
            let g: [f64; 2] = std::array::from_fn(|axis| (0..3).map(|k| x[t[k] as usize] * f64::from(e.weights[k][axis])).sum());
            for k in 0..3 {
                out[t[k] as usize] += f64::from(e.area) * (g[0] * f64::from(e.weights[k][0]) + g[1] * f64::from(e.weights[k][1]));
            }
        }
    };
    let (mut right, mut scale) = (vec![0.0f64; count], vec![0.0f64; count]);
    for ((t, e), w) in sheet.triangles.iter().zip(elements).zip(wanted) {
        for k in 0..3 {
            right[t[k] as usize] += f64::from(e.area * dot(*w, e.weights[k]));
            scale[t[k] as usize] += f64::from(e.area * dot(e.weights[k], e.weights[k]));
        }
    }
    let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let eased = |r: &[f64]| r.iter().zip(&scale).map(|(r, s)| if *s > 0.0 { r / s } else { 0.0 }).collect::<Vec<_>>();
    let mut x: Vec<f64> = guess.into_iter().map(f64::from).collect();
    let mut work = vec![0.0; count];
    apply(&x, &mut work);
    let mut rest: Vec<f64> = right.iter().zip(&work).map(|(b, a)| b - a).collect();
    let mut step = eased(&rest);
    let mut way = step.clone();
    let mut size = product(&rest, &step);
    let enough = product(&right, &eased(&right)) * 1e-6;
    for _ in 0..400 {
        if size <= enough { break; }
        apply(&way, &mut work);
        let along = product(&way, &work);
        if along <= 0.0 { break; }
        let far = size / along;
        for i in 0..count {
            x[i] += far * way[i];
            rest[i] -= far * work[i];
        }
        step = eased(&rest);
        let new = product(&rest, &step);
        for i in 0..count { way[i] = step[i] + new / size * way[i]; }
        size = new;
    }
    let values: Vec<f32> = x.into_iter().map(|v| v as f32).collect();
    let (mut missed, mut area) = (0.0f64, 0.0f64);
    for ((t, e), w) in sheet.triangles.iter().zip(elements).zip(wanted) {
        let off = sub(e.gradient(t.map(|i| values[i as usize])), *w);
        missed += f64::from(e.area * dot(off, off));
        area += f64::from(e.area);
    }
    (values, missed / area.max(1e-6))
}

fn to_segment(p: [f32; 2], [a, b]: [[f32; 2]; 2]) -> f32 {
    let along = sub(b, a);
    let t = (dot(sub(p, a), along) / dot(along, along).max(1e-6)).clamp(0.0, 1.0);
    (p[0] - a[0] - t * along[0]).hypot(p[1] - a[1] - t * along[1])
}

fn sheet(body: &Body) -> Result<FlowSheet, String> {
    if body.faces.iter().any(|face| !face.complete) {
        return Err("some of its faces are not water sheets".to_owned());
    }
    let welded = Sheet::weld(body);
    let banks = welded.banks();
    let mut edge = EDGE;
    let sheet = loop {
        match welded.split(edge) {
            Some(sheet) => break sheet,
            None if edge < EDGE * 16.0 => edge *= 1.5,
            None => return Err("too large".to_owned()),
        }
    };
    let elements: Vec<Element> = sheet.triangles.iter().map(|&t| Element::new(sheet.corners(t))).collect();
    let flow = headings(&sheet, &elements)
        .ok_or("its shader paints no flow (tcMod scroll) and it lies level: nothing says which way it runs")?;
    let wanted: Vec<[f32; 2]> = sheet.triangles.iter().map(|t| {
        let sum = t.iter().fold([0.0f32; 2], |sum, &i| [0, 1].map(|k| sum[k] + flow[i as usize][k]));
        unit(sum).unwrap_or([0.0; 2])
    }).collect();
    // Straight water fits its mean direction at once, and parts that do not touch stay in step.
    let mean = unit(wanted.iter().zip(&elements).fold([0.0f32; 2],
        |sum, (w, e)| [0, 1].map(|k| sum[k] + w[k] * e.area))).unwrap_or([1.0, 0.0]);
    let turned = |v: [f32; 2]| [-v[1], v[0]];
    let guess = |way: [f32; 2]| sheet.points.iter().map(|&p| dot(flat(p), way)).collect::<Vec<_>>();
    let (along, missed) = potential(&sheet, &elements, &wanted, guess(mean));
    if missed > MAX_MISFIT {
        return Err(format!("its painted flow turns in circles or runs against itself ({:.0}% off)", missed * 100.0));
    }
    let across_wanted: Vec<[f32; 2]> = wanted.iter().map(|&w| turned(w)).collect();
    let (across, _) = potential(&sheet, &elements, &across_wanted, guess(turned(mean)));

    // The sheet's own lean at the vertices.
    let mut lean = vec![([0.0f32; 2], 0.0f32); sheet.points.len()];
    for (t, e) in sheet.triangles.iter().zip(&elements) {
        let fall = e.gradient(sheet.corners(*t).map(|p| p[1])).map(|c| -c);
        for &i in t {
            let (sum, area) = &mut lean[i as usize];
            for k in 0..2 { sum[k] += fall[k] * e.area; }
            *area += e.area;
        }
    }
    let nearby = Buckets::new(banks.iter().map(|bank| bounds(bank, BANK_REACH)));
    // The cut kept the welded points in front.
    let ends = welded.ends(&banks, &flow[..welded.points.len()]);
    let length = along.iter().copied().fold(f32::NEG_INFINITY, f32::max) - along.iter().copied().fold(f32::INFINITY, f32::min);
    let end_reach = END_REACH.min(length * 0.15).max(1.0);
    let near_ends = Buckets::new(ends.iter().map(|(end, _)| bounds(end, end_reach)));
    let (low, high) = (0..3).fold(([0.0f32; 3], [0.0f32; 3]), |(mut low, mut high), k| {
        low[k] = sheet.points.iter().map(|p| p[k]).fold(f32::INFINITY, f32::min);
        high[k] = sheet.points.iter().map(|p| p[k]).fold(f32::NEG_INFINITY, f32::max);
        (low, high)
    });
    let plane = (low[1] + high[1]) * 0.5;
    let from = [&along, &across].map(|v| v.iter().copied().fold(f32::INFINITY, f32::min));
    let metres = |v: f32| v / OCEAN_UNITS_PER_METER;
    let vertices = sheet.points.iter().enumerate().map(|(i, &p)| {
        let bank = nearby.near(flat(p)).iter().map(|&k| to_segment(flat(p), banks[k as usize])).fold(BANK_REACH, f32::min);
        let foam = near_ends.near(flat(p)).iter().map(|&k| {
            let (end, square) = ends[k as usize];
            let t = (to_segment(flat(p), end) / end_reach).min(1.0);
            1.0 - square * (1.0 - t * t * (3.0 - 2.0 * t))
        }).fold(1.0, f32::min);
        let (sum, area) = lean[i];
        let fall = sum.map(|c| c / area.max(1e-3));
        let slope = fall[0].hypot(fall[1]);
        let steep = ((slope - 0.04) / 0.26).clamp(0.0, 1.0);
        let fall = fall.map(|c| c * (1.5 / slope.max(1.5)));
        RiverVertex {
            position: [metres(p[0]), metres(p[1] - plane), metres(p[2])],
            stream: [metres(along[i] - from[0]), metres(across[i] - from[1]), flow[i][0], flow[i][1]],
            bank: [metres(bank), steep * steep * (3.0 - 2.0 * steep), fall[0], fall[1]],
            foam,
        }
    }).collect();
    let speed = if body.speed > 0.0 { body.speed } else { UNPAINTED_SPEED };
    Ok(FlowSheet {
        vertices,
        indices: sheet.triangles.into_iter().flatten().collect(),
        plane,
        speed: metres(speed.clamp(*SPEED.start(), *SPEED.end())),
        minimum: low,
        maximum: high,
    })
}

/// Arrows for `r_riverPromotionDebug`, about 200 a river.
fn arrows(sheet: &FlowSheet) -> Vec<([f32; 3], [f32; 2])> {
    let speed = sheet.speed * OCEAN_UNITS_PER_METER;
    sheet.vertices.iter().step_by(sheet.vertices.len() / 200 + 1).map(|v| {
        let p = v.position.map(|c| c * OCEAN_UNITS_PER_METER);
        (jka_position([p[0], p[1] + sheet.plane, p[2]]), [v.stream[2] * speed, -v.stream[3] * speed])
    }).collect()
}

pub(in crate::scene) fn build(bodies: &[Body], debug: &mut [BodyDebug]) -> Vec<Plan> {
    let mut plans = Vec::new();
    // Clear channels first, then the largest: as the simulated rivers.
    let mut order: Vec<_> = bodies.iter().enumerate().filter(|(_, b)| b.candidate).collect();
    order.sort_by(|(_, a), (_, b)| a.wide.cmp(&b.wide).then(b.evidence.min(3).cmp(&a.evidence.min(3))).then(b.area.total_cmp(&a.area)));
    for (i, body) in order {
        if plans.len() == MAX_PLANS {
            debug[i].reason = format!("only {MAX_PLANS} rivers are promoted on one map");
            continue;
        }
        let started = std::time::Instant::now();
        match sheet(body) {
            Ok(flow) => {
                let id = ID_BIT | i as u64;
                eprintln!("[RIVER PROMOTION] source river id={id} triangles={} speed={:.1} m/s in {:.1} ms",
                    flow.indices.len() / 3, flow.speed, started.elapsed().as_secs_f64() * 1000.0);
                debug[i].plan = Some(id);
                debug[i].outcome = Outcome::River;
                debug[i].reason.clear();
                debug[i].flow = arrows(&flow);
                plans.push(Plan {
                    id,
                    corner: [0.0; 2],
                    dx: 0.0,
                    dims: [0; 2],
                    cells: Vec::new(),
                    surfaces: body.faces.iter().map(|f| (f.surface, f.model, f.shader)).collect(),
                    replace: true,
                    level: false,
                    steep: false,
                    world_ranges: Vec::new(),
                    inline_ranges: Vec::new(),
                    source_water: None,
                    flow: Some(std::sync::Arc::new(flow)),
                    movers: Default::default(),
                });
            }
            Err(why) => {
                eprintln!("[RIVER PROMOTION] body={i} keeps its authored water: {why}");
                debug[i].reason = why;
            }
        }
    }
    plans
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter bend 256 units wide around the origin, painted to run along it.
    fn bend() -> Sheet {
        let mut sheet = Sheet::default();
        for i in 0..=16 {
            let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::FRAC_PI_2).sin_cos();
            for radius in [512.0, 768.0] { sheet.points.push([cos * radius, 0.0, sin * radius]); }
        }
        for i in 0..16u32 {
            let (sin, cos) = ((i as f32 + 0.5) / 16.0 * std::f32::consts::FRAC_PI_2).sin_cos();
            let k = i * 2;
            sheet.triangles.extend([[k, k + 1, k + 2], [k + 1, k + 3, k + 2]]);
            sheet.paint.extend([Some([-sin * 80.0, cos * 80.0]); 2]);
        }
        sheet
    }

    #[test]
    fn cutting_keeps_the_sheet_closed_and_its_outline() {
        let sheet = bend();
        let fine = sheet.split(32.0).unwrap();
        let length = |banks: Vec<[[f32; 2]; 2]>| banks.iter().map(|[a, b]| (a[0] - b[0]).hypot(a[1] - b[1])).sum::<f32>();
        assert!((length(sheet.banks()) - length(fine.banks())).abs() < 1.0);
        assert!(fine.triangles.iter().all(|&t| {
            let p = fine.corners(t).map(flat);
            (0..3).all(|k| (p[k][0] - p[(k + 1) % 3][0]).hypot(p[k][1] - p[(k + 1) % 3][1]) <= 32.001)
        }));
    }

    #[test]
    fn a_bend_has_one_end_at_either_side() {
        let sheet = bend();
        let elements: Vec<Element> = sheet.triangles.iter().map(|&t| Element::new(sheet.corners(t))).collect();
        let flow = headings(&sheet, &elements).unwrap();
        let ends = sheet.ends(&sheet.banks(), &flow);
        assert_eq!(ends.iter().filter(|(_, square)| *square > 0.9).count(), 2, "{ends:?}");
        assert!(ends.iter().all(|([a, b], _)| (to_segment([0.0; 2], [*a, *b]) - 512.0).abs() < 1.0));
    }

    #[test]
    fn stream_coordinates_follow_a_bend() {
        let sheet = bend().split(32.0).unwrap();
        let elements: Vec<Element> = sheet.triangles.iter().map(|&t| Element::new(sheet.corners(t))).collect();
        let flow = headings(&sheet, &elements).unwrap();
        let wanted: Vec<_> = sheet.triangles.iter()
            .map(|t| unit([0, 1].map(|k| t.iter().map(|&i| flow[i as usize][k]).sum::<f32>())).unwrap()).collect();
        let (along, missed) = potential(&sheet, &elements, &wanted, vec![0.0; sheet.points.len()]);
        assert!(missed < 0.1, "missed {missed}");
        // From one end to the other: about the length of the middle line.
        let run = along[32] - along[0];
        assert!((run - 640.0 * std::f32::consts::FRAC_PI_2).abs() < 100.0, "run {run}");
    }

    #[test]
    fn level_water_without_paint_has_no_direction() {
        let mut sheet = bend();
        sheet.paint.fill(None);
        let elements: Vec<Element> = sheet.triangles.iter().map(|&t| Element::new(sheet.corners(t))).collect();
        assert!(headings(&sheet, &elements).is_none());
    }
}
