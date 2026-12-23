//! Heat under weather snow, per block of the weather field (CPU only).
//!
//! One texel per 8x8 block holds `[x, y, z, reach]`: the nearest point (render
//! space) of the hot surface that warms the block most, and how far that
//! surface's heat reaches. A reach of 0 means no heat. Storing the point rather
//! than a distance keeps lamps round and pool edges straight at this pitch.
//! A second layer after the first does the same for the storeys below the top one:
//! seen from a walkway high above, lava is out of reach of the rock beside it.
//! `CpuField::heat` reads both, for the melt mask (`weather/melt.rs`) and wall drifts.
use super::Grid;
use crate::scene::WeatherOcclusionSource;
use crate::weather::rain::WEATHER_NO_SURFACE_HEIGHT;
use glam::Vec3;

pub(in crate::weather) const BLOCK: usize = 8;

/// Empty when nothing on the map is hot.
pub(in crate::weather) fn build_heat(source: &WeatherOcclusionSource, ground: &[[f32; 3]]) -> Vec<[f32; 4]> {
    if source.heat.is_empty() {
        return Vec::new();
    }
    let Some(grid) = Grid::for_source(source) else { return Vec::new() };
    let (w, h) = (grid.width / BLOCK, grid.height / BLOCK);
    let step = grid.step.map(|s| s * BLOCK as f32);
    let mut result = vec![[0.0_f32; 4]; 2 * w * h];
    // Distance over reach of the best source so far.
    let mut best = vec![1.0_f32; 2 * w * h];
    for hot in &source.heat {
        let [a, b, c] = hot.positions.map(|p| Vec3::new(p[0], p[2], -p[1]));
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        // One block further than the reach, so every filter tap of a warm pixel is set.
        let blocks = |axis: usize, lo: f32, hi: f32, count: usize| {
            let first = ((lo - hot.reach - grid.min[axis]) / step[axis]).floor() - 1.0;
            let last = ((hi + hot.reach - grid.min[axis]) / step[axis]).ceil() + 1.0;
            (first.max(0.0) as usize).min(count)..(last.max(0.0) as usize).min(count)
        };
        for z in blocks(1, lo.z, hi.z, h) {
            for x in blocks(0, lo.x, hi.x, w) {
                let cell = grid.offset(x * BLOCK + BLOCK / 2, z * BLOCK + BLOCK / 2);
                for (storey, &y) in ground[cell].iter().enumerate() {
                    let y = if y > WEATHER_NO_SURFACE_HEIGHT + 1.0 { y }
                        else if storey == 0 { 0.5 * (lo.y + hi.y) }
                        else { continue };
                    let centre = Vec3::new(
                        grid.min[0] + (x as f32 + 0.5) * step[0],
                        y,
                        grid.min[1] + (z as f32 + 0.5) * step[1],
                    );
                    let point = closest_point(centre, a, b, c);
                    let distance = point.distance(centre) / (hot.reach + step[0].hypot(step[1]));
                    let block = storey.min(1) * w * h + z * w + x;
                    if distance < best[block] {
                        best[block] = distance;
                        result[block] = [point.x, point.y, point.z, hot.reach];
                    }
                }
            }
        }
    }
    if result.iter().all(|t| t[3] == 0.0) { Vec::new() } else { result }
}

/// Closest point on a triangle (Ericson, Real-Time Collision Detection 5.1.5).
fn closest_point(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac) = (b - a, c - a);
    let ap = p - a;
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 && d1 > d3 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 && d2 > d6 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 && (d4 - d3) + (d5 - d6) > 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let sum = va + vb + vc;
    // Degenerate triangles have no interior.
    if sum.abs() <= f32::EPSILON { a } else { a + ab * (vb / sum) + ac * (vc / sum) }
}
