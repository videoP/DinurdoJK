//! Conservative heights for skipping the exposure filter in weather_cover.slang.
//! Each 4x4 block is fully sheltered below the lower bound and open above the upper.
use super::Field;
use crate::weather::rain::WEATHER_NO_SURFACE_HEIGHT;

/// Cover this far above a surface shelters it fully (`exposure_from_cover`), plus
/// the most that `weather_slope_slack` raises the surface.
const FULL_SHELTER: f32 = 24.0 + 40.0;
/// Keeps the result conservative against rounding.
const MARGIN: f32 = 1.0;

fn cover_range(t: [f32; 4], detail: &[[f32; 4]]) -> [f32; 2] {
    if t[2] >= 0.0 { return [t[0]; 2]; }
    let code = (-t[2]) as usize - 1;
    let quads = 1 << (2 * (code & 3));
    let start = code / 4;
    detail[start..start + quads].iter().flatten().fold([t[0]; 2],
        |[lo, hi], &h| [lo.min(h), hi.max(h)])
}

// Two 12-bit heights fit exactly in the existing R32 lane. Round outwards.
// Codes 0 (lower) and 4095 (upper) disable that exit for out-of-range maps.
fn pack_bounds(low: f32, high: f32) -> f32 {
    let lower = (((low - MARGIN) * 0.25).floor() + 2048.0).clamp(0.0, 4095.0);
    let upper = (((high + MARGIN) * 0.25).ceil() + 2048.0).clamp(0.0, 4095.0);
    lower + upper * 4096.0
}

/// Mip 3 of the field: each texel holds 2x2 blocks in row order. The last block of
/// an axis also covers what is left of it.
pub(super) fn build(width: usize, height: usize, field: &[[f32; 4]], detail: &[[f32; 4]], spread: &[[f32; 4]]) -> Field {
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
            let mut cover = f32::INFINITY;
            let mut highest = WEATHER_NO_SURFACE_HEIGHT;
            for j in z0..z1 {
                for &t in &field[j * width + x0..j * width + x1] {
                    let [lo, hi] = cover_range(t, detail);
                    cover = cover.min(lo);
                    highest = highest.max(hi);
                }
            }
            // The kernel sees all taps as open within six units of the highest cover.
            let mut open = highest - 6.0;
            let mut level = if cover <= WEATHER_NO_SURFACE_HEIGHT + 1.0 { f32::MIN } else { cover - FULL_SHELTER };
            let (sx0, sx1) = ((x0 / 4).saturating_sub(1), (x1 / 4 + 1).min(spread_w - 1));
            let (sz0, sz1) = ((z0 / 4).saturating_sub(1), (z1 / 4 + 1).min(spread_h - 1));
            for j in sz0..=sz1 {
                for t in &spread[j * spread_w + sx0..=j * spread_w + sx1] {
                    for (floor, bits) in [(t[0], t[1]), (t[2], t[3])] {
                        if let Some(reach) = super::spread::open_reach(bits) { level = level.min(floor - reach); }
                        // A partially closed spread floor can reduce full exposure.
                        // The shader clamps its vertical reach to 32 units.
                        if bits > 0.0 && (bits as u32 & 4095) != 4095 {
                            open = open.max(floor + 32.0);
                        }
                    }
                }
            }
            result[z / 2 * across + x / 2][(z & 1) * 2 + (x & 1)] = pack_bounds(level, open);
        }
    }
    result
}
