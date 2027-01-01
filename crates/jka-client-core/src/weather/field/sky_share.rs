//! How much of the sky the water sees past the roofs over it: soft under platforms and bridges, the higher the softer,
//! and nothing in a closed room. The lakes and Source rivers take their sky light by it (lake.slang
//! `jka_water_sky_admission`).
use super::{water_columns, Grid, SKY_COVER_NONE};
use crate::{scene::WeatherOcclusionSource, weather::rain::WeatherOcclusionInfo};
use rayon::prelude::*;

/// A roof starts this far over the water and ends counting at `REACH` (lake.slang JKA_WATER_COVER_REACH).
const ABOVE: f32 = 8.0;
const REACH: f32 = 2048.0;
/// Water this much higher or lower is another body.
const SAME_LEVEL: f32 = 16.0;
/// Steps to the neighbour each slice of the sky goes through, 22.5 degrees apart (nearly).
const WAYS: [[i32; 2]; 16] = [
    [1, 0], [2, 1], [1, 1], [1, 2], [0, 1], [-1, 2], [-1, 1], [-2, 1],
    [-1, 0], [-2, -1], [-1, -1], [-1, -2], [0, -1], [1, -2], [1, -1], [2, -1],
];

/// The first roof along one way over the water: how far off it starts and ends, and its height.
#[derive(Clone, Copy)]
struct Roof { from: f32, to: f32, height: f32 }

/// Per texel of the weather grid's mip 1: share * known and known, 0..255. Known 0 where no water is drawn, or two
/// bodies lie over each other. Empty without roofs over water.
pub(in crate::weather) fn build_sky_share(source: &WeatherOcclusionSource, cover: &[[f32; 2]]) -> Vec<[u8; 2]> {
    let Some(grid) = Grid::for_source(source) else { return Vec::new() };
    let info = WeatherOcclusionInfo {
        min_xz: source.min_xz,
        inv_extent_xz: [0, 1].map(|i| 1.0 / (source.max_xz[i] - source.min_xz[i])),
        width: grid.width as u32, height: grid.height as u32,
    };
    let water = water_columns(info, &source.water_volumes);
    let (width, height) = (grid.width / 2, grid.height / 2);
    if water.len() != width * height || cover.len() != grid.width * grid.height { return Vec::new(); }
    let level: Vec<f32> = water.iter().map(|w| if w[0] <= w[1] && w[2] > w[3] { w[1] } else { f32::NAN }).collect();
    // The height of the roof over each texel: half of its four cells are under one.
    let roof: Vec<Option<f32>> = level.iter().enumerate().map(|(i, level)| {
        let (x, z) = (i % width * 2, i / width * 2);
        let (mut count, mut lowest) = (0, f32::MAX);
        for [dx, dz] in [[0, 0], [1, 0], [0, 1], [1, 1]] {
            let layers = cover[(z + dz) * grid.width + x + dx];
            let Some(over) = layers.into_iter().filter(|&b| b < SKY_COVER_NONE).map(|b| b - level)
                .find(|over| (ABOVE..REACH).contains(over)) else { continue };
            count += 1;
            lowest = lowest.min(over);
        }
        (count >= 2).then_some(lowest)
    }).collect();
    if roof.iter().all(Option::is_none) { return Vec::new(); }

    let blocked: Vec<Vec<f32>> = WAYS.par_iter().map(|way| blocked(*way, [width, height], grid.step, &level, &roof)).collect();
    let share: Vec<f32> = (0..level.len())
        .map(|i| 1.0 - blocked.iter().map(|way| way[i]).sum::<f32>() / WAYS.len() as f32).collect();

    // Smooth over the slices, and on past the water's edge for the filter.
    (0..level.len()).into_par_iter().map(|i| {
        let (x, z) = (i % width, i / width);
        let (mut sum, mut weight) = (0.0, 0.0);
        for (at_z, wz) in [(z.wrapping_sub(1), 1.0), (z, 2.0), (z + 1, 1.0)] {
            for (at_x, wx) in [(x.wrapping_sub(1), 1.0), (x, 2.0), (x + 1, 1.0)] {
                if at_x >= width || at_z >= height { continue; }
                let at = at_z * width + at_x;
                if level[at].is_nan() || !level[i].is_nan() && (level[at] - level[i]).abs() > SAME_LEVEL { continue; }
                sum += share[at] * wx * wz;
                weight += wx * wz;
            }
        }
        if weight > 0.0 { [(sum / weight * 255.0).round() as u8, 255] } else { [0, 0] }
    }).collect()
}

/// Share of each texel's sky, in the slice along `way`, that the first roof there hides.
fn blocked(way: [i32; 2], [width, height]: [usize; 2], step: [f32; 2], level: &[f32], roof: &[Option<f32>]) -> Vec<f32> {
    // Two cells of the grid a texel.
    let length = ((way[0] as f32 * step[0]).powi(2) + (way[1] as f32 * step[1]).powi(2)).sqrt() * 2.0;
    let mut roofs: Vec<Option<Roof>> = vec![None; level.len()];
    // The texel ahead is always done first.
    let ahead_first = |count: usize, step: i32| -> Vec<usize> { if step > 0 { (0..count).rev().collect() } else { (0..count).collect() } };
    for z in ahead_first(height, way[1]) {
        for x in ahead_first(width, way[0]) {
            let i = z * width + x;
            if level[i].is_nan() { continue; }
            let (ax, az) = (x as i32 + way[0], z as i32 + way[1]);
            let ahead = (ax >= 0 && az >= 0 && ax < width as i32 && az < height as i32)
                .then(|| az as usize * width + ax as usize)
                .filter(|&a| (level[a] - level[i]).abs() <= SAME_LEVEL);
            roofs[i] = match roof[i] {
                // It runs on to where the next water is open. A bank or wall under it lets nothing in.
                Some(height) => Some(Roof { from: 0.0, height, to: match ahead {
                    Some(a) if roof[a].is_some() => roofs[a].map_or(f32::INFINITY, |r| r.to + length),
                    Some(_) => length * 0.5,
                    None => f32::INFINITY,
                } }),
                None => ahead.and_then(|a| roofs[a].map(|r| Roof {
                    from: if roof[a].is_some() { length * 0.5 } else { r.from + length }, to: r.to + length, height: r.height,
                })),
            };
        }
    }
    // Light from all of an even sky, by the cosine: what lies below an elevation is its squared sine.
    roofs.into_iter().map(|roof| roof.map_or(0.0, |Roof { from, to, height }| {
        let below = |distance: f32| if distance.is_finite() { height * height / (height * height + distance * distance) } else { 0.0 };
        below(from) - below(to)
    })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_is_soft_at_its_edge_and_closed_rooms_see_no_sky() {
        let (width, step) = (64, [8.0; 2]);
        let level = vec![0.0; width];
        // Open water, then a roof 64 units up that ends at a wall.
        let roof: Vec<_> = (0..width).map(|x| (x >= 32).then_some(64.0)).collect();
        let side = |way| blocked(way, [width, 1], step, &level, &roof);
        let (toward, away) = (side([1, 0]), side([-1, 0]));
        assert_eq!(toward[32], 1.0);
        assert!(away[32] < 0.05 && away[40] > away[36] && away[63] > 0.9);
        assert!(toward[0] < toward[31] && toward[31] > 0.9);
        let closed = blocked([-1, 0], [width, 1], step, &level, &vec![Some(64.0); width]);
        assert!(closed.iter().all(|&b| b == 1.0));
    }
}
