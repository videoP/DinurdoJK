//! r_lavaPromotion exposure mask: where each promoted lava body is open to the air and how
//! high that air reaches. Built once on the map upload thread (maps with lava only) and
//! shared by the lava mesh (triangles proven inside solid are not tessellated), the
//! LavaSteam volume (density stops at the first ceiling) and the ember vents (clearance).
//!
//! Deliberately a 2.5D height field per body, not a 3D occupancy volume: the steam rises
//! vertically, so the first obstruction above each cell is what bounds it. Bodies come from
//! the shared promoted-water grouping (`build_water_footprints`: exact, coplanar, touching
//! triangles), so stacked pools keep their own planes and grids.
//!
//! Host-side fix, not Fluid Ninja parity: UE places the LavaSteam box by hand over an open
//! pool; here a box follows every authored sheet, including parts under terrain or caps.
use super::LavaFace;
use crate::scene::{jka_position, DrawBatch, DrawClass, GpuVertex};
use jka_assets::bsp::Visibility;
use rayon::prelude::*;

/// Mask cell, map units (about 80 cm). Very large bodies get a coarser cell.
const CELL_UNITS: f32 = 32.0;
const MAX_CELLS_AXIS: f32 = 256.0;
/// Probes start this far above the authored plane, clear of the liquid boundary.
const SAMPLE_LIFT: f32 = 4.0;
/// Vertical step of the BSP leaf march (structural solids, including caulked cap sides).
const LEAF_STEP: f32 = 8.0;
/// Occluder buckets span this many cells per axis.
const BUCKET_CELLS: u32 = 4;
/// Render triangles closer to vertical than this (projected XZ area) cannot cap a cell.
const MIN_PROJECTED_AREA: f32 = 0.25;
/// Cell value when the probe start lies in a solid (or outside-the-map) BSP leaf. Only
/// this value lets the mesh drop lava triangles.
pub(in crate::renderer) const SOLID: f32 = -1.0;
/// Cell value under a low cap (first obstruction below `MIN_OPEN_CEILING`): no steam at
/// all, but the lava under it may still be seen sideways, so its mesh stays.
pub(in crate::renderer) const CAPPED: f32 = -2.0;
/// Air a cell needs above the plane to keep any steam, map units (about 2.4 m). Steam in
/// a slit under a floor or cap (racepack10: a floor 39 units over the lava) can only leak
/// through it and still costs march steps.
const MIN_OPEN_CEILING: f32 = 96.0;
/// LavaSteam box footprint padding: the material's EdgeMaskMult 10 band (5 % per side).
pub(in crate::renderer) const STEAM_PAD: f32 = 1.0 / 0.9;
/// Mirrors the steam WGSL's ceiling fade, map units.
pub(in crate::renderer) const CEILING_FADE: f32 = 16.0;
/// Steam kept below the authored plane, map units (WGSL NINJA_LAVA_STEAM_FLOOR). Below
/// the opaque lava only the WPO troughs (about 12 units) can show it; deeper box steam
/// was visible only from outside the map (noclip in the void) and cost march steps.
pub(in crate::renderer) const STEAM_FLOOR: f32 = 32.0;

/// LavaSteam box top above the authored plane, map units.
pub(in crate::renderer) fn steam_top() -> f32 {
    (jka_ninja::LAVA_STEAM_BOX_CENTRE_ABOVE_PLANE_CM + 0.5 * jka_ninja::LAVA_STEAM_BOX_HEIGHT_CM)
        / crate::ninja_fire_debug::CM_PER_MAP_UNIT
}

/// Cell value of an unobstructed column: past the box top plus the fade.
fn open_ceiling() -> f32 {
    steam_top() + 2.0 * CEILING_FADE
}

/// Renderer XZ rectangle of the steam box over sheet bounds `min`..`max` (renderer space).
pub(in crate::renderer) fn steam_footprint(min: [f32; 3], max: [f32; 3]) -> ([f32; 2], [f32; 2]) {
    let centre = [(min[0] + max[0]) * 0.5, (min[2] + max[2]) * 0.5];
    let unit = 1.0 / crate::ninja_fire_debug::CM_PER_MAP_UNIT;
    let half = [
        ((max[0] - min[0]).max(unit) * STEAM_PAD) * 0.5,
        ((max[2] - min[2]).max(unit) * STEAM_PAD) * 0.5,
    ];
    ([centre[0] - half[0], centre[1] - half[1]], [centre[0] + half[0], centre[1] + half[1]])
}

#[derive(Clone, Copy, Debug)]
pub(in crate::renderer) struct MaskGrid {
    /// Renderer (x, z) of the grid's minimum corner.
    pub(in crate::renderer) origin: [f32; 2],
    pub(in crate::renderer) cell: f32,
    pub(in crate::renderer) dims: [u32; 2],
    /// First cell in `LavaExposure::cells`.
    pub(in crate::renderer) offset: u32,
}

pub(in crate::renderer) struct LavaBody {
    /// Indices into the world's lava faces.
    pub(in crate::renderer) faces: Vec<usize>,
    /// Exact authored footprint and shared ocean broad phase.
    pub(in crate::renderer) footprint: crate::ocean::footprint_index::FootprintIndex,
    /// Authored plane (renderer Y).
    pub(in crate::renderer) plane: f32,
    /// Sheet bounds, renderer space.
    pub(in crate::renderer) min: [f32; 3],
    pub(in crate::renderer) max: [f32; 3],
    pub(in crate::renderer) grid: MaskGrid,
    /// Highest ceiling over the body's open cells, map units above the plane; <= 0: none.
    pub(in crate::renderer) max_ceiling: f32,
    /// Renderer XZ bounds of the open cells (one cell of margin): all the steam there is.
    pub(in crate::renderer) open_min: [f32; 2],
    pub(in crate::renderer) open_max: [f32; 2],
    /// BSP leaves under the ceiling-clipped steam volume; `None`: unknown (always visible).
    pub(in crate::renderer) steam_leaves: Option<Vec<(usize, Option<usize>)>>,
    /// Acid source hue for a level pool's mesh: the first member face with one (zero: none).
    pub(in crate::renderer) hue: [f32; 3],
}

#[derive(Default)]
pub(in crate::renderer) struct LavaExposure {
    pub(in crate::renderer) bodies: Vec<LavaBody>,
    /// Row-major (x fastest) per body: ceiling above the plane in map units, or `SOLID`.
    pub(in crate::renderer) cells: Vec<f32>,
    /// Body index per world lava face.
    pub(in crate::renderer) body_of_face: Vec<u32>,
}

impl LavaExposure {
    /// Haze uses the steam ceiling grid, intersected with the actual lava
    /// triangles. Steam's padded box alone also covers non-lava holes/land.
    /// Conservative cell coverage preserves narrow pools; built only when the
    /// haze GPU mask is created, not per frame. The steam mask is unchanged.
    pub(in crate::renderer) fn haze_cells(&self, faces: &[LavaFace]) -> Vec<f32> {
        use jka_assets::bsp::bathymetry::triangle_intersects_rect;
        let mut cells = vec![SOLID; self.cells.len()];
        for body in &self.bodies {
            let grid = body.grid;
            if body.max_ceiling <= 0.0 { continue; }
            let cell_index = |p: f32, axis: usize| {
                (((p - grid.origin[axis]) / grid.cell).floor() as i32)
                    .clamp(0, grid.dims[axis] as i32 - 1) as u32
            };
            for &face in &body.faces {
                for tri in &faces[face].triangles {
                    let t = tri.map(|p| [p[0], p[2]]);
                    let lo = [0, 1].map(|a| cell_index(t.iter().map(|p| p[a]).fold(f32::INFINITY, f32::min), a));
                    let hi = [0, 1].map(|a| cell_index(t.iter().map(|p| p[a]).fold(f32::NEG_INFINITY, f32::max), a));
                    for z in lo[1]..=hi[1] {
                        for x in lo[0]..=hi[0] {
                            let index = (grid.offset + z * grid.dims[0] + x) as usize;
                            if self.cells[index] <= 0.0 || cells[index] > 0.0 { continue; }
                            let min = [grid.origin[0] + x as f32 * grid.cell, grid.origin[1] + z as f32 * grid.cell];
                            let max = min.map(|p| p + grid.cell);
                            if triangle_intersects_rect(t, min, max) {
                                cells[index] = self.cells[index];
                            }
                        }
                    }
                }
            }
        }
        cells
    }

    /// Strict open test for spawners (the steam's rule): every cell within `radius` of
    /// (x, z) keeps steam (no `SOLID` or `CAPPED` cell) with at least `clearance` of air.
    /// Off the grid is not open.
    pub(in crate::renderer) fn open_around(&self, body: usize, x: f32, z: f32, radius: f32, clearance: f32) -> bool {
        let Some(grid) = self.bodies.get(body).map(|b| b.grid) else { return false; };
        let range = |v: f32, origin: f32| (((v - radius - origin) / grid.cell).floor(), ((v + radius - origin) / grid.cell).floor());
        let (i0, i1) = range(x, grid.origin[0]);
        let (j0, j1) = range(z, grid.origin[1]);
        if i0 < 0.0 || j0 < 0.0 || i1 >= grid.dims[0] as f32 || j1 >= grid.dims[1] as f32 {
            return false;
        }
        (j0 as usize..=j1 as usize).all(|j| (i0 as usize..=i1 as usize).all(|i| {
            self.cells[grid.offset as usize + j * grid.dims[0] as usize + i] >= clearance.max(MIN_OPEN_CEILING)
        }))
    }

    /// True only when every cell within `radius` of (x, z) is proven solid. Cells outside
    /// the grid prove nothing.
    pub(in crate::renderer) fn solid_around(&self, body: usize, x: f32, z: f32, radius: f32) -> bool {
        self.solid_rect(body, [x - radius, z - radius], [x + radius, z + radius])
    }

    /// `solid_around` for a renderer (x, z) rectangle.
    pub(in crate::renderer) fn solid_rect(&self, body: usize, lo: [f32; 2], hi: [f32; 2]) -> bool {
        let Some(grid) = self.bodies.get(body).map(|b| b.grid) else { return false; };
        let range = |axis: usize| (((lo[axis] - grid.origin[axis]) / grid.cell).floor(), ((hi[axis] - grid.origin[axis]) / grid.cell).floor());
        let (i0, i1) = range(0);
        let (j0, j1) = range(1);
        if i0 < 0.0 || j0 < 0.0 || i1 >= grid.dims[0] as f32 || j1 >= grid.dims[1] as f32 {
            return false;
        }
        (j0 as usize..=j1 as usize).all(|j| (i0 as usize..=i1 as usize).all(|i| {
            self.cells[grid.offset as usize + j * grid.dims[0] as usize + i] == SOLID
        }))
    }

    /// Renderer-space bounds where the body's steam can be non-zero: its open cells, from
    /// `STEAM_FLOOR` below the plane to the highest open ceiling. `None` when no cell is open.
    pub(in crate::renderer) fn steam_bounds(&self, body: usize) -> Option<([f32; 3], [f32; 3])> {
        let body = self.bodies.get(body)?;
        (body.max_ceiling > 0.0).then(|| steam_volume(body.open_min, body.open_max, body.plane, body.max_ceiling))
    }
}

fn steam_volume(lo: [f32; 2], hi: [f32; 2], plane: f32, max_ceiling: f32) -> ([f32; 3], [f32; 3]) {
    let top = plane + max_ceiling.min(steam_top());
    ([lo[0], plane - STEAM_FLOOR, lo[1]], [hi[0], top, hi[1]])
}

/// Renderer AABB -> BSP AABB (BSP x, y, z = renderer x, -z, y).
pub(in crate::renderer) fn bsp_bounds(min: [f32; 3], max: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    ([min[0], -max[2], min[1]], [max[0], -min[2], max[1]])
}

/// World surfaces that can cap lava: opaque, depth-writing, undeformed world geometry.
/// Sky, blended and alpha-tested surfaces (grates, foliage), lava itself and inline
/// models (movers, never permanent) do not.
fn occludes(source: &DrawBatch) -> bool {
    let p = &source.pipeline;
    p.class == DrawClass::Opaque && p.depth_write && !source.thermal_lava && !source.acid_slime
        && !p.auto_sprite && !p.auto_sprite2 && !p.deform_move
}

/// Height of triangle `t` above renderer (x, z), when the vertical line meets it.
pub(in crate::renderer) fn vertical_hit(t: &[[f32; 3]; 3], x: f32, z: f32) -> Option<f32> {
    let [a, b, c] = *t;
    let det = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
    if det.abs() < MIN_PROJECTED_AREA {
        return None;
    }
    let (px, pz) = (x - a[0], z - a[2]);
    let u = (px * (c[2] - a[2]) - pz * (c[0] - a[0])) / det;
    let v = ((b[0] - a[0]) * pz - (b[2] - a[2]) * px) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| a[1] + (b[1] - a[1]) * u + (c[1] - a[1]) * v)
}

struct Region {
    faces: Vec<usize>,
    plane: f32,
    min: [f32; 3],
    max: [f32; 3],
    grid: MaskGrid,
}

impl Region {
    /// Whether triangle bounds could cap any cell of this region.
    fn admits(&self, lo: [f32; 3], hi: [f32; 3]) -> bool {
        let far = [self.grid.origin[0] + self.grid.dims[0] as f32 * self.grid.cell,
            self.grid.origin[1] + self.grid.dims[1] as f32 * self.grid.cell];
        hi[0] >= self.grid.origin[0] && lo[0] <= far[0] && hi[2] >= self.grid.origin[1] && lo[2] <= far[1]
            && hi[1] > self.plane + 0.5 && lo[1] <= self.plane + steam_top()
    }
}

/// Builds the mask for `faces` (renderer space) against the static world geometry in
/// `vertices`/`sources` and the BSP leaf tree. Empty for maps without lava.
pub(in crate::renderer) fn build(
    faces: &[LavaFace],
    vertices: &[GpuVertex],
    sources: &[DrawBatch],
    visibility: Option<&Visibility>,
) -> LavaExposure {
    if faces.is_empty() {
        return LavaExposure::default();
    }
    let started = std::time::Instant::now();
    let water_faces: Vec<_> = faces.iter().map(|f| crate::ocean::WaterFace {
        plane: f.max[1],
        minimum: [f.min[0], f.min[2]],
        maximum: [f.max[0], f.max[2]],
        authored_ocean: None,
        material: 0,
    }).collect();
    let triangles: Vec<Vec<[[f32; 2]; 3]>> = faces.iter()
        .map(|f| f.triangles.iter().map(|t| t.map(|p| [p[0], p[2]])).collect())
        .collect();
    let footprints = crate::ocean::build_water_footprints(&water_faces, &triangles, crate::ocean::WATER_FOOTPRINT_TILE_SIZE);

    let mut regions = Vec::with_capacity(footprints.len());
    let mut offset = 0u32;
    for footprint in &footprints {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &face in &footprint.members {
            for axis in 0..3 {
                min[axis] = min[axis].min(faces[face].min[axis]);
                max[axis] = max[axis].max(faces[face].max[axis]);
            }
        }
        let (lo, hi) = steam_footprint(min, max);
        let cell = CELL_UNITS.max((hi[0] - lo[0]).max(hi[1] - lo[1]) / MAX_CELLS_AXIS);
        let dims = [0, 1].map(|axis| ((hi[axis] - lo[axis]) / cell).ceil().max(1.0) as u32);
        regions.push(Region {
            faces: footprint.members.clone(),
            plane: footprint.plane,
            min,
            max,
            grid: MaskGrid { origin: lo, cell, dims, offset },
        });
        offset += dims[0] * dims[1];
    }

    // One pass over the world: keep the triangles that could cap some region.
    let mut seen = std::collections::HashSet::new();
    let mut occluders = Vec::<[[f32; 3]; 3]>::new();
    for source in sources.iter().filter(|s| occludes(s)) {
        if !seen.insert((source.vertices.start, source.vertices.end)) {
            continue;
        }
        let Some(slice) = vertices.get(source.vertices.start as usize..source.vertices.end as usize) else { continue; };
        for t in slice.chunks_exact(3) {
            let t = [t[0].position, t[1].position, t[2].position];
            let lo = std::array::from_fn(|i| t[0][i].min(t[1][i]).min(t[2][i]));
            let hi = std::array::from_fn(|i| t[0][i].max(t[1][i]).max(t[2][i]));
            if regions.iter().any(|r| r.admits(lo, hi)) {
                occluders.push(t);
            }
        }
    }

    let mut cells = vec![0.0f32; offset as usize];
    let mut bodies = Vec::with_capacity(regions.len());
    let (mut open, mut capped, mut solid) = (0usize, 0usize, 0usize);
    for (region, footprint) in regions.into_iter().zip(footprints.iter()) {
        let grid = region.grid;
        let span = grid.cell * BUCKET_CELLS as f32;
        let buckets_dims = grid.dims.map(|d| d.div_ceil(BUCKET_CELLS));
        let mut buckets = vec![Vec::<u32>::new(); (buckets_dims[0] * buckets_dims[1]) as usize];
        let bucket = |v: f32, origin: f32, dim: u32| (((v - origin) / span).floor().max(0.0) as u32).min(dim - 1);
        for (index, t) in occluders.iter().enumerate() {
            let lo: [f32; 3] = std::array::from_fn(|i| t[0][i].min(t[1][i]).min(t[2][i]));
            let hi: [f32; 3] = std::array::from_fn(|i| t[0][i].max(t[1][i]).max(t[2][i]));
            if !region.admits(lo, hi) {
                continue;
            }
            let (i0, i1) = (bucket(lo[0], grid.origin[0], buckets_dims[0]), bucket(hi[0], grid.origin[0], buckets_dims[0]));
            let (j0, j1) = (bucket(lo[2], grid.origin[1], buckets_dims[1]), bucket(hi[2], grid.origin[1], buckets_dims[1]));
            for j in j0..=j1 {
                for i in i0..=i1 {
                    buckets[(j * buckets_dims[0] + i) as usize].push(index as u32);
                }
            }
        }
        let plane = region.plane;
        let top = steam_top();
        let probe = |x: f32, z: f32, nearby: &[u32]| -> f32 {
            let bsp = |height: f32| jka_position([x, plane + height, z]);
            let mut ceiling = open_ceiling();
            if let Some(vis) = visibility {
                // Solid or outside leaf: no air at all.
                if vis.cluster_at(bsp(SAMPLE_LIFT)).is_none() {
                    return SOLID;
                }
                let mut height = SAMPLE_LIFT + LEAF_STEP;
                while height <= top {
                    if vis.cluster_at(bsp(height)).is_none() {
                        ceiling = height - 0.5 * LEAF_STEP;
                        break;
                    }
                    height += LEAF_STEP;
                }
            }
            // Rendered caps (detail brushes, terrain meshes, patches), either facing.
            for &index in nearby {
                if let Some(y) = vertical_hit(&occluders[index as usize], x, z) {
                    let height = y - plane;
                    if height > 0.5 && height < ceiling {
                        ceiling = height;
                    }
                }
            }
            if ceiling < MIN_OPEN_CEILING { CAPPED } else { ceiling }
        };
        let start = grid.offset as usize;
        let count = (grid.dims[0] * grid.dims[1]) as usize;
        cells[start..start + count].par_iter_mut().enumerate().for_each(|(index, value)| {
            let (i, j) = (index as u32 % grid.dims[0], index as u32 / grid.dims[0]);
            let x = grid.origin[0] + (i as f32 + 0.5) * grid.cell;
            let z = grid.origin[1] + (j as f32 + 0.5) * grid.cell;
            let nearby = &buckets[((j / BUCKET_CELLS) * buckets_dims[0] + i / BUCKET_CELLS) as usize];
            *value = probe(x, z, nearby);
        });
        let mut max_ceiling = 0.0f32;
        let mut open_cells = [u32::MAX, u32::MAX, 0u32, 0u32];
        for (index, &value) in cells[start..start + count].iter().enumerate() {
            if value == SOLID { solid += 1; } else if value < 0.0 { capped += 1; } else { open += 1; }
            if value > 0.0 {
                max_ceiling = max_ceiling.max(value);
                let (i, j) = (index as u32 % grid.dims[0], index as u32 / grid.dims[0]);
                open_cells = [open_cells[0].min(i), open_cells[1].min(j), open_cells[2].max(i), open_cells[3].max(j)];
            }
        }
        // One cell of margin for the bilinear ceiling at the open edge.
        let open_min = [0, 1].map(|axis| grid.origin[axis] + open_cells[axis].saturating_sub(1) as f32 * grid.cell);
        let open_max = [0, 1].map(|axis| grid.origin[axis]
            + (open_cells[axis + 2] + 2).min(grid.dims[axis]) as f32 * grid.cell);
        let steam_leaves = visibility.filter(|_| max_ceiling > 0.0).and_then(|vis| {
            let (lo, hi) = steam_volume(open_min, open_max, plane, max_ceiling);
            let (lo, hi) = bsp_bounds(lo, hi);
            vis.box_leaves(lo, hi)
        });
        let hue = region.faces.iter().filter_map(|&f| faces.get(f)).map(|f| f.hue)
            .find(|h| h.iter().any(|&c| c > 0.0)).unwrap_or([0.0; 3]);
        bodies.push(LavaBody {
            hue,
            faces: region.faces,
            footprint: crate::ocean::footprint_index::FootprintIndex::new(footprint),
            plane,
            min: region.min,
            max: region.max,
            grid,
            max_ceiling,
            open_min,
            open_max,
            steam_leaves,
        });
    }
    let mut body_of_face = vec![0u32; faces.len()];
    for (index, body) in bodies.iter().enumerate() {
        for &face in &body.faces {
            body_of_face[face] = index as u32;
        }
    }
    // println: the log facade does not reach latest.log, and this line is how a capped
    // floor that the mask missed shows up (racepack10).
    println!("[NINJA LAVA] exposure: {} bodies, {} cells ({} KiB): {open} open, {capped} capped (< {MIN_OPEN_CEILING} units), \
        {solid} solid; {} occluder triangles, BSP leaves {}, {:.1} ms",
        bodies.len(), cells.len(), cells.len() * 4 / 1024, occluders.len(),
        if visibility.is_some() { "used" } else { "missing" }, started.elapsed().as_secs_f64() * 1000.0);
    for (index, body) in bodies.iter().enumerate().take(12) {
        let cells = &cells[body.grid.offset as usize..(body.grid.offset + body.grid.dims[0] * body.grid.dims[1]) as usize];
        println!("[NINJA LAVA]   body {index}: plane {:.0}, {} faces, grid {}x{} @ {:.1}: {} open / {} capped / {} solid, open xz {:.0?}..{:.0?}",
            body.plane, body.faces.len(), body.grid.dims[0], body.grid.dims[1], body.grid.cell,
            cells.iter().filter(|&&v| v >= 0.0).count(), cells.iter().filter(|&&v| v == CAPPED).count(),
            cells.iter().filter(|&&v| v == SOLID).count(), body.open_min, body.open_max);
    }
    LavaExposure { bodies, cells, body_of_face }
}
