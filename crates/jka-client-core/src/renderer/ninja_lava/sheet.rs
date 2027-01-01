//! The lava or slime of a level pool on the water surfaces' mesh (`blue_water_gpu::cdlod`), in map units. The nodes
//! overhang the pool: `lava_edge_fragment` (ninja_lava_sheet.slang) keeps those along its outline to the exact
//! authored triangles. Uneven pools keep the static mesh of `ninja_lava.rs`.
use super::{exposure::{bsp_bounds, LavaBody}, lava_vertex_light, LavaExposure, WPO_MARGIN_UNITS};
use crate::scene::ClassicEntityLightGrid;
use blue_water_gpu::cdlod::{self, Cdlod, CdlodConfig, Hooks, Patch, PatchBuffers};
use glam::{DVec3, DVec4, Vec3};
use jka_assets::bsp::Visibility;
use rayon::prelude::*;
use wgpu::util::DeviceExt;

/// Rows of the morph table (ninja_lava_sheet.slang).
pub(super) const LEVELS: usize = 8;
/// A leaf node, and the least size of a visibility tile.
const LEAF_UNITS: f64 = 384.0;
/// 12-unit cells within 768 units of the eye, twice as coarse at every doubling.
const MESH: CdlodConfig = CdlodConfig { grid_size: 32, leaf_size: LEAF_UNITS, levels: LEVELS, range_factor: 2.0,
    morph_start_ratio: 0.66, max_instances: MAX_NODES, min_y: -WPO_MARGIN_UNITS as f64, max_y: WPO_MARGIN_UNITS as f64,
    pad_xz: 0.0, fixed_root: None };
const MAX_NODES: usize = 1024;
const MAX_TILES_AXIS: f32 = 96.0;
/// Footprint cells the edge test looks its triangles up in.
const CELL_UNITS: f32 = 48.0;
const MAX_CELLS_AXIS: f32 = 256.0;
/// The outline is this much outside the authored one, so two triangles leave no gap between them.
const OUTSET: f32 = 0.03;
/// `sheet_cells` value of a cell the pool fills.
const FULL_CELL: u32 = u32::MAX;
/// Map light lattice: the light grid's own spacing in most maps.
const LIGHT_UNITS: f32 = 64.0;
const MAX_LIGHT_AXIS: f32 = 256.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SheetGpu {
    lod: [[f32; 4]; LEVELS],
    /// Acid source hue, and the pool's height.
    hue_plane: [f32; 4],
    /// Corner xz of the light texture and 1 / its size.
    light: [f32; 4],
    /// Corner xz of the footprint cells and 1 / cell size.
    cells: [f32; 4],
    cell_count: [u32; 4],
}

/// Whether a rectangle touches a marked cell of a grid, in four lookups.
struct Marks {
    origin: [f32; 2],
    cell: f32,
    dims: [usize; 2],
    sums: Vec<u32>,
}
impl Marks {
    fn new(origin: [f32; 2], cell: f32, dims: [usize; 2], marked: impl Fn(usize) -> bool) -> Self {
        let mut marks = Self { origin, cell, dims, sums: vec![0; (dims[0] + 1) * (dims[1] + 1)] };
        marks.fill(marked);
        marks
    }
    fn fill(&mut self, marked: impl Fn(usize) -> bool) {
        let row = self.dims[0] + 1;
        for z in 0..self.dims[1] {
            let mut sum = 0;
            for x in 0..self.dims[0] {
                sum += u32::from(marked(z * self.dims[0] + x));
                self.sums[(z + 1) * row + x + 1] = self.sums[z * row + x + 1] + sum;
            }
        }
    }
    fn any(&self, rect: [f64; 4]) -> bool {
        let at = |v: f64, axis: usize, up: bool| {
            let cells = (v - f64::from(self.origin[axis])) / f64::from(self.cell);
            (if up { cells.ceil() } else { cells.floor() }).clamp(0.0, self.dims[axis] as f64) as usize
        };
        let (x0, z0, x1, z1) = (at(rect[0], 0, false), at(rect[1], 1, false), at(rect[2], 0, true), at(rect[3], 1, true));
        let sum = |x: usize, z: usize| self.sums[z * (self.dims[0] + 1) + x];
        x0 < x1 && z0 < z1 && sum(x1, z1) + sum(x0, z0) > sum(x0, z1) + sum(x1, z0)
    }
}

/// What a tile's visibility was worked out for: whether there is PVS data, the eye's cluster and the closed areas.
type ViewKey = (bool, Option<usize>, Option<[u8; 32]>);
type Leaves = Option<Vec<(usize, Option<usize>)>>;

/// The parts of a pool that are not inside solid, with the BSP leaves they touch.
struct Tiles {
    /// Per tile: `None` has nothing to draw.
    leaves: Vec<Option<Leaves>>,
    visible: Marks,
    key: Option<ViewKey>,
}
impl Tiles {
    fn new(body: &LavaBody, index: usize, exposure: &LavaExposure, visibility: Option<&Visibility>) -> Self {
        let (lo, hi) = ([body.min[0], body.min[2]], [body.max[0], body.max[2]]);
        let mut size = LEAF_UNITS as f32;
        while (hi[0] - lo[0]).max(hi[1] - lo[1]) / size > MAX_TILES_AXIS { size *= 2.0; }
        // On the quadtree's own lattice, so a leaf node is one tile.
        let origin = lo.map(|v| (v / size).floor() * size);
        let dims = [0, 1].map(|a| (((hi[a] - origin[a]) / size).ceil() as usize).max(1));
        let leaves: Vec<_> = (0..dims[0] * dims[1]).into_par_iter().map(|tile| {
            let corner = [origin[0] + (tile % dims[0]) as f32 * size, origin[1] + (tile / dims[0]) as f32 * size];
            let min = [0, 1].map(|a| corner[a].max(lo[a]));
            let max = [0, 1].map(|a| (corner[a] + size).min(hi[a]));
            let cell = body.grid.cell;
            if !body.footprint.rect_may_contain(min, max)
                || exposure.solid_rect(index, min.map(|v| v - cell), max.map(|v| v + cell)) { return None; }
            Some(visibility.and_then(|vis| {
                let (lo, hi) = bsp_bounds([min[0], body.plane - WPO_MARGIN_UNITS, min[1]], [max[0], body.plane + WPO_MARGIN_UNITS, max[1]]);
                vis.box_leaves(lo, hi)
            }))
        }).collect();
        let visible = Marks::new(origin, size, dims, |_| false);
        Self { leaves, visible, key: None }
    }
    fn look_from(&mut self, pvs: Option<&Visibility>, cluster: Option<usize>, area_mask: Option<&[u8; 32]>) {
        let key = (pvs.is_some(), cluster, area_mask.copied());
        if self.key == Some(key) { return; }
        self.key = Some(key);
        let leaves = &self.leaves;
        self.visible.fill(|tile| leaves[tile].as_ref().is_some_and(|leaves| match (pvs, leaves) {
            (Some(vis), Some(leaves)) => vis.leaves_visible(cluster, leaves, area_mask),
            _ => true,
        }));
    }
}

/// Area of triangle `t` inside `lo..hi`.
fn area_inside(t: &[[f32; 2]; 3], lo: [f32; 2], hi: [f32; 2]) -> f64 {
    let mut polygon: Vec<[f64; 2]> = t.iter().map(|p| p.map(f64::from)).collect();
    for (axis, bound, side) in [(0, lo[0], 1.0), (1, lo[1], 1.0), (0, hi[0], -1.0), (1, hi[1], -1.0)] {
        let inside = |p: &[f64; 2]| (p[axis] - f64::from(bound)) * side;
        let mut kept = Vec::with_capacity(polygon.len() + 1);
        for (i, p) in polygon.iter().enumerate() {
            let q = &polygon[(i + 1) % polygon.len()];
            let (dp, dq) = (inside(p), inside(q));
            if dp >= 0.0 { kept.push(*p); }
            if (dp < 0.0) != (dq < 0.0) {
                let share = dp / (dp - dq);
                kept.push([p[0] + (q[0] - p[0]) * share, p[1] + (q[1] - p[1]) * share]);
            }
        }
        polygon = kept;
        if polygon.len() < 3 { return 0.0; }
    }
    (0..polygon.len()).map(|i| {
        let (p, q) = (polygon[i], polygon[(i + 1) % polygon.len()]);
        p[0] * q[1] - p[1] * q[0]
    }).sum::<f64>().abs() * 0.5
}

/// A triangle's sides as (normal xz, offset), positive inside and `OUTSET` outside it; `None` without an area.
fn sides(t: &[[f32; 2]; 3]) -> Option<[[f32; 4]; 3]> {
    let p = t.map(|p| glam::DVec2::new(f64::from(p[0]), f64::from(p[1])));
    let turn = (p[1] - p[0]).perp_dot(p[2] - p[0]);
    if turn.abs() < 1e-3 { return None; }
    Some([0, 1, 2].map(|i| {
        let along = (p[(i + 1) % 3] - p[i]).normalize_or_zero() * turn.signum();
        let normal = glam::DVec2::new(-along.y, along.x);
        [normal.x as f32, normal.y as f32, (f64::from(OUTSET) - normal.dot(p[i])) as f32, 0.0]
    }))
}

/// The pool's outline for the edge test: per cell nothing, everything, or the triangles that reach into it.
struct Outline {
    origin: [f32; 2],
    cell: f32,
    dims: [usize; 2],
    cells: Vec<u32>,
    sides: Vec<[f32; 4]>,
}
impl Outline {
    fn new(body: &LavaBody) -> Self {
        // A margin, so no cell at the border is full: a point past it reads the border cell.
        let lo = [body.min[0] - 1.0, body.min[2] - 1.0];
        let size = [body.max[0] + 1.0 - lo[0], body.max[2] + 1.0 - lo[1]];
        let cell = CELL_UNITS.max(size[0].max(size[1]) / MAX_CELLS_AXIS);
        let dims = size.map(|v| ((v / cell).ceil() as usize).max(1));
        let found: Vec<(bool, Vec<[[f32; 4]; 3]>)> = (0..dims[0] * dims[1]).into_par_iter().map(|index| {
            let min = [lo[0] + (index % dims[0]) as f32 * cell, lo[1] + (index / dims[0]) as f32 * cell];
            let max = min.map(|v| v + cell);
            let (mut area, mut triangles) = (0.0, Vec::new());
            body.footprint.visit_triangles(min.map(|v| v - OUTSET), max.map(|v| v + OUTSET), |t| {
                area += area_inside(t, min, max);
                triangles.extend(sides(t));
            });
            // Triangles of two brushes may lie over each other, so the area alone proves nothing.
            let inside = |x: usize, z: usize| {
                let p = [min[0] + cell * x as f32 * 0.25, min[1] + cell * z as f32 * 0.25];
                triangles.iter().any(|t| t.iter().all(|s| s[0] * p[0] + s[1] * p[1] + s[2] >= 0.0))
            };
            let full = area >= f64::from(cell) * f64::from(cell) * 0.9999 && (0..25).all(|i| inside(i % 5, i / 5));
            (full, triangles)
        }).collect();
        let (mut cells, mut all) = (Vec::with_capacity(found.len()), Vec::new());
        for (full, triangles) in found {
            // 8 bits of count, 24 of place.
            if full || triangles.len() > 254 { cells.push(FULL_CELL); continue; }
            cells.push((triangles.len() as u32) << 24 | (all.len() / 3) as u32);
            all.extend(triangles.into_iter().flatten());
        }
        Self { origin: lo, cell, dims, cells, sides: all }
    }
}

/// The map's light over a pool, in three layers: ambient, directed and the direction towards it.
struct Light {
    texels: Vec<u16>,
    dims: [u32; 2],
    corner: [f32; 2],
    spacing: f32,
    /// Mean ambient + directed over the pool.
    mean: [f32; 3],
}
impl Light {
    fn new(body: &LavaBody, grid: Option<&ClassicEntityLightGrid>) -> Self {
        let (lo, hi) = ([body.min[0], body.min[2]], [body.max[0], body.max[2]]);
        let mut spacing = LIGHT_UNITS;
        while (hi[0] - lo[0]).max(hi[1] - lo[1]) / spacing > MAX_LIGHT_AXIS - 2.0 { spacing *= 2.0; }
        let first = lo.map(|v| (v / spacing).floor());
        let dims = [0, 1].map(|a| ((hi[a] / spacing).ceil() - first[a]) as u32 + 1);
        let samples: Vec<_> = (0..dims[0] * dims[1]).into_par_iter().map(|i| {
            let p = [(first[0] + (i % dims[0]) as f32) * spacing, (first[1] + (i / dims[0]) as f32) * spacing];
            (lava_vertex_light(grid, Vec3::new(p[0], body.plane, p[1])), body.footprint.rect_may_contain(p, p))
        }).collect();
        let (mut sum, mut count) = ([0.0f32; 3], 0usize);
        let over_pool = samples.iter().any(|(_, over)| *over);
        for ((ambient, directed, _), _) in samples.iter().filter(|(_, over)| *over || !over_pool) {
            for c in 0..3 { sum[c] += ambient[c] + directed[c]; }
            count += 1;
        }
        let layer = |pick: fn(&([f32; 3], [f32; 3], [f32; 3])) -> [f32; 3]| samples.iter()
            .flat_map(move |(light, _)| { let v = pick(light); [v[0], v[1], v[2], 1.0] }).map(super::f32_to_f16_bits);
        let texels = layer(|l| l.0).chain(layer(|l| l.1)).chain(layer(|l| l.2)).collect();
        Self { texels, dims, corner: first.map(|v| (v - 0.5) * spacing), spacing, mean: sum.map(|v| v / count.max(1) as f32) }
    }
}

/// Group 2 of the sheet pipelines.
pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ninja lava sheet"),
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, buffer(wgpu::BufferBindingType::Uniform)),
            entry(1, wgpu::ShaderStages::VERTEX, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            }),
            entry(2, wgpu::ShaderStages::FRAGMENT, buffer(wgpu::BufferBindingType::Storage { read_only: true })),
            entry(3, wgpu::ShaderStages::FRAGMENT, buffer(wgpu::BufferBindingType::Storage { read_only: true })),
        ],
    })
}

struct Sheet {
    plane: f32,
    min: [f32; 3],
    max: [f32; 3],
    tiles: Tiles,
    /// Footprint cells the pool does not fill: a node over one needs the edge test.
    partial: Marks,
    nodes: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// Nodes inside the pool, and all of this frame's.
    inside: u32,
    count: u32,
}

/// Every level pool of a map.
pub(super) struct Sheets {
    lod: Cdlod,
    patch: PatchBuffers,
    sheets: Vec<Sheet>,
}

/// Whether a body is one level sheet.
pub(super) fn is_level(body: &LavaBody) -> bool { (body.max[1] - body.min[1]).abs() <= 0.001 }

impl Sheets {
    /// `light[body]` gets each level pool's mean light.
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, exposure: &LavaExposure,
        grid: Option<&ClassicEntityLightGrid>, visibility: Option<&Visibility>, light: &mut [[f32; 3]]) -> Self {
        let lod = Cdlod::new(MESH);
        let patch = PatchBuffers::new(device, "Ninja lava patch", &lod);
        let sheets = exposure.bodies.iter().enumerate().filter(|(_, body)| is_level(body)).filter_map(|(index, body)| {
            let lit = Light::new(body, grid);
            light[index] = lit.mean;
            let tiles = Tiles::new(body, index, exposure, visibility);
            tiles.leaves.iter().any(Option::is_some).then(|| Sheet::new(device, queue, layout, &lod, body, tiles, &lit))
        }).collect();
        Self { lod, patch, sheets }
    }

    pub(super) fn is_empty(&self) -> bool { self.sheets.is_empty() }
    pub(super) fn len(&self) -> usize { self.sheets.len() }
    pub(super) fn in_view(&self) -> bool { self.sheets.iter().any(|sheet| sheet.count > 0) }

    /// Selects this view's nodes. Returns how far the farthest reaches from the eye, 0 without any.
    pub(super) fn update(&mut self, queue: &wgpu::Queue, camera: Vec3, view_proj: glam::Mat4, pvs: Option<&Visibility>,
        cluster: Option<usize>, area_mask: Option<&[u8; 32]>) -> f64 {
        let planes = cdlod::frustum_planes(view_proj.to_cols_array_2d());
        let mut farthest = 0.0f64;
        for sheet in &mut self.sheets {
            (sheet.inside, sheet.count) = (0, 0);
            if !super::aabb_intersects_clip_frustum(sheet.min, sheet.max, view_proj) { continue; }
            sheet.tiles.look_from(pvs, cluster, area_mask);
            let plane = f64::from(sheet.plane);
            let eye = DVec3::new(f64::from(camera.x), f64::from(camera.y) - plane, f64::from(camera.z));
            let admit = |rect: [f64; 4]| sheet.tiles.visible.any(rect);
            let hooks = Hooks { admit: Some(&admit), ..Default::default() };
            self.lod.update(eye, planes.map(|p| DVec4::new(p.x, p.y, p.z, p.w + p.y * plane)), hooks);
            self.lod.add_horizon_rings(1, hooks);
            if self.lod.count() == 0 { continue; }
            sheet.inside = self.lod.partition(|rect| {
                farthest = farthest.max(cdlod::farthest(eye, rect));
                !sheet.partial.any(rect)
            });
            sheet.count = self.lod.count() as u32;
            queue.write_buffer(&sheet.nodes, 0, self.lod.node_bytes());
        }
        farthest
    }

    /// Draws the nodes inside the pools with `inside`, those along their outlines with `edge`. Groups 0 and 1 are set.
    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, inside: &'a wgpu::RenderPipeline, edge: &'a wgpu::RenderPipeline) {
        for (pipeline, part) in [(inside, true), (edge, false)] {
            let range = |sheet: &Sheet| if part { 0..sheet.inside } else { sheet.inside..sheet.count };
            let mut set = false;
            for sheet in self.sheets.iter().filter(|sheet| !range(sheet).is_empty()) {
                if !std::mem::replace(&mut set, true) { pass.set_pipeline(pipeline); }
                pass.set_bind_group(2, &sheet.group, &[]);
                self.patch.draw(pass, &sheet.nodes, range(sheet), Patch::Full);
            }
        }
    }
}

impl Sheet {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, lod: &Cdlod, body: &LavaBody,
        tiles: Tiles, light: &Light) -> Self {
        let outline = Outline::new(body);
        let buffer = |label, contents: &[u8], usage| device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let per_unit = light.dims.map(|n| 1.0 / (n as f32 * light.spacing));
        let uniform = buffer("Ninja lava sheet", bytemuck::bytes_of(&SheetGpu {
            lod: lod.morph_rows(),
            hue_plane: [body.hue[0], body.hue[1], body.hue[2], body.plane],
            light: [light.corner[0], light.corner[1], per_unit[0], per_unit[1]],
            cells: [outline.origin[0], outline.origin[1], 1.0 / outline.cell, 0.0],
            cell_count: [outline.dims[0] as u32, outline.dims[1] as u32, 0, 0],
        }), wgpu::BufferUsages::UNIFORM);
        let cells = buffer("Ninja lava footprint cells", bytemuck::cast_slice(&outline.cells), wgpu::BufferUsages::STORAGE);
        let none = [[0.0f32; 4]; 3];
        let sides = buffer("Ninja lava footprint sides",
            bytemuck::cast_slice(if outline.sides.is_empty() { &none } else { &outline.sides }), wgpu::BufferUsages::STORAGE);
        let light = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: Some("Ninja lava map light"),
            size: wgpu::Extent3d { width: light.dims[0], height: light.dims[1], depth_or_array_layers: 3 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(&light.texels));
        let light = light.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja lava sheet"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&light) },
                wgpu::BindGroupEntry { binding: 2, resource: cells.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: sides.as_entire_binding() },
            ],
        });
        Self {
            plane: body.plane,
            min: body.min.map(|v| v - WPO_MARGIN_UNITS),
            max: body.max.map(|v| v + WPO_MARGIN_UNITS),
            tiles,
            partial: Marks::new(outline.origin, outline.cell, outline.dims, |i| outline.cells[i] != FULL_CELL),
            nodes: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Ninja lava nodes"),
                size: (MAX_NODES * 16) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            group,
            inside: 0,
            count: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(triangles: Vec<[[f32; 2]; 3]>, max: [f32; 2]) -> LavaBody {
        let face = crate::ocean::WaterFace { plane: 0.0, minimum: [0.0; 2], maximum: max, material: 0, authored_ocean: None };
        let footprint = crate::ocean::build_water_footprints(&[face], &[triangles], 256.0).remove(0);
        LavaBody {
            faces: vec![0], footprint: crate::ocean::footprint_index::FootprintIndex::new(&footprint), plane: 0.0,
            min: [0.0; 3], max: [max[0], 0.0, max[1]],
            grid: super::super::exposure::MaskGrid { origin: [0.0; 2], cell: 32.0, dims: [1, 1], offset: 0 },
            max_ceiling: 0.0, open_min: [0.0; 2], open_max: [0.0; 2], steam_leaves: None, hue: [0.0; 3],
        }
    }

    /// ninja_lava_sheet.slang `lava_sheet_contains`.
    fn contains(o: &Outline, p: [f32; 2]) -> bool {
        let at = [0, 1].map(|a| (((p[a] - o.origin[a]) / o.cell).floor().max(0.0) as usize).min(o.dims[a] - 1));
        let value = o.cells[at[1] * o.dims[0] + at[0]];
        if value == FULL_CELL { return true; }
        let first = (value & 0xff_ffff) as usize * 3;
        o.sides[first..first + (value >> 24) as usize * 3].chunks_exact(3)
            .any(|t| t.iter().all(|s| s[0] * p[0] + s[1] * p[1] + s[2] >= 0.0))
    }

    #[test]
    fn outline_matches_the_authored_triangles() {
        // An L: the square (256..512)² is dry. One half is a slanted triangle.
        let square = |x: f32, z: f32| [[[x, z], [x + 256.0, z], [x + 256.0, z + 256.0]], [[x, z], [x + 256.0, z + 256.0], [x, z + 256.0]]];
        let body = pool([square(0.0, 0.0), square(256.0, 0.0), square(0.0, 256.0)].concat(), [512.0; 2]);
        let outline = Outline::new(&body);
        assert!(outline.cells.iter().any(|&c| c == FULL_CELL));
        for z in -4..36 { for x in -4..36 {
            let p = [x as f32 * 16.0 + 5.3, z as f32 * 16.0 + 3.1];
            let wet = p[0] > 0.0 && p[1] > 0.0 && p[0] < 512.0 && p[1] < 512.0 && !(p[0] > 256.0 && p[1] > 256.0);
            assert_eq!(contains(&outline, p), wet, "{p:?}");
        } }
        let partial = Marks::new(outline.origin, outline.cell, outline.dims, |i| outline.cells[i] != FULL_CELL);
        assert!(!partial.any([60.0, 60.0, 180.0, 180.0]), "inside the pool");
        assert!(partial.any([200.0, 200.0, 300.0, 300.0]), "over the inner corner");
    }

    #[test]
    fn marks_find_any_marked_cell() {
        let marks = Marks::new([10.0, -20.0], 4.0, [7, 5], |i| i == 2 * 7 + 3);
        assert!(marks.any([23.0, -11.0, 24.0, -10.0]) && marks.any([-1e5, -1e5, 1e5, 1e5]));
        assert!(!marks.any([10.0, -20.0, 21.9, 0.0]) && !marks.any([26.0, -20.0, 1e5, 1e5]));
    }
}
