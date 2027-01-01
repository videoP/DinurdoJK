//! The water surfaces' mesh: a quadtree of square grid patches around the camera, coarser with distance and
//! morphed from each level to the next (CDLOD). Tidewater `src/core/CDLOD.js:19–63,101–166,180–318` (CPU logic),
//! `src/engine/math/Frustum.js:85–101`, `Plane.js:44`, `src/App.js:176,663`.
//!
//! Y up, XZ horizontal, in the surface's own unit; the still surface is y = 0. CPU arithmetic is f64 (JS Number);
//! only GPU attribute/uniform writes round to f32, as the upstream typed arrays do. The vertex stages place the
//! patches with `cdlod.slang` (tidewater/djk_shared) or its WGSL twin in `ninja_host.wgsl`.
use glam::{DVec3, DVec4};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug)]
pub struct FixedRoot {
    pub x: f64,
    pub z: f64,
    pub size: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct CdlodConfig {
    pub grid_size: u32,
    pub leaf_size: f64,
    pub levels: usize,
    pub range_factor: f64,
    pub morph_start_ratio: f64,
    pub max_instances: usize,
    pub min_y: f64,
    pub max_y: f64,
    /// How far the displacement can move a vertex sideways (frustum test only).
    pub pad_xz: f64,
    pub fixed_root: Option<FixedRoot>,
}
impl Default for CdlodConfig {
    /// CDLOD constructor defaults, not the App's ocean overrides.
    fn default() -> Self {
        Self { grid_size: 64, leaf_size: 8.0, levels: 12, range_factor: 2.5,
            morph_start_ratio: 0.66, max_instances: 1500, min_y: -20.0,
            max_y: 20.0, pad_xz: 0.0, fixed_root: None }
    }
}
impl CdlodConfig {
    /// App.js:176, with no `G` URL override. Matches WP1's 12-element morph ABI.
    pub fn ocean() -> Self {
        // DinurdoJK: 8192 leaves room for r_tidewaterBreakDetail 3 near the camera.
        Self { grid_size: 32, min_y: -25.0, max_y: 25.0, max_instances: 8192, ..Self::default() }
    }
}

/// Optional upstream `heightBounds(x0,z0,x1,z1)`; normally None for open sea.
pub type HeightBounds<'a> = dyn Fn(f64, f64, f64, f64) -> (f64, f64) + 'a;

/// What a surface adds to the selection. Rectangles are `[x0, z0, x1, z1]`. The default is the upstream tree.
#[derive(Clone, Copy, Default)]
pub struct Hooks<'a> {
    pub height_bounds: Option<&'a HeightBounds<'a>>,
    /// Extra levels of detail a node may need somewhere inside it: it is selected as if 2^levels times nearer,
    /// continuing below LOD 0. The shader folds the vertices back where they are not needed (`CDLOD_DETAIL`).
    /// The first value is the most any node can get.
    pub detail: Option<(f64, &'a dyn Fn([f64; 4]) -> f64)>,
    /// Whether the surface has anything to draw in a node. Must hold for every node around one it holds for.
    pub admit: Option<&'a dyn Fn([f64; 4]) -> bool>,
}
impl Hooks<'_> {
    fn extra_levels(&self) -> f64 { self.detail.map_or(0.0, |(most, _)| most) }
    fn admits(&self, x: f64, z: f64, size: f64) -> bool {
        self.admit.is_none_or(|admit| admit([x, z, x + size, z + size]))
    }
}

/// Six inward planes (n, d), inside where dot(n, p) + d >= 0, of a WebGPU
/// 0..1-depth view-projection (Gribb-Hartmann on the rows). The fifth is the far plane (reversed depth).
pub fn frustum_planes(view_projection: [[f32; 4]; 4]) -> [DVec4; 6] {
    let m = glam::Mat4::from_cols_array_2d(&view_projection).as_dmat4();
    let r = |i| m.row(i);
    [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1), r(2), r(3) - r(2)].map(|plane| {
        let length = plane.truncate().length();
        if length > 1e-12 { plane / length } else { plane }
    })
}
/// A plane everything is inside of: in place of the far plane for a surface drawn to the horizon.
pub const EVERYTHING: DVec4 = DVec4::new(0.0, 0.0, 0.0, 1.0);

#[derive(Clone, Copy)]
struct Bounds { min: DVec3, max: DVec3 }

pub struct Cdlod {
    config: CdlodConfig,
    far_range_factor: f64,
    /// Cells per node side now (`set_lod`): config.grid_size, or fewer on low seas.
    grid: u32,
    pub ranges: Vec<f64>,
    /// Upstream uMorph.array: (start, inverse morph range).
    pub u_morph: Vec<[f64; 2]>,
    pub u_spacing: Vec<f64>,
    /// CDLODParams.morph, vec4f per LOD: start, inv range, spacing, 0.
    pub morph: Vec<[f32; 4]>,
    /// Grid geometry: positions in [0,1]^2, Y=0, original index order.
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    /// Only the active prefix of the upstream fixed-capacity nodeArray.
    /// Each entry: (origin x, origin z, size, packed), tightly packed 16 bytes.
    /// packed = lod + 8 + 32 * edges (DinurdoJK): edges holds, 4 bits each for
    /// -x, +x, -z, +z, how many levels coarser the neighbour across that edge
    /// is. The shader places those edge vertices as the neighbour's (stitching),
    /// so the detail hook's bias needs no transition ring.
    pub node_array: Vec<[f32; 4]>,
    pub lod_counts: Vec<usize>,
    cam: DVec3,
    frustum: [DVec4; 6],
}
impl Cdlod {
    /// Original constructor CPU setup. Config must describe a valid grid/LOD tree.
    pub fn new(config: CdlodConfig) -> Self {
        assert!(config.grid_size > 0 && config.grid_size % 2 == 0);
        assert!(config.levels > 0 && config.leaf_size > 0.0);
        let mut ranges = Vec::with_capacity(config.levels);
        let mut u_morph = Vec::with_capacity(config.levels);
        let mut u_spacing = Vec::with_capacity(config.levels);
        let mut morph = Vec::with_capacity(config.levels);
        let mut prev = 0.0;
        for l in 0..config.levels {
            let r = config.leaf_size * 2.0_f64.powi(l as i32) * config.range_factor;
            let start = prev + (r - prev) * config.morph_start_ratio;
            let inv = 1.0 / (r - start).max(1e-3);
            let spacing = config.leaf_size * 2.0_f64.powi(l as i32) / config.grid_size as f64;
            ranges.push(r);
            u_morph.push([start, inv]);
            u_spacing.push(spacing);
            morph.push([start as f32, inv as f32, spacing as f32, 0.0]);
            prev = r;
        }
        let (vertices, indices) = grid_mesh(config.grid_size);
        Self { config, far_range_factor: config.range_factor,
            grid: config.grid_size, ranges, u_morph, u_spacing, morph, vertices, indices,
            node_array: Vec::with_capacity(config.max_instances.min(1024)), lod_counts: vec![0; config.levels],
            cam: DVec3::ZERO, frustum: [DVec4::ZERO; 6] }
    }

    /// DinurdoJK: tune distant selection without rebuilding the grid or changing
    /// the outer root coverage. Preserve LOD 0..2; ramp into the requested
    /// factor over LOD 3..6. Keep the final range at the upstream value.
    ///
    /// `grid` is the cells per node side (`grid_for`). Nodes and LOD distances
    /// stay, so every cell grows by the same factor at every distance.
    ///
    /// Returns whether the GPU morph uniform and the grid buffers need uploading.
    pub fn set_lod(&mut self, factor: f64, grid: u32) -> (bool, bool) {
        let factor = factor.clamp(1.0, self.config.range_factor);
        let regrid = self.grid != grid;
        if self.far_range_factor == factor && !regrid { return (false, false); }
        self.far_range_factor = factor;
        if regrid {
            self.grid = grid;
            (self.vertices, self.indices) = grid_mesh(grid);
        }
        let mut prev = 0.0;
        for l in 0..self.config.levels {
            let weight = if l + 1 == self.config.levels { 0.0 }
                else { (l.saturating_sub(2) as f64 / 4.0).min(1.0) };
            let range_factor = self.config.range_factor
                + (factor - self.config.range_factor) * weight;
            let size = self.config.leaf_size * 2.0_f64.powi(l as i32);
            let r = size * range_factor;
            let start = prev + (r - prev) * self.config.morph_start_ratio;
            let inv = 1.0 / (r - start).max(1e-3);
            self.ranges[l] = r;
            self.u_morph[l] = [start, inv];
            self.u_spacing[l] = size / f64::from(self.grid);
            self.morph[l] = [start as f32, inv as f32, self.u_spacing[l] as f32, 0.0];
            prev = r;
        }
        (true, regrid)
    }

    /// Cells per node side for a sea `wave_scale` times the reference height.
    /// The vertex stage band-limits the waves to the vertex spacing, and in the
    /// spectrum's tail the height that drops is proportional to amplitude x
    /// spacing: a cell size over the amplitude keeps the reference sea's error,
    /// in metres, at each distance. Even, as the morph folds cells in pairs, and
    /// at least a quarter of the reference's. Higher seas keep the reference.
    pub fn grid_for(&self, wave_scale: f64) -> u32 {
        let full = self.config.grid_size;
        (((wave_scale * f64::from(full) / 2.0).ceil() as u32).saturating_mul(2)).clamp(full / 4, full)
    }

    /// LOD levels the current grid is coarser than the reference's.
    pub fn coarser_levels(&self) -> f64 {
        (f64::from(self.config.grid_size) / f64::from(self.grid)).log2()
    }

    /// JS update(camera): frustum extraction is replaced by six caller-provided
    /// inward planes (nx,ny,nz,d), inside when dot(n,p)+d >= 0. Pass camera world
    /// position and planes from the original unjittered camera projection/view.
    pub fn update(&mut self, camera: DVec3, frustum: [DVec4; 6], hooks: Hooks<'_>) {
        self.cam = camera;
        self.frustum = frustum;
        self.node_array.clear();
        self.lod_counts.fill(0);
        let top = self.config.levels - 1;
        let root_size = self.config.leaf_size * 2.0_f64.powi(top as i32);
        if let Some(root) = self.config.fixed_root {
            let n = (root.size / root_size).ceil() as usize;
            for j in 0..n { for i in 0..n {
                self.select(root.x + i as f64 * root_size, root.z + j as f64 * root_size, root_size, top as i32, hooks);
            }}
        } else {
            let cx = (camera.x / root_size).floor();
            let cz = (camera.z / root_size).floor();
            for j in -1..=1 { for i in -1..=1 {
                self.select((cx + i as f64) * root_size, (cz + j as f64) * root_size, root_size, top as i32, hooks);
            }}
        }
        // Front-to-back order, based on the f32-rounded node array (not centers).
        // JS Array.sort is stable; preserve selection order for equal distances.
        self.node_array.sort_by(|a, b| {
            let distance = |v: &[f32; 4]| {
                let x = v[0] as f64; let z = v[1] as f64; let s = v[2] as f64;
                let dx = (x - camera.x).max(0.0).max(camera.x - x - s);
                let dz = (z - camera.z).max(0.0).max(camera.z - z - s);
                dx * dx + dz * dz
            };
            distance(a).partial_cmp(&distance(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
        if hooks.extra_levels() > 0.0 { self.stitch(); }
    }

    /// DinurdoJK: record per edge how many levels coarser the neighbour is.
    /// Quadtree nodes are aligned, so a coarser neighbour covers the whole
    /// edge, and its size is >= this node's (a quarter keeps its parent's
    /// lod at the child's size). Culled neighbours count as not coarser.
    fn stitch(&mut self) {
        let key = |x: f32, z: f32, s: f32| (x.to_bits(), z.to_bits(), s.to_bits());
        let anchor = match self.config.fixed_root {
            Some(r) => (r.x, r.z),
            None => {
                let root = self.config.leaf_size * 2.0_f64.powi(self.config.levels as i32 - 1);
                (((self.cam.x / root).floor() - 1.0) * root, ((self.cam.z / root).floor() - 1.0) * root)
            }
        };
        let top = self.config.leaf_size * 2.0_f64.powi(self.config.levels as i32 - 1);
        let lods: std::collections::HashMap<_, i32> = self.node_array.iter()
            .map(|n| (key(n[0], n[1], n[2]), unpack_lod(n[3]))).collect();
        for n in &mut self.node_array {
            let (x, z, size, lod) = (f64::from(n[0]), f64::from(n[1]), f64::from(n[2]), unpack_lod(n[3]));
            let mut edges = 0u32;
            for (e, (px, pz)) in [(x - size * 0.25, z + size * 0.5), (x + size * 1.25, z + size * 0.5),
                (x + size * 0.5, z - size * 0.25), (x + size * 0.5, z + size * 1.25)].into_iter().enumerate() {
                let mut s = size;
                while s <= top {
                    let ox = anchor.0 + ((px - anchor.0) / s).floor() * s;
                    let oz = anchor.1 + ((pz - anchor.1) / s).floor() * s;
                    if let Some(&l) = lods.get(&key(ox as f32, oz as f32, s as f32)) {
                        edges |= ((l - lod).clamp(0, 15) as u32) << (4 * e);
                        break;
                    }
                    s *= 2.0;
                }
            }
            n[3] = (lod + 8 + 32 * edges as i32) as f32;
        }
    }

    /// DinurdoJK: open sea to the horizon past the 3x3 roots (upstream's eye stays
    /// near the surface, where they reach past the horizon). After `update`: rings
    /// of top-LOD nodes, each ring's nodes three times the last ring's, 8 around
    /// the block so far; frustum and `Hooks::admit` tested only (past the top range the mesh is fully
    /// morphed and the waves are sub-pixel). Appended after the front-to-back sort,
    /// they stay last. Their vertices lie on the top LOD's lattice.
    pub fn add_horizon_rings(&mut self, rings: usize, hooks: Hooks<'_>) {
        if self.config.fixed_root.is_some() { return; }
        let top = self.config.levels - 1;
        let root = self.config.leaf_size * 2.0_f64.powi(top as i32);
        let mut x0 = ((self.cam.x / root).floor() - 1.0) * root;
        let mut z0 = ((self.cam.z / root).floor() - 1.0) * root;
        let mut size = 3.0 * root;
        for _ in 0..rings {
            for j in -1..=1 { for i in -1..=1 {
                if i == 0 && j == 0 { continue; }
                let (x, z) = (x0 + f64::from(i) * size, z0 + f64::from(j) * size);
                if self.intersects_box(self.bounds(x, z, size, None)) && hooks.admits(x, z, size) {
                    self.add(x, z, size, top as i32);
                }
            }}
            x0 -= size;
            z0 -= size;
            size *= 3.0;
        }
    }

    /// The vertex spacing `distance` away.
    pub fn spacing_at(&self, distance: f64) -> f64 {
        let level = self.ranges.iter().position(|&range| distance < range).unwrap_or(self.ranges.len() - 1);
        self.u_spacing[level]
    }

    /// JS geometry.instanceCount and nodeAttr update range count/4.
    pub fn count(&self) -> usize { self.node_array.len() }

    /// Upload bytes for the active instance prefix.
    pub fn node_bytes(&self) -> &[u8] { bytemuck::cast_slice(&self.node_array) }

    /// Uniform block CDLODParams.morph, 16 bytes per LOD (192 for WP1).
    pub fn morph_bytes(&self) -> &[u8] { bytemuck::cast_slice(&self.morph) }

    /// The morph table for a shader with `N` rows; rows past the last level repeat it.
    pub fn morph_rows<const N: usize>(&self) -> [[f32; 4]; N] {
        std::array::from_fn(|l| self.morph[l.min(self.morph.len() - 1)])
    }

    /// Moves the nodes `first` holds for to the front, each part keeping its near-to-far order, and returns their
    /// number. Takes `[x0, z0, x1, z1]`.
    pub fn partition(&mut self, mut first: impl FnMut([f64; 4]) -> bool) -> u32 {
        let (mut head, tail): (Vec<_>, Vec<_>) = self.node_array.iter().partition(|node| first(node_rect(node)));
        let count = head.len() as u32;
        head.extend(tail);
        self.node_array = head;
        count
    }

    /// Triangles of a node nothing displaces: its edge vertices, where neighbours join, around its middle one.
    /// Indexes `vertices`; a sixteenth of a 32-cell grid's triangles.
    pub fn flat_indices(&self) -> Vec<u32> {
        let (g, row) = (self.grid, self.grid + 1);
        let middle = g / 2 * row + g / 2;
        let edge: Vec<u32> = (0..g).map(|i| i * row)
            .chain((0..g).map(|i| g * row + i))
            .chain((0..g).map(|i| (g - i) * row + g))
            .chain((0..g).map(|i| g - i))
            .collect();
        (0..edge.len()).flat_map(|i| [middle, edge[i], edge[(i + 1) % edge.len()]]).collect()
    }

    fn bounds(&self, x: f64, z: f64, size: f64, height_bounds: Option<&HeightBounds<'_>>) -> Bounds {
        let (a, b) = match height_bounds {
            Some(f) => f(x, z, x + size, z + size),
            None => (self.config.min_y, self.config.max_y),
        };
        Bounds { min: DVec3::new(x, a, z), max: DVec3::new(x + size, b, z + size) }
    }
    /// DinurdoJK: the vertical term is the camera's height over the still plane
    /// (y = 0), the distance cdlodMorph morphs by (y0 = 0), not the box's
    /// +-25 m wave bounds. With those, a camera above 25 m kept LOD 0 nodes
    /// under it while their LOD 1 neighbours were already morphing to LOD 2,
    /// and the innermost seam showed as a hard square.
    fn intersects_sphere(&self, b: Bounds, r: f64) -> bool {
        let c = self.cam;
        let dx = (b.min.x - c.x).max(0.0).max(c.x - b.max.x);
        let dz = (b.min.z - c.z).max(0.0).max(c.z - b.max.z);
        dx * dx + c.y * c.y + dz * dz <= r * r
    }
    fn intersects_box(&self, b: Bounds) -> bool {
        let pad = self.config.pad_xz;
        for p in &self.frustum {
            let x = if p.x > 0.0 { b.max.x + pad } else { b.min.x - pad };
            let y = if p.y > 0.0 { b.max.y } else { b.min.y };
            let z = if p.z > 0.0 { b.max.z + pad } else { b.min.z - pad };
            if p.x * x + p.y * y + p.z * z + p.w < 0.0 { return false; }
        }
        true
    }
    fn add(&mut self, x: f64, z: f64, size: f64, lod: i32) {
        if self.node_array.len() >= self.config.max_instances { return; }
        self.node_array.push([x as f32, z as f32, size as f32, (lod + 8) as f32]);
        self.lod_counts[lod.max(0) as usize] += 1;
    }
    /// Range of LOD `lod`; levels below 0 halve LOD 0's per level.
    fn range(&self, lod: i32) -> f64 {
        if lod >= 0 { self.ranges[lod as usize] } else { self.ranges[0] * 2.0_f64.powi(lod) }
    }
    /// Box test against LOD distance `r`. The shader divides the distance by up to 2^levels where
    /// the detail hook asks for them; a box it asks for anywhere takes the full bias, so the finer
    /// nodes are there.
    fn within(&self, b: Bounds, r: f64, hooks: Hooks<'_>) -> bool {
        let Some((_, levels)) = hooks.detail.filter(|(most, _)| *most > 0.0) else { return self.intersects_sphere(b, r); };
        let c = self.cam;
        let dx = (b.min.x - c.x).max(0.0).max(c.x - b.max.x);
        let dz = (b.min.z - c.z).max(0.0).max(c.z - b.max.z);
        let d = (dx * dx + c.y * c.y + dz * dz).sqrt();
        d * 0.5_f64.powf(levels([b.min.x, b.min.z, b.max.x, b.max.z])) <= r
    }
    fn select(&mut self, x: f64, z: f64, size: f64, lod: i32, hooks: Hooks<'_>) -> bool {
        let b = self.bounds(x, z, size, hooks.height_bounds);
        if !self.within(b, self.range(lod), hooks) { return false; }
        // True here is deliberate: a culled child must not trigger a coarse fallback.
        if !self.intersects_box(b) || !hooks.admits(x, z, size) { return true; }
        let finest = -(hooks.extra_levels().ceil() as i32);
        if lod <= finest || !self.within(b, self.range(lod - 1), hooks) {
            self.add(x, z, size, lod);
            return true;
        }
        let h = size * 0.5;
        for (cx, cz) in [(x, z), (x + h, z), (x, z + h), (x + h, z + h)] {
            if !self.select(cx, cz, h, lod - 1, hooks) {
                // Quarter node outside finer range retains its parent's LOD.
                let b = self.bounds(cx, cz, h, hooks.height_bounds);
                if self.intersects_box(b) && hooks.admits(cx, cz, h) { self.add(cx, cz, h, lod); }
            }
        }
        true
    }
}

/// `[x0, z0, x1, z1]` of a selected node.
fn node_rect(node: &[f32; 4]) -> [f64; 4] {
    let [x, z, size, _] = node.map(f64::from);
    [x, z, x + size, z + size]
}

/// The farthest a node `[x0, z0, x1, z1]` is from `camera`, over the still surface.
pub fn farthest(camera: DVec3, rect: [f64; 4]) -> f64 {
    let dx = (rect[0] - camera.x).abs().max((rect[2] - camera.x).abs());
    let dz = (rect[1] - camera.z).abs().max((rect[3] - camera.z).abs());
    DVec3::new(dx, camera.y, dz).length()
}

/// The nearest a node `[x0, z0, x1, z1]` is to `camera`, over the still surface.
pub fn nearest(camera: DVec3, rect: [f64; 4]) -> f64 {
    let dx = (rect[0] - camera.x).max(camera.x - rect[2]).max(0.0);
    let dz = (rect[1] - camera.z).max(camera.z - rect[3]).max(0.0);
    DVec3::new(dx, camera.y, dz).length()
}

/// Whether the far plane `plane` (`frustum_planes`' fifth) cuts through a node, or comes near it. A water shader
/// holds the depth of vertices past that plane, so a triangle across it must be small.
pub fn crosses(plane: DVec4, rect: [f64; 4]) -> bool {
    let corner = |x: f64, z: f64| plane.x * x + plane.z * z + plane.w;
    let sides = [corner(rect[0], rect[1]), corner(rect[2], rect[1]), corner(rect[0], rect[3]), corner(rect[2], rect[3])];
    sides.iter().any(|&d| d > 0.0) && sides.iter().any(|&d| d < 0.0)
}

/// One rectangle as a node the shaders place as it is (`cdlodRect`): the whole of a still pool.
pub fn rect_node(rect: [f32; 4]) -> [f32; 4] {
    [rect[0], rect[1], rect[2] - rect[0], -(rect[3] - rect[1]).max(1e-3)]
}

pub const GRID_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 12,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
};
pub const NODE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 16,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![1 => Float32x4],
};

/// A `Cdlod`'s patch on the GPU, with its index lists one after the other.
pub struct PatchBuffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Every cell, `Cdlod::flat_indices`, and the two triangles of a `rect_node`.
    full: u32,
    flat: u32,
}

/// How a run of nodes is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patch { Full, Flat, Rect }

impl PatchBuffers {
    pub fn new(device: &wgpu::Device, label: &str, lod: &Cdlod) -> Self {
        let buffer = |contents, usage| device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let (flat, g) = (lod.flat_indices(), lod.grid);
        let (far, last) = (g * (g + 1), g * (g + 1) + g);
        let indices: Vec<u32> = lod.indices.iter().chain(&flat).copied().chain([0, far, g, g, far, last]).collect();
        Self {
            vertices: buffer(bytemuck::cast_slice(&lod.vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            full: lod.indices.len() as u32,
            flat: flat.len() as u32,
        }
    }

    pub fn triangles(&self, patch: Patch) -> u32 {
        match patch { Patch::Full => self.full / 3, Patch::Flat => self.flat / 3, Patch::Rect => 2 }
    }

    /// `nodes` holds one vec4 per node; draws `range` of them.
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, nodes: &'a wgpu::Buffer, range: std::ops::Range<u32>, patch: Patch) {
        if range.is_empty() { return; }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        // Offset in the buffer, not the first instance: some drivers count instances from it.
        pass.set_vertex_buffer(1, nodes.slice(u64::from(range.start) * 16..u64::from(range.end) * 16));
        let indices = match patch {
            Patch::Full => 0..self.full,
            Patch::Flat => self.full..self.full + self.flat,
            Patch::Rect => self.full + self.flat..self.full + self.flat + 6,
        };
        pass.draw_indexed(indices, 0, 0..range.end - range.start);
    }
}

/// One surface's nodes on the GPU, the displaced ones first.
pub struct NodeBuffer {
    buffer: wgpu::Buffer,
    full: u32,
    count: u32,
    rect: bool,
}
impl NodeBuffer {
    pub fn new(device: &wgpu::Device, label: &str, capacity: usize) -> Self {
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (capacity.max(1) * 16) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            full: 0,
            count: 0,
            rect: false,
        }
    }
    /// The nodes of `lod`, the first `full` of which are displaced.
    pub fn write(&mut self, queue: &wgpu::Queue, lod: &Cdlod, full: u32) {
        let count = lod.count().min((self.buffer.size() / 16) as usize);
        if count > 0 { queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&lod.node_array[..count])); }
        (self.count, self.full, self.rect) = (count as u32, full.min(count as u32), false);
    }
    /// One rectangle, `[x0, z0, x1, z1]`, that nothing displaces.
    pub fn write_rect(&mut self, queue: &wgpu::Queue, rect: [f32; 4]) {
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&rect_node(rect)));
        (self.count, self.full, self.rect) = (1, 0, true);
    }
    pub fn count(&self) -> u32 { self.count }
    fn parts(&self) -> [(std::ops::Range<u32>, Patch); 2] {
        [(0..self.full, Patch::Full), (self.full..self.count, if self.rect { Patch::Rect } else { Patch::Flat })]
    }
    pub fn triangles(&self, patch: &PatchBuffers) -> u64 {
        self.parts().into_iter().map(|(range, kind)| range.len() as u64 * u64::from(patch.triangles(kind))).sum()
    }
    /// Returns the draw calls.
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, patch: &'a PatchBuffers) -> u32 {
        let parts = self.parts();
        let draws = parts.iter().filter(|(range, _)| !range.is_empty()).count() as u32;
        for (range, kind) in parts { patch.draw(pass, &self.buffer, range, kind); }
        draws
    }
}

/// One node's grid: positions in [0,1]^2 and its triangles.
fn grid_mesh(g: u32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut vertices = Vec::with_capacity((g as usize + 1).pow(2));
    for j in 0..=g {
        for i in 0..=g {
            vertices.push([(i as f64 / g as f64) as f32, 0.0, (j as f64 / g as f64) as f32]);
        }
    }
    // Quads in column strips: preserve vertex-cache order and alternating diagonals.
    const STRIP: u32 = 8;
    let mut indices = Vec::with_capacity(g as usize * g as usize * 6);
    for i0 in (0..g).step_by(STRIP as usize) {
        for j in 0..g {
            for i in i0..(i0 + STRIP).min(g) {
                let a = j * (g + 1) + i;
                let b = a + 1;
                let c = a + g + 1;
                let d = c + 1;
                if (i + j) % 2 == 0 { indices.extend_from_slice(&[a, c, b, b, c, d]); }
                else { indices.extend_from_slice(&[a, c, d, a, d, b]); }
            }
        }
    }
    (vertices, indices)
}
/// Lod of a packed node (see `node_array`).
fn unpack_lod(w: f32) -> i32 { (w as i32 & 31) - 8 }

#[cfg(test)]
mod tests {
    use super::*;

    /// cdlod.slang `cdlodMorph` without detail levels, in f32 as the GPU runs it.
    fn placed(lod: &Cdlod, node: [f32; 4], grid: [f32; 3], eye: [f32; 3]) -> [f32; 2] {
        let first = (node[3] as i32 & 31) - 8;
        let h = lod.morph[first as usize][2];
        let mut w = [0, 1].map(|a| {
            let (origin, offset) = (node[a], grid[a * 2] * node[2]);
            ((origin / h * 64.0).round() / 64.0 + offset / h + 1.0 / 256.0).floor() * h
        });
        let distance = |w: [f32; 2]| glam::Vec3::new(eye[0] - w[0], eye[1], eye[2] - w[1]).length();
        for m in &lod.morph[first as usize..] {
            let k = ((distance(w) - m[0]) * m[1]).clamp(0.0, 1.0);
            if k <= 0.0 { break; }
            w = w.map(|v| { let cell = (v / m[2]).round_ties_even(); (cell - (cell * 0.5).rem_euclid(1.0) * 2.0 * k) * m[2] });
            if k < 1.0 { break; }
        }
        w
    }

    fn configs() -> [CdlodConfig; 3] {
        [
            CdlodConfig { grid_size: 32, leaf_size: 8.0, levels: 10, range_factor: 2.0, ..Default::default() },
            CdlodConfig { grid_size: 8, leaf_size: 4.0, levels: 10, range_factor: 2.0, ..Default::default() },
            CdlodConfig { grid_size: 32, leaf_size: 384.0, levels: 8, range_factor: 2.0, ..Default::default() },
        ]
    }

    /// Every triangle edge inside the mesh is shared by exactly two triangles, so no seam between nodes or levels
    /// can open, whether nodes are drawn full or flat.
    #[test]
    fn nodes_and_levels_join_without_gaps() {
        for (at, config) in configs().into_iter().enumerate() {
            let mut lod = Cdlod::new(config);
            let unit = config.leaf_size;
            for step in 0..6 {
                let eye = DVec3::new(13.37 + 0.41 * step as f64, 0.15 + 0.6 * step as f64, -7.91 + 0.77 * step as f64) * unit;
                let reach = unit * 30.0;
                let admit = |r: [f64; 4]| r[0] < eye.x + reach && r[2] > eye.x - reach && r[1] < eye.z + reach && r[3] > eye.z - reach;
                lod.update(eye, [EVERYTHING; 6], Hooks { admit: Some(&admit), ..Default::default() });
                let full = lod.partition(|r| farthest(eye, r) < unit * 12.0) as usize;
                assert!(full > 0 && full < lod.count());
                let eye32 = eye.as_vec3().to_array();
                let flat = lod.flat_indices();
                let mut edges = std::collections::HashMap::<[[u32; 2]; 2], i32>::new();
                for (i, &node) in lod.node_array.iter().enumerate() {
                    for tri in (if i < full { &lod.indices } else { &flat }).chunks_exact(3) {
                        let p = [0, 1, 2].map(|k| placed(&lod, node, lod.vertices[tri[k] as usize], eye32).map(f32::to_bits));
                        if p[0] == p[1] || p[1] == p[2] || p[2] == p[0] { continue; }
                        for k in 0..3 {
                            let (a, b) = (p[k], p[(k + 1) % 3]);
                            // Both directions must cancel.
                            if a < b { *edges.entry([a, b]).or_default() += 1; } else { *edges.entry([b, a]).or_default() -= 1; }
                        }
                    }
                }
                let inner = unit * 14.0;
                for (edge, count) in edges {
                    let near = edge.iter().all(|v| {
                        let v = v.map(|b| f64::from(f32::from_bits(b)));
                        (v[0] - eye.x).abs() < inner && (v[1] - eye.z).abs() < inner
                    });
                    assert!(!near || count == 0, "config {at} step {step}: open edge {:?}", edge.map(|v| v.map(f32::from_bits)));
                }
            }
        }
    }

    #[test]
    fn flat_patch_covers_the_node_with_the_grids_edges() {
        let lod = Cdlod::new(configs()[0]);
        let flat = lod.flat_indices();
        assert_eq!(flat.len(), 4 * 32 * 3);
        let area = |indices: &[u32]| indices.chunks_exact(3).map(|t| {
            let p = [0, 1, 2].map(|k| lod.vertices[t[k] as usize]);
            (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0])
        }).sum::<f32>();
        assert!((area(&flat) - area(&lod.indices)).abs() < 1e-4, "same area and winding");
    }

    #[test]
    fn far_plane_nodes_and_partition() {
        let plane = DVec4::new(-1.0, 0.0, 0.0, 100.0);
        assert!(crosses(plane, [90.0, 0.0, 110.0, 10.0]));
        assert!(!crosses(plane, [10.0, 0.0, 20.0, 10.0]) && !crosses(plane, [110.0, 0.0, 120.0, 10.0]));
        let mut lod = Cdlod::new(configs()[1]);
        lod.update(DVec3::new(1.0, 2.0, 3.0), [EVERYTHING; 6], Hooks::default());
        let all = lod.count();
        let near = lod.partition(|r| farthest(DVec3::new(1.0, 2.0, 3.0), r) < 50.0) as usize;
        assert!(near > 0 && near < all && lod.count() == all);
    }
}
