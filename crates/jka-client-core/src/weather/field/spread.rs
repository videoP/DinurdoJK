//! Surface accumulation under raised cover. The exact height atlas still
//! controls falling particles. A wider footprint models lateral travel
//! between a high opening and the receiver without projecting a hard stencil.
use super::{smooth_unit, Field, Grid, Layer, LayerStack};
use crate::weather::cpu_field::exposure_from_cover;
use rayon::prelude::*;

fn open_fraction(t: [f32; 4], detail: &[[f32; 4]], y: f32) -> f32 {
    if t[2] >= 0.0 {
        return exposure_from_cover(t[0], y);
    }
    let code = (-t[2]) as usize - 1;
    let quads = 1 << (2 * (code & 3));
    let start = code / 4;
    let mut sum = 0.0;
    for quad in &detail[start..start + quads] {
        for &h in quad {
            sum += exposure_from_cover(h, y);
        }
    }
    sum / (4 * quads) as f32
}

/// Covered floors closer than this in height are one storey (steps, gentle slopes).
const SEPARATION: f32 = 48.0;
/// Clearance at which the shader's blend strength and vertical reach are both full.
const FULL_CLEARANCE: f32 = 40.0;

/// Open fraction and clearance as two 12-bit fields, exact in an f32. Zero is no floor.
fn pack(open: f32, clearance: f32) -> f32 {
    let unit = |v: f32| (v.clamp(0.0, 1.0) * 4095.0).round();
    unit(open) + 4096.0 * unit(clearance / FULL_CLEARANCE)
}

/// The blend of one packed floor at height `y`: (exposure, weight).
/// `weather_spread_floor` in weather_cover.slang and weather_surface.wgsl does the same.
pub(in crate::weather) fn unpack(height: f32, packed: f32, y: f32) -> (f32, f32) {
    let bits = packed as u32;
    let clearance = (bits >> 12) as f32 * (FULL_CLEARANCE / 4095.0);
    // Even a low overhang needs a continuous edge. Leaving much of
    // the column mask in the blend reintroduces its square steps.
    let strength = smooth_unit(clearance, 2.0, 20.0);
    // Restrict the blend vertically under a low lip so its
    // exposed top cannot inherit the shelter of the floor.
    let reach = (clearance * 0.8).clamp(4.0, 32.0);
    let open = (bits & 4095) as f32 / 4095.0;
    (open * (2.0 - open), strength * (1.0 - smooth_unit((height - y).abs(), 0.4 * reach, reach)))
}

/// How far from its height a packed floor adds exposure, `None` where it never does.
pub(super) fn open_reach(packed: f32) -> Option<f32> {
    let bits = packed as u32;
    let clearance = (bits >> 12) as f32 * (FULL_CLEARANCE / 4095.0);
    (bits & 4095 != 0 && clearance > 2.0).then(|| (clearance * 0.8).clamp(4.0, 32.0))
}

// Mip 2 holds two receivers per 4x4 block, (height, packed) each: floors under
// actual air space. A solid extending to the floor has no fall distance. One is
// not enough: the hollow inside a roof slab would hide the ground below it.
pub(super) fn build(
    grid: &Grid,
    layers: &[LayerStack],
    field: &[[f32; 4]],
    detail: &[[f32; 4]],
) -> Field {
    let (w, h) = (grid.width / 4, grid.height / 4);
    let mut result = vec![[0.0; 4]; w * h];
    // Every texel only reads the inputs, so the rows are independent.
    result.par_chunks_mut(w.max(1)).enumerate().for_each(|(z, row)| {
        for (x, texel) in row.iter_mut().enumerate() {
            let (cx, cz) = (4 * x + 2, 4 * z + 2);
            let mut floors: Vec<(f32, Layer)> = Vec::new();
            for j in cz.saturating_sub(4)..(cz + 4).min(grid.height) {
                for i in cx.saturating_sub(4)..(cx + 4).min(grid.width) {
                    let d2 =
                        (i as f32 + 0.5 - cx as f32).powi(2) + (j as f32 + 0.5 - cz as f32).powi(2);
                    for layer in layers[grid.offset(i, j)] {
                        if !layer.is_valid() {
                            break;
                        }
                        if !layer.clearance.is_finite() || layer.clearance <= 6.0 {
                            continue;
                        }
                        match floors.iter_mut().find(|(_, f)| (f.height - layer.height).abs() < SEPARATION) {
                            Some(floor) if d2 < floor.0 => *floor = (d2, layer),
                            Some(_) => {}
                            None => floors.push((d2, layer)),
                        }
                    }
                }
            }
            // Keep the two floors nearest to a shelter line. Elsewhere the
            // filter only repeats the column test.
            let mut kept = [(-1.0, 0.0, 0.0); 2];
            for (_, floor) in floors {
                // A compact radially symmetric filter. Bound the work on tiny
                // maps and keep the support in world units on normal maps.
                // Clearance controls the radius rather than opacity.
                let radius = (42.0 + 0.25 * floor.clearance).min(104.0);
                let reach = grid.step.map(|s| (radius / s).ceil().min(13.0) as usize);
                // The same floor further up or down a slope.
                let rise = (1.0 - floor.upness * floor.upness).max(0.0).sqrt() / floor.upness;
                let mut total = 0.0;
                let mut open = 0.0;
                for j in cz.saturating_sub(reach[1])..(cz + reach[1]).min(grid.height) {
                    let dz = (j as f32 + 0.5 - cz as f32) * grid.step[1];
                    for i in cx.saturating_sub(reach[0])..(cx + reach[0]).min(grid.width) {
                        let dx = (i as f32 + 0.5 - cx as f32) * grid.step[0];
                        let d2 = dx * dx + dz * dz;
                        let k = 1.0 - d2 / (radius * radius);
                        if k <= 0.0 {
                            continue;
                        }
                        let id = grid.offset(i, j);
                        // Ignore other storeys, solid walls and open drops.
                        let away = |l: &Layer| (l.height - floor.height).abs();
                        let Some(layer) = layers[id].iter().min_by(|a, b| away(a).total_cmp(&away(b)))
                            .filter(|l| away(l) < 12.0 + rise * d2.sqrt())
                        else {
                            continue;
                        };
                        if layer.clearance <= 0.0 {
                            continue;
                        }
                        let weight = k * k * k;
                        open += weight * open_fraction(field[id], detail, layer.height);
                        total += weight;
                    }
                }
                if total > 0.0 {
                    let open: f32 = open / total;
                    let entry = (open * (1.0 - open), floor.height, pack(open, floor.clearance));
                    if entry.0 > kept[0].0 {
                        kept = [entry, kept[0]];
                    } else if entry.0 > kept[1].0 {
                        kept[1] = entry;
                    }
                }
            }
            *texel = [kept[0].1, kept[0].2, kept[1].1, kept[1].2];
        }
    });
    result
}
