//! The craft seen from above, folded: what is wing, its tops, and the mantle the sheet wraps. Ported from aeronautic as
//! ksp-wingtip-vortex carries it (Source/Aeronautic/WingCover.cs; github.com/Romainlg29/aeronautic), MIT, (c) 2026
//! Romain Le Gall, release-licenses/aeronautic-MIT.txt. Left out: what only concerns canards.
use super::planform::{median, raster, Outline, Shape, STATIONS};

const RESOLUTION: f64 = 128.0;
const TOP_TOLERANCE: f64 = 0.15;
/// Nothing there.
pub const EMPTY: f64 = -1e4;
pub const MAX_RISE: f64 = 1.2;
const SPIKE: f64 = 0.4;
/// A body whose median rise over the wing is under the first is flat all over, past the second round.
const FLAT_CRAFT: [f64; 2] = [0.42, 0.47];
pub const REACH_SPAN_SHARE: f64 = 0.6;
pub const REFERENCE_CHORD: f64 = 3.3;
pub const FLOW_LEAN: f64 = 0.8;
/// Narrower than twice this, seen from above, is cut off the tops: for the body, for what is wing, for the mantle.
const NARROW: f64 = 0.6;
const GRILLE: f64 = 0.3;
const MANTLE_THIN: f64 = 0.2;
const MANTLE_SPREAD: f64 = 0.35;
pub const WRAP_FULL_M: f64 = 0.6;
pub const WRAP_NONE_M: f64 = 1.0;
pub const BODY_STRENGTH: f64 = 0.6;
pub const BODY_REACH: f64 = 0.5;
const BODY_DOME_EDGE: f64 = 0.35;
const BODY_BLUR: usize = 3;
const HOLE_MOST_M2: f64 = 2.0;
const LEVEL: f64 = 0.15;
const LEVEL_STEP: f64 = 0.08;
const TOUCH: f64 = 0.05;
const FIT_SLACK: f64 = 0.3;
const NOTCH: f64 = 0.6;
const JOIN: f64 = 0.6;

pub fn profile(height: f64, reach: f64) -> f64 { (-(height / reach.max(1e-6)).max(0.0).powi(2)).exp() }
/// How far up the profile falls from `ratio` times the deficit needed to the deficit needed, in reaches.
pub fn profile_top(ratio: f64) -> f64 { ratio.max(1.0).ln().sqrt() }

/// Every triangle by the strips of span it touches.
#[derive(Debug)]
struct Roof { triangles: Vec<[[f64; 3]; 3]>, from: i64, bins: Vec<Vec<u32>>, cell: f64 }

impl Roof {
    fn new(triangles: Vec<[[f64; 3]; 3]>, cell: f64) -> Self {
        let bin = |z: f64| (z / cell).floor() as i64;
        let ends = |t: &[[f64; 3]; 3]| (bin(t[0][2].min(t[1][2]).min(t[2][2]) - 1e-6), bin(t[0][2].max(t[1][2]).max(t[2][2]) + 1e-6));
        let from = triangles.iter().map(|t| ends(t).0).min().unwrap_or(0);
        let to = triangles.iter().map(|t| ends(t).1).max().unwrap_or(0);
        let mut bins = vec![Vec::new(); (to - from + 1).max(0) as usize];
        for (i, triangle) in triangles.iter().enumerate() {
            let (low, high) = ends(triangle);
            for b in low..=high { bins[(b - from) as usize].push(i as u32); }
        }
        Self { triangles, from, bins, cell }
    }
    /// The highest surface at a point, exactly.
    fn at(&self, x: f64, z: f64) -> f64 {
        let bin = (z / self.cell).floor() as i64 - self.from;
        let Some(near) = usize::try_from(bin).ok().and_then(|bin| self.bins.get(bin)) else { return EMPTY };
        near.iter().fold(EMPTY, |roof, &i| {
            let [a, b, c] = self.triangles[i as usize];
            let (bx, bz, cx, cz) = (b[0] - a[0], b[2] - a[2], c[0] - a[0], c[2] - a[2]);
            let det = bx * cz - bz * cx;
            if det.abs() < 1e-10 { return roof; }
            let u = ((x - a[0]) * cz - (z - a[2]) * cx) / det;
            let v = (bx * (z - a[2]) - bz * (x - a[0])) / det;
            if u < -1e-7 || v < -1e-7 || u + v > 1.000_000_1 { return roof; }
            roof.max(a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]))
        })
    }
    fn both(&self, x: f64, span: f64) -> f64 { self.at(x, span).max(self.at(x, -span)) }
}

#[derive(Debug)]
pub struct Cover {
    pub origin: f64,
    pub cell: f64,
    /// Cells along x, and along the folded span from the middle.
    pub width: usize,
    pub height: usize,
    pub wing: Vec<f64>,
    pub top: Vec<f64>,
    raw_top: Vec<f64>,
    pub mantle: Vec<f64>,
    pub body: Option<Vec<f64>>,
    pub body_x: [f64; 2],
    pub body_top: f64,
    pub body_span: f64,
    pub body_radius: f64,
    /// 1 for a craft flat all over, 0 for one with a round body.
    pub flat: f64,
    /// How far ahead of the wing's edge the wing's cells go.
    pub front: f64,
    pub raised_root: f64,
    roof: Roof,
}

/// The least or greatest over a square `r` cells either way; past the edge is nothing.
fn spread(grid: &[f64], width: usize, height: usize, r: usize, least: bool) -> Vec<f64> {
    let pass = |grid: &[f64], along_x: bool| -> Vec<f64> {
        (0..grid.len()).map(|i| {
            let (u, v) = ((i % width) as isize, (i / width) as isize);
            let mut best = if least { f64::INFINITY } else { f64::NEG_INFINITY };
            for d in -(r as isize)..=r as isize {
                let (u, v) = if along_x { (u + d, v) } else { (u, v + d) };
                let x = if u < 0 || v < 0 || u as usize >= width || v as usize >= height { f64::NEG_INFINITY } else { grid[v as usize * width + u as usize] };
                best = if least { best.min(x) } else { best.max(x) };
            }
            best
        }).collect()
    };
    pass(&pass(grid, true), false)
}
fn open(grid: &[f64], width: usize, height: usize, r: usize) -> Vec<f64> { spread(&spread(grid, width, height, r, true), width, height, r, false) }

impl Cover {
    pub fn build(triangles: Vec<[[f64; 3]; 3]>, outlines: &[Outline], root_span: f64) -> Option<Self> {
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in triangles.iter().flatten() { for axis in 0..3 { low[axis] = low[axis].min(p[axis]); high[axis] = high[axis].max(p[axis]); } }
        if high[0] <= low[0] || !low.iter().chain(&high).all(|v| v.is_finite()) { return None; }
        let cell = (0..3).map(|axis| high[axis] - low[axis]).fold(1e-6, f64::max) / RESOLUTION;
        let origin = [low[0] - cell, low[2] - cell];
        let width = ((high[0] - low[0]) / cell).ceil() as usize + 2;
        let across = ((high[2] - low[2]) / cell).ceil() as usize + 2;
        let nothing = vec![f64::NEG_INFINITY; width * across];
        let (mut top, mut lift, mut under) = (nothing.clone(), nothing.clone(), nothing);
        for t in &triangles {
            raster(*t, origin, cell, width, across, |i, y| { top[i] = top[i].max(y); under[i] = under[i].max(-y); });
        }
        for outline in outlines {
            for k in 1..outline.corners.len().saturating_sub(1) {
                raster([outline.corners[0], outline.corners[k], outline.corners[k + 1]], origin, cell, width, across,
                    |i, y| lift[i] = lift[i].max(y + outline.thickness / 2.0));
            }
        }
        let held = |v: f64| v > f64::NEG_INFINITY;
        let is_wing = |i: usize| held(lift[i]) && held(top[i]) && top[i] <= lift[i] + TOP_TOLERANCE;
        // How far the body stands over the wing's plane.
        let plane = median((0..top.len()).filter(|&i| is_wing(i)).map(|i| top[i]).collect());
        let band = root_span.max(cell);
        let inboard = |i: usize| (origin[1] + ((i / width) as f64 + 0.5) * cell).abs() <= band;
        let rises: Vec<f64> = (0..top.len()).filter(|&i| inboard(i) && held(top[i]) && !is_wing(i)).map(|i| top[i] - plane).collect();
        let flat = if rises.is_empty() { 1.0 } else { 1.0 - super::air::step(FLAT_CRAFT[0], FLAT_CRAFT[1], median(rises)) };

        let cells = |metres: f64| ((metres / cell).round() as usize).max(1);
        let raw_top = top.clone();
        let mantle_top = spread(&open(&top, width, across, cells(MANTLE_THIN)), width, across, cells(MANTLE_SPREAD), false);
        let mask_top = open(&top, width, across, cells(GRILLE));
        let top = open(&top, width, across, cells(NARROW));
        let under = open(&under, width, across, cells(NARROW));

        // The round body of the largest cross-section inside the wing's root.
        let mut largest: f64 = 0.0;
        for u in 0..width {
            let area: f64 = (0..across).map(|row| row * width + u).filter(|&i| inboard(i) && held(top[i]) && held(under[i]))
                .map(|i| (top[i] + under[i]).max(0.0) * cell).sum();
            largest = largest.max(area);
        }

        // Folded: each cell from the middle out, of both sides.
        let height = ((-low[2]).max(high[2]) / cell).ceil() as usize + 1;
        let mut cover = Self {
            origin: origin[0], cell, width, height, wing: vec![0.0; width * height], top: vec![EMPTY; width * height],
            raw_top: vec![EMPTY; width * height], mantle: vec![EMPTY; width * height], body: None, body_x: [0.0; 2], body_top: 0.0, body_span: 0.0,
            body_radius: (largest / std::f64::consts::PI).sqrt(), flat, front: 0.0, raised_root: 0.0, roof: Roof::new(triangles, cell),
        };
        for v in 0..height {
            for side in [-1.0, 1.0] {
                let row = ((side * (v as f64 + 0.5) * cell - origin[1]) / cell).floor();
                if row < 0.0 || row as usize >= across { continue; }
                for u in 0..width {
                    let (i, to) = (row as usize * width + u, v * width + u);
                    if held(lift[i]) && mask_top[i] <= lift[i] + WRAP_FULL_M { cover.wing[to] += 0.5; }
                    for (grid, from) in [(&mut cover.top, &top), (&mut cover.raw_top, &raw_top), (&mut cover.mantle, &mantle_top)] {
                        if held(from[i]) { grid[to] = grid[to].max(from[i]); }
                    }
                }
            }
        }
        cover.fill_holes();
        for _ in 0..2 {
            cover.wing = cover.blur(&cover.wing);
            cover.top = cover.smooth(&cover.top);
        }
        let floor = cover.mantle.clone();
        for _ in 0..2 { cover.mantle = cover.smooth(&cover.mantle); }
        for (mantle, floor) in cover.mantle.iter_mut().zip(floor) { *mantle = mantle.max(floor); }
        Some(cover)
    }

    fn cell_at(&self, grid: &[f64], outside: f64, u: isize, v: isize) -> f64 {
        let v = if v < 0 { -v - 1 } else { v };
        if u < 0 || u as usize >= self.width || v as usize >= self.height { outside } else { grid[v as usize * self.width + u as usize] }
    }
    fn around(&self, i: usize) -> impl Iterator<Item = (isize, isize)> + use<> {
        let (u, v) = ((i % self.width) as isize, (i / self.width) as isize);
        (-1..=1).flat_map(move |dv| (-1..=1).map(move |du| (u + du, v + dv)))
    }
    fn blur(&self, grid: &[f64]) -> Vec<f64> {
        (0..grid.len()).map(|i| self.around(i).map(|(u, v)| self.cell_at(grid, 0.0, u, v)).sum::<f64>() / 9.0).collect()
    }
    /// Over the cells that have a height alone.
    fn smooth(&self, grid: &[f64]) -> Vec<f64> {
        (0..grid.len()).map(|i| {
            if grid[i] <= EMPTY { return EMPTY; }
            let (sum, n) = self.around(i).map(|(u, v)| self.cell_at(grid, EMPTY, u, v)).filter(|&t| t > EMPTY).fold((0.0, 0.0), |(sum, n), t| (sum + t, n + 1.0));
            sum / n
        }).collect()
    }
    fn next_to(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (u, v, width, height) = ((i % self.width) as isize, (i / self.width) as isize, self.width as isize, self.height as isize);
        [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(move |(du, dv)| (u + du, v + dv))
            .filter(move |&(u, v)| u >= 0 && u < width && v >= 0 && v < height).map(move |(u, v)| (v * width + u) as usize)
    }
    fn x_of(&self, i: usize) -> f64 { self.origin + ((i % self.width) as f64 + 0.5) * self.cell }
    fn span_of(&self, i: usize) -> f64 { ((i / self.width) as f64 + 0.5) * self.cell }

    /// Small holes that wing encloses are wing.
    fn fill_holes(&mut self) {
        let mut seen: Vec<bool> = self.wing.iter().map(|&wing| wing >= 0.5).collect();
        for start in 0..seen.len() {
            if seen[start] { continue; }
            seen[start] = true;
            let (mut region, mut next, mut open) = (vec![start], 0, false);
            while next < region.len() {
                let i = region[next];
                next += 1;
                let (u, v) = (i % self.width, i / self.width);
                open |= u == 0 || u == self.width - 1 || v == self.height - 1;
                for j in self.next_to(i) { if !seen[j] { seen[j] = true; region.push(j); } }
            }
            if !open && region.len() as f64 * self.cell * self.cell <= HOLE_MOST_M2 { for i in region { self.wing[i] = 1.0; } }
        }
    }

    /// The four cells round a point with their weights.
    fn corners(&self, x: f64, span: f64) -> Option<[(isize, isize, f64); 4]> {
        let (u, v) = ((x - self.origin) / self.cell - 0.5, span.abs() / self.cell - 0.5);
        if u < -0.5 || v > self.height as f64 - 0.5 || u > self.width as f64 - 0.5 { return None; }
        let (u0, v0) = (u.floor(), v.floor());
        let (tu, tv) = (u - u0, v - v0);
        let (u0, v0) = (u0 as isize, v0 as isize);
        Some([(u0, v0, (1.0 - tu) * (1.0 - tv)), (u0 + 1, v0, tu * (1.0 - tv)), (u0, v0 + 1, (1.0 - tu) * tv), (u0 + 1, v0 + 1, tu * tv)])
    }
    fn sample(&self, grid: &[f64], x: f64, span: f64) -> f64 {
        self.corners(x, span).map_or(0.0, |corners| corners.iter().map(|&(u, v, w)| w * self.cell_at(grid, 0.0, u, v)).sum())
    }
    fn sample_height(&self, grid: &[f64], x: f64, span: f64, least: f64) -> f64 {
        let Some(corners) = self.corners(x, span) else { return EMPTY };
        let (total, weight) = corners.iter().map(|&(u, v, w)| (self.cell_at(grid, EMPTY, u, v), w)).filter(|&(value, w)| value > EMPTY && w > 0.0)
            .fold((0.0, 0.0), |(total, weight), (value, w)| (total + w * value, weight + w));
        if weight >= least { total / weight } else { EMPTY }
    }
    pub fn wing_at(&self, x: f64, span: f64) -> f64 { self.sample(&self.wing, x, span) }
    pub fn body_at(&self, x: f64, span: f64) -> f64 { self.body.as_ref().map_or(0.0, |body| self.sample(body, x, span)) }
    pub fn top_at(&self, x: f64, span: f64) -> f64 { self.sample_height(&self.top, x, span, 0.5) }
    pub fn raw_roof_at(&self, x: f64, span: f64) -> f64 { self.sample_height(&self.raw_top, x, span, 1e-6) }
    pub fn mantle_at(&self, x: f64, span: f64) -> f64 { self.sample_height(&self.mantle, x, span, 0.5) }
    pub fn body_base(&self, x: f64, span: f64) -> f64 { let top = self.top_at(x, span); top.max(self.mantle_at(x, span).min(top + MAX_RISE)) }
    /// How high the body's cloud reaches here, of its reach at the middle.
    pub fn body_dome(&self, span: f64) -> f64 {
        let t = (span.abs() / self.body_span.max(1e-3)).min(1.0);
        BODY_DOME_EDGE + (1.0 - BODY_DOME_EDGE) * (1.0 - t * t)
    }
    /// The sheet's base, on the mantle where that rises less than the sheet is tall.
    pub fn base(&self, surface: f64, wing: f64, sheet: f64, x: f64, span: f64, most: f64) -> f64 {
        let rise = (self.mantle_at(x, span) - surface).max(0.0).min(most);
        surface + rise.min(sheet.max(1e-4).min(WRAP_FULL_M)).max(rise * wing)
    }

    /// WingCover.BuildBody.
    pub fn build_body(&mut self, shape: &mut Shape, outlines: &[Outline]) {
        self.exact_leading_edges(shape, outlines);
        self.extend_wing_skin(shape);
        self.extend_level(shape);
        self.extend_shoulders(shape);
        if self.flat > 0.0 { self.lay_body(shape); }
        self.smooth_skin_front(shape);
        self.suppress_raised(shape);
        shape.despike(SPIKE);
        self.seat_step(shape);
    }

    /// The leading edges put exactly on the outlines' own.
    fn exact_leading_edges(&self, shape: &mut Shape, outlines: &[Outline]) {
        let mut found = [false; STATIONS];
        for k in 0..STATIONS - 1 {
            let span = shape.span_of(k);
            let mut runs: Vec<[f64; 2]> = outlines.iter().flat_map(|outline| [-span, span].map(|z| across(outline, z))).flatten().collect();
            let (leading, trailing) = (shape.stations[k].leading, shape.stations[k].leading + shape.stations[k].chord);
            let on_wing = |run: &[f64; 2]| run[1] >= leading - FIT_SLACK && run[0] <= trailing;
            let mut taken: Vec<[f64; 2]> = runs.iter().copied().filter(on_wing).collect();
            if taken.is_empty() { taken.extend(runs.iter().copied().filter(|run| run[0] <= trailing).max_by(|a, b| a[1].total_cmp(&b[1]))); }
            let Some(mut whole) = taken.into_iter().reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]) else { continue };
            found[k] = true;
            while let Some(i) = runs.iter().position(|run| run[1] >= whole[0] - TOUCH && run[0] <= whole[1] + TOUCH) {
                let run = runs.swap_remove(i);
                whole = [whole[0].min(run[0]), whole[1].max(run[1])];
            }
            shape.stations[k].leading = whole[0];
            shape.stations[k].chord = (trailing - whole[0]).max(0.05);
        }
        // Inside the root's gap the stations take the root's.
        if let Some(inner) = (0..STATIONS).find(|&k| shape.span_of(k) >= shape.inner_span).filter(|&inner| shape.inner_span > 1e-3 && inner > 0) {
            let join = (inner..STATIONS).take_while(|&k| shape.span_of(k) <= shape.inner_span + JOIN).map(|k| shape.stations[k].leading).fold(f64::INFINITY, f64::min);
            let trailing = shape.stations[inner].leading + shape.stations[inner].chord;
            for k in 0..inner {
                let leading = if found[k] { shape.stations[k].leading.min(join) } else { join };
                shape.stations[k] = super::planform::Station { leading, chord: (trailing - leading).max(0.05), ..shape.stations[inner] };
            }
        }
        // A narrow notch between edges further ahead is filled.
        let lead: Vec<f64> = shape.stations.iter().map(|s| s.leading).collect();
        for k in 0..STATIONS {
            let span = shape.span_of(k);
            let right = (k + 1..STATIONS).take_while(|&j| shape.span_of(j) <= span + NOTCH).map(|j| lead[j]).fold(f64::INFINITY, f64::min);
            let left = if k == 0 { right } else { (0..k).rev().take_while(|&j| shape.span_of(j) >= span - NOTCH).map(|j| lead[j]).fold(f64::INFINITY, f64::min) };
            let fill = left.max(right);
            if fill < lead[k] { shape.set_leading(k, fill); }
        }
    }

    /// Shallow trim ahead of the wing joins the lifting skin.
    fn extend_wing_skin(&mut self, shape: &mut Shape) {
        let within = |shape: &Shape, span: f64| span < shape.semispan && span >= 0.45 * self.body_radius;
        for k in 0..STATIONS {
            let (span, s) = (shape.span_of(k), shape.stations[k]);
            if !within(shape, span) { continue; }
            let limit = 1.2f64.min(s.chord * 0.35);
            let (mut gap, mut front, mut x) = (0.0, s.leading, s.leading + 0.12f64.min(s.chord * 0.1));
            while x >= s.leading - limit {
                let roof = self.roof.both(x, span);
                let skin = roof > EMPTY && roof >= s.mid - 0.2 && roof <= s.mid + WRAP_FULL_M;
                gap = if skin { 0.0 } else { gap + 0.04 };
                if gap > 0.12 { break; }
                if skin { front = front.min(x); }
                x -= 0.04;
            }
            shape.set_leading(k, front);
        }
        // A lumpy skin leaves valleys between the stations that took the trim forward.
        let front: Vec<f64> = shape.stations.iter().map(|s| s.leading).collect();
        for k in 0..STATIONS - 1 {
            let span = shape.span_of(k);
            let best = (0..STATIONS - 1).map(|m| (m, (shape.span_of(m) - span).abs())).filter(|&(_, d)| d <= 1.0).map(|(m, d)| front[m] + d).fold(front[k], f64::min);
            if best >= front[k] { continue; }
            let roof = self.roof.both(best + 0.1, span);
            let mid = shape.stations[k].mid;
            if roof > EMPTY && roof <= mid + WRAP_FULL_M && roof >= mid - 0.8 { shape.set_leading(k, best); }
        }
        for i in 0..self.mantle.len() {
            let (span, x, raw) = (self.span_of(i), self.x_of(i), self.raw_top[i]);
            if !(span < shape.semispan && span >= 0.45 * self.body_radius) { continue; }
            let s = shape.at(span);
            if x >= s.leading && x <= s.leading + s.chord && raw > s.mid && raw <= s.mid + WRAP_FULL_M { self.mantle[i] = self.mantle[i].max(raw); }
        }
    }

    /// Level surface ahead of the wing (a strake, a chine) counts as wing.
    fn extend_level(&mut self, shape: &Shape) {
        self.front = 0.0;
        let lifting: Vec<bool> = self.wing.iter().map(|&wing| wing >= 0.5).collect();
        let mut level = vec![false; self.wing.len()];
        let mut queue = Vec::new();
        for i in 0..self.wing.len() {
            let (span, x) = (self.span_of(i), self.x_of(i));
            if span < shape.semispan && x < shape.at(span).leading - self.cell {
                if !lifting[i] || self.raw_top[i] <= EMPTY { self.wing[i] = 0.0; continue; }
                self.front = self.front.max(shape.at(span).leading - x);
            }
            if lifting[i] && self.raw_top[i] > EMPTY { level[i] = true; queue.push(i); }
        }
        while let Some(i) = queue.pop() {
            for j in self.next_to(i) {
                if level[j] || lifting[j] || self.raw_top[j] <= EMPTY || (self.raw_top[j] - self.raw_top[i]).abs() > LEVEL_STEP { continue; }
                let (span, x) = (self.span_of(j), self.x_of(j));
                if span >= shape.semispan { continue; }
                let s = shape.at(span);
                if x >= s.leading || self.raw_top[j] - s.mid > LEVEL { continue; }
                level[j] = true;
                self.front = self.front.max(s.leading - x);
                queue.push(j);
            }
        }
        if self.front <= 0.0 { return; }
        let extended = self.blur(&self.blur(&level.iter().map(|&level| f64::from(u8::from(level))).collect::<Vec<_>>()));
        for (wing, extended) in self.wing.iter_mut().zip(extended) { *wing = wing.max(extended); }
    }

    fn extend_shoulders(&mut self, shape: &mut Shape) {
        if self.flat > 0.5 || self.body_radius <= 0.0 { return; }
        for k in 0..STATIONS {
            let (span, s) = (shape.span_of(k), shape.stations[k]);
            if span < self.body_radius * 0.45 || span > shape.root_span + 0.4 { continue; }
            let row = ((span / self.cell) as usize).min(self.height - 1);
            let start = (((s.leading - self.origin) / self.cell).max(0.0) as usize).min(self.width - 1);
            let (mut gap, mut front) = (0.0, s.leading);
            for u in (0..=start).rev() {
                let i = row * self.width + u;
                let x = self.x_of(i);
                if s.leading - x > 2f64.min(s.chord * 0.35) { break; }
                let shoulder = self.top[i] > EMPTY && self.top[i] >= s.mid - 0.15 && self.top[i] <= s.mid + 0.6;
                gap = if shoulder { 0.0 } else { gap + self.cell };
                if gap > 2.0 * self.cell { break; }
                if !shoulder { continue; }
                front = front.min(x - self.cell * 0.5);
                self.wing[i] = 1.0;
            }
            if front < s.leading {
                self.front = self.front.max(s.leading - front);
                shape.set_leading(k, front);
            }
        }
    }

    /// A flat craft's body seen from above, for a cloud of its own.
    fn lay_body(&mut self, shape: &mut Shape) {
        let half = shape.root_span;
        let narrow = self.body_radius.min(half);
        let mut body = vec![0.0; self.wing.len()];
        let (mut ends, mut top) = ([f64::INFINITY, f64::NEG_INFINITY], f64::NEG_INFINITY);
        for i in 0..body.len() {
            let (span, x) = (self.span_of(i), self.x_of(i));
            if span > half || self.top[i] <= EMPTY { continue; }
            let s = shape.at(span);
            let shoulder = span >= 0.6 * narrow && x >= s.leading - 3f64.min(0.4 * s.chord);
            if (x < s.leading && !shoulder) || (x > s.leading + s.chord && span > narrow) { continue; }
            body[i] = 1.0;
            ends = [ends[0].min(x), ends[1].max(x)];
            top = top.max(self.top[i]);
        }
        if ends[0].is_infinite() { return; }
        (self.body_x, self.body_top, self.body_span) = (ends, top, half);
        for _ in 0..BODY_BLUR { body = self.blur(&body); }
        // The blur fades the cloud inside the airframe, never out past its edge.
        let held: Vec<f64> = self.raw_top.iter().map(|&raw| if raw > EMPTY { 0.0 } else { f64::NEG_INFINITY }).collect();
        let grown = spread(&held, self.width, self.height, BODY_BLUR, false);
        for i in 0..body.len() {
            let (u, v) = ((i % self.width) as isize, (i / self.width) as isize);
            let r = BODY_BLUR as isize;
            let inside = (-r..=r).all(|dv| (-r..=r).all(|du| {
                let (u, v) = (u + du, v + dv);
                u < 0 || v < 0 || u as usize >= self.width || v as usize >= self.height || grown[v as usize * self.width + u as usize] > f64::NEG_INFINITY
            }));
            if !inside { body[i] = 0.0; }
        }
        for k in 0..STATIONS {
            let span = shape.span_of(k);
            if span < 0.6 * narrow || span >= half { continue; }
            let row = ((span / self.cell) as usize).min(self.height - 1) * self.width;
            if let Some(i) = (row..row + self.width).find(|&i| body[i] >= 0.5) {
                let front = self.x_of(i);
                if front < shape.stations[k].leading { shape.set_leading(k, front); }
            }
        }
        self.body = Some(body);
    }

    /// The sheet's front smoothed over the root.
    fn smooth_skin_front(&self, shape: &mut Shape) {
        if self.body_radius <= 0.0 || shape.root_span <= 0.0 { return; }
        let sigma = (self.body_radius * 0.5).clamp(0.15, 0.7);
        let outer = shape.root_span + 2.0 * sigma;
        let front: Vec<f64> = shape.stations.iter().map(|s| s.leading).collect();
        for k in 0..STATIONS {
            let span = shape.span_of(k);
            if span >= outer { break; }
            let (mut sum, mut weight) = (0.0, 0.0);
            for (j, front) in front.iter().enumerate() {
                let at = shape.span_of(j);
                let d = (at - span) / sigma;
                if d.abs() > 3.0 { continue; }
                let w = (-0.5 * d * d).exp() + (-0.5 * ((at + span) / sigma).powi(2)).exp();
                sum += front * w;
                weight += w;
            }
            if weight <= 0.0 { continue; }
            let blend = super::air::step(0.0, 2.0 * sigma, outer - span);
            let leading = front[k] + (sum / weight - front[k]) * blend;
            let roof = self.top_at(leading + 0.1, span);
            if leading < front[k] && (roof <= EMPTY || self.roof.both(leading + 0.1, span) <= EMPTY || roof > shape.stations[k].mid + WRAP_NONE_M) { continue; }
            shape.set_leading(k, leading);
        }
    }

    /// No sheet over a raised intake or spine beside the root.
    fn suppress_raised(&mut self, shape: &Shape) {
        self.raised_root = 0.0;
        if self.flat > 0.5 || self.front >= 0.3 { return; }
        let (mut edge, mut standing) = (shape.root_span, true);
        for v in 0..self.height {
            let span = (v as f64 + 0.5) * self.cell;
            if span >= shape.semispan { break; }
            let s = shape.at(span);
            let (top, reach) = (s.mid + 0.5 * s.thickness * s.chord, (0.12 * s.chord).max(0.2));
            let (mut tall, mut roofs) = (0, 0);
            for i in v * self.width..(v + 1) * self.width {
                if self.raw_top[i] <= EMPTY { continue; }
                let x = self.x_of(i);
                let t = ((self.raw_top[i] - top - 0.25 * reach) / (0.65 * reach)).clamp(0.0, 1.0);
                if x >= s.leading && x <= s.leading + 0.5 * s.chord { roofs += 1; if t >= 0.5 { tall += 1; } }
                self.wing[i] *= 1.0 - t * t * (3.0 - 2.0 * t);
            }
            if standing && span <= shape.root_span + 1.5 && span >= shape.root_span - self.cell {
                if roofs > 0 && tall * 2 >= roofs { edge = edge.max(span + 0.5 * self.cell); } else if span > shape.root_span { standing = false; }
            }
        }
        if edge > shape.root_span + self.cell { self.raised_root = edge; }
    }

    /// Where the leading edge jumps aft between two stations, those inboard that reach ahead over open air take the
    /// outboard wing's line.
    fn seat_step(&self, shape: &mut Shape) {
        for k in 1..STATIONS - 2 {
            if shape.stations[k + 1].leading - shape.stations[k].leading < 0.5 { continue; }
            let slope = shape.stations[k + 2].leading - shape.stations[k + 1].leading;
            for j in (0..=k).rev() {
                let (span, leading) = (shape.span_of(j), shape.stations[j].leading);
                let line = shape.stations[k + 1].leading - slope * (k + 1 - j) as f64;
                if span <= self.body_radius || leading >= line { break; }
                let open = (1..=4).filter(|&q| self.roof.at(leading + (line - leading) * f64::from(q) / 5.0, span) < -100.0).count();
                if open < 3 { break; }
                shape.set_leading(j, line);
            }
        }
    }

}

/// Where the line across the span at `z` crosses an outline: x from and to.
fn across(outline: &Outline, z: f64) -> Option<[f64; 2]> {
    let n = outline.corners.len();
    let mut run = [f64::INFINITY, f64::NEG_INFINITY];
    for i in 0..n {
        let (a, b) = (outline.corners[i], outline.corners[(i + 1) % n]);
        if (a[2] - z) * (b[2] - z) > 0.0 || a[2] == b[2] { continue; }
        let x = a[0] + (b[0] - a[0]) * (z - a[2]) / (b[2] - a[2]);
        run = [run[0].min(x), run[1].max(x)];
    }
    (run[1] > run[0]).then_some(run)
}
