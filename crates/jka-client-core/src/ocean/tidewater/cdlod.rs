//! Tidewater `src/core/CDLOD.js:19–63,101–166,180–318` (CPU logic),
//! `src/engine/math/Frustum.js:85–101`, `Plane.js:44`, `src/App.js:176,663`.
//! Metres, Y up, XZ horizontal. CPU arithmetic is f64 (JS Number); only GPU
//! attribute/uniform writes round to f32, as the upstream typed arrays do.
//! Camera matrices, GPU buffers and shader morphing remain the integrator's job.
use glam::{DVec3, DVec4};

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
    pub fixed_root: Option<FixedRoot>,
}
impl Default for CdlodConfig {
    /// CDLOD constructor defaults, not the App's ocean overrides.
    fn default() -> Self {
        Self { grid_size: 64, leaf_size: 8.0, levels: 12, range_factor: 2.5,
            morph_start_ratio: 0.66, max_instances: 1500, min_y: -20.0,
            max_y: 20.0, fixed_root: None }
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

#[derive(Clone, Copy)]
struct Bounds { min: DVec3, max: DVec3 }

pub struct Cdlod {
    /// DinurdoJK break band (r_tidewaterBreakDetail): in the strip where
    /// ShoreBreak crests can break (`zone_reach` metres shoreward, seaward of
    /// the landing contour) nodes are placed for a LOD distance divided by
    /// 2^zone_levels (continuing below LOD 0). The shader folds them onto the
    /// regular mesh except where a crest is breaking now (cdlodBreakLevels).
    /// Everywhere else the upstream tree is unchanged. Camera pool only; None
    /// or 0 is the upstream tree.
    pub zone: Option<std::sync::Arc<super::shoreline::BreakZone>>,
    pub zone_levels: f64,
    pub zone_reach: [f32; 2],
    /// The same for the Fluid Ninja wake window: its box (min x, min z, max x,
    /// max z) and levels (twNinjaMeshLevels).
    pub wake: Option<([f64; 4], f64)>,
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
    /// so the band's bias needs no transition ring.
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
        Self { zone: None, zone_levels: 0.0, zone_reach: [0.0; 2], wake: None, config, far_range_factor: config.range_factor,
            grid: config.grid_size, ranges, u_morph, u_spacing, morph, vertices, indices,
            node_array: Vec::with_capacity(config.max_instances), lod_counts: vec![0; config.levels],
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
    pub fn update(&mut self, camera: DVec3, frustum: [DVec4; 6], height_bounds: Option<&HeightBounds<'_>>) {
        self.cam = camera;
        self.frustum = frustum;
        self.node_array.clear();
        self.lod_counts.fill(0);
        let top = self.config.levels - 1;
        let root_size = self.config.leaf_size * 2.0_f64.powi(top as i32);
        if let Some(root) = self.config.fixed_root {
            let n = (root.size / root_size).ceil() as usize;
            for j in 0..n { for i in 0..n {
                self.select(root.x + i as f64 * root_size, root.z + j as f64 * root_size, root_size, top as i32, height_bounds);
            }}
        } else {
            let cx = (camera.x / root_size).floor();
            let cz = (camera.z / root_size).floor();
            for j in -1..=1 { for i in -1..=1 {
                self.select((cx + i as f64) * root_size, (cz + j as f64) * root_size, root_size, top as i32, height_bounds);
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
        if self.extra_levels() > 0.0 { self.stitch(); }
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
    /// the block so far; frustum tested only (past the top range the mesh is fully
    /// morphed and the waves are sub-pixel). Appended after the front-to-back sort,
    /// they stay last. Their vertices lie on the top LOD's lattice.
    pub fn add_horizon_rings(&mut self, rings: usize) {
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
                if self.intersects_box(self.bounds(x, z, size, None)) { self.add(x, z, size, top as i32); }
            }}
            x0 -= size;
            z0 -= size;
            size *= 3.0;
        }
    }

    /// JS geometry.instanceCount and nodeAttr update range count/4.
    pub fn count(&self) -> usize { self.node_array.len() }

    /// Upload bytes for the active instance prefix. No dependency on bytemuck.
    pub fn node_bytes(&self) -> Vec<u8> { pack_vec4(&self.node_array) }

    /// Uniform block CDLODParams.morph, 16 bytes per LOD (192 for WP1).
    pub fn morph_bytes(&self) -> Vec<u8> { pack_vec4(&self.morph) }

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
        for p in &self.frustum {
            let x = if p.x > 0.0 { b.max.x } else { b.min.x };
            let y = if p.y > 0.0 { b.max.y } else { b.min.y };
            let z = if p.z > 0.0 { b.max.z } else { b.min.z };
            if p.x * x + p.y * y + p.z * z + p.w < 0.0 { return false; }
        }
        true
    }
    fn add(&mut self, x: f64, z: f64, size: f64, lod: i32) {
        if self.node_array.len() >= self.config.max_instances { return; }
        self.node_array.push([x as f32, z as f32, size as f32, (lod + 8) as f32]);
        self.lod_counts[lod.max(0) as usize] += 1;
    }
    /// Range of LOD `lod`; break-zone levels (< 0) halve LOD 0's per level.
    fn range(&self, lod: i32) -> f64 {
        if lod >= 0 { self.ranges[lod as usize] } else { self.ranges[0] * 2.0_f64.powi(lod) }
    }
    /// Most levels the break strip or the wake window can add this frame.
    fn extra_levels(&self) -> f64 {
        let zone = if self.zone.is_some() { self.zone_levels } else { 0.0 };
        zone.max(self.wake.map_or(0.0, |(_, levels)| levels))
    }
    /// Box test against LOD distance `r`. In the break strip the shader divides
    /// the distance by up to 2^zone_levels where a crest is breaking
    /// (cdlodBreakLevels), in the wake window by up to 2^levels; a box touching
    /// either takes the full bias, so the finer nodes are there.
    fn within(&self, b: Bounds, r: f64) -> bool {
        if self.extra_levels() <= 0.0 { return self.intersects_sphere(b, r); }
        let c = self.cam;
        let dx = (b.min.x - c.x).max(0.0).max(c.x - b.max.x);
        let dz = (b.min.z - c.z).max(0.0).max(c.z - b.max.z);
        let d = (dx * dx + c.y * c.y + dz * dz).sqrt();
        let [shore, sea] = self.zone_reach.map(|v| v + BREAK_PAD);
        let band = self.zone.as_ref().is_some_and(|zone| zone.overlaps(b.min.x, b.min.z, b.max.x, b.max.z, shore, sea));
        let zone = if band { self.zone_levels } else { 0.0 };
        let wake = self.wake.filter(|(w, _)| b.min.x < w[2] && b.max.x > w[0] && b.min.z < w[3] && b.max.z > w[1])
            .map_or(0.0, |(_, levels)| levels);
        d * 0.5_f64.powf(zone.max(wake)) <= r
    }
    fn select(&mut self, x: f64, z: f64, size: f64, lod: i32, height_bounds: Option<&HeightBounds<'_>>) -> bool {
        let b = self.bounds(x, z, size, height_bounds);
        if !self.within(b, self.range(lod)) { return false; }
        // True here is deliberate: a culled child must not trigger a coarse fallback.
        if !self.intersects_box(b) { return true; }
        let finest = -(self.extra_levels().ceil() as i32);
        if lod <= finest || !self.within(b, self.range(lod - 1)) {
            self.add(x, z, size, lod);
            return true;
        }
        let h = size * 0.5;
        for (cx, cz) in [(x, z), (x + h, z), (x, z + h), (x + h, z + h)] {
            if !self.select(cx, cz, h, lod - 1, height_bounds) {
                // Quarter node outside finer range retains its parent's LOD.
                let b = self.bounds(cx, cz, h, height_bounds);
                if self.intersects_box(b) { self.add(cx, cz, h, lod); }
            }
        }
        true
    }
}
/// Margin on the break strip for the shader's slice frame against the CPU's
/// cell-centre distances (metres).
const BREAK_PAD: f32 = 0.5;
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
fn pack_vec4(values: &[[f32; 4]]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 16);
    for v in values { for f in v { bytes.extend_from_slice(&f.to_le_bytes()); } }
    bytes
}
