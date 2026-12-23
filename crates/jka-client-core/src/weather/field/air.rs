//! Air under the rain cover, per texel of the weather field: the gaps between the
//! solid masses of a column. A snowflake the wind carries in through a window or
//! under a roof edge stays in such a gap; the weather field alone cannot tell it
//! from one that fell onto the roof.
use super::{rasterize_blockers, Grid, WeatherOcclusionSource, WEATHER_NO_SURFACE_HEIGHT};

/// Solid masses closer than this are one: no flake drifts between them.
const MERGE_GAP: f32 = 1.0;
/// Gap edges per texel (`[underside, next top]` pairs, highest first).
pub const EDGES: usize = 8;
/// No further gap (the lowest finite half float): everything below is solid.
const NONE: f32 = -65504.0;

/// Half-float texels of a two-layer RGBA16F array, layer by layer: underside of the
/// top mass, top of the mass below it, that one's underside, and so on.
pub(in crate::weather) fn build_air_gaps(source: &WeatherOcclusionSource) -> Vec<[u16; 4]> {
    let Some(grid) = Grid::for_source(source) else { return Vec::new() };
    let texels = grid.width * grid.height;
    // Blockers per texel, in one array: `starts[i]..starts[i + 1]`.
    let mut starts = vec![0_u32; texels + 1];
    rasterize_blockers(&grid, source, |_| true, |offset, _, _| starts[offset + 1] += 1);
    for i in 0..texels { starts[i + 1] += starts[i]; }
    let mut spans = vec![[0.0_f32; 2]; starts[texels] as usize];
    let mut next = starts.clone();
    rasterize_blockers(&grid, source, |_| true, |offset, top, bottom| {
        spans[next[offset] as usize] = [top, bottom];
        next[offset] += 1;
    });
    drop(next);
    let mut out = vec![[0_u16; 4]; texels * 2];
    for i in 0..texels {
        let edges = gap_edges(&mut spans[starts[i] as usize..starts[i + 1] as usize])
            .map(crate::materials::f32_to_f16_bits);
        out[i].copy_from_slice(&edges[..4]);
        out[texels + i].copy_from_slice(&edges[4..]);
    }
    out
}

/// `spans` are the `[top, bottom]` of one column's blockers.
fn gap_edges(spans: &mut [[f32; 2]]) -> [f32; EDGES] {
    spans.sort_unstable_by(|a, b| b[0].total_cmp(&a[0]));
    let mut edges = [NONE; EDGES];
    let mut used = 0;
    let mut bottom = f32::INFINITY;
    for &[top, low] in spans.iter() {
        if top <= WEATHER_NO_SURFACE_HEIGHT + 1.0 { continue; }
        if bottom.is_finite() && top < bottom - MERGE_GAP {
            if used + 2 > EDGES { return edges; }
            edges[used] = bottom.max(NONE);
            edges[used + 1] = top.max(NONE);
            used += 2;
        }
        bottom = bottom.min(low);
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_leaves_a_gap_between_lintel_and_sill() {
        // Roof slab on a lintel, then air, then the sill standing on the ground.
        let edges = gap_edges(&mut [[40.0, 0.0], [128.0, 112.0], [112.0, 96.0], [0.0, -64.0]]);
        assert_eq!(edges[..2], [96.0, 40.0]);
        assert_eq!(edges[2..], [NONE; 6]);
    }

    #[test]
    fn a_wall_leaves_no_gap() {
        assert_eq!(gap_edges(&mut [[128.0, 0.0], [0.0, -64.0]]), [NONE; EDGES]);
    }

    #[test]
    fn storeys_are_listed_from_the_top_until_the_texel_is_full() {
        let mut spans: Vec<[f32; 2]> = (0..7).map(|i| [i as f32 * 100.0 + 8.0, i as f32 * 100.0]).collect();
        assert_eq!(gap_edges(&mut spans), [600.0, 508.0, 500.0, 408.0, 400.0, 308.0, 300.0, 208.0]);
    }
}
