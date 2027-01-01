//! The wing, station by station, measured from its outline seen from above. Ported from aeronautic
//! (github.com/Romainlg29/aeronautic), MIT, (c) 2026 Romain Le Gall, release-licenses/aeronautic-MIT.txt:
//! WingShape, PlanformMeasure, AirframeBuilder. Left out: canards and tailplanes, which JKA's fighters do not have.
use super::air::Airframe;
use super::cover::Cover;
use std::f64::consts::PI;

pub const STATIONS: usize = 64;
const PANELS: usize = 48;
const RESOLUTION: f64 = 256.0;
const POD_STATIONS: isize = 4;

/// A lifting outline in the canonical frame (x aft, y up, z along a wing, metres).
#[derive(Clone, Debug)]
pub struct Outline { pub corners: Vec<[f64; 3]>, pub thickness: f64 }

#[derive(Clone, Copy, Debug, Default)]
pub struct Station { pub leading: f64, pub chord: f64, pub mid: f64, pub thickness: f64, pub loading: f64 }

/// One wing: station k is k / (STATIONS - 1) of the semispan out.
#[derive(Clone, Debug)]
pub struct Shape {
    pub semispan: f64,
    pub root_span: f64,
    /// Where the lifting surface starts inboard of the root.
    pub inner_span: f64,
    pub stations: [Station; STATIONS],
}

impl Shape {
    pub fn at(&self, span: f64) -> Station {
        let share = (span.abs() / self.semispan).min(1.0) * (STATIONS - 1) as f64;
        let along = share as usize;
        let (a, b, t) = (self.stations[along], self.stations[(along + 1).min(STATIONS - 1)], share - along as f64);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Station { leading: mix(a.leading, b.leading), chord: mix(a.chord, b.chord), mid: mix(a.mid, b.mid),
            thickness: mix(a.thickness, b.thickness), loading: mix(a.loading, b.loading) }
    }
    pub fn span_of(&self, station: usize) -> f64 { self.semispan * station as f64 / (STATIONS - 1) as f64 }

    /// The leading edge moved, the trailing edge kept.
    pub fn set_leading(&mut self, k: usize, leading: f64) {
        let trailing = self.stations[k].leading + self.stations[k].chord;
        self.stations[k].leading = leading;
        self.stations[k].chord = (trailing - leading).max(0.05);
    }

    /// One or two stations whose edge stands `spike` beyond both neighbours go back on the line between them.
    pub fn despike(&mut self, spike: f64) {
        let mut leading: Vec<f64> = self.stations.iter().map(|s| s.leading).collect();
        let mut trailing: Vec<f64> = self.stations.iter().map(|s| s.leading + s.chord).collect();
        for edge in [&mut leading, &mut trailing] {
            for width in 1..=2 {
                for k in 1..STATIONS - width {
                    let (a, b) = (edge[k - 1], edge[k + width]);
                    let above = (0..width).all(|j| edge[k + j] > a.max(b) + spike);
                    let below = (0..width).all(|j| edge[k + j] < a.min(b) - spike);
                    if above || below { for j in 0..width { edge[k + j] = a + (b - a) * (j + 1) as f64 / (width + 1) as f64; } }
                }
            }
        }
        for (k, station) in self.stations.iter_mut().enumerate() {
            station.leading = leading[k];
            station.chord = (trailing[k] - leading[k]).max(0.05);
        }
    }

    /// KspBaseline.Prepare: the loading by chord over mean chord, so wings fog from the root out, and one thickness.
    pub fn prepare(&mut self) {
        let mean = self.stations.windows(2).map(|pair| (pair[0].chord + pair[1].chord) / 2.0).sum::<f64>() / (STATIONS - 1) as f64;
        for station in &mut self.stations {
            station.loading = (station.chord / mean.max(1e-3)).sqrt();
            station.thickness = 0.06;
        }
    }

    /// Weissinger's lifting line: the loading's shape along the span, over its mean.
    fn lattice(&self) -> [f64; STATIONS] {
        let edge = |i: usize| -self.semispan * (PI * i as f64 / PANELS as f64).cos();
        let quarter = |span: f64| { let s = self.at(span); s.leading + 0.25 * s.chord };
        let far = self.semispan * 1e3;
        let mut control = [0.0; PANELS];
        let mut rows = vec![[0.0; PANELS + 1]; PANELS];
        for i in 0..PANELS {
            let pz = (edge(i) + edge(i + 1)) / 2.0;
            let s = self.at(pz);
            let px = s.leading + 0.75 * s.chord;
            control[i] = pz;
            for j in 0..PANELS {
                let (za, zb) = (edge(j), edge(j + 1));
                let (xa, xb) = (quarter(za), quarter(zb));
                rows[i][j] = segment([px, pz], [far, za], [xa, za]) + segment([px, pz], [xa, za], [xb, zb]) + segment([px, pz], [xb, zb], [far, zb]);
            }
            rows[i][PANELS] = 1.0;
        }
        for column in 0..PANELS {
            let pivot = (column..PANELS).max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs())).unwrap_or(column);
            rows.swap(column, pivot);
            let lead = rows[column];
            let divisor = if lead[column] == 0.0 { 1e-12 } else { lead[column] };
            for row in rows.iter_mut().skip(column + 1) {
                let factor = row[column] / divisor;
                for k in column..=PANELS { row[k] -= factor * lead[k]; }
            }
        }
        let mut circulation = [0.0; PANELS];
        for row in (0..PANELS).rev() {
            let sum = rows[row][PANELS] - (row + 1..PANELS).map(|k| rows[row][k] * circulation[k]).sum::<f64>();
            circulation[row] = sum / if rows[row][row] == 0.0 { 1e-12 } else { rows[row][row] };
        }
        let read = |x: f64| {
            if x <= control[0] { return circulation[0]; }
            if x >= control[PANELS - 1] { return circulation[PANELS - 1]; }
            let i = control.iter().position(|&at| at >= x).unwrap_or(1).max(1);
            circulation[i - 1] + (circulation[i] - circulation[i - 1]) * (x - control[i - 1]) / (control[i] - control[i - 1])
        };
        let mut loading: [f64; STATIONS] = std::array::from_fn(|k| (read(self.span_of(k)) + read(-self.span_of(k))) / 2.0);
        loading[STATIONS - 1] = 0.0;
        let mean = loading.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0).sum::<f64>() / (STATIONS - 1) as f64;
        loading.map(|l| (l / if mean == 0.0 { 1.0 } else { mean }).max(0.0))
    }
}

fn segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (r1, r2) = ([p[0] - a[0], p[1] - a[1]], [p[0] - b[0], p[1] - b[1]]);
    let cross = r1[0] * r2[1] - r1[1] * r2[0];
    if cross.abs() < 1e-10 { return 0.0; }
    let (l1, l2) = (r1[0].hypot(r1[1]), r2[0].hypot(r2[1]));
    ((b[0] - a[0]) * (r1[0] / l1 - r2[0] / l2) + (b[1] - a[1]) * (r1[1] / l1 - r2[1] / l2)) / cross / (4.0 * PI)
}

#[derive(Clone, Copy, Debug)]
struct Column { leading: f64, trailing: f64, mid: f64, thickness: f64 }
impl Column {
    fn chord(&self) -> f64 { self.trailing - self.leading }
    fn mix(self, b: Self, t: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Self { leading: mix(self.leading, b.leading), trailing: mix(self.trailing, b.trailing), mid: mix(self.mid, b.mid), thickness: mix(self.thickness, b.thickness) }
    }
}

/// The silhouette: how many outlines cover a cell, their heights' sum and the thickest.
struct View { origin: [f64; 2], cell: f64, width: usize, height: usize, cells: Vec<(u32, f64, f64)> }

impl View {
    fn draw(outlines: &[Outline]) -> Self {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in outlines.iter().flat_map(|o| &o.corners) {
            for (axis, value) in [p[0], p[2]].into_iter().enumerate() { low[axis] = low[axis].min(value); high[axis] = high[axis].max(value); }
        }
        let cell = (high[0] - low[0]).max(high[1] - low[1]).max(1e-6) / RESOLUTION;
        let size = |axis: usize| ((high[axis] - low[axis]) / cell).ceil() as usize + 2;
        let mut view = Self { origin: [low[0] - cell, low[1] - cell], cell, width: size(0), height: size(1), cells: vec![(0, 0.0, 0.0); size(0) * size(1)] };
        let mut last = vec![usize::MAX; view.cells.len()];
        for (index, outline) in outlines.iter().enumerate() {
            for k in 1..outline.corners.len().saturating_sub(1) {
                let corners = [outline.corners[0], outline.corners[k], outline.corners[k + 1]];
                raster(corners, view.origin, view.cell, view.width, view.height, |i, y| {
                    if last[i] == index { return; }
                    last[i] = index;
                    let cell = &mut view.cells[i];
                    *cell = (cell.0 + 1, cell.1 + y, cell.2.max(outline.thickness));
                });
            }
        }
        view
    }

    fn read(&self, span: f64) -> Option<Column> {
        let at = (span - self.origin[1]) / self.cell - 0.5;
        let row = at.floor();
        let t = at - row;
        match (self.row(row as isize), self.row(row as isize + 1)) {
            (Some(a), Some(b)) => Some(a.mix(b, t)),
            (a, b) => if t < 0.5 { a } else { b },
        }
    }

    /// The longest run along the chord; runs closer than a seam are one.
    fn row(&self, row: isize) -> Option<Column> {
        if row < 0 || row as usize >= self.height { return None; }
        let cells = &self.cells[row as usize * self.width..][..self.width];
        let gap = (1.5 * self.cell).max(0.12);
        let mut runs: Vec<[usize; 2]> = Vec::new();
        for u in (0..self.width).filter(|&u| cells[u].0 > 0) {
            match runs.last_mut() {
                Some(run) if (u - run[1]) as f64 * self.cell <= gap => run[1] = u,
                _ => runs.push([u, u]),
            }
        }
        let run = runs.into_iter().rev().max_by_key(|run| run[1] - run[0])?;
        let covered = || cells[run[0]..=run[1]].iter().filter(|cell| cell.0 > 0);
        Some(Column {
            leading: self.origin[0] + run[0] as f64 * self.cell,
            trailing: self.origin[0] + (run[1] + 1) as f64 * self.cell,
            mid: median(covered().map(|cell| cell.1 / f64::from(cell.0)).collect()),
            thickness: median(covered().map(|cell| cell.2).collect()),
        })
    }
}

/// Every cell centre in a triangle seen from above (x, z), with its height there.
pub fn raster(corners: [[f64; 3]; 3], origin: [f64; 2], cell: f64, width: usize, height: usize, mut hit: impl FnMut(usize, f64)) {
    let [a, b, c] = corners.map(|p| [(p[0] - origin[0]) / cell, (p[2] - origin[1]) / cell]);
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-12 { return; }
    let from = |axis: usize| a[axis].min(b[axis]).min(c[axis]).floor().max(0.0) as usize;
    let to = |axis: usize, size: usize| (a[axis].max(b[axis]).max(c[axis]).ceil().max(0.0) as usize).min(size - 1);
    for v in from(1)..=to(1, height) {
        for u in from(0)..=to(0, width) {
            let (su, sv) = (u as f64 + 0.5, v as f64 + 0.5);
            let wa = ((b[0] - su) * (c[1] - sv) - (b[1] - sv) * (c[0] - su)) / area;
            let wb = ((c[0] - su) * (a[1] - sv) - (c[1] - sv) * (a[0] - su)) / area;
            let wc = 1.0 - wa - wb;
            if wa < 0.0 || wb < 0.0 || wc < 0.0 { continue; }
            hit(v * width + u, wa * corners[0][1] + wb * corners[1][1] + wc * corners[2][1]);
        }
    }
}

pub fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() { return 0.0; }
    values.sort_by(f64::total_cmp);
    let m = values.len() / 2;
    if values.len() % 2 == 1 { values[m] } else { (values[m - 1] + values[m]) / 2.0 }
}

/// Intercept and slope of the weighted line through (x, y, weight).
fn fit(points: impl Iterator<Item = (f64, f64, f64)> + Clone) -> (f64, f64) {
    let total: f64 = points.clone().map(|p| p.2).sum();
    let mx = points.clone().map(|p| p.2 * p.0).sum::<f64>() / total;
    let my = points.clone().map(|p| p.2 * p.1).sum::<f64>() / total;
    let covariance: f64 = points.clone().map(|p| p.2 * (p.0 - mx) * (p.1 - my)).sum();
    let variance: f64 = points.map(|p| p.2 * (p.0 - mx) * (p.0 - mx)).sum();
    let slope = if variance > 0.0 { covariance / variance } else { 0.0 };
    (my - slope * mx, slope)
}

/// The airframe and its wing table. `side`: half the body's width; `nose` and `tail` along x.
pub fn measure(outlines: &[Outline], side: f64, nose: f64, tail: f64, mass: f64) -> Option<(Airframe, Shape)> {
    let semispan = outlines.iter().flat_map(|o| &o.corners).map(|p| p[2].abs()).fold(0.0, f64::max);
    if semispan < 0.1 { return None; }
    let side = if side < 0.5 * semispan { side } else { 0.0 };
    let last = STATIONS - 1;
    let step = semispan / last as f64;
    let (outer_from, outer_to) = ((0.5 * last as f64) as usize, (0.92 * last as f64) as usize);
    let view = View::draw(outlines);
    let mut columns: Vec<Option<Column>> = (0..STATIONS).map(|k| {
        let inside = (step * k as f64).min(semispan - view.cell * 0.5);
        match (view.read(inside), view.read(-inside)) { (Some(a), Some(b)) => Some(a.mix(b, 0.5)), (a, b) => a.or(b) }
    }).collect();
    let present = |columns: &[Option<Column>], from: usize, to: usize| -> Vec<(f64, Column)> {
        (from..=to).filter_map(|k| columns[k].map(|column| (step * k as f64, column))).collect()
    };
    if present(&columns, outer_from, outer_to).len() < 2 { return None; }

    // The root: inward until the leading edge leaps forward to the nose.
    let mut wing_root = 0;
    let mut outboard: Option<Column> = None;
    let mut station = outer_from as isize;
    while station >= 0 {
        let k = station as usize;
        station -= 1;
        let Some(column) = columns[k] else { continue };
        let Some(out) = outboard.filter(|out| (out.leading - column.leading) / step > 9.5) else { outboard = Some(column); continue };
        let resumes = (0..k).rev().take(2 * POD_STATIONS as usize).find(|&i| columns[i].is_some_and(|next| {
            (out.leading - next.leading).abs() <= 3.0 * step * (k - i) as f64
                && (next.chord().max(view.cell) / out.chord().max(view.cell)).ln().abs() < 0.4
        }));
        let Some(i) = resumes else { wing_root = k + 1; break };
        station = i as isize;
    }
    let mut inner = outer_from;
    while inner > 0 {
        match (columns[inner - 1], columns[inner]) {
            (Some(a), Some(b)) if a.trailing > b.leading && a.leading < b.trailing => inner -= 1,
            _ => break,
        }
    }
    while inner < STATIONS - 2 && columns[inner].is_none() { inner += 1; }
    let mut root = wing_root.max(inner);
    while root < STATIONS - 2 && (step * (root as f64) < side || columns[root].is_none()) { root += 1; }

    // Nacelles and pods cut off the edges.
    let leading = without_pods(&columns, inner, |column| -column.leading);
    let trailing = without_pods(&columns, inner, |column| column.trailing);
    for k in inner..STATIONS {
        if let (Some(column), Some(l), Some(t)) = (columns[k].as_mut(), leading[k], trailing[k]) { (column.leading, column.trailing) = (-l, t); }
    }

    let outer = present(&columns, outer_from, outer_to);
    let mut wing = present(&columns, root, outer_to);
    if wing.len() < 2 { wing = outer.clone(); }
    let line = |points: &[(f64, Column)], read: fn(&Column) -> f64| fit(points.to_vec().into_iter().map(move |(x, column)| (x, read(&column), 1.0)));
    let (apex, tan_sweep) = line(&outer, |c| c.leading);
    let (trailing0, trailing_slope) = line(&outer, |c| c.trailing);
    let (mid0, tan_dihedral) = line(&wing, |c| c.mid);
    let thickness = median(wing.iter().map(|(_, c)| c.thickness / c.chord().max(view.cell)).collect()).clamp(0.02, 0.15);

    let mut shape = Shape { semispan, root_span: step * root as f64, inner_span: step * inner as f64, stations: [Station::default(); STATIONS] };
    for k in 0..STATIONS {
        let span = step * k as f64;
        shape.stations[k] = match columns[k].filter(|_| k >= inner) {
            Some(c) => {
                let chord = c.chord().max(view.cell);
                Station { leading: c.leading, chord, mid: c.mid, thickness: (c.thickness / chord).min(1.5 * thickness).max(0.02), loading: 0.0 }
            }
            None => {
                let leading = apex + tan_sweep * span;
                Station { leading, chord: (trailing0 + trailing_slope * span - leading).max(view.cell), mid: mid0 + tan_dihedral * span, thickness, loading: 0.0 }
            }
        };
    }
    smooth_table(&mut shape, inner);
    let loading = shape.lattice();
    for (station, loading) in shape.stations.iter_mut().zip(loading) { station.loading = loading; }
    let airframe = Airframe {
        span: 2.0 * semispan, root_chord: (trailing0 - apex).max(view.cell), tip_chord: shape.stations[last].chord, sweep: tan_sweep.atan(),
        nose: -nose, length: (tail - nose).max(0.5), radius: side.max(0.1), mass: mass.max(1.0), sharpness: 1.0,
    };
    Some((airframe, shape))
}

/// Eroded then opened over a few stations; the ends carried on straight.
fn without_pods(columns: &[Option<Column>], from: usize, read: impl Fn(&Column) -> f64) -> Vec<Option<f64>> {
    let edge: Vec<Option<f64>> = columns.iter().map(|column| column.as_ref().map(&read)).collect();
    let sweep = |edge: &[Option<f64>], least: bool| -> Vec<Option<f64>> {
        let last = edge.len() - 1;
        let at = |s: isize| -> Option<f64> {
            if s >= from as isize && s <= last as isize { return edge[s as usize]; }
            let (end, inside) = if s < from as isize { (from, (from + 1).min(last)) } else { (last, (last - 1).max(from)) };
            let slope = match (edge[end], edge[inside]) { (Some(a), Some(b)) if end != inside => (a - b) / (end as f64 - inside as f64), _ => 0.0 };
            edge[end].map(|value| value + slope * (s - end as isize) as f64)
        };
        (0..edge.len()).map(|s| {
            if s < from { return edge[s]; }
            edge[s]?;
            (-POD_STATIONS..=POD_STATIONS).filter_map(|o| at(s as isize + o)).reduce(|a, b| if least { a.min(b) } else { a.max(b) })
        }).collect()
    };
    sweep(&sweep(&edge, true), false)
}

/// A Gaussian-weighted straight line through the stations round each.
fn smooth_table(shape: &mut Shape, from: usize) {
    let sigma = 0.06 * (STATIONS - 1) as f64;
    let reach = (3.0 * sigma).ceil() as usize;
    let before = shape.stations;
    for k in from..STATIONS {
        let near = k.saturating_sub(reach).max(from)..=(k + reach).min(STATIONS - 1);
        let line = |read: fn(&Station) -> f64| {
            fit(near.clone().map(|other| { let x = other as f64 - k as f64; (x, read(&before[other]), (-(x * x) / (2.0 * sigma * sigma)).exp()) })).0
        };
        let leading = line(|s| s.leading);
        let station = &mut shape.stations[k];
        station.leading = leading;
        station.chord = (line(|s| s.leading + s.chord) - leading).max(1e-3);
        station.mid = line(|s| s.mid);
        station.thickness = line(|s| s.thickness);
    }
}

/// A craft measured for the vapor.
#[derive(Debug)]
pub struct Craft { pub airframe: Airframe, pub shape: Shape, pub cover: Cover }

/// `triangles`: every visible one of the craft.
pub fn measure_craft(triangles: Vec<[[f64; 3]; 3]>, outlines: &[Outline], side: f64, mass: f64) -> Option<Craft> {
    let ends = triangles.iter().flatten().fold([f64::INFINITY, f64::NEG_INFINITY], |e, p| [e[0].min(p[0]), e[1].max(p[0])]);
    let (mut airframe, mut shape) = measure(outlines, side, ends[0], ends[1], mass)?;
    let mut cover = Cover::build(triangles, outlines, shape.root_span)?;
    if cover.body_radius > 0.0 { airframe.radius = cover.body_radius.max(0.1); }
    cover.build_body(&mut shape, outlines);
    shape.prepare();
    Some(Craft { airframe, shape, cover })
}
