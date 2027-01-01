//! Cold-path hydraulic reconstruction. A failed plan leaves authored water.
use super::debug::{BodyDebug, Outcome, Terminal};
use super::{Body, Face};
use jka_assets::bsp::river::{CollisionSurface, SolidBrush};
use jka_river::river_promotion::{Cell, Plan, ID_BIT, MAX_CELLS, MAX_PLANS};
use std::collections::{BTreeSet, VecDeque};

const MAX_RASTER_WORK: usize = 12_000_000;
/// Drop per unit of length that makes a river a steep stream.
const STEEP: f32 = 0.07;
/// Depth of a steep stream at its average slope, in units.
const STREAM_DEPTH: f32 = 24.0;
/// Mean width in cells below which the solver cannot form a flow.
const MIN_WIDTH: usize = 4;
/// Square units of open water; the widest river found so far covers half of it.
const MAX_OPEN_AREA: f32 = 4096.0 * 4096.0;
/// Units a source raises the resting water by, before `r_riverPromotionFlow`.
const MAX_LIFT: f32 = 3.0;

struct Raster {
    corner: [f32; 2],
    dx: f32,
    dims: [u32; 2],
}
impl Raster {
    fn len(&self) -> usize {
        self.dims[0] as usize * self.dims[1] as usize
    }
    fn xy(&self, i: usize) -> [f32; 2] {
        let w = self.dims[0] as usize;
        [
            self.corner[0] + (i % w) as f32 * self.dx + self.dx * 0.5,
            self.corner[1] + (i / w) as f32 * self.dx + self.dx * 0.5,
        ]
    }
    fn offset(&self, i: usize, x: i32, y: i32) -> Option<usize> {
        let w = self.dims[0] as i32;
        let (x, y) = (i as i32 % w + x, i as i32 / w + y);
        (x >= 0 && y >= 0 && x < w && y < self.dims[1] as i32).then(|| (y * w + x) as usize)
    }
    fn raster(
        &self,
        t: [[f32; 3]; 3],
        budget: &mut usize,
        mut visit: impl FnMut(usize, [f32; 3]),
    ) -> Result<(), String> {
        let a = t[0];
        let b = t[1];
        let c = t[2];
        let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if !d.is_finite() || d.abs() < 1e-5 {
            return Ok(());
        }
        let lo: [i32; 2] = std::array::from_fn(|k| {
            ((a[k].min(b[k]).min(c[k]) - self.corner[k]) / self.dx - 0.5).ceil() as i32
        });
        let hi: [i32; 2] = std::array::from_fn(|k| {
            ((a[k].max(b[k]).max(c[k]) - self.corner[k]) / self.dx - 0.5).floor() as i32
        });
        let lo = lo.map(|v| v.max(0));
        let hi: [i32; 2] = std::array::from_fn(|k| hi[k].min(self.dims[k] as i32 - 1));
        if lo[0] > hi[0] || lo[1] > hi[1] {
            return Ok(());
        }
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                if *budget == 0 {
                    return Err("raster budget exceeded".into());
                }
                *budget -= 1;
                let i = (y * self.dims[0] as i32 + x) as usize;
                let p = self.xy(i);
                let u = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / d;
                let v = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / d;
                if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 {
                    visit(i, [1.0 - u - v, u, v]);
                }
            }
        }
        Ok(())
    }
}
const N8: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];
const N4: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
fn neighbors<'a>(g: &'a Raster, mask: &'a [bool], i: usize) -> impl Iterator<Item = usize> + 'a {
    N8.iter()
        .filter_map(move |&(x, y)| g.offset(i, x, y))
        .filter(move |&j| mask[j])
}
/// Zhang-Suen thinning preserves branches and loops. The footprint, not the
/// skeleton, remains the simulation domain.
fn skeleton(g: &Raster, wet: &[bool]) -> Result<Vec<bool>, String> {
    let mut s = wet.to_vec();
    let mut active: Vec<_> = (0..s.len()).filter(|&i| s[i]).collect();
    for _ in 0..256 {
        let mut changed = false;
        for pass in 0..2 {
            let mut remove = Vec::new();
            for &i in &active {
                if !s[i] {
                    continue;
                }
                let n = N8.map(|(x, y)| g.offset(i, x, y).is_some_and(|j| s[j]));
                let count = n.iter().filter(|&&x| x).count();
                if !(2..=6).contains(&count) {
                    continue;
                }
                if (0..8).filter(|&k| !n[k] && n[(k + 1) % 8]).count() != 1 {
                    continue;
                }
                let blocked = if pass == 0 {
                    (n[0] && n[2] && n[4]) || (n[2] && n[4] && n[6])
                } else {
                    (n[0] && n[2] && n[6]) || (n[0] && n[4] && n[6])
                };
                if !blocked {
                    remove.push(i)
                }
            }
            changed |= !remove.is_empty();
            for i in remove {
                s[i] = false
            }
            active.retain(|&i| s[i]);
        }
        if !changed {
            return Ok(s);
        }
    }
    Err("channel skeleton did not converge".into())
}
fn connected(g: &Raster, wet: &[bool]) -> bool {
    let Some(start) = wet.iter().position(|&v| v) else {
        return false;
    };
    let mut seen = vec![false; wet.len()];
    seen[start] = true;
    let mut q = VecDeque::from([start]);
    let mut n = 0;
    while let Some(i) = q.pop_front() {
        n += 1;
        for (x, y) in N4 {
            if let Some(j) = g.offset(i, x, y) {
                if wet[j] && !seen[j] {
                    seen[j] = true;
                    q.push_back(j)
                }
            }
        }
    }
    n == wet.iter().filter(|&&v| v).count()
}
/// The largest 4-connected part of `open`.
fn largest_component(g: &Raster, open: &[bool]) -> Vec<bool> {
    let mut seen = vec![false; open.len()];
    let mut best = Vec::new();
    for start in 0..open.len() {
        if !open[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut part = vec![start];
        let mut at = 0;
        while at < part.len() {
            let i = part[at];
            at += 1;
            for (x, y) in N4 {
                if let Some(j) = g.offset(i, x, y) {
                    if open[j] && !seen[j] {
                        seen[j] = true;
                        part.push(j)
                    }
                }
            }
        }
        if part.len() > best.len() {
            best = part
        }
    }
    let mut mask = vec![false; open.len()];
    for i in best {
        mask[i] = true
    }
    mask
}
/// The cell of `open` nearest to `start` along the channel `footprint`.
fn nearest_open(g: &Raster, footprint: &[bool], open: &[bool], start: usize) -> Option<usize> {
    let mut seen = vec![false; open.len()];
    seen[start] = true;
    let mut queue = VecDeque::from([start]);
    while let Some(i) = queue.pop_front() {
        if open[i] {
            return Some(i);
        }
        for (x, y) in N4 {
            if let Some(j) = g.offset(i, x, y) {
                if footprint[j] && !seen[j] {
                    seen[j] = true;
                    queue.push_back(j)
                }
            }
        }
    }
    None
}
fn interp(t: [[f32; 3]; 3], w: [f32; 3]) -> f32 {
    (0..3).map(|k| t[k][2] * w[k]).sum()
}
fn close_fall<'a>(p: [f32; 2], z: f32, mut faces: impl Iterator<Item = &'a Face>, dx: f32) -> bool {
    faces.any(|f| {
        let dz = f.max[2] - f.min[2];
        dz > 96.0
            && f.falls()
            && (z - f.min[2]).abs() < dx * 4.0
            && (0..2).all(|k| p[k] >= f.min[k] - dx * 4.0 && p[k] <= f.max[k] + dx * 4.0)
    })
}

/// A strip of cells where the simulation adds or removes water.
struct End {
    lanes: Vec<usize>,
    /// -1 source, 1 drain, 0 undecided.
    role: i32,
    reason: &'static str,
    /// The map shows it, by a waterfall, the sea, a slope or painted flow.
    known: bool,
    head: f32,
    speed: f32,
}

/// The 8-connected groups of `cells`, without stray bits beside a real strip.
fn strips(g: &Raster, cells: &[usize]) -> Vec<Vec<usize>> {
    let mut left: BTreeSet<usize> = cells.iter().copied().collect();
    let mut out: Vec<Vec<usize>> = Vec::new();
    while let Some(start) = left.pop_first() {
        let mut part = vec![start];
        let mut at = 0;
        while at < part.len() {
            let i = part[at];
            at += 1;
            for (x, y) in N8 {
                if let Some(j) = g.offset(i, x, y) {
                    if left.remove(&j) {
                        part.push(j)
                    }
                }
            }
        }
        out.push(part);
    }
    let largest = out.iter().map(Vec::len).max().unwrap_or(0);
    out.retain(|part| part.len() >= 3 && part.len() * 5 >= largest);
    out
}

/// Steps from `start` to every open cell it reaches.
fn distances(g: &Raster, open: &[bool], start: &[usize]) -> Vec<u32> {
    let mut steps = vec![u32::MAX; open.len()];
    let mut queue: VecDeque<usize> = start.iter().copied().collect();
    for &i in start {
        steps[i] = 0
    }
    while let Some(i) = queue.pop_front() {
        for (x, y) in N4 {
            if let Some(j) = g.offset(i, x, y) {
                if open[j] && steps[j] == u32::MAX {
                    steps[j] = steps[i] + 1;
                    queue.push_back(j)
                }
            }
        }
    }
    steps
}

/// The open water together with the rocks that stand in it.
fn without_islands(g: &Raster, open: &[bool]) -> Vec<bool> {
    let mut filled = vec![true; open.len()];
    // The raster's outer cells are never water.
    let mut queue = VecDeque::from([0usize]);
    filled[0] = false;
    while let Some(i) = queue.pop_front() {
        for (x, y) in N4 {
            if let Some(j) = g.offset(i, x, y) {
                if filled[j] && !open[j] {
                    filled[j] = false;
                    queue.push_back(j)
                }
            }
        }
    }
    filled
}

/// Sources and drains of wide water, which has no channel line with two ends.
/// Waterfalls into and out of it come first, then the two sides its painted
/// flow runs between, then the far end from a waterfall.
fn wide_ends(
    g: &Raster,
    cells: &[Cell],
    open: &[bool],
    steered: bool,
    falls: &[&Face],
) -> Result<Vec<End>, String> {
    let all: Vec<usize> = (0..open.len()).filter(|&i| open[i]).collect();
    let mut flow = [0.0f32; 2];
    let mut speed = 0.0;
    for &i in &all {
        let v = cells[i].velocity;
        let length = v[0].hypot(v[1]);
        if length > 1.0 {
            flow = [flow[0] + v[0] / length, flow[1] + v[1] / length];
            speed += length;
        }
    }
    let count = all.len().max(1) as f32;
    let (heading, speed) = (flow[0].hypot(flow[1]) / count, speed / count);
    let flow = (steered && heading > 0.9).then(|| flow.map(|v| v / (heading * count)));
    let end = |lanes: Vec<usize>, role: i32, reason: &'static str| {
        let head = lanes.iter().map(|&i| cells[i].level).sum::<f32>() / lanes.len() as f32;
        End { lanes, role, reason, known: true, head, speed }
    };
    // Cells at the foot (source) or at the lip (drain) of a waterfall.
    let at_falls = |lip: bool| -> Vec<Vec<usize>> {
        let near: Vec<usize> = all.iter().copied().filter(|&i| {
            let p = g.xy(i);
            falls.iter().any(|f| {
                // A waterfall often ends below the water it falls into.
                let [top, foot] = [f.max[2], f.min[2]].map(|z| cells[i].level - z);
                (if lip { top.abs() < 64.0 && foot > 96.0 } else { (-64.0..160.0).contains(&foot) && top < -96.0 })
                    && (0..2).all(|k| p[k] >= f.min[k] - g.dx * 2.0 && p[k] <= f.max[k] + g.dx * 2.0)
            })
        }).collect();
        strips(g, &near)
    };
    // The last cells of the water along (or against) the painted flow.
    let side = |sign: f32| -> Vec<Vec<usize>> {
        let Some(flow) = flow else { return Vec::new() };
        let along = |i: usize| {
            let p = g.xy(i);
            (p[0] * flow[0] + p[1] * flow[1]) * sign
        };
        let (low, high) = all.iter().map(|&i| along(i))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let edge: Vec<usize> = all.iter().copied().filter(|&i| {
            along(i) > high - (high - low) * 0.12
                && (1..=3).any(|k| {
                    let step = flow.map(|v| (v * sign * k as f32).round() as i32);
                    g.offset(i, step[0], step[1]).is_none_or(|j| !open[j])
                })
        }).collect();
        strips(g, &edge)
    };
    let mut sources: Vec<End> =
        at_falls(false).into_iter().map(|lanes| end(lanes, -1, "under a waterfall")).collect();
    let fed = !sources.is_empty();
    if !fed {
        sources.extend(side(-1.0).into_iter().map(|lanes| end(lanes, -1, "painted flow enters here")));
    }
    if sources.is_empty() {
        return Err("no waterfall or painted flow feeds it".into());
    }
    if let (false, Some(flow)) = (fed, flow) {
        let span = |x: f32, y: f32| {
            let (low, high) = all.iter().map(|&i| { let p = g.xy(i); p[0] * x + p[1] * y })
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
            high - low
        };
        if span(flow[0], flow[1]) * 2.0 < span(-flow[1], flow[0]) {
            return Err("the painted flow runs across the water, not along it".into());
        }
    }
    let start: Vec<usize> = sources.iter().flat_map(|e| e.lanes.iter().copied()).collect();
    let steps = distances(g, open, &start);
    let farthest = all.iter().map(|&i| steps[i]).filter(|&s| s != u32::MAX).max().unwrap_or(0);
    let nearest = |lanes: &[usize]| lanes.iter().map(|&i| steps[i]).min().unwrap_or(0);
    let mut drains: Vec<End> = at_falls(true).into_iter()
        .filter(|lanes| nearest(lanes) > 3)
        .map(|lanes| end(lanes, 1, "falls away here")).collect();
    if drains.is_empty() {
        // Paint that runs towards the waterfall is wrong: the waterfall is real.
        drains.extend(side(1.0).into_iter()
            .filter(|lanes| nearest(lanes) * 3 > farthest)
            .map(|lanes| end(lanes, 1, "painted flow leaves here")));
    }
    if drains.is_empty() && fed {
        let edge: Vec<usize> = all.iter().copied()
            .filter(|&i| steps[i] != u32::MAX && steps[i] + 3 > farthest).collect();
        drains.extend(strips(g, &edge).into_iter().take(1)
            .map(|lanes| end(lanes, 1, "far end from the waterfall")));
    }
    if drains.is_empty() {
        return Err("no way out for the water".into());
    }
    let height = |ends: &[End]| ends.iter().map(|e| e.head).sum::<f32>() / ends.len() as f32;
    if height(&sources) + 16.0 < height(&drains) {
        // The waterfall found above is where this water leaves.
        std::mem::swap(&mut sources, &mut drains);
        for e in sources.iter_mut().chain(&mut drains) {
            e.role = -e.role;
            e.reason = if e.role < 0 { "the water comes from higher up" } else { "the water runs down here" };
        }
    }
    sources.append(&mut drains);
    if sources.len() > 24 {
        return Err(format!("ambiguous water: {} ends", sources.len()));
    }
    Ok(sources)
}

/// Sources and drains at the ends of a channel, found along its middle line.
fn channel_ends(
    g: &Raster,
    cells: &[Cell],
    wet: &[bool],
    open: &[bool],
    ocean: &[bool],
    ocean_level: Option<f32>,
    falls: &[&Face],
) -> Result<Vec<End>, String> {
    if !connected(g, wet) {
        return Err("the water is in separate pieces".into());
    }
    let sk = skeleton(g, wet)?;
    let ends: Vec<_> = (0..sk.len())
        .filter(|&i| sk[i] && neighbors(g, &sk, i).count() == 1)
        .collect();
    if !(2..=12).contains(&ends.len()) {
        return Err(format!("ambiguous channel: {} endpoints", ends.len()));
    }
    let mut terminals = Vec::new();
    let mut assigned = vec![false; cells.len()];
    for end in ends {
        let mut prev = end;
        let Some(mut inner) = neighbors(g, &sk, end).next() else {
            continue;
        };
        let mut steps = 1;
        while steps < 8 {
            let mut successors = neighbors(g, &sk, inner).filter(|&i| i != prev);
            let Some(next) = successors.next() else { break };
            if successors.next().is_some() {
                break;
            }
            prev = inner;
            inner = next;
            steps += 1
        }
        let p = g.xy(end);
        let q = g.xy(inner);
        let d = [p[0] - q[0], p[1] - q[1]];
        let len = d[0].hypot(d[1]);
        if len < g.dx {
            return Err("short terminal spur".into());
        }
        let dir = d.map(|v| v / len);
        let mut edge = end;
        for k in 1..=64 {
            let off = dir.map(|v| (v * k as f32).round() as i32);
            let Some(j) = g.offset(end, off[0], off[1]) else {
                break;
            };
            if !wet[j] {
                break;
            }
            edge = j
        }
        let ep = g.xy(edge);
        let v = cells[edge].velocity;
        let speed = v[0].hypot(v[1]);
        let dot = dir[0] * v[0] + dir[1] * v[1];
        let drop = cells[inner].level - cells[edge].level;
        let mouth = ocean_level.is_some()
            && (0..ocean.len()).any(|i| {
                ocean[i] && {
                    let p = g.xy(i);
                    (p[0] - ep[0]).hypot(p[1] - ep[1]) < g.dx * 4.0
                }
            });
        let waterfall = close_fall(
            ep,
            cells[edge].level,
            falls.iter().copied(),
            g.dx,
        );
        let (role, reason) = if mouth {
            (1, "reaches the sea")
        } else if waterfall {
            (-1, "under a waterfall")
        } else if speed > 12.0 && dot.abs() > speed * 0.55 {
            if dot > 0.0 {
                (1, "painted flow leaves here")
            } else {
                (-1, "painted flow enters here")
            }
        } else if drop.abs() > g.dx * 0.5 {
            if drop > 0.0 {
                (1, "water falls away here")
            } else {
                (-1, "water comes down here")
            }
        } else {
            (0, "guessed: no flow or slope")
        };
        // The sheet often runs on behind rocks or a wall. Water enters and
        // leaves at the last cells of the channel that it can reach.
        let anchor = nearest_open(g, wet, open, edge).ok_or("unreachable terminal")?;
        let ap = g.xy(anchor);
        // Connected terminal strip, extending across the channel only. Flood
        // within a 3-cell-thick cross-section, not into neighbouring branches.
        let mut lanes = Vec::new();
        let mut queue = VecDeque::from([anchor]);
        let mut seen = std::collections::BTreeSet::from([anchor]);
        while let Some(i) = queue.pop_front() {
            if !wet[i] {
                continue;
            }
            let a = g.xy(i);
            let along = (a[0] - ap[0]) * dir[0] + (a[1] - ap[1]) * dir[1];
            if !(-g.dx * 2.5..=g.dx * 1.5).contains(&along)
                || (a[0] - ap[0]).hypot(a[1] - ap[1]) > g.dx * 32.0
            {
                continue;
            }
            if open[i] {
                if assigned[i] {
                    return Err("overlapping terminal strips".into());
                }
                lanes.push(i);
            }
            for (x, y) in N4 {
                if let Some(j) = g.offset(i, x, y) {
                    if wet[j] && seen.insert(j) {
                        queue.push_back(j)
                    }
                }
            }
        }
        if lanes.is_empty() {
            return Err("empty terminal".into());
        }
        for &i in &lanes {
            assigned[i] = true
        }
        let head = if mouth {
            ocean_level.unwrap()
        } else {
            cells[anchor].level
        };
        eprintln!("[RIVER PROMOTION] terminal {:?} role={} phase={:.1} drop={:.1} waterfall={} ocean={} cells={}",ap,role,speed,drop,waterfall,mouth,lanes.len());
        terminals.push(End {
            lanes,
            role,
            reason,
            known: role != 0,
            head,
            speed,
        });
    }
    // Ambiguous flat terminals can be explored in preview only if a definite
    // inlet exists. In production no guessed outlet is permitted.
    let has_in = terminals.iter().any(|e| e.role < 0);
    if has_in {
        for e in &mut terminals {
            if e.role == 0 {
                e.role = 1
            }
        }
    }
    if !terminals.iter().any(|e| e.role < 0) || !terminals.iter().any(|e| e.role > 0) {
        return Err("found no source and drain pair".into());
    }
    Ok(terminals)
}

/// How far along its way from source (0) to drain (1) each open cell is. Cells
/// that are equally far lie on a line straight across the stream, also in bends.
fn progress(g: &Raster, open: &[bool], ends: &[End]) -> Option<Vec<f32>> {
    let lanes = |source: bool| -> Vec<usize> {
        ends.iter().filter(|e| e.role != 0 && (e.role < 0) == source).flat_map(|e| e.lanes.iter().copied()).collect()
    };
    let (from, to) = (lanes(true), lanes(false));
    if from.is_empty() || to.is_empty() {
        return None;
    }
    let (down, up) = (distances(g, open, &from), distances(g, open, &to));
    let mut way = vec![0.0f32; open.len()];
    let mut inner = Vec::new();
    let held: BTreeSet<usize> = from.iter().chain(&to).copied().collect();
    for i in (0..open.len()).filter(|&i| open[i]) {
        if down[i] == u32::MAX || up[i] == u32::MAX {
            return None;
        }
        way[i] = down[i] as f32 / (down[i] + up[i]).max(1) as f32;
        if !held.contains(&i) {
            let near: Vec<usize> =
                N4.iter().filter_map(|&(x, y)| g.offset(i, x, y)).filter(|&j| open[j]).collect();
            inner.push((i, near));
        }
    }
    // Potential flow between closed banks. The distances above start it close.
    for _ in 0..1000 {
        for (i, near) in &inner {
            let mean = near.iter().map(|&j| way[j]).sum::<f32>() / near.len().max(1) as f32;
            way[*i] += 1.9 * (mean - way[*i]);
        }
    }
    Some(way)
}

/// A steep stream runs thin: no source could keep a deep channel full there.
/// Mappers draw it as a puffed-up sheet, which real water would run off. So the
/// water lies level across the stream where the sheet meets its lower bank, and
/// its bed is raised so that the same flow passes every cell (Manning: depth ~
/// slope^-0.3). A sheet that is level across keeps its surface.
fn lay_steep_stream(
    g: &Raster,
    cells: &mut [Cell],
    open: &[bool],
    ends: &mut Vec<End>,
    slope: f32,
    sea: Option<f32>,
) -> Result<(), String> {
    let way = progress(g, open, ends).ok_or("the steep stream has no way from source to drain")?;
    let mut order: Vec<usize> = (0..cells.len()).filter(|&i| open[i]).collect();
    order.sort_by(|&a, &b| way[a].total_cmp(&way[b]));
    // Two rows of cells at a time.
    let length = distances(g, open, &ends.iter().filter(|e| e.role < 0).flat_map(|e| e.lanes.iter().copied()).collect::<Vec<_>>())
        .into_iter().filter(|&d| d != u32::MAX).max().unwrap_or(1) as usize;
    let rows = (order.len() * 2).div_ceil(length.max(1)).max(4);
    let mut line: Vec<(f32, f32)> = Vec::new();
    for band in order.chunks(rows) {
        let mut edge: Vec<f32> = band.iter().filter(|&&i| {
            N4.iter().any(|&(x, y)| g.offset(i, x, y).is_none_or(|j| !open[j]))
        }).map(|&i| cells[i].level).collect();
        if edge.is_empty() {
            continue;
        }
        edge.sort_by(f32::total_cmp);
        line.push((band.iter().map(|&i| way[i]).sum::<f32>() / band.len() as f32, edge[edge.len() / 4]));
    }
    if line.len() < 4 {
        return Err("the steep stream is too short".into());
    }
    let smooth: Vec<f32> = (0..line.len()).map(|k| {
        // As many on both sides, or the ends would be pulled toward the middle.
        let reach = 4.min(k).min(line.len() - 1 - k);
        line[k - reach..=k + reach].iter().map(|v| v.1).sum::<f32>() / (2 * reach + 1) as f32
    }).collect();
    // Water never climbs: a hollow on the way fills up to its lip.
    let mut lip = f32::NEG_INFINITY;
    for (point, z) in line.iter_mut().zip(smooth).rev() {
        lip = lip.max(z);
        point.1 = lip;
    }
    let level = |at: f32| {
        let k = line.partition_point(|p| p.0 < at).clamp(1, line.len() - 1);
        let (a, b) = (line[k - 1], line[k]);
        a.1 + (b.1 - a.1) * ((at - a.0) / (b.0 - a.0).max(1e-9)).clamp(-1.0, 2.0)
    };
    for &i in &order {
        cells[i].level = level(way[i]);
    }
    let water: Vec<Option<f32>> = (0..cells.len()).map(|i| open[i].then_some(cells[i].level)).collect();
    for &i in &order {
        // Over four cells each way, so that one facet of the sheet does not decide.
        let along = |x: i32, y: i32| {
            let end = |sign: i32| (1..=4).rev()
                .find_map(|k| g.offset(i, x * k * sign, y * k * sign).and_then(|j| water[j]).map(|z| (z, k)))
                .unwrap_or((cells[i].level, 0));
            let ((a, m), (b, n)) = (end(1), end(-1));
            if m + n == 0 { 0.0 } else { (a - b) / ((m + n) as f32 * g.dx) }
        };
        let local = along(1, 0).hypot(along(0, 1)).max(1e-3);
        let depth = (STREAM_DEPTH * (slope / local).powf(0.3)).clamp(STREAM_DEPTH * 0.5, STREAM_DEPTH * 2.0);
        let c = &mut cells[i];
        if c.bed > c.level - 2.0 {
            // The hillside stands out of the water here.
            c.wet = false;
        } else {
            c.bed = c.bed.max(c.level - depth);
        }
    }
    // Laid lower, the stream meets the sea sooner than its sheet did.
    let drowned: Vec<usize> = order.iter().copied()
        .filter(|&i| cells[i].wet && sea.is_some_and(|sea| cells[i].level < sea + 8.0)).collect();
    for &i in &drowned {
        cells[i].wet = false;
    }
    let wet: Vec<bool> = cells.iter().zip(open).map(|(c, &o)| o && c.wet).collect();
    let left = largest_component(g, &wet);
    for &i in &order {
        cells[i].wet &= left[i];
    }
    // The water is drawn one cell on into its new banks, and not where the sheet was.
    for i in 0..cells.len() {
        let touches = || (-1..=1).any(|y| (-1..=1).any(|x| g.offset(i, x, y).is_some_and(|j| left[j])));
        cells[i].covered &= cells[i].wet || touches();
    }
    for &i in &drowned {
        cells[i].covered = false;
    }
    if !drowned.is_empty() {
        let steps = distances(g, &left, &drowned);
        let shore: Vec<usize> = order.iter().copied().filter(|&i| cells[i].wet && steps[i] <= 3).collect();
        let speed = ends.iter().find(|e| e.role > 0).map_or(64.0, |e| e.speed);
        ends.retain(|e| e.role <= 0 || e.lanes.iter().any(|&i| cells[i].wet && steps[i] > 16));
        let head = shore.iter().map(|&i| cells[i].level).sum::<f32>() / shore.len().max(1) as f32;
        ends.push(End { lanes: shore, role: 1, reason: "the stream meets the sea", known: true, head, speed });
    }
    if ends.iter().any(|e| e.role != 0 && !e.lanes.iter().any(|&i| cells[i].wet)) {
        return Err("the ground cuts the steep stream off".into());
    }
    Ok(())
}

/// What the whole map offers to every river on it.
struct Map<'a> {
    bodies: &'a [Body],
    collision: &'a [CollisionSurface],
    brushes: &'a [SolidBrush],
    visibility: Option<&'a jka_assets::bsp::Visibility>,
    mode: u8,
}

fn reconstruct(
    body: &Body,
    map: &Map<'_>,
    id: u64,
    debug: &mut BodyDebug,
) -> Result<Plan, String> {
    let &Map { bodies: all, collision, brushes, visibility, mode } = map;
    let mut dx = 16.0f32;
    let margin = jka_river::river_promotion::MARGIN_CELLS as f32;
    let g = loop {
        // The solver draws nothing in the outer two cells; the third is for the bank.
        let corner = std::array::from_fn(|k| (body.min[k] / dx).floor() * dx - margin * dx);
        let dimensions: [f32; 2] =
            std::array::from_fn(|k| ((body.max[k] - corner[k]) / dx).ceil() + margin);
        if dimensions.iter().all(|&d| (1.0..=768.0).contains(&d)) {
            let g = Raster {
                corner,
                dx,
                dims: dimensions.map(|d| d as u32),
            };
            if g.len() <= MAX_CELLS {
                break g;
            }
        }
        dx *= 2.0;
        if dx > 64.0 {
            return Err("domain too large".into());
        }
    };
    let mut budget = MAX_RASTER_WORK;
    let mut cells = vec![Cell::default(); g.len()];
    let mut alpha = vec![255.0f32; g.len()];
    let mut stacked = false;
    for f in &body.faces {
        for t in &f.triangles {
            g.raster(t.points, &mut budget, |i, w| {
                let z = interp(t.points, w);
                let c = &mut cells[i];
                if c.wet && (z - c.level).abs() > 2.0 {
                    stacked = true;
                    return;
                }
                c.wet = true;
                c.level = z;
                c.bed = f32::NEG_INFINITY;
                c.velocity = t.flow.unwrap_or([0.0; 2]);
                alpha[i] = (0..3).map(|k| f32::from(t.alpha[k]) * w[k]).sum();
            })?
        }
    }
    if stacked {
        return Err("overlapping water elevations".into());
    }
    // Only consider a broad standing surface when the authored river itself
    // fades below it. Never clip arbitrary overlapping cave waters.
    let mut ocean = vec![false; g.len()];
    let mut ocean_level = None;
    for b in all.iter().filter(|b| {
        !b.candidate
            && b.area > 1_000_000.0
            && b.elongation < 2.5
            && b.max[2] - b.min[2] < 2.0
            && body.min[2] < b.min[2]
            && body.max[2] > b.max[2]
    }) {
        let z = b.min[2];
        let mut covered = vec![false; g.len()];
        for f in &b.faces {
            for t in &f.triangles {
                g.raster(t.points, &mut budget, |i, _| covered[i] = true)?
            }
        }
        if !(0..cells.len())
            .any(|i| cells[i].wet && covered[i] && cells[i].level < z && alpha[i] < 64.0)
        {
            continue;
        }
        if ocean_level.is_some() {
            return Err("multiple possible receiving reservoirs".into());
        }
        ocean_level = Some(z);
        for i in 0..cells.len() {
            if cells[i].wet && covered[i] && cells[i].level < z {
                ocean[i] = true;
                cells[i].wet = false
            }
        }
    }
    let authored = cells.iter().filter(|c| c.wet).count();
    if authored < 24 {
        return Err("too few cells".into());
    }
    // Water level of the sheet's cells and of the cells just around it.
    let level: Vec<Option<f32>> = (0..cells.len()).map(|i| {
        if cells[i].wet { return Some(cells[i].level) }
        N8.iter().filter_map(|&(x, y)| g.offset(i, x, y)).find(|&j| cells[j].wet).map(|j| cells[j].level)
    }).collect();
    // Rock is what is solid at the water level itself. An overhang whose
    // underside clears the water there leaves the channel open below it.
    let mut solid = vec![false; g.len()];
    for brush in brushes {
        let range = |k: usize| {
            let at = |v: f32| (v - g.corner[k]) / g.dx - 0.5;
            let low = at(brush.mins[k]).ceil().max(0.0) as u32;
            let high = at(brush.maxs[k]).floor().min(g.dims[k] as f32 - 1.0);
            low..if high < 0.0 { low } else { high as u32 + 1 }
        };
        for y in range(1) {
            for x in range(0) {
                let i = (y * g.dims[0] + x) as usize;
                let Some(z) = level[i].filter(|z| brush.mins[2] < z - 0.25 && brush.maxs[2] >= z - 0.25) else {
                    continue;
                };
                budget = budget.checked_sub(1).ok_or("raster budget exceeded")?;
                if brush.column(g.xy(i)).is_some_and(|[low, high]| low < z - 0.25 && high >= z - 0.25) {
                    solid[i] = true
                }
            }
        }
    }
    // Solid seen from above: rock where there is no floor below the overhang either.
    let mut below = vec![false; g.len()];
    let mut bank = vec![false; g.len()];
    // Any ground above the sheet. Where no floor lies below it, the sheet runs on inside a hill.
    let mut buried = vec![false; g.len()];
    for s in collision {
        if s.wall {
            continue;
        }
        g.raster(s.triangle, &mut budget, |i, w| {
            let c = &mut cells[i];
            let z = interp(s.triangle, w);
            if !c.wet {
                // Curved ground has no brush: a slope just above the water hides it as well.
                bank[i] |= level[i].is_some_and(|l| (l - 0.25..l + 64.0).contains(&z));
                return;
            }
            if z < c.level - 0.25 {
                c.bed = c.bed.max(z)
            } else if s.solid_bottom_z.is_some_and(|b| b < c.level - 0.25) {
                below[i] = true
            } else {
                buried[i] = true
            }
        })?
    }
    for i in 0..cells.len() {
        if cells[i].wet {
            let c = &cells[i];
            if !c.bed.is_finite() || c.level - c.bed > 512.0 {
                // The sheet runs on under the ground, or out of the map behind a wall.
                let [x, y] = g.xy(i);
                solid[i] |= below[i] || buried[i]
                    || visibility.is_some_and(|vis| vis.cluster_at([x, y, c.level + 1.0]).is_none());
            }
            cells[i].covered = true
        } else if let Some(l) = level[i].filter(|_| solid[i] || bank[i]) {
            // One cell on into the bank: the sheet's own edge falls between cells.
            cells[i].level = l;
            cells[i].covered = true
        }
    }
    // Rocks and banks standing out of the water are dry walls of the channel,
    // not holes in its bed. The authored sheet runs through them, so it alone
    // describes the shape of the river; water moves only through `open`.
    let mut missing = 0;
    let mut rocks = 0;
    let mut wet = vec![false; cells.len()];
    for (i, c) in cells.iter_mut().enumerate() {
        if !c.wet {
            continue;
        }
        if solid[i] {
            wet[i] = true;
            c.wet = false;
            rocks += 1
        } else if !c.bed.is_finite() || c.level - c.bed > 512.0 {
            c.wet = false;
            missing += 1
        } else {
            wet[i] = true
        }
    }
    if missing * 100 > authored * 5 {
        return Err(format!("no floor under {missing} of {authored} water cells"));
    }
    // Pools cut off by rocks keep their still water.
    let open = largest_component(&g, &cells.iter().map(|c| c.wet).collect::<Vec<_>>());
    let open_cells = open.iter().filter(|&&v| v).count();
    let afloat = cells.iter().filter(|c| c.wet).count();
    if open_cells * 20 < authored {
        return Err(format!("nearly all of it is buried: {open_cells} of {authored} cells are open"));
    }
    if open_cells < 24 || open_cells * 2 < if body.wide { afloat } else { authored } {
        return Err(format!("solid ground blocks the channel: {open_cells} of {authored} cells connect"));
    }
    if open_cells as f32 * g.dx * g.dx > MAX_OPEN_AREA {
        return Err("open sea, not a river".into());
    }
    let falls: Vec<&Face> = all.iter().flat_map(|b| &b.faces).filter(|f| f.falls()).collect();
    let wide = || wide_ends(&g, &cells, &open, body.steered(mode), &falls);
    let mut terminals = if body.wide {
        // Paint that turns with the water shows a bend: follow the shape of the real water.
        wide().or_else(|error| {
            channel_ends(&g, &cells, &without_islands(&g, &open), &open, &ocean, ocean_level, &falls).map_err(|_| error)
        })?
    } else {
        // A channel whose line has no two clear ends may still show where it flows.
        channel_ends(&g, &cells, &wet, &open, &ocean, ocean_level, &falls)
            .or_else(|error| if body.steered(mode) { wide().map_err(|_| error) } else { Err(error) })?
    };
    let drop = body.max[2] - body.min[2];
    let from: Vec<usize> =
        terminals.iter().filter(|e| e.role < 0).flat_map(|e| e.lanes.iter().copied()).collect();
    let steps = distances(&g, &open, &from);
    let length = steps.iter().copied().filter(|&d| d != u32::MAX).max().unwrap_or(0) as usize;
    if open_cells < length * MIN_WIDTH {
        return Err(format!("too narrow to simulate: {:.0} units", open_cells as f32 / length as f32 * g.dx));
    }
    let slope = drop / (body.max[0] - body.min[0]).hypot(body.max[1] - body.min[1]).max(1.0);
    // A deep chute at the source would flood the gentle river below it.
    let mean_level = |near: std::ops::RangeInclusive<u32>| {
        let (sum, n) = steps.iter().zip(&cells).filter(|(d, _)| near.contains(d))
            .fold((0.0, 0.0f32), |(sum, n), (_, c)| (sum + c.level, n + 1.0));
        sum / n.max(1.0)
    };
    let chute = length >= 24 && mean_level(0..=2) - mean_level(15..=17) > 15.0 * g.dx * STEEP * 2.0;
    let steep = slope > STEEP || chute;
    if steep {
        lay_steep_stream(&g, &mut cells, &open, &mut terminals, slope, ocean_level)?;
    }
    debug.dx = dx;
    debug.terminals = terminals.iter().filter(|e| e.role != 0).map(|e| {
        let points: Vec<_> = e.lanes.iter().map(|&i| {
            let p = g.xy(i);
            [p[0], p[1], cells[i].level]
        }).collect();
        let mean: [f32; 3] =
            std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f32>() / points.len() as f32);
        Terminal { source: e.role < 0, reason: e.reason, position: mean, cells: points }
    }).collect();
    debug.flow = (0..cells.len()).filter(|&i| {
        cells[i].wet && i % g.dims[0] as usize % 6 == 3 && i / g.dims[0] as usize % 6 == 3
    }).map(|i| {
        let p = g.xy(i);
        ([p[0], p[1], cells[i].level], cells[i].velocity)
    }).collect();
    for e in &terminals {
        if e.role == 0 {
            continue;
        }
        for &i in &e.lanes {
            let c = &mut cells[i];
            if !c.wet {
                continue;
            }
            let depth = c.level - c.bed;
            let speed = e.speed.clamp(16.0, 128.0);
            c.exchange = -(e.role as f32) * (depth * speed / (dx * 2.0)).clamp(0.5, 64.0);
            // A small step is enough to move deep water; a share of it would be a wall.
            c.target = if e.role < 0 {
                c.level + (depth * 0.05).min(MAX_LIFT)
            } else {
                (c.level - (depth * 0.10).min(MAX_LIFT * 2.0)).min(e.head).max(c.bed)
            };
        }
    }
    let bold = mode != super::CONSERVATIVE;
    let blocker = if missing * 100 > authored && !bold {
        Some("part of the water has no floor")
    } else if terminals.iter().any(|e| !e.known) && !bold {
        Some("a drain is only a guess")
    } else if body.faces.iter().any(|f| !f.complete) {
        Some("some of its faces are not water sheets")
    } else {
        None
    };
    let replace = blocker.is_none();
    debug.plan = Some(id);
    debug.reason = blocker.map_or_else(String::new, |why| format!("preview only, {why}"));
    if replace {
        debug.outcome = Outcome::River
    }
    eprintln!("[RIVER PROMOTION] plan id={id} grid={:?} dx={dx} wet={} rocks={rocks} missing={missing} replace={replace}",g.dims,authored-missing-rocks);
    Ok(Plan {
        id,
        corner: g.corner,
        dx,
        dims: g.dims,
        cells,
        surfaces: body
            .faces
            .iter()
            .map(|f| (f.surface, f.model, f.shader))
            .collect(),
        replace,
        level: drop < g.dx,
        steep,
        world_ranges: Vec::new(),
        inline_ranges: Vec::new(),
        source_water: None,
        flow: None,
    })
}

pub(in crate::scene) fn build(
    bsp: &jka_assets::bsp::Bsp,
    bodies: &[Body],
    debug: &mut [BodyDebug],
    mode: u8,
) -> Vec<Plan> {
    if !bodies.iter().any(|b| b.candidate) {
        return Vec::new();
    }
    let collision = match jka_assets::bsp::river::collision_surfaces(bsp) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[RIVER PROMOTION] collision unavailable: {e}");
            for (_, d) in bodies.iter().zip(debug).filter(|(b, _)| b.candidate) {
                d.reason = format!("no collision: {e}")
            }
            return Vec::new();
        }
    };
    let brushes = match jka_assets::bsp::river::solid_brushes(bsp, 0) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("[RIVER PROMOTION] solid brushes unavailable: {e}");
            for (_, d) in bodies.iter().zip(debug).filter(|(b, _)| b.candidate) {
                d.reason = format!("no collision: {e}")
            }
            return Vec::new();
        }
    };
    let mut plans = Vec::new();
    let mut total = 0;
    let map = Map { bodies, collision: &collision, brushes: &brushes, visibility: bsp.visibility.as_ref(), mode };
    // Clear channels first, so aggressive never drops what conservative takes. Then
    // water sounds and effects mark the rivers players come to see; then the largest.
    let mut order: Vec<_> = bodies.iter().enumerate().filter(|(_, b)| b.candidate).collect();
    order.sort_by(|(_, a), (_, b)| a.wide.cmp(&b.wide).then(b.evidence.min(3).cmp(&a.evidence.min(3))).then(b.area.total_cmp(&a.area)));
    for (i, b) in order {
        if plans.len() == MAX_PLANS {
            debug[i].reason = format!("only {MAX_PLANS} rivers are promoted on one map");
            continue;
        }
        match reconstruct(b, &map, ID_BIT | i as u64, &mut debug[i]) {
            Ok(p) if total + p.cells.len() <= MAX_CELLS * 2 => {
                total += p.cells.len();
                plans.push(p)
            }
            Ok(_) => {
                eprintln!("[RIVER PROMOTION] total cell budget exceeded");
                debug[i].outcome = Outcome::Rejected;
                debug[i].reason = "the map's rivers are too large together".to_owned()
            }
            Err(e) => {
                eprintln!("[RIVER PROMOTION] body={i} retained: {e}");
                debug[i].reason = e
            }
        }
    }
    plans
}
