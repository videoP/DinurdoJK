//! Screen tiles that the display-space transfers of the BSP blend queues need.
//!
//! A floating-point scene is copied into display space before the blended
//! stages and back afterwards. Only samples a blended stage can reach need
//! either copy, so each queue marks the tiles its surfaces cover, and every
//! tile is drawn at the nearest depth any of them can have there. The ordinary
//! depth test then drops the samples where something nearer hides them all.
//!
//! This is exact, not an approximation. A blended draw only changes samples
//! that pass its own depth test, those pass the tile's nearer depth as well,
//! and scene depth only ever moves closer between the two copies. When a stage
//! moves closer itself, its own tiles still cover it on the way back.
use crate::renderer::{DrawClass, FacePlaneRun, Mat4, WorldBatch, world::types::WorldPipelineVariant};
use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DMat4, DVec3, DVec4, Vec4, Vec4Swizzles};

const TILE: u32 = 64;
/// Pixels around each tile. Covers raster precision, camera jitter and the
/// difference between CPU and shader projection.
const PIXEL_PADDING: f32 = 2.0;
/// World units around each surface box, for the same reasons.
const BOX_PADDING: f32 = 0.125;
/// Relative slack on inverse view depth, far above float interpolation error.
const DEPTH_SLACK: f32 = 1.0e-3;
/// Queues in one frame: movers, pre-optics overlays, deferred transparency.
pub(in crate::renderer) const QUEUES: u32 = 3;
/// Past this many surfaces the full-frame transfer is the safer choice.
const MAX_SURFACES: usize = 8192;

/// The part of the screen both transfers of one queue draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::renderer) enum TransferArea {
    Full,
    Tiles { first: u32, count: u32 },
}

/// NDC corners and depth of one tile.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TileInstance {
    rect: [f32; 4],
    depth: f32,
}

pub(in crate::renderer) const TILE_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32];

pub(in crate::renderer) fn tile_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<TileInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &TILE_ATTRIBUTES,
    }
}

/// Tile grid of one render size, with the instances of this frame's queues.
pub(in crate::renderer) struct TransferTiles {
    grid: Grid,
    instances: Vec<TileInstance>,
    buffer: wgpu::Buffer,
}

impl TransferTiles {
    pub(in crate::renderer) fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let grid = Grid::new(width, height);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA world transfer tiles"),
            size: u64::from(QUEUES) * (grid.nearest.len() * std::mem::size_of::<TileInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { grid, instances: Vec::new(), buffer }
    }

    pub(in crate::renderer) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// Tiles for the display-space batches of `queue`. Geometry without
    /// trustworthy bounds returns the full frame.
    pub(in crate::renderer) fn queue_area<'a>(
        &mut self, gpu: &wgpu::Queue, queue: u32,
        batches: impl Iterator<Item = &'a WorldBatch>,
        pipelines: &WorldPipelineVariant, view_proj: Mat4,
    ) -> TransferArea {
        let Some(view) = View::new(view_proj, self.grid.width, self.grid.height) else { return TransferArea::Full; };
        self.grid.nearest.fill(0.0);
        let mut surfaces = 0;
        let mut previous: Option<&WorldBatch> = None;
        for batch in batches {
            if batch.source.glass_primary || !pipelines.encodes(batch) { continue; }
            // Stages of one surface follow each other and mark the same tiles.
            if previous.replace(batch).is_some_and(|marked| marks_same_tiles(marked, batch)) { continue; }
            surfaces += batch.face_cull_runs.len().max(1);
            if surfaces > MAX_SURFACES || !self.grid.add_batch(&view, batch) { return TransferArea::Full; }
        }
        self.instances.clear();
        self.grid.instances(&view, &mut self.instances);
        let first = queue * self.grid.nearest.len() as u32;
        if !self.instances.is_empty() {
            gpu.write_buffer(&self.buffer, u64::from(first) * std::mem::size_of::<TileInstance>() as u64,
                bytemuck::cast_slice(&self.instances));
        }
        TransferArea::Tiles { first, count: self.instances.len() as u32 }
    }
}

/// Boxes of a batch's surfaces. Empty: use the bounds of the whole batch. A
/// single surface has the same box, and reading it there skips a cache miss.
fn surface_boxes(batch: &WorldBatch) -> &[FacePlaneRun] {
    if batch.is_inline_entity || batch.face_cull_runs.len() == 1 { &[] } else { &batch.face_cull_runs }
}

/// Biased depth can pass in front of a box, and a stage without a depth test
/// passes everywhere.
fn any_depth(batch: &WorldBatch) -> bool {
    batch.source.pipeline.offset || batch.source.pipeline.depth_test_disabled
}

/// False if the batch can draw outside the bounds known here.
fn bounded(batch: &WorldBatch) -> bool {
    let source = &batch.source;
    let key = source.pipeline;
    !(batch.hmm_redirected || batch.ocean_pool.is_some() || source.water || source.water_deformed
        || source.foliage_wind || key.deform_move || key.auto_sprite || key.auto_sprite2
        || key.class == DrawClass::Sky)
}

/// Compares everything `Grid::add_batch` reads.
fn marks_same_tiles(a: &WorldBatch, b: &WorldBatch) -> bool {
    let (left, right) = (surface_boxes(a), surface_boxes(b));
    a.bounds_min == b.bounds_min && a.bounds_max == b.bounds_max
        && any_depth(a) == any_depth(b) && bounded(a) == bounded(b)
        && left.len() == right.len()
        && (std::ptr::eq(left, right) || left.iter().zip(right)
            .all(|(l, r)| l.bounds_min == r.bounds_min && l.bounds_max == r.bounds_max))
}

/// Camera terms for bounding a box inside a tile. A pixel's ray is
/// `eye + w * direction`, where `w` is clip-space w, so a plane `x = c` is
/// crossed at `1/w = direction.x / (c - eye.x)`: linear across the screen.
struct View {
    /// Double precision: a box corner thousands of units away must not disturb
    /// where its edge crosses the near plane.
    precise: DMat4,
    columns: [Vec4; 4],
    /// Half the near plane's view depth. Nothing closer is ever drawn.
    clip_w: f64,
    eye: Vec4,
    /// Ray direction at the center of the first tile, its change per tile
    /// across and down, and how far it strays inside a tile.
    origin: Vec4,
    step_x: Vec4,
    step_y: Vec4,
    reach: Vec4,
    /// Reversed-Z depth is `depth_far + depth_scale / w`.
    depth_far: f32,
    depth_scale: f32,
}

impl View {
    /// None for a projection whose depth is not reversed-Z over view depth.
    fn new(view_proj: Mat4, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || !view_proj.is_finite() { return None; }
        let [x, y, z, w] = [0, 1, 2, 3].map(|row| view_proj.row(row).as_dvec4());
        let depth_far = z.xyz().dot(w.xyz()) / w.xyz().length_squared();
        let depth_scale = z.w - depth_far * w.w;
        let skew = (z.xyz() - w.xyz() * depth_far).length();
        if !(depth_scale > 0.0) || !(depth_far < 1.0) || !(skew <= 1.0e-5) { return None; }
        let to_clip = DMat3::from_cols(x.xyz(), y.xyz(), w.xyz()).transpose();
        if to_clip.determinant().abs() < 1.0e-9 { return None; }
        let inverse = to_clip.inverse();
        let [right, up, forward] = [inverse.x_axis, inverse.y_axis, inverse.z_axis].map(|axis| axis.as_vec3().extend(0.0));
        let (to_x, to_y) = (2.0 / width as f32, 2.0 / height as f32);
        let half = TILE as f32 * 0.5;
        Some(Self {
            precise: view_proj.as_dmat4(),
            columns: [view_proj.x_axis, view_proj.y_axis, view_proj.z_axis, view_proj.w_axis],
            clip_w: depth_scale / (1.0 - depth_far) * 0.5,
            eye: (inverse * -DVec3::new(x.w, y.w, w.w)).as_vec3().extend(0.0),
            origin: forward + right * (half * to_x - 1.0) + up * (1.0 - half * to_y),
            step_x: right * (TILE as f32 * to_x),
            step_y: up * (TILE as f32 * -to_y),
            reach: (right.abs() * to_x + up.abs() * to_y) * (half + PIXEL_PADDING),
            depth_far: depth_far as f32,
            depth_scale: depth_scale as f32,
        })
    }

    /// Pixel bounds of the drawable part of a box, or None if it has none.
    /// No closures or array adapters here and in `Grid::add_box`: the -Fast
    /// build leaves those as calls, which doubles the cost of a box.
    fn screen_rect(&self, lo: Vec4, hi: Vec4, width: u32, height: u32) -> Option<[f32; 4]> {
        let columns = &self.columns;
        let (size, middle) = ((hi - lo) * 0.5, (hi + lo) * 0.5);
        let half = [columns[0] * size.x, columns[1] * size.y, columns[2] * size.z];
        let center = columns[3] + columns[0] * middle.x + columns[1] * middle.y + columns[2] * middle.z;
        let extent = half[0].abs() + half[1].abs() + half[2].abs();
        // Most surfaces of a large map are off screen. The slack is far above
        // rounding, and an ambiguous box only costs the full test below.
        let slack = 1.0 + center.abs().max_element() * 1.0e-4;
        let reach = center.w + extent.w + slack;
        if reach < 0.0 || center.x.abs() - extent.x > reach || center.y.abs() - extent.y > reach { return None; }
        if center.w - extent.w - slack > self.clip_w as f32 {
            let (x, y) = (corners(center.x, half[0].x, half[1].x, half[2].x), corners(center.y, half[0].y, half[1].y, half[2].y));
            let w = corners(center.w, half[0].w, half[1].w, half[2].w);
            let ((left, right), (bottom, top)) = (ndc_range(x, w), ndc_range(y, w));
            let (width, height) = (width as f32 * 0.5, height as f32 * 0.5);
            return Some([(left + 1.0) * width, (1.0 - top) * height, (right + 1.0) * width, (1.0 - bottom) * height]);
        }
        self.clipped_rect(lo.to_array(), hi.to_array(), width, height)
    }

    /// `screen_rect` of a box that reaches the camera plane.
    #[cold]
    fn clipped_rect(&self, lo: [f32; 4], hi: [f32; 4], width: u32, height: u32) -> Option<[f32; 4]> {
        let clip: [DVec4; 8] = std::array::from_fn(|corner| {
            let at = |axis: usize| f64::from(if corner >> axis & 1 == 0 { lo[axis] } else { hi[axis] });
            self.precise * DVec4::new(at(0), at(1), at(2), 1.0)
        });
        let mut rect = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        let mut add = |x: f64, y: f64| {
            rect = [rect[0].min(x), rect[1].min(y), rect[2].max(x), rect[3].max(y)];
        };
        for (corner, from) in clip.iter().enumerate() {
            if from.w >= self.clip_w { add(from.x / from.w, -from.y / from.w); }
            for axis in 0..3 {
                if corner >> axis & 1 != 0 { continue; }
                let to = clip[corner | 1 << axis];
                if (from.w >= self.clip_w) != (to.w >= self.clip_w) {
                    let cut = *from + (to - *from) * ((self.clip_w - from.w) / (to.w - from.w));
                    add(cut.x / self.clip_w, -cut.y / self.clip_w);
                }
            }
        }
        let (width, height) = (f64::from(width), f64::from(height));
        (rect[0] <= rect[2]).then(|| [
            ((rect[0] * 0.5 + 0.5) * width) as f32, ((rect[1] * 0.5 + 0.5) * height) as f32,
            ((rect[2] * 0.5 + 0.5) * width) as f32, ((rect[3] * 0.5 + 0.5) * height) as f32,
        ])
    }
}

/// One clip coordinate of a box's eight corners.
#[inline(always)]
fn corners(center: f32, x: f32, y: f32, z: f32) -> [Vec4; 2] {
    let face = Vec4::splat(center) + Vec4::new(-1.0, -1.0, 1.0, 1.0) * x + Vec4::new(-1.0, 1.0, -1.0, 1.0) * y;
    [face - z, face + z]
}

#[inline(always)]
fn ndc_range(position: [Vec4; 2], w: [Vec4; 2]) -> (f32, f32) {
    let (a, b) = (position[0] / w[0], position[1] / w[1]);
    (a.min(b).min_element(), a.max(b).max_element())
}

/// Zero where the distance is not positive.
#[inline(always)]
fn inverse(distance: Vec4) -> Vec4 {
    Vec4::select(distance.cmpgt(Vec4::ZERO), distance.recip(), Vec4::ZERO)
}

struct Grid {
    width: u32,
    height: u32,
    columns: u32,
    /// Largest `1/w` a surface can have in each tile; zero where there is none.
    nearest: Vec<f32>,
}

impl Grid {
    fn new(width: u32, height: u32) -> Self {
        let (columns, rows) = (width.max(1).div_ceil(TILE), height.max(1).div_ceil(TILE));
        Self { width, height, columns, nearest: vec![0.0; (columns * rows) as usize] }
    }

    /// False if the batch can draw outside the bounds known here.
    fn add_batch(&mut self, view: &View, batch: &WorldBatch) -> bool {
        if !bounded(batch) { return false; }
        let any_depth = any_depth(batch);
        let whole = (batch.bounds_min, batch.bounds_max);
        let boxes = surface_boxes(batch);
        if boxes.is_empty() { return self.add_box(view, whole, any_depth); }
        boxes.iter().all(|run| {
            let bounds = (run.bounds_min, run.bounds_max);
            let known = bounds.0.iter().chain(&bounds.1).all(|v| v.is_finite());
            self.add_box(view, if known { bounds } else { whole }, any_depth)
        })
    }

    /// Mark the tiles a box can cover, each with the box's nearest depth there.
    fn add_box(&mut self, view: &View, (lo, hi): ([f32; 3], [f32; 3]), any_depth: bool) -> bool {
        // The fourth lane stays neutral.
        let padding = Vec4::new(BOX_PADDING, BOX_PADDING, BOX_PADDING, 0.0);
        let (lo, hi) = (Vec4::new(lo[0], lo[1], lo[2], 0.0), Vec4::new(hi[0], hi[1], hi[2], 0.0));
        if !lo.is_finite() || !hi.is_finite() { return false; }
        let (lo, hi) = (lo - padding, hi + padding);
        let Some([x0, y0, x1, y1]) = view.screen_rect(lo, hi, self.width, self.height) else { return true; };
        let Some((left, right)) = tile_span(x0, x1, self.width) else { return true; };
        let Some((top, bottom)) = tile_span(y0, y1, self.height) else { return true; };
        // One lane per axis. Outside a slab a ray
        // enters through its near side; inside, the box may start at the eye.
        let (lo, hi) = (lo - view.eye, hi - view.eye);
        let (above, below) = (inverse(lo), inverse(-hi));
        let (leave_above, leave_below) = (inverse(hi), inverse(-lo));
        let outside = lo.cmpgt(Vec4::ZERO) | hi.cmplt(Vec4::ZERO);
        let (origin, reach, step_x, step_y) = (view.origin, view.reach, view.step_x, view.step_y);
        // Every bound is linear in the direction.
        let (near_scale, near_offset) = (above - below, Vec4::select(outside, reach * (above + below), Vec4::INFINITY));
        let (far_above, far_below) = (-reach * leave_above, -reach * leave_below);
        for row in top..=bottom {
            let start = origin + step_y * row as f32;
            let first = (row * self.columns) as usize;
            let tiles = &mut self.nearest[first + left as usize..=first + right as usize];
            for (column, tile) in (left..=right).zip(tiles) {
                let direction = start + step_x * column as f32;
                let near = (direction * near_scale + near_offset).min_element() * (1.0 + DEPTH_SLACK);
                let far = (direction * leave_above + far_above).max(far_below - direction * leave_below).max_element();
                // No branches: whether a box reaches a tile is unpredictable.
                let reached = if any_depth { f32::INFINITY } else { near };
                let reached = if (near > 0.0) & (near >= far) { reached } else { 0.0 };
                *tile = if reached > *tile { reached } else { *tile };
            }
        }
        true
    }

    fn instances(&self, view: &View, out: &mut Vec<TileInstance>) {
        // Neighbours compute a shared edge from the same pixel, so they meet exactly.
        let x = |tile: u32| (tile * TILE).min(self.width) as f32 / self.width as f32 * 2.0 - 1.0;
        let y = |tile: u32| 1.0 - (tile * TILE).min(self.height) as f32 / self.height as f32 * 2.0;
        for (index, &nearest) in self.nearest.iter().enumerate() {
            if nearest <= 0.0 { continue; }
            let (column, row) = (index as u32 % self.columns, index as u32 / self.columns);
            out.push(TileInstance {
                rect: [x(column), y(row), x(column + 1), y(row + 1)],
                depth: (view.depth_far + view.depth_scale * nearest).clamp(0.0, 1.0),
            });
        }
    }
}

/// Inclusive tile range of a pixel interval, or None if it is off screen.
#[inline]
fn tile_span(from: f32, to: f32, size: u32) -> Option<(u32, u32)> {
    let (from, to) = (from - PIXEL_PADDING, to + PIXEL_PADDING);
    if to < 0.0 || from >= size as f32 { return None; }
    let last = size - 1;
    Some(((from.max(0.0) as u32).min(last) / TILE, (to as u32).min(last) / TILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    const SIZE: (u32, u32) = (1280, 720);

    fn camera(eye: Vec3, target: Vec3) -> Mat4 {
        glam::camera::rh::proj::directx::perspective_infinite_reverse(1.2, SIZE.0 as f32 / SIZE.1 as f32, 4.0)
            * Mat4::look_at_rh(eye, target, Vec3::Y)
    }

    /// Every projected point of a box must land in a marked tile, behind or at
    /// that tile's depth.
    #[test]
    fn tiles_cover_every_point_of_a_box() {
        let boxes = [
            ([-40.0, 0.0, -300.0], [60.0, 90.0, -300.0]),
            ([-2000.0, -20.0, -3000.0], [2000.0, -20.0, 500.0]),
            ([30.0, -50.0, -900.0], [30.0, 200.0, 100.0]),
            ([-10.0, -10.0, -10.0], [10.0, 10.0, 10.0]),
            // Large boxes across the camera plane.
            ([-4928.0, -30.0, -5376.0], [9760.0, 704.0, 840.0]),
        ];
        let views = [
            camera(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0)),
            camera(Vec3::new(120.0, 64.0, 40.0), Vec3::new(-30.0, -40.0, -500.0)),
            camera(Vec3::new(30.0, 20.0, -400.0), Vec3::new(31.0, 10.0, 0.0)),
        ];
        for view_proj in views {
            let view = View::new(view_proj, SIZE.0, SIZE.1).expect("reversed-Z camera");
            for (lo, hi) in boxes {
                let mut grid = Grid::new(SIZE.0, SIZE.1);
                assert!(grid.add_box(&view, (lo, hi), false));
                for step in 0..=20 * 21 * 21 {
                    let t = [step % 21, step / 21 % 21, step / 441 % 21].map(|i| i as f32 / 20.0);
                    let point: [f32; 3] = std::array::from_fn(|axis| lo[axis] + (hi[axis] - lo[axis]) * t[axis]);
                    let clip = view_proj * Vec3::from_array(point).extend(1.0);
                    if clip.w <= 4.0 || clip.x.abs() >= clip.w || clip.y.abs() >= clip.w { continue; }
                    let x = ((clip.x / clip.w * 0.5 + 0.5) * SIZE.0 as f32) as u32;
                    let y = ((0.5 - clip.y / clip.w * 0.5) * SIZE.1 as f32) as u32;
                    let nearest = grid.nearest[(y / TILE * grid.columns + x / TILE) as usize];
                    let depth = view.depth_far + view.depth_scale * nearest;
                    assert!(nearest > 0.0 && depth >= clip.z / clip.w, "{point:?} of {lo:?}..{hi:?}");
                }
            }
        }
    }

    /// A small far surface must not mark the whole screen, and its tiles must
    /// stay far enough back for a nearer wall to reject them.
    #[test]
    fn far_surface_stays_small_and_far() {
        let view = View::new(camera(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0)), SIZE.0, SIZE.1).unwrap();
        let mut grid = Grid::new(SIZE.0, SIZE.1);
        assert!(grid.add_box(&view, ([-20.0, -20.0, -1000.0], [20.0, 20.0, -1000.0]), false));
        let marked = grid.nearest.iter().filter(|&&nearest| nearest > 0.0).count();
        assert!((1..=4).contains(&marked), "{marked} tiles");
        assert!(grid.nearest.iter().all(|&nearest| nearest < 1.0 / 990.0));
    }
}
