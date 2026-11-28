//! Lava adapter for the existing Blue Water native clipmap. No independent
//! ring topology or meshoptimizer path: the shared sparse native mesh supplies
//! the indices, snapped positions and watertight ring seams. Only footprint
//! clipping, light-grid sampling and the Lava_Sparse tile are material-specific.
use super::{LavaDraw, LavaVertex, LavaExposure, WPO_MARGIN_UNITS, CHUNK_UNITS};
use blue_water_gpu::{geometry::Clipmap, submerged_mesh::{submerged_indices, snapped_vertex_position, SubmergedDetail}};
use crate::scene::ClassicEntityLightGrid;
use std::{collections::{BTreeMap, HashMap}, sync::{Arc, mpsc, atomic::{AtomicBool, Ordering}}};
use wgpu::util::DeviceExt;

static CLIPMAP: AtomicBool = AtomicBool::new(true);
static DYNAMIC_UPDATES: AtomicBool = AtomicBool::new(false);
pub(crate) fn clipmap_enabled() -> bool { CLIPMAP.load(Ordering::Relaxed) }
pub(crate) fn set_clipmap_enabled(value: bool) { CLIPMAP.store(value, Ordering::Relaxed); }
pub(crate) fn dynamic_updates() -> bool { DYNAMIC_UPDATES.load(Ordering::Relaxed) }
pub(crate) fn set_dynamic_updates(value: bool) { DYNAMIC_UPDATES.store(value, Ordering::Relaxed); }

struct Snapshot {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
    time: f32,
    due: f32,
    valid: bool,
}

/// Ocean-style spatially reduced displacement snapshots. The private lava tile
/// solver remains at its authored 60 Hz; only distant vertex WPO uses these.
/// Fragment shading, steam, activity, embers and light readback remain live.
pub(super) struct DisplacementCache {
    snapshots: [Snapshot; 2],
    pipeline: Option<(wgpu::ComputePipeline, [wgpu::BindGroup; 2])>,
    failed: bool,
}

impl DisplacementCache {
    pub(super) fn new(device: &wgpu::Device, tile: &wgpu::Texture) -> Self {
        let snapshots = std::array::from_fn(|i| {
            let size = [(tile.width() >> (i + 1)).max(1), (tile.height() >> (i + 1)).max(1)];
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Ninja lava displacement LOD snapshot"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            Snapshot { _texture: texture, view, size, time: 0.0, due: 0.0, valid: false }
        });
        Self { snapshots, pipeline: None, failed: false }
    }

    pub(super) fn view(&self, i: usize) -> &wgpu::TextureView { &self.snapshots[i].view }

    pub(super) fn update(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        tile: &wgpu::TextureView, now: f32, time: f32, stepped: bool, needed: bool) -> [f32; 4] {
        if !needed || self.failed {
            for snapshot in &mut self.snapshots { snapshot.valid = false; }
            return [0.0; 4];
        }
        // Compile only when the setting first needs the cache. Validation failure
        // is an optimization failure, never a reason to disable the lava itself.
        if self.pipeline.is_none() {
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Ninja lava displacement LOD downsample"),
                source: wgpu::ShaderSource::Wgsl(include_str!("lod_snapshot.wgsl").into()),
            });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Ninja lava displacement LOD downsample"), layout: None,
                module: &shader, entry_point: Some("main"), compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            });
            let layout = pipeline.get_bind_group_layout(0);
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Ninja lava LOD periodic linear sampler"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                min_filter: wgpu::FilterMode::Linear,
                mag_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let groups = std::array::from_fn(|i| device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Ninja lava LOD downsample"), layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(tile) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(self.view(i)) },
                ],
            }));
            if let Err(error) = jka_river::river_ninja::checked_scope(scope) {
                log::warn!("[NINJA LAVA] dynamic mesh LOD unavailable ({error})");
                self.failed = true;
                return [0.0; 4];
            }
            self.pipeline = Some((pipeline, groups));
        }
        let (pipeline, groups) = self.pipeline.as_ref().expect("initialized above");
        for (i, snapshot) in self.snapshots.iter_mut().enumerate() {
            let hz = crate::ocean::mesh_lod_update_hz(48.0, i);
            if !snapshot.valid { snapshot.due = now; }
            if snapshot.valid && !stepped { continue; }
            if !crate::ocean::ocean_lod_deadline(&mut snapshot.due, now, hz) { continue; }
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Ninja lava LOD displacement snapshot"), timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &groups[i], &[]);
            pass.dispatch_workgroups(snapshot.size[0].div_ceil(8), snapshot.size[1].div_ceil(8), 1);
            snapshot.time = time;
            snapshot.valid = true;
        }
        [1.0, self.snapshots[0].time, self.snapshots[1].time, 0.0]
    }
}

// A 128-cell native grid, with the original lava cell budget as its finest
// scale. The sqrt(2) accounts for the diagonal of a square lattice. 128 x 10
// keeps the 256 x 9 finest cell and outer reach but puts every 2:1 ring step at
// half the distance (segments must be a power of two).
const SEGMENTS: u32 = 128;
const LEVELS: usize = 10;
const RECENTER_UNITS: f32 = 256.0;
const MIN_NEAR_RADIUS: f32 = 1024.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    frames: [[f32; 4]; 10],
    first: usize,
    outer: usize,
    scale: f32,
    centre: [f32; 2],
}

fn key(body: &super::exposure::LavaBody, cell: f32, camera: glam::Vec3) -> Option<Key> {
    // The native mesh is planar. Keep the existing exact barycentric mesh for
    // slopes, warped patches and bodies grouped at slightly different heights.
    if (body.max[1] - body.min[1]).abs() > 0.001 { return None; }
    let map = Clipmap::new(SEGMENTS, LEVELS);
    let scale = cell / (std::f32::consts::SQRT_2 * map.cell(0) as f32);
    if !scale.is_finite() || scale <= 0.0 { return None; }
    let eye = [camera.x, camera.z];
    let nearest = body.footprint.closest_point(eye)?;
    let distance = (eye[0] - nearest[0]).hypot(eye[1] - nearest[1]).hypot(camera.y - body.plane);
    let centre = body.footprint.closest_point(eye.map(|v| (v / RECENTER_UNITS).round() * RECENTER_UNITS))?;
    let near = MIN_NEAR_RADIUS.max(map.half(0) as f32 * scale);
    // The native distance-selected centre fill, but deliberately hold the
    // finest level longer than the ocean's ordinary projected-detail policy.
    let mut first = 0;
    while first < 3 && first + 1 < map.levels && distance >= near * (1u32 << first) as f32 {
        first += 1;
    }
    let radius = (body.min[0] - centre[0]).abs().max((body.max[0] - centre[0]).abs())
        .max((body.min[2] - centre[1]).abs()).max((body.max[2] - centre[1]).abs());
    // A small nearby pool has no useful outer rings: retain the original
    // exact geometry and avoid any clipmap preparation for it.
    if first == 0 && radius <= map.half(0) as f32 * scale - 2.0 * RECENTER_UNITS {
        return None;
    }
    // Leave one native cell of room for the per-level frame snapping. Never
    // truncate an unusually large pool; use the original mesh if it cannot fit.
    let outer = (first..map.levels).find(|&l| (map.half(l) - map.cell(l)) as f32 * scale >= radius)?;
    let frames = map.frames(f64::from(centre[0] / scale), f64::from(centre[1] / scale));
    Some(Key { frames, first, outer, scale, centre })
}

struct CpuMesh {
    vertices: Vec<LavaVertex>,
    indices: Vec<u32>,
    draws: Vec<LavaDraw>,
}

struct NativeMesh {
    key: Key,
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    draws: Vec<LavaDraw>,
    visible: Vec<u32>,
}

impl NativeMesh {
    fn upload(device: &wgpu::Device, queue: &wgpu::Queue, old: Option<Self>, key: Key,
        mut mesh: CpuMesh, visibility: Option<&jka_assets::bsp::Visibility>) -> Option<Self> {
        if mesh.indices.is_empty() { return None; }
        for draw in &mut mesh.draws {
            draw.leaves = visibility.and_then(|vis| {
                let (lo, hi) = super::exposure::bsp_bounds(draw.min, draw.max);
                vis.box_leaves(lo, hi)
            });
        }
        // Reuse GPU allocations across snapped-centre changes; grow only when
        // the active topology outgrows its buffer. Old draws are not submitted
        // after publishing the new CPU/GPU pair.
        fn upload(device: &wgpu::Device, queue: &wgpu::Queue, old: Option<wgpu::Buffer>,
            bytes: &[u8], usage: wgpu::BufferUsages, label: &str) -> wgpu::Buffer {
            if let Some(buffer) = old.filter(|b| b.size() >= bytes.len() as u64) {
                queue.write_buffer(&buffer, 0, bytes);
                buffer
            } else {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label), contents: bytes, usage: usage | wgpu::BufferUsages::COPY_DST,
                })
            }
        }
        log::debug!("[NINJA LAVA] native clipmap levels {}..{}, {} vertices, {} triangles", key.first, key.outer, mesh.vertices.len(), mesh.indices.len() / 3);
        let (vertex, index, visible) = old.map_or((None, None, Vec::new()), |m| (Some(m.vertex), Some(m.index), m.visible));
        let vertex = upload(device, queue, vertex, bytemuck::cast_slice(&mesh.vertices), wgpu::BufferUsages::VERTEX, "Lava native clipmap vertices");
        let index = upload(device, queue, index, bytemuck::cast_slice(&mesh.indices), wgpu::BufferUsages::INDEX, "Lava native clipmap indices");
        Some(Self { key, vertex, index, draws: mesh.draws, visible })
    }
}

#[derive(Default)]
struct BodyMesh {
    mesh: Option<NativeMesh>,
    // Avoid retrying a genuinely empty/invalid topology every frame.
    attempted: Option<Key>,
    active: bool,
}

pub(super) struct Clipmaps {
    cell: f32,
    bodies: Vec<BodyMesh>,
    wanted: Vec<bool>,
    next_body: usize,
    grid: Option<Arc<ClassicEntityLightGrid>>,
    // At most one rebuild in flight per loaded lava map. A worker can finish
    // after map unload safely: its receiver and old buffers are then gone.
    pending: Option<(usize, Key, mpsc::Receiver<CpuMesh>)>,
}

impl Clipmaps {
    pub(super) fn new(cell: f32, bodies: usize) -> Self {
        Self { cell, bodies: (0..bodies).map(|_| BodyMesh::default()).collect(), wanted: vec![false; bodies], next_body: 0, grid: None, pending: None }
    }

    pub(super) fn active(&self, body: u32) -> bool {
        self.bodies.get(body as usize).is_some_and(|b| b.active)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, exposure: &Arc<LavaExposure>,
        grid: Option<&ClassicEntityLightGrid>, visibility: Option<&jka_assets::bsp::Visibility>,
        original_draws: &[LavaDraw], original_visible: &[u32], camera: glam::Vec3,
        view_proj: glam::Mat4, pvs: Option<&jka_assets::bsp::Visibility>, cluster: Option<usize>, area_mask: Option<&[u8; 32]>) {
        if !clipmap_enabled() {
            for b in &mut self.bodies { b.active = false; }
            return;
        }
        if let Some((body, key, receiver)) = self.pending.take() {
            match receiver.try_recv() {
                Ok(cpu) => {
                    let b = &mut self.bodies[body];
                    b.mesh = NativeMesh::upload(device, queue, b.mesh.take(), key, cpu, visibility);
                    b.attempted = Some(key);
                }
                Err(mpsc::TryRecvError::Empty) => self.pending = Some((body, key, receiver)),
                Err(mpsc::TryRecvError::Disconnected) => { self.bodies[body].attempted = Some(key); }
            }
        }
        self.wanted.fill(false);
        for &index in original_visible {
            if let Some(b) = self.wanted.get_mut(original_draws[index as usize].body as usize) { *b = true; }
        }
        let count = self.bodies.len();
        // Round-robin admission: a moving camera over one huge body must not
        // starve the other visible pools' first topology jobs.
        let start = self.next_body;
        for offset in 0..count {
            let body = (start + offset) % count;
            let state = &mut self.bodies[body];
            state.active = false;
            if !self.wanted[body] { continue; }
            let Some(key) = key(&exposure.bodies[body], self.cell, camera) else { continue; };
            if let Some(mesh) = state.mesh.as_mut() {
                // Every cached mesh covers the entire exact pool. A nearby
                // camera may reuse it while a worker re-centres, but never
                // keep a coarse fill after the eye moves back into fine range.
                let shift = (key.centre[0] - mesh.key.centre[0]).hypot(key.centre[1] - mesh.key.centre[1]);
                state.active = mesh.key.first <= key.first && shift <= RECENTER_UNITS * 2.0;
                if state.active {
                    mesh.visible.clear();
                    for (i, draw) in mesh.draws.iter().enumerate() {
                        if super::lava_draw_visible(draw, pvs, cluster, area_mask, view_proj) {
                            mesh.visible.push(i as u32);
                        }
                    }
                }
            }
            if self.pending.is_none() && state.attempted != Some(key) {
                if self.grid.is_none() { self.grid = grid.cloned().map(Arc::new); }
                let grid = self.grid.clone();
                let exposure = Arc::clone(exposure);
                let (tx, rx) = mpsc::channel();
                rayon::spawn(move || { let _ = tx.send(build_native_mesh(&exposure, body, key, grid.as_deref())); });
                self.pending = Some((body, key, rx));
                self.next_body = (body + 1) % count;
            }
        }
    }

    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, view_proj: glam::Mat4) {
        for body in self.bodies.iter().filter(|b| b.active) {
            let Some(mesh) = body.mesh.as_ref() else { continue; };
            pass.set_vertex_buffer(0, mesh.vertex.slice(..));
            pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint32);
            for draw in mesh.visible.iter().map(|&i| &mesh.draws[i as usize]) {
                if super::aabb_intersects_clip_frustum(draw.min, draw.max, view_proj) {
                    pass.draw_indexed(draw.indices.clone(), 0, 0..1);
                }
            }
        }
    }
}

// Convex triangle/triangle clipping in f64. A triangle intersected with a
// triangle has at most six vertices; stack arrays avoid per-cell allocation.
// The native mesh remains exact at pool shores and holes rather than relying
// on a bounding rectangle or a fragment discard at a displaced edge.
fn clip_triangle(subject: [[f32; 2]; 3], boundary: [[f32; 2]; 3]) -> ([glam::DVec2; 8], usize) {
    use glam::DVec2;
    let to_d = |p: [f32; 2]| DVec2::new(f64::from(p[0]), f64::from(p[1]));
    let boundary = boundary.map(to_d);
    let orientation = (boundary[1] - boundary[0]).perp_dot(boundary[2] - boundary[0]);
    let mut a = [DVec2::ZERO; 8];
    if orientation.abs() <= 1.0e-10 { return (a, 0); }
    for (dst, src) in a.iter_mut().zip(subject) { *dst = to_d(src); }
    let mut count = 3;
    let mut b = [DVec2::ZERO; 8];
    for edge in 0..3 {
        if count == 0 { break; }
        let origin = boundary[edge];
        let direction = boundary[(edge + 1) % 3] - origin;
        let signed = |p| direction.perp_dot(p - origin) * orientation.signum();
        let mut out = 0;
        for i in 0..count {
            let p = a[i];
            let q = a[(i + 1) % count];
            let dp = signed(p);
            let dq = signed(q);
            if dp >= 0.0 { b[out] = p; out += 1; }
            if (dp < 0.0 && dq > 0.0) || (dp > 0.0 && dq < 0.0) {
                // Canonical endpoint order gives adjacent triangles the same
                // rounded intersection along their shared lattice edge.
                let (p, q, dp, dq) = if (p.x, p.y) <= (q.x, q.y) { (p,q,dp,dq) } else { (q,p,dq,dp) };
                b[out] = p + (q - p) * (dp / (dp - dq)); out += 1;
            }
        }
        std::mem::swap(&mut a, &mut b);
        count = out;
    }
    (a, count)
}

fn build_native_mesh(exposure: &LavaExposure, body_index: usize, key: Key, grid: Option<&ClassicEntityLightGrid>) -> CpuMesh {
    let body = &exposure.bodies[body_index];
    let map = Clipmap::new(SEGMENTS, LEVELS);
    // Same sparse native topology used by Blue Water's submerged mesh. Do not
    // add the underwater-specific distance decimation; only the actual 2:1
    // rings reduce lava geometry (near infinity keeps each ring's native cells).
    let lattice = submerged_indices(map, key.first, key.outer, &key.frames,
        SubmergedDetail { eye: [0.0; 2], near: f32::INFINITY, opaque: f32::INFINITY, growth: 0.0 },
        |lo, hi| body.footprint.rect_may_contain(lo.map(|x| x * key.scale), hi.map(|x| x * key.scale)));
    let mut vertices = Vec::new();
    let mut unique = HashMap::<[u32; 2], u32>::new();
    let mut chunks = BTreeMap::<(i32, i32), Vec<u32>>::new();
    for tri in lattice.chunks_exact(3) {
        let points = [tri[0], tri[1], tri[2]].map(|i| snapped_vertex_position(map, &key.frames, i).map(|x| x * key.scale));
        let lo = [0, 1].map(|a| points.iter().map(|p| p[a]).fold(f32::INFINITY, f32::min));
        let hi = [0, 1].map(|a| points.iter().map(|p| p[a]).fold(f32::NEG_INFINITY, f32::max));
        if hi[0] <= lo[0] || hi[1] <= lo[1] { continue; }
        let centre = [0, 1].map(|a| (lo[a] + hi[a]) * 0.5);
        let radius = ((hi[0] - lo[0]).max(hi[1] - lo[1])) * 0.5 + body.grid.cell;
        if exposure.solid_around(body_index, centre[0], centre[1], radius) { continue; }
        body.footprint.visit_triangles(lo, hi, |authored| {
            let (polygon, n) = clip_triangle(points, *authored);
            for i in 1..n.saturating_sub(1) {
                let p = [polygon[0], polygon[i], polygon[i + 1]];
                if (p[1] - p[0]).perp_dot(p[2] - p[0]).abs() <= 1.0e-8 { continue; }
                let centroid = (p[0] + p[1] + p[2]) / 3.0;
                let chunk = ((centroid.x as f32 / CHUNK_UNITS).floor() as i32, (centroid.y as f32 / CHUNK_UNITS).floor() as i32);
                let ids = p.map(|p| {
                    let pos = [p.x as f32, body.plane, p.y as f32];
                    let bits = [pos[0], pos[2]].map(|v| if v == 0.0 { 0 } else { v.to_bits() });
                    *unique.entry(bits).or_insert_with(|| {
                        let id = vertices.len() as u32;
                        let (ambient, directed, light_dir) = super::lava_vertex_light(grid, glam::Vec3::from_array(pos));
                        vertices.push(LavaVertex { position: pos, normal: [0.0, 1.0, 0.0], ambient, directed, light_dir, tint: body.hue });
                        id
                    })
                });
                if ids[0] != ids[1] && ids[1] != ids[2] && ids[2] != ids[0] {
                    chunks.entry(chunk).or_default().extend_from_slice(&ids);
                }
            }
        });
    }
    let mut indices = Vec::with_capacity(chunks.values().map(Vec::len).sum());
    let mut draws = Vec::with_capacity(chunks.len());
    for chunk in chunks.into_values() {
        let first = indices.len() as u32;
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &i in &chunk {
            let p = vertices[i as usize].position;
            for a in 0..3 { min[a] = min[a].min(p[a] - WPO_MARGIN_UNITS); max[a] = max[a].max(p[a] + WPO_MARGIN_UNITS); }
        }
        indices.extend_from_slice(&chunk);
        draws.push(LavaDraw { body: body_index as u32, indices: first..indices.len() as u32, min, max, leaves: None });
    }
    CpuMesh { vertices, indices, draws }
}
