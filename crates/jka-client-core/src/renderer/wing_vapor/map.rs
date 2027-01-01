//! What `wing_vapor` draws of a model: aeronautic's vapor (`field`) over its hardest-loaded wings, asked once and laid
//! down as a map seen from above. JKA's vehicles come as meshes, so their wings are found here first.
use super::air::Air;
use super::field::{self, Ask};
use super::planform::{self, Craft, Outline};
use crate::vehicle_fx::{HullPart, VehicleHull};

/// JKA units in a metre.
const UNITS: f32 = 40.0;
/// Cells of the map along the vehicle and out along a wing, at most.
const CELLS: [usize; 2] = [160, 96];
/// The load (g) at which aeronautic's sheet is at its fullest, and VaporLook's reach.
const FULL_LOAD: f64 = 6.5;
const REACH: f64 = 2.9;
/// A column of the field is read this far apart (m).
const RISE: f64 = 0.04;
/// Under this many times what condenses at the fullest load there is no layer: no turn brings it out.
const LEAST: f64 = 2.0;
const SMOOTHING: usize = 3;
const MOST_STRENGTH: f32 = 0.2 * 1.65;

/// Over a wing, folded to one side: x aft, y up, z out along it, metres.
pub struct WingMap {
    /// The box of all there is, both sides. The map is as long and half as broad.
    pub low: [f32; 3],
    pub high: [f32; 3],
    pub size: [u32; 2],
    /// Where the layer lies, its pressure deficit there over what condenses the moistest air, and how high it reaches (m).
    pub texels: Vec<[f32; 3]>,
}

/// None for a model without flat wings.
pub fn bake(hull: &VehicleHull, scale: f32, mass: f64) -> Option<WingMap> {
    let craft = measure(hull, scale, mass)?;
    let air = Air::day();
    let saturation = air.condensing_deficit();
    let alpha = craft.airframe.field_angle(FULL_LOAD, &air);
    let ask = Ask { alpha, reach: REACH };
    let moment = field::compute(&craft, &ask, &air, saturation)?;
    let (low, high, f) = (moment.low, moment.high, &moment.field);
    let at = |x: f64, y: f64, span: f64| field::wing_deficit(f, &craft, x, y, span) + field::body_deficit(f, &craft, x, y, span);
    let levels = ((high[1] - low[1]) / RISE).ceil() as usize;
    // Where the layer lies over a place, its strength, and its reach: the height of the bell with as much in it.
    let column = |x: f64, span: f64| -> Option<[f64; 3]> {
        let column: Vec<f64> = (0..=levels).map(|i| at(x, low[1] + i as f64 * RISE, span).max(0.0)).collect();
        let peak = column.iter().copied().fold(0.0, f64::max);
        if peak < LEAST * saturation { return None; }
        // It starts all at once on the wing: exactly there.
        let first = column.iter().position(|&d| d >= 0.5 * peak)?;
        let (mut under, mut over) = (low[1] + (first as f64 - 1.0) * RISE, low[1] + first as f64 * RISE);
        for _ in 0..6 {
            let middle = (under + over) / 2.0;
            if at(x, middle, span) >= 0.5 * peak { over = middle } else { under = middle }
        }
        Some([over, peak / saturation, 2.0 * column.iter().sum::<f64>() * RISE / (peak * std::f64::consts::PI.sqrt())])
    };
    // The field's own box is wide of what condenses: a coarse look finds where that is.
    let coarse = ((high[0] - low[0]) / 64.0).max(high[2] / 32.0);
    let mut ends = [f64::INFINITY, f64::NEG_INFINITY];
    for u in 0..((high[0] - low[0]) / coarse).ceil() as usize {
        let x = low[0] + (u as f64 + 0.5) * coarse;
        if (0..(high[2] / coarse).ceil() as usize).any(|v| column(x, (v as f64 + 0.5) * coarse).is_some()) { ends = [ends[0].min(x), ends[1].max(x)]; }
    }
    if ends[0] > ends[1] { return None; }
    let (from, to) = ((ends[0] - coarse).max(low[0]), (ends[1] + coarse).min(high[0]));
    let cell = ((to - from) / CELLS[0] as f64).max(high[2] / CELLS[1] as f64);
    let size = [((to - from) / cell).ceil() as usize + 1, (high[2] / cell).ceil() as usize + 1];
    let mut texels: Vec<Option<[f32; 3]>> = (0..size[0] * size[1])
        .map(|i| column(from + ((i % size[0]) as f64 + 0.5) * cell, ((i / size[0]) as f64 + 0.5) * cell).map(|texel| texel.map(|v| v as f32))).collect();
    let (mut foot, mut head) = (f32::INFINITY, f32::NEG_INFINITY);
    for [base, strength, reach] in texels.iter().flatten() {
        // As strong as a turn (STRENGTH of mod.rs) and the noise (PATCHES of the shader) make it at most.
        (foot, head) = (foot.min(*base), head.max(base + reach * (strength * MOST_STRENGTH).max(1.0).ln().sqrt()));
    }
    // Round what there is the layer goes on as high, with nothing in it: the filter reads across the edge.
    let [width, height] = size;
    while texels.iter().any(Option::is_none) {
        let before = texels.clone();
        let mut spread = false;
        for (i, texel) in texels.iter_mut().enumerate().filter(|(_, texel)| texel.is_none()) {
            let (u, v) = (i % width, i / width);
            let near = [(u > 0).then(|| i - 1), (u + 1 < width).then(|| i + 1), (v > 0).then(|| i - width), (v + 1 < height).then(|| i + width)];
            let (sum, n) = near.into_iter().flatten().filter_map(|j| before[j]).fold(([0.0; 2], 0.0), |(s, n), t| ([s[0] + t[0], s[1] + t[2]], n + 1.0));
            if n > 0.0 { (*texel, spread) = (Some([sum[0] / n, 0.0, sum[1] / n]), true); }
        }
        if !spread { return None; }
    }
    let mut texels: Vec<[f32; 3]> = texels.into_iter().flatten().collect();
    // Without the steps of a column between two parts of the model.
    for _ in 0..SMOOTHING {
        let before = texels.clone();
        for (i, texel) in texels.iter_mut().enumerate() {
            let (u, v) = (i % width, i / width);
            let near = [v * width + u.saturating_sub(1), v * width + (u + 1).min(width - 1), v.saturating_sub(1) * width + u, (v + 1).min(height - 1) * width + u];
            for channel in 1..3 { texel[channel] = 0.5 * before[i][channel] + 0.125 * near.iter().map(|&j| before[j][channel]).sum::<f32>(); }
        }
    }
    let (length, breadth) = ((width as f64 * cell) as f32, (height as f64 * cell) as f32);
    Some(WingMap { low: [from as f32, foot, -breadth], high: [from as f32 + length, head, breadth], size: size.map(|v| v as u32), texels })
}

/// A model's triangles in the vapor's frame (x aft, y up, z to the left, metres), and the outlines of its flat wings.
pub fn measure(hull: &VehicleHull, scale: f32, mass: f64) -> Option<Craft> {
    let place = |p: [f32; 3]| [-p[0], p[2], p[1]].map(|v| f64::from(v * scale / UNITS));
    let mut triangles = Vec::new();
    let (mut outlines, mut side) = (Vec::new(), 0.0f64);
    for part in &hull.parts {
        let own: Vec<[[f64; 3]; 3]> = part.triangles.iter().map(|t| t.map(|i| place(part.vertices[i as usize]))).collect();
        let (low, high) = (place([part.maxs[0], part.mins[1], part.mins[2]]), place([part.mins[0], part.maxs[1], part.maxs[2]]));
        if low[2] < 0.0 && high[2] > 0.0 { side = side.max(high[2].min(-low[2])); }
        wing_outlines(part, &own, low, high, &mut outlines);
        triangles.extend(own);
    }
    if outlines.is_empty() { return None; }
    planform::measure_craft(triangles, &outlines, side, mass)
}

/// JKA's wings come with their guns and engines in one piece: seen from above, only rows that run on across a good part
/// of the span are wing, a barrel's are not. Of an X-wing's two on a side, the upper. A part that stands upright, as a
/// TIE's panels do, is a fin and no wing.
fn wing_outlines(part: &HullPart, triangles: &[[[f64; 3]; 3]], low: [f64; 3], high: [f64; 3], out: &mut Vec<Outline>) {
    if part.triangles.is_empty() || (low[2] < -0.05 && high[2] > 0.05) { return; }
    let size: [f64; 3] = std::array::from_fn(|i| high[i] - low[i]);
    // By how its surfaces lie, not its height: an X-wing's two wings on a side are one part, and spread it stands tall.
    if size[2] < 0.5 { return; }
    let (mut area, mut flat) = (0.0, 0.0);
    for [a, b, c] in triangles.iter().map(|t| t.map(glam::DVec3::from_array)) {
        let normal = (b - a).cross(c - a);
        area += normal.length();
        flat += normal.y.abs();
    }
    if flat < 0.6 * area { return; }
    let cell = (size[2] / 48.0).max(0.04);
    let (width, height) = ((size[0] / cell).ceil() as usize + 1, (size[2] / cell).ceil() as usize + 1);
    // The top, and the next surface under it.
    let mut cells = vec![[f64::NEG_INFINITY; 2]; width * height];
    for t in triangles {
        planform::raster(*t, [low[0], low[2]], cell, width, height, |i, y| {
            let [top, next] = cells[i];
            if y > top + 0.01 { cells[i] = [y, top]; } else if y < top - 0.01 && y > next { cells[i][1] = y; }
        });
    }
    let held = |i: usize| cells[i][0].is_finite();
    let mut keep = vec![false; cells.len()];
    let least = (0.35 * size[2] / cell) as usize;
    for u in 0..width {
        let mut from = 0;
        for v in 0..=height {
            if v < height && held(v * width + u) { continue; }
            if v - from >= least.max(3) { for v in from..v { keep[v * width + u] = true; } }
            from = v + 1;
        }
    }
    // A chord for each column out along the span, joined to the next.
    let chords: Vec<Option<([f64; 2], f64, f64)>> = (0..height).map(|v| {
        let row = v * width;
        let kept: Vec<usize> = (0..width).filter(|&u| keep[row + u]).collect();
        let (first, last) = (*kept.first()?, *kept.last()?);
        let top = planform::median(kept.iter().map(|&u| cells[row + u][0]).collect());
        let thick = planform::median(kept.iter().map(|&u| (cells[row + u][0] - cells[row + u][1]).min(1.0)).collect()).clamp(0.02, 0.4);
        Some(([low[0] + first as f64 * cell, low[0] + (last + 1) as f64 * cell], top - thick / 2.0, thick))
    }).collect();
    let z = |v: usize, last: bool| low[2] + (v as f64 + if last { 1.0 } else { 0.5 }) * cell;
    for v in 0..height {
        let Some((x, y, thickness)) = chords[v] else { continue };
        let (next, end) = match chords.get(v + 1).copied().flatten() { Some(next) => (next, z(v + 1, false)), None => ((x, y, thickness), z(v, true).min(high[2])) };
        out.push(Outline { thickness, corners: vec![[x[0], y, z(v, false)], [next.0[0], next.1, end], [next.0[1], next.1, end], [x[1], y, z(v, false)]] });
    }
}

impl WingMap {
    /// The map at half the size each time, down to a texel: width, height and texels.
    pub fn levels(&self) -> Vec<([u32; 2], Vec<[f32; 3]>)> {
        let mut levels = vec![(self.size, self.texels.clone())];
        while let Some(([width, height], texels)) = levels.last().filter(|(size, _)| size[0].max(size[1]) > 1) {
            let size = [(width / 2).max(1), (height / 2).max(1)];
            let read = |u: u32, v: u32| texels[(v.min(height - 1) * width + u.min(width - 1)) as usize];
            let half = (0..size[0] * size[1]).map(|i| {
                let (u, v) = (i % size[0] * 2, i / size[0] * 2);
                let four = [read(u, v), read(u + 1, v), read(u, v + 1), read(u + 1, v + 1)];
                std::array::from_fn(|channel| 0.25 * four.iter().map(|texel| texel[channel]).sum::<f32>())
            }).collect();
            levels.push((size, half));
        }
        levels
    }
}
