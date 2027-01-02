//! Cold-path hydraulic reconstruction. A failed plan leaves authored water.
use super::debug::{BodyDebug, Outcome, Terminal};
use super::{Body, Face};
use jka_assets::bsp::river::{CollisionSurface, SolidBrush};
use jka_river::river_promotion::{Cell, Mover, Plan, ID_BIT, MAX_CELLS, MAX_PLANS};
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
/// The drains of a falling river can take this much more than its sources pour.
const DRAIN_RESERVE: f32 = 1.5;

/// Water passes below a beam at its surface where at least this much is open, and half of the depth.
const MIN_PASSAGE: f32 = 24.0;
/// A brush model of more brushes is scenery, too costly to test per cell.
const MAX_MOVER_BRUSHES: usize = 64;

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
    let dry: Vec<usize> = (0..wet.len()).filter(|&i| !wet[i]).collect();
    // Steps from each water cell to the bank.
    let bank = distances(g, wet, &dry);
    let mut terminals: Vec<End> = Vec::new();
    let mut assigned = vec![false; cells.len()];
    for end in ends {
        // At a wide blunt end the middle line runs off into one of the corners,
        // over about the channel's half width. The heading comes from behind that.
        let mut line = vec![end];
        let mut straight = None;
        loop {
            let last = *line.last().unwrap();
            if straight.is_none() && line.len() * 4 > (bank[last] as usize).max(3) * 5 {
                straight = Some(line.len() - 1);
            }
            if straight.is_some_and(|k| line.len() > k + (bank[line[k]] as usize).max(8)) {
                break;
            }
            let Some(next) =
                neighbors(g, &sk, last).filter(|i| !line.contains(i)).max_by_key(|&i| bank[i]) else { break };
            line.push(next);
        }
        let tip = g.xy(end);
        let q = g.xy(*line.last().unwrap());
        // A channel too short for that is measured from its very end.
        let straight = straight.filter(|&k| line.len() > k + 4).unwrap_or(0);
        let middle = g.xy(line[straight]);
        let half = bank[line[straight]] as f32;
        let d = [middle[0] - q[0], middle[1] - q[1]];
        let len = d[0].hypot(d[1]);
        if len < g.dx {
            return Err("short terminal spur".into());
        }
        let dir = d.map(|v| v / len);
        let mut edge = line[straight];
        for k in 1..=64 + straight {
            let off = dir.map(|v| (v * k as f32).round() as i32);
            let Some(j) = g.offset(line[straight], off[0], off[1]) else {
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
        let drop = cells[*line.last().unwrap()].level - cells[edge].level;
        let mouth = ocean_level.is_some()
            && (0..ocean.len()).any(|i| {
                ocean[i] && {
                    let p = g.xy(i);
                    [ep, tip].iter().any(|e| (p[0] - e[0]).hypot(p[1] - e[1]) < g.dx * 4.0)
                }
            });
        let waterfall = [(ep, edge), (tip, end)].iter()
            .any(|&(at, i)| close_fall(at, cells[i].level, falls.iter().copied(), g.dx));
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
        // The last cells of the channel, bank to bank, also where its end is
        // slanted or rounded. Flood around the end only, not into other branches.
        let place = |i: usize| {
            let a = g.xy(i);
            let a = [a[0] - middle[0], a[1] - middle[1]];
            (a[0] * dir[0] + a[1] * dir[1], a[1] * dir[0] - a[0] * dir[1])
        };
        let slant = g.dx * (half * 0.5 + 2.5);
        let lowest = place(anchor).0 - slant - g.dx * 2.5;
        let mut near = Vec::new();
        let mut queue = VecDeque::from([anchor]);
        let mut seen = std::collections::BTreeSet::from([anchor]);
        while let Some(i) = queue.pop_front() {
            let (along, across) = place(i);
            if along < lowest || along > lowest + slant * 3.0 || across.abs() > g.dx * (half * 1.5 + 2.0) {
                continue;
            }
            if open[i] {
                near.push((i, along, (across / g.dx).round() as i32));
            }
            for (x, y) in N4 {
                if let Some(j) = g.offset(i, x, y) {
                    if wet[j] && seen.insert(j) {
                        queue.push_back(j)
                    }
                }
            }
        }
        let mut last = std::collections::BTreeMap::new();
        for &(_, along, row) in &near {
            let v = last.entry(row).or_insert(along);
            *v = along.max(*v);
        }
        let mut reach: Vec<f32> = last.values().copied().collect();
        reach.sort_by(f32::total_cmp);
        let typical = reach.get(reach.len() / 2).copied().unwrap_or(0.0);
        // Down a slope, the banks beside the end are not the end any more.
        let (front, top) = (place(anchor).0, cells[anchor].level);
        let lanes: Vec<usize> = near.iter()
            .filter(|(_, along, row)| last[row] > typical - slant && *along > last[row] - g.dx * 3.5)
            .filter(|&&(i, along, _)| (cells[i].level - top).abs() < g.dx * 0.5
                || (-g.dx * 2.5..=g.dx * 1.5).contains(&(along - front)))
            .map(|&(i, ..)| i).collect();
        if lanes.is_empty() {
            return Err("empty terminal".into());
        }
        if lanes.iter().any(|&i| assigned[i]) {
            // Both corners of one blunt end lead to the same strip.
            if terminals.iter().any(|e| e.role == role && lanes.iter().filter(|i| e.lanes.contains(i)).count() * 2 > lanes.len()) {
                continue;
            }
            return Err("overlapping terminal strips".into());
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

/// How far a source lifts the resting water of a cell, and a drain lowers it, before `r_riverPromotionFlow`.
/// A small step is enough to move deep water; a share of it would be a wall.
fn lift(depth: f32) -> f32 {
    (depth * 0.05).min(MAX_LIFT)
}
fn fall(depth: f32) -> f32 {
    (depth * 0.10).min(MAX_LIFT * 2.0)
}

/// How far above (or below) the map's level side sources hold the water, before `r_riverPromotionFlow`; `None` for
/// every other end. A source holds a level. Two at the same level leave the water between them standing, so one that joins
/// on the way is set lower than the source farthest from the drain. Where the map's own water already falls that
/// far between the two, nothing is added.
fn side_source_levels(g: &Raster, cells: &[Cell], open: &[bool], ends: &[End]) -> Vec<Option<f32>> {
    let mut levels = vec![None; ends.len()];
    if ends.iter().filter(|e| e.role < 0).count() < 2 {
        return levels;
    }
    let water: Vec<bool> = cells.iter().zip(open).map(|(c, &o)| o && c.wet).collect();
    let lanes = |e: &End| -> Vec<usize> { e.lanes.iter().copied().filter(|&i| water[i]).collect() };
    let mean = |e: &End, value: fn(&Cell) -> f32| {
        let lanes = lanes(e);
        lanes.iter().map(|&i| value(&cells[i])).sum::<f32>() / lanes.len().max(1) as f32
    };
    let nearest = |field: &[u32], e: &End| {
        lanes(e).iter().map(|&i| field[i]).min().filter(|&d| d != u32::MAX).map(|d| d as f32)
    };
    let drains: Vec<usize> = ends.iter().filter(|e| e.role > 0).flat_map(lanes).collect();
    let down = distances(g, &water, &drains);
    let Some((main, length)) = ends.iter().enumerate().filter(|(_, e)| e.role < 0)
        .filter_map(|(k, e)| Some((k, nearest(&down, e)?))).max_by(|a, b| a.1.total_cmp(&b.1)) else { return levels };
    let from_main = distances(g, &water, &lanes(&ends[main]));
    let drop = ends.iter().filter(|e| e.role > 0).map(|e| mean(e, |c| fall(c.level - c.bed))).fold(0.0, f32::max);
    let (top, push) = (mean(&ends[main], |c| c.level), mean(&ends[main], |c| lift(c.level - c.bed)));
    for (k, e) in ends.iter().enumerate().filter(|&(k, e)| e.role < 0 && k != main) {
        let (Some(rest), Some(between)) = (nearest(&down, e), nearest(&from_main, e)) else { continue };
        // Its way meets the main one after `upper` cells, `shared` cells before the drain; `branch` is its own part.
        let upper = (length + between - rest) * 0.5;
        let branch = ((between + rest - length) * 0.5).max(0.0);
        let shared = (length + rest - between) * 0.5;
        if shared <= 0.0 {
            // It runs to another drain.
            continue;
        }
        // Twice the water below the junction needs about four times the slope.
        let share = ((upper - branch) / (upper + 4.0 * shared)).clamp(0.0, 1.0);
        let authored = (top - mean(e, |c| c.level)).max(0.0);
        let step = ((push + drop) * share - authored / jka_river::river_runtime::PROMOTION_FLOW_DEFAULT).max(0.0);
        levels[k] = Some(push - step);
        eprintln!("[RIVER PROMOTION] side source at {:?}: {between} cells from the main source, {rest} to the drain, map falls {authored:.1}, lowered by {:.1}",
            g.xy(e.lanes[0]), step);
    }
    levels
}

/// The cells of `g` whose middle may lie in `brush`, along one axis.
fn span(g: &Raster, brush: &SolidBrush, k: usize) -> std::ops::Range<u32> {
    let at = |v: f32| (v - g.corner[k]) / g.dx - 0.5;
    let low = at(brush.mins[k]).ceil().max(0.0) as u32;
    let high = at(brush.maxs[k]).floor().min(g.dims[k] as f32 - 1.0);
    low..if high < 0.0 { low } else { high as u32 + 1 }
}

/// Water under blocks that rest on its surface. The map compiler dropped the sheet there, so it looks like a wall,
/// but the map's water volume goes on below. Adds such cells that join the sheet, and returns how many.
fn water_under_blocks(g: &Raster, cells: &mut [Cell], ocean: &[bool], waters: &[SolidBrush], brushes: &[SolidBrush],
    budget: &mut usize) -> Result<usize, String> {
    let (bottom, top) = cells.iter().filter(|c| c.wet)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), c| (a.min(c.level), b.max(c.level)));
    let columns = |list: &[SolidBrush], wanted: &dyn Fn(usize) -> bool, budget: &mut usize| {
        let mut out: std::collections::BTreeMap<usize, Vec<[f32; 2]>> = Default::default();
        for brush in list.iter().filter(|b| b.maxs[2] >= bottom - 1.0 && b.mins[2] <= top + 1.0) {
            for y in span(g, brush, 1) {
                for x in span(g, brush, 0) {
                    let i = (y * g.dims[0] + x) as usize;
                    if !wanted(i) { continue }
                    *budget = budget.checked_sub(1).ok_or("raster budget exceeded")?;
                    if let Some(column) = brush.column(g.xy(i)) { out.entry(i).or_default().push(column) }
                }
            }
        }
        Ok::<_, String>(out)
    };
    let water = columns(waters, &|i| !cells[i].wet && !ocean[i], budget)?;
    if water.is_empty() { return Ok(0) }
    let rock = columns(brushes, &|i| water.contains_key(&i), budget)?;
    let sheet = cells.iter().filter(|c| c.wet).count();
    let mut queue: VecDeque<usize> = (0..cells.len()).filter(|&i| cells[i].wet).collect();
    let mut added = Vec::new();
    while let Some(i) = queue.pop_front() {
        let from = cells[i];
        for j in N4.iter().filter_map(|&(x, y)| g.offset(i, x, y)) {
            if cells[j].wet { continue }
            let (Some(water), Some(rock)) = (water.get(&j), rock.get(&j)) else { continue };
            let Some(z) = water.iter().find(|c| (c[1] - from.level).abs() <= 1.0 && c[0] < c[1] - MIN_PASSAGE).map(|c| c[1]) else { continue };
            let blocked = rock.iter().any(|c| c[0] < z - 0.25 && c[1] >= z - 0.25);
            if blocked || !rock.iter().any(|c| (c[0] - z).abs() <= 1.0 && c[1] > z + 1.0) { continue }
            cells[j] = Cell { wet: true, level: z, bed: f32::NEG_INFINITY, velocity: from.velocity, ..Cell::default() };
            added.push(j);
            queue.push_back(j);
        }
    }
    // A building over water, not a block in the river.
    if added.len() * 2 > sheet {
        for i in added { cells[i] = Cell::default() }
        return Ok(0);
    }
    Ok(added.len())
}

/// What the whole map offers to every river on it.
struct Map<'a> {
    bodies: &'a [Body],
    collision: &'a [CollisionSurface],
    brushes: &'a [SolidBrush],
    /// Its water volumes.
    waters: &'a [SolidBrush],
    visibility: Option<&'a jka_assets::bsp::Visibility>,
    mode: u8,
}

fn reconstruct(
    body: &Body,
    map: &Map<'_>,
    id: u64,
    debug: &mut BodyDebug,
) -> Result<Plan, String> {
    let &Map { bodies: all, collision, brushes, waters, visibility, mode } = map;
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
    if cells.iter().filter(|c| c.wet).count() < 24 {
        return Err("too few cells".into());
    }
    let hidden = water_under_blocks(&g, &mut cells, &ocean, waters, brushes, &mut budget)?;
    let authored = cells.iter().filter(|c| c.wet).count();
    // Water level of the sheet's cells and of the cells just around it.
    let level: Vec<Option<f32>> = (0..cells.len()).map(|i| {
        if cells[i].wet { return Some(cells[i].level) }
        N8.iter().filter_map(|&(x, y)| g.offset(i, x, y)).find(|&j| cells[j].wet).map(|j| cells[j].level)
    }).collect();
    let range = |brush: &SolidBrush, k: usize| span(&g, brush, k);
    // Rock is what is solid at the water level itself. An overhang whose
    // underside clears the water there leaves the channel open below it.
    let mut solid = vec![false; g.len()];
    for brush in brushes {
        for y in range(brush, 1) {
            for x in range(brush, 0) {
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
    // Underside of that rock, through every brush it stands on: open water may lie below a beam.
    let mut underside = vec![f32::NAN; g.len()];
    if solid.contains(&true) {
        let mut columns: std::collections::BTreeMap<usize, Vec<[f32; 2]>> = Default::default();
        for brush in brushes {
            for y in range(brush, 1) {
                for x in range(brush, 0) {
                    let i = (y * g.dims[0] + x) as usize;
                    let Some(z) = level[i].filter(|z| solid[i] && cells[i].wet && brush.mins[2] < z - 0.25) else { continue };
                    budget = budget.checked_sub(1).ok_or("raster budget exceeded")?;
                    if let Some(column) = brush.column(g.xy(i)).filter(|c| c[0] < z - 0.25) {
                        columns.entry(i).or_default().push(column);
                    }
                }
            }
        }
        for (i, mut column) in columns {
            // From the top down: what touches the rock above it belongs to it.
            column.sort_by(|a, b| b[1].total_cmp(&a[1]));
            let mut bottom = cells[i].level;
            for [low, high] in column {
                if high >= bottom - 1.0 { bottom = bottom.min(low); }
            }
            underside[i] = bottom;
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
                // Inside the rock there is no floor.
                if !(z > underside[i] - 0.25) { c.bed = c.bed.max(z) }
            } else if s.solid_bottom_z.is_some_and(|b| b < c.level - 0.25) {
                below[i] = true
            } else {
                buried[i] = true
            }
        })?
    }
    let mut passages = 0;
    for i in 0..cells.len() {
        let (c, gap) = (&cells[i], underside[i] - cells[i].bed);
        if !solid[i] || !c.bed.is_finite() || !(gap >= MIN_PASSAGE && gap * 2.0 >= c.level - c.bed) {
            continue;
        }
        // At the lip of a fall the sheet leaves the river: only level water runs on below a beam.
        if !N8.iter().filter_map(|&(x, y)| g.offset(i, x, y).and_then(|j| level[j])).all(|l| (l - c.level).abs() < g.dx * 0.25) {
            continue;
        }
        let [x, y] = g.xy(i);
        // Hollows outside the map are not water.
        if visibility.is_none_or(|vis| vis.cluster_at([x, y, c.bed + gap * 0.5]).is_some()) {
            solid[i] = false;
            passages += 1;
        }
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
        Terminal { source: e.role < 0, reason: e.reason, position: mean, cells: points, push: 0.0 }
    }).collect();
    debug.flow = (0..cells.len()).filter(|&i| {
        cells[i].wet && i % g.dims[0] as usize % 6 == 3 && i / g.dims[0] as usize % 6 == 3
    }).map(|i| {
        let p = g.xy(i);
        ([p[0], p[1], cells[i].level], cells[i].velocity)
    }).collect();
    let side_levels = side_source_levels(&g, &cells, &open, &terminals);
    for (e, side_level) in terminals.iter().zip(side_levels) {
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
            c.target = if e.role < 0 {
                // Never lower than a drain would hold it.
                c.level + side_level.map_or(lift(depth), |side: f32| side.min(lift(depth)).max(-fall(depth)))
            } else {
                (c.level - fall(depth)).min(e.head).max(c.bed)
            };
        }
    }
    // Water runs away from a source above its drain, which then pours all it can: what the drains cannot take
    // fills the lower end like a bath. They never lower the water below their target, so more strength is safe.
    let (inflow, outflow) = cells.iter().filter(|c| c.wet)
        .fold((0.0f32, 0.0f32), |(i, o), c| (i + c.exchange.max(0.0), o - c.exchange.min(0.0)));
    let level = drop < g.dx;
    if !level && outflow > 0.0 && outflow < inflow * DRAIN_RESERVE {
        let gain = inflow * DRAIN_RESERVE / outflow;
        eprintln!("[RIVER PROMOTION] sources pour {inflow:.0}, drains take {outflow:.0}: drains strengthened {gain:.1}x");
        for c in cells.iter_mut().filter(|c| c.wet && c.exchange < 0.0) { c.exchange *= gain }
    }
    for (shown, e) in debug.terminals.iter_mut().zip(terminals.iter().filter(|e| e.role != 0)) {
        let pushes: Vec<f32> = e.lanes.iter().map(|&i| &cells[i]).filter(|c| c.wet).map(|c| c.target - c.level).collect();
        shown.push = pushes.iter().sum::<f32>() / pushes.len().max(1) as f32;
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
    eprintln!("[RIVER PROMOTION] plan id={id} grid={:?} dx={dx} wet={} rocks={rocks} passages={passages} under_blocks={hidden} missing={missing} replace={replace}",g.dims,authored-missing-rocks);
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
        level,
        steep,
        world_ranges: Vec::new(),
        inline_ranges: Vec::new(),
        source_water: None,
        flow: None,
        movers: Default::default(),
    })
}

/// The solid brush models of the map, any of which an entity may move through a river.
fn brush_models(bsp: &jka_assets::bsp::Bsp) -> Vec<Mover> {
    (1..bsp.models.len()).filter_map(|model| {
        let brushes = jka_assets::bsp::river::solid_brushes(bsp, model).ok()?;
        if !(1..=MAX_MOVER_BRUSHES).contains(&brushes.len()) {
            return None;
        }
        let edge = |pick: fn(f32, f32) -> f32, side: fn(&SolidBrush) -> [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|k| brushes.iter().map(|b| side(b)[k]).reduce(pick).unwrap_or(0.0))
        };
        let (low, high) = (edge(f32::min, |b| b.mins), edge(f32::max, |b| b.maxs));
        let half: [f32; 3] = std::array::from_fn(|k| (high[k] - low[k]) * 0.5);
        Some(Mover {
            model: model as u32,
            brushes: brushes.iter().map(|b| b.planes.iter().map(|&([x, y, z], d)| [x, y, z, d]).collect()).collect(),
            center: std::array::from_fn(|k| (high[k] + low[k]) * 0.5),
            radius: half.iter().map(|v| v * v).sum::<f32>().sqrt(),
        })
    }).collect()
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
    // Without them the rivers only miss what blocks hide.
    let waters = jka_assets::bsp::river::water_brushes(bsp).unwrap_or_default();
    let mut plans = Vec::new();
    let mut movers = None;
    let mut total = 0;
    let map = Map { bodies, collision: &collision, brushes: &brushes, waters: &waters, visibility: bsp.visibility.as_ref(), mode };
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
            Ok(mut p) if total + p.cells.len() <= MAX_CELLS * 2 => {
                total += p.cells.len();
                p.movers = std::sync::Arc::clone(movers.get_or_insert_with(|| std::sync::Arc::new(brush_models(bsp))));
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
