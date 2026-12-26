//! Adaptive vertical precipitation cover. The base R/G channels stay readable
//! by particles, grass and fog. Only mixed cells consume mip 1, with a hard
//! budget of the previous shelter mip. Identical height tiles share storage.
use super::{rasterize_brush, Grid, WeatherOcclusionSource, WEATHER_NO_SURFACE_HEIGHT};
use crate::renderer::static_ao::adaptive_density::{storage_level, EDGE_FINE_GRID};
use rayon::prelude::*;
use std::{collections::HashMap, ops::Range};

const N: usize = EDGE_FINE_GRID as usize;
/// Rows one job refines. Jobs only read the source and the field.
const BAND_ROWS: usize = 8;
/// Bands refined before their tiles are stored, which bounds the waiting tiles.
const BANDS_AT_ONCE: usize = 32;

#[derive(Default)]
struct Cell {
    solid: Option<f32>,
    brushes: Vec<usize>,
    triangles: Vec<usize>,
}

/// Quads of the refined cells. Identical cells share theirs.
/// A source primitive (brushes first, then triangles) and the texels it may touch.
struct Footprint {
    id: usize,
    xs: Range<usize>,
    zs: Range<usize>,
}

/// A texel whose heights differ from its base cover.
struct MixedTexel {
    texel: usize,
    level: usize,
    edge: bool,
    /// Bits of the heights, four per quad.
    key: Vec<u32>,
}

#[derive(Default)]
struct Pages {
    quads: Vec<[f32; 4]>,
    directory: HashMap<Vec<u32>, usize>,
}

impl Pages {
    fn insert(&mut self, key: &[u32], capacity: usize) -> Option<usize> {
        if let Some(&offset) = self.directory.get(key) {
            return Some(offset);
        }
        if self.quads.len() + key.len() / 4 > capacity {
            return None;
        }
        let offset = self.quads.len();
        self.quads.extend(
            key.chunks_exact(4)
                .map(|q| std::array::from_fn(|k| f32::from_bits(q[k]))),
        );
        self.directory.insert(key.to_vec(), offset);
        Some(offset)
    }
}

/// Whether the cover drops off inside the cell. A slope only climbs, and its cells
/// can number far more than the budget holds.
fn has_edge(heights: &[f32; N * N], step: f32) -> bool {
    let drop = (4.0 * step).max(8.0);
    (0..N * N).any(|i| {
        (i % N + 1 < N && (heights[i] - heights[i + 1]).abs() > drop)
            || (i / N + 1 < N && (heights[i] - heights[i + N]).abs() > drop)
    })
}

/// Negative B identifies a page. All codes and the two UNORM12
/// puddle scores in A are exactly representable f32 integers.
fn point_to_page(texel: &mut [f32; 4], offset: usize, level: usize) {
    let score = |v: f32| (v.clamp(0., 1.) * 4095.).round();
    texel[3] = score(texel[2]) + 4096. * score(texel[3]);
    texel[2] = -((offset * 4 + level + 1) as f32);
}

/// Geometry bins are built one row at a time. Visiting projected bounds also
/// catches thin ledges that miss every coarse sample. Fully covering axial
/// brushes need just one height, even across a map-sized floor. Edges take the budget
/// first and slopes what is left: in map order, the steep rock of mp/duel5 used it all
/// up and left nearly every ledge and walkway with a shelter line in 8-unit blocks.
pub(in crate::weather) fn build_cover_detail(
    source: &WeatherOcclusionSource,
    field: &mut [[f32; 4]],
) -> Vec<[f32; 4]> {
    let Some(grid) = Grid::for_source(source) else {
        return Vec::new();
    };
    let capacity = (grid.width / 2) * (grid.height / 2);
    let mut pages = Pages::default();
    let mut slopes = Pages::default();
    // Texel, level, and the place and length of its quads in `slopes`.
    let mut slope_cells = Vec::<(usize, usize, usize, usize)>::new();
    let footprints = footprints(&grid, source);
    let bands: Vec<Range<usize>> = (0..grid.height)
        .step_by(BAND_ROWS)
        .map(|start| start..(start + BAND_ROWS).min(grid.height))
        .collect();
    for bands in bands.chunks(BANDS_AT_ONCE) {
        let refined: Vec<Vec<MixedTexel>> = bands
            .par_iter()
            .map(|rows| refine_rows(&grid, source, &footprints, field, rows.clone()))
            .collect();
        // Tiles are stored in texel order, so the pages do not depend on the threads.
        for MixedTexel { texel, level, edge, key } in refined.into_iter().flatten() {
            if edge {
                if let Some(offset) = pages.insert(&key, capacity) {
                    point_to_page(&mut field[texel], offset, level);
                }
            } else if let Some(offset) = slopes.insert(&key, capacity) {
                slope_cells.push((texel, level, offset, key.len() / 4));
            }
        }
    }
    let mut key = Vec::with_capacity(N * N);
    for (texel, level, offset, len) in slope_cells {
        key.clear();
        key.extend(slopes.quads[offset..offset + len].iter().flatten().map(|h| h.to_bits()));
        if let Some(offset) = pages.insert(&key, capacity) {
            point_to_page(&mut field[texel], offset, level);
        }
    }
    let mut pages = pages.quads;
    // Only the final row needs padding for a single rectangular GPU upload.
    if !pages.is_empty() {
        let stride = grid.width / 2;
        pages.resize(pages.len().div_ceil(stride) * stride, [0.0; 4]);
    }
    pages
}

fn footprints(grid: &Grid, source: &WeatherOcclusionSource) -> Vec<Footprint> {
    let footprint = |id: usize, x: [f32; 2], z: [f32; 2]| {
        let xs = grid.span(0, x[0], x[1]);
        let zs = grid.span(1, z[0], z[1]);
        (!xs.is_empty() && !zs.is_empty()).then_some(Footprint { id, xs, zs })
    };
    let brushes = source.brushes.iter().enumerate().filter_map(|(i, b)| {
        footprint(i, [b.mins_xy[0], b.maxs_xy[0]], [-b.maxs_xy[1], -b.mins_xy[1]])
    });
    let triangles = source.triangles.iter().enumerate().filter_map(|(i, t)| {
        let bounds = |v: [f32; 3]| [v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2])];
        footprint(
            source.brushes.len() + i,
            bounds(t.positions.map(|p| p[0])),
            bounds(t.positions.map(|p| -p[1])),
        )
    });
    brushes.chain(triangles).collect()
}

/// Refines the texels of `rows` that a primitive covers only partly or at a slope.
fn refine_rows(
    grid: &Grid,
    source: &WeatherOcclusionSource,
    footprints: &[Footprint],
    field: &[[f32; 4]],
    rows: Range<usize>,
) -> Vec<MixedTexel> {
    let near: Vec<&Footprint> = footprints
        .iter()
        .filter(|f| f.zs.start < rows.end && f.zs.end > rows.start)
        .collect();
    let mut cells: Vec<Cell> = (0..grid.width).map(|_| Cell::default()).collect();
    let mut mixed = Vec::new();
    for z in rows {
        let z0 = grid.min[1] + z as f32 * grid.step[1];
        for &Footprint { id, ref xs, .. } in near.iter().copied().filter(|f| f.zs.contains(&z)) {
            for x in xs.clone() {
                let cell = &mut cells[x];
                if let Some(b) = source.brushes.get(id) {
                    let x0 = grid.min[0] + x as f32 * grid.step[0];
                    if b.sides.len() == 6
                        && b.sides[5].normal == [0., 0., 1.]
                        && x0 >= b.mins_xy[0]
                        && x0 + grid.step[0] <= b.maxs_xy[0]
                        && z0 >= -b.maxs_xy[1]
                        && z0 + grid.step[1] <= -b.mins_xy[1]
                    {
                        cell.solid = Some(
                            cell.solid
                                .unwrap_or(WEATHER_NO_SURFACE_HEIGHT)
                                .max(b.sides[5].distance),
                        );
                    } else {
                        cell.brushes.push(id);
                    }
                } else {
                    cell.triangles.push(id - source.brushes.len());
                }
            }
        }
        for (x, cell) in cells.iter_mut().enumerate() {
            let base = cell.solid.take().unwrap_or(WEATHER_NO_SURFACE_HEIGHT);
            if cell.brushes.is_empty() && cell.triangles.is_empty() {
                continue;
            }
            let fine = Grid {
                min: [grid.min[0] + x as f32 * grid.step[0], z0],
                step: grid.step.map(|s| s / N as f32),
                width: N,
                height: N,
            };
            let mut heights = [base; N * N];
            for i in cell.brushes.drain(..) {
                rasterize_brush(&fine, &source.brushes[i], |j, h, _| {
                    heights[j] = heights[j].max(h)
                });
            }
            for i in cell.triangles.drain(..) {
                fine.rasterize_triangle(&source.triangles[i].positions, |j, h| {
                    heights[j] = heights[j].max(h)
                });
            }
            let texel = grid.offset(x, z);
            // Small changes are already within the slope/self-cover tolerance.
            if heights.iter().all(|h| (h - field[texel][0]).abs() <= 6.0) {
                continue;
            }
            let level = storage_level(|level| {
                let step = N / (2 << level);
                heights.iter().enumerate().all(|(i, h)| {
                    let origin = (i / N / step * N + i % N / step) * step;
                    (h - heights[origin]).abs() <= 0.25
                })
            });
            let step = N / (2 << level);
            let mut key = Vec::with_capacity((N / step) * (N / step));
            // One RGBA load covers a spatial 2x2 quad. The surface filter
            // compares all four heights while particles pick a single lane.
            for row in (0..N).step_by(2 * step) {
                for col in (0..N).step_by(2 * step) {
                    let i = row * N + col;
                    for j in [i, i + step, i + N * step, i + (N + 1) * step] {
                        key.push(heights[j].to_bits());
                    }
                }
            }
            mixed.push(MixedTexel { texel, level, edge: has_edge(&heights, fine.mean_step()), key });
        }
    }
    mixed
}
