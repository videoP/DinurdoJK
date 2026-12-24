//! Lowest height at which a surface can have any sky exposure, per 4x4 block of
//! the weather field. Below it `weather_surface_exposure` and `weather_spread`
//! are exactly zero, so the snow and sand ground skips both (`weather_sheltered`
//! in weather_cover.slang).
use super::Field;
use crate::weather::rain::WEATHER_NO_SURFACE_HEIGHT;

/// Cover this far above a surface shelters it fully (`exposure_from_cover`), plus
/// the most that `weather_slope_slack` raises the surface.
const FULL_SHELTER: f32 = 24.0 + 40.0;
/// Keeps the result conservative against rounding.
const MARGIN: f32 = 1.0;

fn lowest_cover(t: [f32; 4], detail: &[[f32; 4]]) -> f32 {
    if t[2] >= 0.0 { return t[0]; }
    let code = (-t[2]) as usize - 1;
    let quads = 1 << (2 * (code & 3));
    let start = code / 4;
    detail[start..start + quads].iter().flatten().copied().fold(t[0], f32::min)
}

/// Mip 3 of the field: each texel holds 2x2 blocks in row order. The last block of
/// an axis also covers what is left of it.
pub(super) fn build(width: usize, height: usize, field: &[[f32; 4]], detail: &[[f32; 4]], spread: &[[f32; 4]]) -> Field {
    let lowest: Vec<f32> = field.iter().map(|&t| lowest_cover(t, detail)).collect();
    let (across, down) = (width / 8, height / 8);
    let (spread_w, spread_h) = (width / 4, height / 4);
    // The texels a block's points filter: its own and one more on each side.
    let texels = |block: usize, blocks: usize, size: usize| {
        let end = if block + 1 == blocks { size } else { 4 * block + 4 };
        ((4 * block).saturating_sub(1), (end + 1).min(size))
    };
    let mut result = vec![[0.0; 4]; across * down];
    for z in 0..2 * down {
        let (z0, z1) = texels(z, 2 * down, height);
        for x in 0..2 * across {
            let (x0, x1) = texels(x, 2 * across, width);
            let cover = (z0..z1).flat_map(|j| &lowest[j * width + x0..j * width + x1])
                .fold(f32::INFINITY, |low, &h| low.min(h));
            let mut level = if cover <= WEATHER_NO_SURFACE_HEIGHT + 1.0 { f32::MIN } else { cover - FULL_SHELTER };
            let (sx0, sx1) = ((x0 / 4).saturating_sub(1), (x1 / 4 + 1).min(spread_w - 1));
            let (sz0, sz1) = ((z0 / 4).saturating_sub(1), (z1 / 4 + 1).min(spread_h - 1));
            for j in sz0..=sz1 {
                for t in &spread[j * spread_w + sx0..=j * spread_w + sx1] {
                    for (floor, bits) in [(t[0], t[1]), (t[2], t[3])] {
                        if let Some(reach) = super::spread::open_reach(bits) { level = level.min(floor - reach); }
                    }
                }
            }
            result[z / 2 * across + x / 2][(z & 1) * 2 + (x & 1)] = level - MARGIN;
        }
    }
    result
}
