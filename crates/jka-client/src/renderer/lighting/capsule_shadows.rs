//! Independent UE-style capsule shadows: model-space cached fits, half-resolution
//! tiled visibility and a depth-tested receiver mask. Optional indexed mesh BVH. No shadow-map rendering.
use crate::renderer::world::types::WorldGpu;
use crate::renderer::{
    DynamicModelAlphaMode, DynamicModelRenderer, DynamicModelSurface, EntityDlight, EntitySunRelight,
    Ghoul2GpuSkinning, Mat4, ModelGeometrySource, Vec3, sample_entity_classic_light, scene,
};
use jka_movement::{TraceQuery, TraceWorld};
use crate::renderer::models::native::{self, Variant, VertexStage};
use bytemuck::{Pod, Zeroable};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

const MAX_GROUPS: usize = 64;
const MAX_CAPSULES: usize = 24;
const MAX_ASSETS: usize = 256;
// 32 MiB hard cap; indices are encoded as exact numeric f32 values in the
// shared two-vec4 shape stream. Only mesh mode can grow beyond capsule capacity.
const MAX_SHAPE_RECORDS: usize = 1_048_576;
const DIRECT_RANGE: f32 = 128.0; // lightgrid + lamp light
const SUN_RANGE: f32 = 512.0;
// Cone growth per unit along each light (penumbra). The sun is nearly a
// point with slow growth; a configurable softness floor hides proxy edges.
// The grid/lamp light is a wider estimate.
// Restore the local-light profile from the original combined integrator.
const GRID_CONE: f32 = 0.12;
const CONE_GROWTH_LIMIT: f32 = DIRECT_RANGE;
// Retain the efficient V4 world receiver/filter for capsule geometry.
// All geometries now use the same independent light selector.
const CAPSULE_DIRECT_REFERENCE_V4: bool = true;
const MAX_DIRECT_LIGHTS: usize = 4;
const CACHE_VERSION: u32 = 2; // Dominant-bone V3 fit layout is unchanged.
const TILE: u32 = 8; // 8x8 half-res pixels = 16x16 full-res.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Fit {
    a: [f32; 3],
    bone: u32,
    b: [f32; 3],
    radius: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Capsule {
    a: [f32; 4],
    b: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DirectLight {
    // xyz = direction (0/2) or position (1); w = type (2 = mapped sun).
    source: [f32; 4],
    // weight, maximum reach, positional cutoff, reserved.
    params: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Group {
    rect: [f32; 4],    // NDC lower left / upper right
    light: [f32; 4],   // toward the sun (grid light without one), unused
    params: [f32; 4],  // any direct, unused, sun range, unused
    span: [u32; 4],    // first record, record count; z = V4 direct reference, w = independent direct-light count
    low: [f32; 4],     // xyz caster bounds, w minimum direct softness radius
    high: [f32; 4],    // xyz caster bounds, w local-light weight without a visibility map
    grid: [f32; 4],    // toward the lightgrid + lamp light, its range
    weights: [f32; 4], // sun, sun cone growth, grid where the sun is blocked, grid cone growth
    lights: [DirectLight; MAX_DIRECT_LIGHTS],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraData {
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    view_proj: [[f32; 4]; 4],
    tile: [u32; 4],
    sun_view_proj: [[f32; 4]; 4],
    sun: [f32; 4], // toward the authored sun, 1 when its cached map is bound
    screen: [f32; 4], // render width, height
}

pub(in crate::renderer) struct CapsuleFrame {
    groups: Vec<Group>,
    capsules: Vec<Capsule>,
    pub(in crate::renderer) direct_caster_entities: HashSet<u16>,
    contact_lights: HashMap<u16, ([DirectLight; MAX_DIRECT_LIGHTS], usize)>,
    mode: u8,
    debug: bool,
    mesh: bool,
}
impl CapsuleFrame {
    pub(in crate::renderer) fn has_draws(&self) -> bool { !self.groups.is_empty() }
}
struct FitSource<'a> {
    key: &'a Arc<str>,
    vertices: &'a Arc<Vec<crate::renderer::Ghoul2GpuVertex>>,
}
struct Asset {
    // Weak references invalidate resident keys even if a PK3 is replaced at
    // the same path. Disk identity additionally hashes the actual geometry.
    sources: Vec<Weak<Vec<crate::renderer::Ghoul2GpuVertex>>>,
    fits: Vec<Fit>,
}
struct ReceiverPipeline {
    stage: VertexStage,
    raw: u8, // 0 normal, 1 fixture, 2 RT
    pipeline: Option<wgpu::RenderPipeline>,
}
struct Gpu {
    shader_input_mode: u8,
    format: wgpu::TextureFormat,
    samples: u32,
    width: u32,
    height: u32,
    evaluate_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    debug_layout: wgpu::BindGroupLayout,
    evaluate: [Option<wgpu::ComputePipeline>; 2],
    composite: [Option<wgpu::RenderPipeline>; 2],
    debug_pipeline: Option<wgpu::RenderPipeline>,
    camera: wgpu::Buffer,
    capsules: wgpu::Buffer,
    shape_capacity: usize,
    groups: wgpu::Buffer,
    tiles: wgpu::Buffer,
    // Indirect draw args (6 vertices, shadowed-tile count) followed by the
    // packed tiles the evaluate pass found shadowed; the composite draws
    // only those tiles.
    active: wgpu::Buffer,
    _receiver: wgpu::Texture,
    receiver: wgpu::TextureView,
    _half: wgpu::Texture,
    half: wgpu::TextureView,
    receiver_pipelines: [Option<ReceiverPipeline>; 6],
}
pub(in crate::renderer) struct CapsuleShadows {
    directory: PathBuf,
    assets: HashMap<(Vec<Arc<str>>, u64), Asset>,
    gpu: Option<Gpu>,
    // Contact opacity only: no temporal filtering of the actual sun shadow.
    contact_history: HashMap<u16, ContactHistory>,
}
struct ContactHistory {
    map: u64,
    center: Vec3,
    scale: f32,
    target: f32,
    sample_center: Vec3,
    sampled: std::time::Instant,
    updated: std::time::Instant,
}

/// r_capsuleShadowDebug light log: at most once per second, first 4 groups.
fn debug_log_due(group: usize) -> bool {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if group >= 4 {
        return false;
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if group == 0 {
        if last.is_some_and(|t| t.elapsed().as_secs_f32() < 1.0) {
            return false;
        }
        *last = Some(std::time::Instant::now());
        return true;
    }
    last.is_some_and(|t| t.elapsed().as_secs_f32() < 0.01)
}
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn contact_ray_clear(world: &mut jka_movement::CollisionWorld, start: Vec3, end: Vec3, sky_ok: bool) -> bool {
    let hit = world.trace(TraceQuery {
        start: scene::jka_position(start.to_array()), end: scene::jka_position(end.to_array()),
        mins: [0.0; 3], maxs: [0.0; 3], pass_entity: jka_movement::ENTITY_NONE,
        mask: (jka_assets::bsp::CONTENTS_SOLID | jka_assets::bsp::CONTENTS_TERRAIN) as i32,
    });
    hit.start_solid == 0 && hit.all_solid == 0 && (hit.fraction >= 0.9999
        || (sky_ok && hit.surface_flags as u32 & jka_assets::bsp::SURF_SKY != 0))
}
fn fingerprint(skins: &[FitSource<'_>], joint_key: u64) -> u64 {
    // Stable across launches, unlike DefaultHasher; include geometry and all
    // weights, and version separately in the filename. No trust in the qpath.
    let mut h = 0xcbf29ce484222325u64;
    let mut add = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    };
    add(&joint_key.to_le_bytes());
    for s in skins {
        add(s.key.as_bytes());
        add(&[0]);
        add(&(s.vertices.len() as u64).to_le_bytes());
        for v in s.vertices.iter() {
            for x in v.position {
                add(&x.to_bits().to_le_bytes());
            }
            for x in v.bone_indices {
                add(&x.to_le_bytes());
            }
            for x in v.weights {
                add(&x.to_bits().to_le_bytes());
            }
            add(&v.weight_count.to_le_bytes());
        }
    }
    h
}
fn fit_model(skins: &[FitSource<'_>], bone_count: usize) -> Vec<Fit> {
    let mut points: BTreeMap<u32, Vec<Vec3>> = BTreeMap::new();
    for s in skins {
        for v in s.vertices.iter() {
            let p = Vec3::from_array(v.position);
            if !p.is_finite() || v.weight_count == 0 {
                continue;
            }
            let count = v.weight_count.min(4) as usize;
            let mut best = (0, f32::NEG_INFINITY);
            let mut sum = 0.0;
            for i in 0..count {
                let w = if i + 1 == count {
                    1.0 - sum
                } else {
                    v.weights[i]
                };
                sum += w;
                if w > best.1 {
                    best = (i, w);
                }
            }
            let bone = v.bone_indices[best.0];
            if bone < bone_count as u32 {
                points.entry(bone).or_default().push(p);
            }
        }
    }
    let mut fits = Vec::new();
    for (bone, ps) in points {
        if ps.len() < 4 {
            continue;
        }
        let mean = ps.iter().copied().sum::<Vec3>() / ps.len() as f32;
        // Principal axis, by power iteration of the point covariance. Starting
        // on the longest variance axis avoids a perpendicular initial vector.
        let mut covariance = [Vec3::ZERO; 3];
        for &p in &ps {
            let d = p - mean;
            covariance[0] += d * d.x;
            covariance[1] += d * d.y;
            covariance[2] += d * d.z;
        }
        let mut axis = [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .max_by(|a, b| {
                let variance = |v: Vec3| {
                    (covariance[0] * v.x + covariance[1] * v.y + covariance[2] * v.z).dot(v)
                };
                variance(*a).total_cmp(&variance(*b))
            })
            .unwrap_or(Vec3::Z);
        for _ in 0..8 {
            axis = (covariance[0] * axis.x + covariance[1] * axis.y + covariance[2] * axis.z)
                .try_normalize()
                .unwrap_or(axis);
        }
        let mut radial = Vec::with_capacity(ps.len());
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for p in ps {
            let d = p - mean;
            let t = d.dot(axis);
            lo = lo.min(t);
            hi = hi.max(t);
            radial.push((d - axis * t).length());
        }
        radial.sort_unstable_by(f32::total_cmp);
        // Trim rare vertices (cloth spikes etc.); this is a proxy, not collision.
        let radius = radial[(radial.len() - 1) * 9 / 10].max(0.5);
        let mid = (lo + hi) * 0.5;
        let a = mean + axis * (lo + radius).min(mid);
        let b = mean + axis * (hi - radius).max(mid);
        if radius.is_finite() && radius < 128.0 && a.is_finite() && b.is_finite() {
            let importance = radius * radius * ((b - a).length() + radius);
            fits.push((
                importance,
                Fit {
                    a: a.to_array(),
                    b: b.to_array(),
                    bone,
                    radius,
                },
            ));
        }
    }
    fits.sort_by(|a, b| b.0.total_cmp(&a.0));
    fits.into_iter()
        .take(MAX_CAPSULES)
        .map(|(_, f)| f)
        .collect()
}

fn read_fits(path: &Path, bone_count: usize) -> Option<Vec<Fit>> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() < 8 || meta.len() > (8 + MAX_CAPSULES * 32) as u64 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 8
        || bytes.len() > 8 + MAX_CAPSULES * 32
        || &bytes[..4] != b"DJKC"
        || u32::from_le_bytes(bytes[4..8].try_into().ok()?) != CACHE_VERSION
        || (bytes.len() - 8) % 32 != 0
    {
        return None;
    }
    let fits: Vec<Fit> = bytes[8..]
        .chunks_exact(32)
        .map(bytemuck::pod_read_unaligned)
        .collect();
    if fits.iter().any(|f| {
        f.bone as usize >= bone_count
            || !f.radius.is_finite()
            || f.radius <= 0.0
            || f.radius >= 128.0
            || !Vec3::from_array(f.a).is_finite()
            || !Vec3::from_array(f.b).is_finite()
    }) {
        return None;
    }
    Some(fits)
}
fn write_fits(path: &Path, fits: &[Fit]) {
    if let Some(dir) = path.parent() {
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
    }
    let mut bytes = b"DJKC".to_vec();
    bytes.extend(CACHE_VERSION.to_le_bytes());
    bytes.extend(bytemuck::cast_slice(fits));
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
    let _ = std::fs::remove_file(tmp);
}
fn transform(s: &Ghoul2GpuSkinning, bone: u32, p: [f32; 3]) -> Option<Vec3> {
    let b = s.bones.get(bone as usize)?;
    let row = |r: [f32; 4]| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3];
    let q = Vec3::new(row(b.row0), row(b.row1), row(b.row2));
    let w = Vec3::from_array(s.origin)
        + Vec3::from_array(s.axis[0]) * q.x
        + Vec3::from_array(s.axis[1]) * q.y
        + Vec3::from_array(s.axis[2]) * q.z;
    Some(Vec3::from_array(scene::render_position(w.to_array())))
}
// Exact weighted Ghoul2 bone skinning for the submitted indexed triangles.
// This is a CPU reference path; it does not read the GPU vertex buffer back.
fn mesh_vertex(s: &Ghoul2GpuSkinning, v: &crate::renderer::Ghoul2GpuVertex) -> Option<Vec3> {
    let n = v.weight_count.clamp(1, 4) as usize;
    let mut q = [Vec3::ZERO; 4];
    for i in 0..n {
        let b = s.bones.get(v.bone_indices[i] as usize)?;
        let row = |r: [f32; 4]| r[0]*v.position[0]+r[1]*v.position[1]+r[2]*v.position[2]+r[3];
        q[i] = Vec3::new(row(b.row0), row(b.row1), row(b.row2));
    }
    let w = v.weights;
    let mut p = match n {
        1 => q[0],
        2 => (q[0]-q[1])*w[0]+q[1],
        3 => q[0]*w[0]+q[1]*w[1]+q[2]*(1.0-w[0]-w[1]),
        _ => q[0]*w[0]+q[1]*w[1]+q[2]*w[2]+q[3]*(1.0-w[0]-w[1]-w[2]),
    };
    if v.jiggle_weight > 0.0 {
        if let Some(o) = s.jiggle_offsets.get(v.jiggle_region as usize) {
            let mut weight = v.jiggle_weight;
            if v.jiggle_coord.abs() < 2.0 {
                let bottom = s.jiggle_offsets[0][3]; let top = s.jiggle_offsets[1][3];
                weight *= smoothstep(-0.70+bottom, -0.15+bottom, v.jiggle_coord);
                if top < 0.0 { weight *= 1.0-smoothstep(0.65+top, 1.0+top, v.jiggle_coord); }
            }
            p += Vec3::new(o[0],o[1],o[2])*weight;
        }
    }
    if s.bulge_height != 0.0 {
        let b = s.bones.get(v.bone_indices[0] as usize)?;
        let row = |r: [f32; 4]| r[0]*v.normal[0]+r[1]*v.normal[1]+r[2]*v.normal[2];
        p += Vec3::new(row(b.row0),row(b.row1),row(b.row2)).try_normalize().unwrap_or(Vec3::ZERO)*s.bulge_height;
    }
    let w = Vec3::from_array(s.origin)+Vec3::from_array(s.axis[0])*p.x+Vec3::from_array(s.axis[1])*p.y+Vec3::from_array(s.axis[2])*p.z;
    let p = Vec3::from_array(scene::render_position(w.to_array()));
    p.is_finite().then_some(p)
}
#[derive(Clone, Copy)]
struct MeshTriangle { a: Vec3, b: Vec3, c: Vec3 }
impl MeshTriangle {
    fn center(self) -> Vec3 { (self.a+self.b+self.c)/3.0 }
}
fn append_mesh_triangles(s: &Ghoul2GpuSkinning, vertices: &[crate::renderer::Ghoul2GpuVertex], indices: &[u32], out: &mut Vec<MeshTriangle>) {
    let points: Vec<_> = vertices.iter().map(|v| mesh_vertex(s,v)).collect();
    // Two-sided authored surfaces can contain reverse-winding duplicates.
    let mut seen = std::collections::HashSet::new();
    for t in indices.chunks_exact(3) {
        let mut key = [t[0],t[1],t[2]]; key.sort_unstable();
        if !seen.insert(key) { continue; }
        let get = |i:u32| points.get(i as usize).copied().flatten();
        let (Some(a),Some(b),Some(c)) = (get(t[0]),get(t[1]),get(t[2])) else { continue; };
        if (b-a).cross(c-a).length_squared() > 1e-10 { out.push(MeshTriangle{a,b,c}); }
    }
}
fn mesh_bounds(tris: &[MeshTriangle]) -> (Vec3, Vec3) {
    tris.iter().fold((Vec3::splat(f32::INFINITY),Vec3::splat(f32::NEG_INFINITY)), |(lo,hi),t| {
        (lo.min(t.a).min(t.b).min(t.c),hi.max(t.a).max(t.b).max(t.c))
    })
}
// Preorder threaded BVH. Node: min.xyz / escape index, max.xyz / leaf count.
// Leaf triangles: two records, a.xyz, b.xyz, then c.xyz. Internal children
// immediately follow their parent. Misses jump to escape; no GPU stack needed.
fn append_mesh_bvh(tris: &mut [MeshTriangle], out: &mut Vec<Capsule>) {
    let node = out.len();
    let (lo,hi) = mesh_bounds(tris);
    out.push(Capsule::zeroed());
    let count = if tris.len() <= 4 {
        for t in tris.iter() {
            out.push(Capsule{a:t.a.extend(0.0).to_array(),b:t.b.extend(0.0).to_array()});
            out.push(Capsule{a:t.c.extend(0.0).to_array(),b:[0.0;4]});
        }
        tris.len()
    } else {
        let extent = hi-lo;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {0} else if extent.y >= extent.z {1} else {2};
        let mid = tris.len()/2;
        tris.select_nth_unstable_by(mid, |a,b| a.center()[axis].total_cmp(&b.center()[axis]));
        let (a,b) = tris.split_at_mut(mid);
        append_mesh_bvh(a,out); append_mesh_bvh(b,out);
        0
    };
    out[node] = Capsule{a:lo.extend(out.len() as f32).to_array(),b:hi.extend(count as f32).to_array()};
}
impl CapsuleShadows {
    pub(in crate::renderer) fn new(base: &Path) -> Self {
        Self {
            directory: jka_assets::pk3::dinurdojk_cache_directory(base).join("capsule_ao"),
            assets: HashMap::new(),
            gpu: None,
            contact_history: HashMap::new(),
        }
    }
    fn asset(&mut self, skins: &[FitSource<'_>], bone_count: usize) -> &[Fit] {
        let jk = 0;
        let key = (skins.iter().map(|s| Arc::clone(s.key)).collect(), jk);
        let current = self.assets.get(&key).is_some_and(|a| {
            a.sources
                .iter()
                .zip(skins)
                .all(|(w, s)| w.as_ptr() == Arc::as_ptr(s.vertices))
        });
        if !current {
            if self.assets.len() >= MAX_ASSETS {
                self.assets.clear();
            }
            let id = fingerprint(skins, jk);
            let path = self
                .directory
                .join(format!("v{CACHE_VERSION}-{id:016x}.cap"));
            let fits = match read_fits(&path, bone_count) {
                Some(f) => {
                    println!("[CAPSULE AO] cache hit {id:016x} ({} capsules)", f.len());
                    f
                }
                None => {
                    let f = fit_model(skins, bone_count);
                    write_fits(&path, &f);
                    println!("[CAPSULE AO] generated {id:016x} ({} capsules)", f.len());
                    f
                }
            };
            self.assets.insert(
                key.clone(),
                Asset {
                    sources: skins.iter().map(|s| Arc::downgrade(s.vertices)).collect(),
                    fits,
                },
            );
        }
        &self.assets[&key].fits
    }
    pub(in crate::renderer) fn prepare(
        &mut self,
        models: &[DynamicModelSurface],
        world: Option<&WorldGpu>,
        relight: Option<EntitySunRelight>,
        sun: Option<Vec3>,
        dlights: &[EntityDlight],
        transient_count: usize,
        lamp_sources: u32,
        mapped_sun: Option<Vec3>,
        max_lights: u8,
        mode: u8,
        geometry: u8,
        inflate: f32,
        extend: f32,
        min_softness: f32,
        direct_strength: f32,
        debug: bool,
        view_proj: Mat4,
        width: u32,
        height: u32,
    ) -> Option<CapsuleFrame> {
        // Every surface and material stage sharing the palette is one caster;
        // do not multiply darkness or refit the same geometry per shader stage.
        let mut poses: BTreeMap<(u16, usize, [u32; 3]), Vec<&Ghoul2GpuSkinning>> = BTreeMap::new();
        for m in models {
            if m.geometry_source != ModelGeometrySource::Ghoul2
                || !m.raster_visible
                || m.portal_only
                || m.authored_glow
                || !matches!(
                    m.alpha_mode,
                    DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask
                )
            {
                continue;
            }
            let Some(s) = m.ghoul2_gpu.as_ref() else {
                continue;
            };
            if s.bones.is_empty() || s.vertices.is_empty() || s.color[3] < 0.95 {
                continue;
            }
            poses
                .entry((
                    m.entity_num,
                    Arc::as_ptr(&s.bones) as usize,
                    s.origin.map(f32::to_bits),
                ))
                .or_default()
                .push(s);
        }
        let mut frame = CapsuleFrame {
            groups: Vec::new(),
            capsules: Vec::new(),
            direct_caster_entities: HashSet::new(),
            contact_lights: HashMap::new(),
            mode,
            debug,
            mesh: geometry != 0,
        };
        for ((entity_num, _, _), mut skins) in poses {
            if frame.groups.len() >= MAX_GROUPS {
                break;
            }
            skins.sort_unstable_by(|a, b| a.mesh_key.cmp(&b.mesh_key));
            skins.dedup_by(|a, b| a.mesh_key == b.mesh_key);
            // Use authored LOD 0 independent of camera distance. Unsupported
            // presenters retain their actual submitted geometry as fallback.
            let s = skins[0];
            let fit_sources: Vec<FitSource<'_>> = if frame.mesh { Vec::new() } else if let Some(proxy) = skins
                .iter()
                .find_map(|s| s.capsule_proxy.as_ref().filter(|p| !p.lowest && !p.meshes.is_empty()))
            {
                proxy
                    .meshes
                    .iter()
                    .map(|mesh| FitSource {
                        key: &mesh.key,
                        vertices: &mesh.vertices,
                    })
                    .collect()
            } else {
                skins
                    .iter()
                    .map(|s| FitSource {
                        key: &s.mesh_key,
                        vertices: &s.vertices,
                    })
                    .collect()
            };
            let start = frame.capsules.len();
            let mut low = Vec3::splat(f32::INFINITY);
            let mut high = Vec3::splat(f32::NEG_INFINITY);
            let mut base_low = Vec3::splat(f32::INFINITY);
            let mut base_high = Vec3::splat(f32::NEG_INFINITY);
            let scale = s
                .axis
                .iter()
                .map(|a| Vec3::from_array(*a).length())
                .fold(0.0f32, f32::max);
            let mut triangles = Vec::new();
            if frame.mesh {
                if let Some(proxy) = (geometry == 1).then(|| skins.iter().find_map(|s| s.capsule_proxy.as_ref().filter(|p| p.lowest && !p.meshes.is_empty()))).flatten() {
                    for m in &proxy.meshes {
                        append_mesh_triangles(s, &m.vertices, &m.indices, &mut triangles);
                    }
                } else {
                    // Presenters without independent authored LOD data retain
                    // their real current mesh, never a fitted capsule.
                    for skin in &skins {
                        append_mesh_triangles(skin, &skin.vertices, &skin.indices, &mut triangles);
                    }
                }
                if triangles.is_empty() { continue; }
                (low, high) = mesh_bounds(&triangles);
                base_low = low;
                base_high = high;
                // At most one node per triangle plus two triangle records;
                // this deliberately conservative bound avoids partial trees.
                if triangles.len().saturating_mul(4) > MAX_SHAPE_RECORDS.saturating_sub(start) { continue; }
            } else {
                for f in self.asset(&fit_sources, s.bones.len()) {
                    let (Some(a), Some(b)) = (transform(s, f.bone, f.a), transform(s, f.bone, f.b))
                    else {
                        continue;
                    };
                    let bone = &s.bones[f.bone as usize];
                    let bone_scale = [bone.row0, bone.row1, bone.row2]
                        .into_iter()
                        .map(|r| Vec3::new(r[0], r[1], r[2]).length())
                        .fold(0.0f32, f32::max);
                    let base_r = f.radius * scale * bone_scale;
                    let r = base_r * inflate;
                    if !a.is_finite()
                        || !b.is_finite()
                        || !r.is_finite()
                        || base_r <= 0.0
                        || base_r > 128.0
                    {
                        continue;
                    }
                    // Keep lightgrid sampling independent of the shape tuning.
                    base_low = base_low.min(a.min(b) - Vec3::splat(base_r));
                    base_high = base_high.max(a.max(b) + Vec3::splat(base_r));
                    // Keep disk fits immutable. Extend the animated spine at both ends;
                    // a degenerate spine is a sphere and remains one.
                    let delta = (b - a).try_normalize().unwrap_or(Vec3::ZERO) * (base_r * extend);
                    let (a, b) = (a - delta, b + delta);
                    low = low.min(a.min(b) - Vec3::splat(r));
                    high = high.max(a.max(b) + Vec3::splat(r));
                    // Preserve the padding/layout for the debug wireframe; no proximity mask.
                    frame.capsules.push(Capsule {
                        a: a.extend(r).to_array(),
                        b: b.extend(base_r).to_array(),
                    });
                }
            }
            if !frame.mesh && start == frame.capsules.len() {
                continue;
            }
            // A valid proxy owns the direct shadow even when its light weight
            // is zero or its influence is offscreen. Never resurrect a CSM
            // shadow merely because the capsule has no visible contribution.
            if mode & 1 != 0 { frame.direct_caster_entities.insert(entity_num); }
            let center = (base_low + base_high) * 0.5;
            let origin = scene::jka_position(center.to_array());
            let grid = world.and_then(|w| w.entity_light_grid.as_ref());
            let mut classic_light = grid.and_then(|g| sample_entity_classic_light(g, origin, relight));
            // Use the existing continuous baked-sun estimate and its residual
            // direction reconstruction. Never classify the whole blended grid
            // direction as sun at an arbitrary alignment/energy threshold.
            if relight.is_none() && grid.is_some_and(|g| !g.sun_relight_cached()) {
                if let (Some(l), Some(dir)) = (classic_light.as_mut(), grid.and_then(|g| g.map_toward_sun())) {
                    l.relight_sun(dir, dir, [1.0; 3]);
                }
            }
            let luma = |x: [f32; 3]| Vec3::from_array(x).dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(0.0);
            let elevation = |d: Vec3| smoothstep(0.0, 0.2, d.y);
            let base = if mode != 0 { direct_strength * 0.65 } else { 0.0 };
            let v4_direct = CAPSULE_DIRECT_REFERENCE_V4 && !frame.mesh && mode != 0;
            let mut lights = [DirectLight::zeroed(); MAX_DIRECT_LIGHTS];
            let mut light_count = 0usize;
            if base > 0.0 {
                let (sun_dir, sun_l, grid_dir, grid_l, ambient_l, coherence) = classic_light.map_or(
                    (sun.unwrap_or(Vec3::Y), if sun.is_some() { 0.65 } else { 0.0 }, Vec3::Y, 0.0, 0.35, 0.0),
                    |l| (Vec3::from_array(l.sun_direction), luma(l.sun_directed), Vec3::from_array(l.direction),
                        luma(l.directed), luma(l.ambient), l.direction_coherence.clamp(0.0, 1.0)),
                );
                let total = (sun_l + grid_l + ambient_l).max(1e-6);
                let mut candidates: Vec<(f32, usize, DirectLight)> = Vec::new();
                let mut transient_total = 0.0f32;
                for (index, dl) in dlights.iter().take(transient_count).enumerate() {
                    let distance = dl.position.distance(center);
                    if !distance.is_finite() || !dl.radius.is_finite() || dl.radius <= 0.0 || distance >= dl.radius + 32.0 || distance <= 1e-3 { continue; }
                    let energy = if let Some(exponent) = dl.radial_exponent {
                        (1.0 - (distance / dl.radius.max(1.0)).powi(2)).max(0.0).powf(exponent) * 255.0
                    } else { 16.0 * dl.radius.powi(2) / distance.max(16.0).powi(2) };
                    let energy = luma(dl.color.to_array()) * energy;
                    if !energy.is_finite() || energy <= 0.0 { continue; }
                    transient_total += energy;
                    candidates.push((energy, index, DirectLight {
                        source: dl.position.extend(1.0).to_array(), params: [0.0, DIRECT_RANGE, dl.radius, 0.0],
                    }));
                }
                let denominator = total + transient_total;
                for (energy, _, light) in &mut candidates { light.params[0] = base * *energy / denominator; }
                // Shadow-only lamp proxies are NOT represented by the entity
                // lightgrid. Their calibrated importance is independent of it.
                // Use the same power, emission and finite-range falloff as the
                // lamp selector, then map that score to bounded darkness.
                let mut lamp_scores = Vec::new();
                if lamp_sources != 0 {
                    if let Some(w) = world {
                        for index in super::local_shadows::select_relevant_shadow_lights(w, center, false, false, false, 0, lamp_sources) {
                            let Some(&lamp) = w.dynamic_lights.get(index) else { continue; };
                            let pos = Vec3::from_array(lamp.position);
                            let distance = pos.distance(center);
                            if !distance.is_finite() || distance <= 1e-3 || distance >= lamp.radius + DIRECT_RANGE { continue; }
                            let score = super::local_shadows::local_shadow_importance(lamp, center, false) * luma(lamp.color);
                            if score.is_finite() && score > 0.0 { lamp_scores.push((index, pos, lamp.radius, score)); }
                        }
                    }
                }
                // Soft saturation retains a nonzero ambient floor. Reference
                // score 0.12 is an artistic contrast calibration, not a unit
                // conversion to lightgrid irradiance (which is unavailable).
                let lamp_sum: f32 = lamp_scores.iter().map(|x| x.3).sum();
                let lamp_budget = (base * lamp_sum / (0.12 + lamp_sum)).min(0.85);
                for (index, pos, radius, score) in lamp_scores {
                    let weight = lamp_budget * score / lamp_sum;
                    candidates.push((score, transient_count + index, DirectLight {
                        source: pos.extend(1.0).to_array(), params: [weight, DIRECT_RANGE, radius + DIRECT_RANGE, 0.0],
                    }));
                }
                if let Some(dir) = sun_dir.try_normalize() {
                    // This comparison is between two map/settings directions,
                    // not a moving player's lightgrid direction. The authored
                    // receiver map handles actual sunlight visibility.
                    let mapped = mapped_sun.is_some_and(|d| d.dot(dir) > 0.995);
                    let weight = base * sun_l / denominator * elevation(dir);
                    candidates.push((sun_l, usize::MAX - 1, DirectLight {
                        source: dir.extend(if mapped { 2.0 } else { 0.0 }).to_array(),
                        params: [weight, SUN_RANGE, 0.0, 0.0],
                    }));
                }
                if let Some(dir) = grid_dir.try_normalize() {
                    // The blended residual is only a fallback. Fade it away
                    // as explicit lamps become reliable, rather than producing
                    // a second competing artificial shadow from the grid.
                    let weight = base * grid_l / denominator * coherence * elevation(dir)
                        * (1.0 - smoothstep(0.0, 0.35, lamp_budget));
                    candidates.push((grid_l, usize::MAX, DirectLight {
                        source: dir.extend(0.0).to_array(), params: [weight, DIRECT_RANGE, 0.0, 0.0],
                    }));
                }
                candidates.retain(|(_,_,l)| l.params[0].is_finite() && l.params[0] > 0.001);
                candidates.sort_by(|a,b| b.2.params[0].total_cmp(&a.2.params[0]).then_with(|| a.1.cmp(&b.1)));
                let budget = usize::from(max_lights.clamp(1, MAX_DIRECT_LIGHTS as u8));
                // Keep the sun in a multi-light budget when present, so a
                // nearby lamp cannot abruptly evict the solar direction.
                if budget > 1 {
                    if let Some(i) = candidates.iter().position(|(_,i,_)| *i == usize::MAX - 1) {
                        candidates.swap(0, i);
                        candidates[1..].sort_by(|a,b| b.2.params[0].total_cmp(&a.2.params[0]).then_with(|| a.1.cmp(&b.1)));
                    }
                }
                for (_, _, light) in candidates.into_iter().take(budget) {
                    lights[light_count] = light;
                    light_count += 1;
                }
                if debug && debug_log_due(frame.groups.len()) {
                    println!("[CAPSULE LIGHTS] entity {} sun {:.2} grid {:.2} lamp_score {:.3} lamp_budget {:.3}: {:?}", entity_num, sun_l, grid_l, lamp_sum, lamp_budget,
                        lights[..light_count].iter().map(|l| (l.source, l.params)).collect::<Vec<_>>());
                }
            }
            if mode & 1 != 0 {
                frame.contact_lights.insert(entity_num, (lights, light_count));
            }
            let direct = lights[..light_count].iter().map(|l| l.params[0]).sum::<f32>();
            if direct < 0.001 && !debug {
                frame.capsules.truncate(start);
                continue;
            }
            // Directional influence is swept away from the light;
            // near-plane-clipped bounds feed tile lists.
            let (mut lo, mut hi) = (low, high);
            if light_count > 0 {
                for light in &lights[..light_count] {
                    let source = Vec3::from_array([light.source[0],light.source[1],light.source[2]]);
                    let range = light.params[1];
                    let pad = Vec3::splat(20.0f32.max(min_softness).max(range.min(CONE_GROWTH_LIMIT)*GRID_CONE));
                    if light.source[3] == 1.0 {
                        // All points in the padded caster box project away
                        // from the source. Bound each normalized direction
                        // component using the minimum distance to the box.
                        // If the light is inside, fall back to the full sphere.
                        let padded_low = low - pad;
                        let padded_high = high + pad;
                        let nearest = source.clamp(padded_low, padded_high);
                        let min_dist = source.distance(nearest);
                        let (min_dir, max_dir) = if min_dist > 1e-3 {
                            (((padded_low-source)/min_dist).clamp(Vec3::splat(-1.0), Vec3::ZERO),
                             ((padded_high-source)/min_dist).clamp(Vec3::ZERO, Vec3::ONE))
                        } else { (Vec3::splat(-1.0), Vec3::ONE) };
                        lo = lo.min(padded_low + min_dir * range);
                        hi = hi.max(padded_high + max_dir * range);
                    } else {
                        let offset = -source * range;
                        lo = lo.min(low.min(low + offset) - pad);
                        hi = hi.max(high.max(high + offset) + pad);
                    }
                }
            }
            if !crate::renderer::aabb_intersects_clip_frustum(
                lo.to_array(),
                hi.to_array(),
                view_proj,
            ) {
                frame.capsules.truncate(start);
                continue;
            }
            let Some((x0, y0, x1, y1)) = clipped_rect(lo, hi, view_proj, width, height) else {
                frame.capsules.truncate(start);
                continue;
            };
            let rect = [
                (2.0 * x0 / width as f32 - 1.0).clamp(-1.0, 1.0),
                (1.0 - 2.0 * y1 / height as f32).clamp(-1.0, 1.0),
                (2.0 * x1 / width as f32 - 1.0).clamp(-1.0, 1.0),
                (1.0 - 2.0 * y0 / height as f32).clamp(-1.0, 1.0),
            ];
            if rect[0] >= rect[2] || rect[1] >= rect[3] {
                frame.capsules.truncate(start);
                continue;
            }
            // The independent list is the sole direct-light source. Legacy
            // uniform fields remain zero for the shared receiver ABI.
            if frame.mesh { append_mesh_bvh(&mut triangles, &mut frame.capsules); }
            frame.groups.push(Group {
                rect,
                light: [0.0; 4],
                params: [direct, 0.0, 0.0, 0.0],
                span: [start as u32, (frame.capsules.len() - start) as u32, u32::from(v4_direct), light_count as u32],
                low: low.extend(min_softness).to_array(),
                high: high.extend(0.0).to_array(),
                grid: [0.0; 4],
                weights: [0.0; 4],
                lights,
            });
        }
        (!frame.groups.is_empty() || !frame.direct_caster_entities.is_empty()).then_some(frame)
    }
    /// Scale the existing projected contact mark using the actual selected
    /// lights. A few collision rays estimate exposure for the fallback only;
    /// the direct sun shadow still uses GPU receiver visibility, not this fade.
    pub(in crate::renderer) fn contact_scale(
        &mut self, frame: Option<&CapsuleFrame>, world: &mut WorldGpu,
        entity: u16, center: Vec3, left: Vec3, up: Vec3,
    ) -> f32 {
        let now = std::time::Instant::now();
        let map = world.remap_asset_hash;
        // Collision exposure is only a contact-opacity estimate. Refresh at
        // ~30 Hz or after appreciable movement, not on every rendered frame.
        // Reset on teleports, map changes and reused/stale entity numbers.
        self.contact_history.retain(|_, h| h.map == map && now.duration_since(h.updated).as_secs_f32() < 0.5);
        let previous = self.contact_history.get(&entity);
        let reset = previous.is_none_or(|h| h.center.distance_squared(center) > 128.0 * 128.0);
        let resample = reset || previous.is_none_or(|h| {
            h.sample_center.distance_squared(center) >= 4.0 * 4.0
                || now.duration_since(h.sampled).as_secs_f32() >= 1.0 / 30.0
        });
        if !resample {
            if let Some(h) = self.contact_history.get_mut(&entity) {
                let dt = now.duration_since(h.updated).as_secs_f32();
                h.scale += (h.target - h.scale) * (1.0 - (-dt / 0.08).exp());
                h.center = center;
                h.updated = now;
                return h.scale;
            }
        }
        let normal = left.cross(up).normalize_or_zero();
        let mut effective = 0.0f32;
        if let Some((lights, count)) = frame.and_then(|f| f.contact_lights.get(&entity)) {
            for light in &lights[..*count] {
                let source = Vec3::from_array([light.source[0], light.source[1], light.source[2]]);
                let positional = light.source[3] == 1.0;
                let delta = if positional { source - center } else { source };
                let Some(dir) = delta.try_normalize() else { continue; };
                let facing = smoothstep(0.0, 0.15, normal.dot(dir));
                if facing <= 0.0 { continue; }
                let mut exposure = 1.0;
                if positional {
                    let distance = delta.length();
                    exposure *= 1.0 - smoothstep(light.params[2] * 0.8, light.params[2], distance);
                    if let Some(collision) = world.view_contents_collision.as_mut() {
                        let start = center + normal * 2.0;
                        let end = source - dir * 4.0;
                        if distance > 6.0 && !contact_ray_clear(collision, start, end, false) { exposure = 0.0; }
                    }
                } else if light.source[3] == 2.0 {
                    if let Some(collision) = world.view_contents_collision.as_mut() {
                        let mut visible = 0.0;
                        for offset in [Vec3::ZERO, left * 0.45, -left * 0.45, up * 0.45, -up * 0.45] {
                            let start = center + normal * 2.0 + offset;
                            if contact_ray_clear(collision, start, start + dir * 65536.0, true) { visible += 0.2; }
                        }
                        exposure = visible;
                    }
                }
                effective += light.params[0] * facing * exposure;
            }
        }
        // Never remove grounding entirely. In ambient-only rooms restore
        // the existing full contact opacity, including the airborne fade.
        let target = 1.0 - 0.90 * smoothstep(0.04, 0.65, effective);
        let h = self.contact_history.entry(entity).or_insert(ContactHistory {
            map, center, scale: target, target, sample_center: center, sampled: now, updated: now,
        });
        let dt = now.duration_since(h.updated).as_secs_f32();
        if reset { h.scale = target; }
        else { h.scale += (target - h.scale) * (1.0 - (-dt / 0.08).exp()); }
        h.target = target;
        h.sample_center = center;
        h.sampled = now;
        h.center = center;
        h.updated = now;
        h.scale
    }
    pub(in crate::renderer) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        samples: u32,
        width: u32,
        height: u32,
        view_proj: Mat4,
        eye: Vec3,
        frame: &CapsuleFrame,
        models: &DynamicModelRenderer,
        camera_bind: &wgpu::BindGroup,
        shader_input_mode: u8,
        rt_models: Option<&crate::renderer::rt_models::RtModelReceivers>,
        sun_map: Option<(Mat4, Vec3)>,
        sun_depth: &wgpu::TextureView,
        sun_sky: &wgpu::TextureView,
    ) {
        if width == 0 || height == 0 {
            return;
        }
        if self.gpu.as_ref().is_none_or(|g| {
            g.format != format || g.samples != samples || g.width != width || g.height != height
        }) {
            self.gpu = Some(Gpu::new(device, format, samples, width, height));
        }
        let g = self.gpu.as_mut().unwrap();
        // Compiler changes invalidate only the lazily built PSOs. Keep the
        // receiver/half-res textures, buffers and per-model asset cache.
        if g.shader_input_mode != shader_input_mode {
            g.shader_input_mode = shader_input_mode;
            g.evaluate = Default::default();
            g.composite = Default::default();
            g.debug_pipeline = None;
            g.receiver_pipelines = Default::default();
        }
        let v4_reference = CAPSULE_DIRECT_REFERENCE_V4 && !frame.mesh && frame.mode != 0;
        // Bind the authored map only if a matched source in the new list needs it.
        // The original V4 comparison path never samples it.
        let sun_map = if v4_reference && !frame.groups.iter().any(|g| g.lights[..g.span[3] as usize].iter().any(|l| l.source[3] >= 2.0)) { None } else { sun_map };
        let tiles = TileList::new(frame, width, height);
        let origin = tiles
            .bounds
            .map_or([0, 0], |b| [b[0].saturating_sub(1), b[1].saturating_sub(1)]);
        let camera = CameraData {
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            eye: eye.extend(0.0).to_array(),
            view_proj: view_proj.to_cols_array_2d(),
            tile: [tiles.cols, tiles.rows, origin[0], origin[1]],
            sun_view_proj: sun_map.map_or(Mat4::IDENTITY, |(m, _)| m).to_cols_array_2d(),
            sun: sun_map.map_or([0.0; 4], |(_, toward)| toward.extend(if frame.debug && !v4_reference { 2.0 } else { 1.0 }).to_array()),
            screen: [width as f32, height as f32, 0.0, 0.0],
        };
        queue.write_buffer(&g.camera, 0, bytemuck::bytes_of(&camera));
        if frame.capsules.len() > g.shape_capacity {
            let record_size = std::mem::size_of::<Capsule>();
            let limits = device.limits();
            let max_records = ((limits.max_buffer_size.min(u64::from(limits.max_storage_buffer_binding_size))) / record_size as u64) as usize;
            if frame.capsules.len() > max_records { return; }
            g.shape_capacity = frame.capsules.len().next_power_of_two().min(MAX_SHAPE_RECORDS).min(max_records);
            g.capsules = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("skeletal shadow shape stream"),
                size: (g.shape_capacity * std::mem::size_of::<Capsule>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&g.capsules, 0, bytemuck::cast_slice(&frame.capsules));
        if let Some(b) = tiles.bounds.filter(|_| frame.mode != 0) {
            let slot = usize::from(frame.mesh);
            g.ensure_mode(device, frame.mesh);
            g.ensure_mask(device, models, rt_models);
            queue.write_buffer(&g.groups, 0, bytemuck::cast_slice(&frame.groups));
            queue.write_buffer(&g.tiles, 0, bytemuck::cast_slice(&tiles.masks));
            queue.write_buffer(&g.active, 0, bytemuck::cast_slice(&[6u32, 0, 0, 0]));
            // The same prepared, animated geometry and main-scene depth classify
            // model samples and their smooth normals. No second world prepass.
            let x = b[0] * TILE * 2;
            let y = b[1] * TILE * 2;
            let x1 = (b[2] * TILE * 2).min(width);
            let y1 = (b[3] * TILE * 2).min(height);
            let end_x = (b[2] + 1).min(tiles.cols);
            let end_y = (b[3] + 1).min(tiles.rows);
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Capsule receiver normals"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &g.receiver,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                // Pad for the bilateral taps and depth-normal neighbors.
                let mx = (origin[0] * TILE * 2).saturating_sub(1);
                let my = (origin[1] * TILE * 2).saturating_sub(1);
                let ex = (end_x * TILE * 2 + 1).min(width);
                let ey = (end_y * TILE * 2 + 1).min(height);
                pass.set_scissor_rect(mx, my, ex - mx, ey - my);
                g.draw_mask(&mut pass, models, camera_bind);
            }
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: g.camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: g.capsules.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: g.groups.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&g.receiver),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: g.tiles.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(sun_depth),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(sun_sky),
                },
            ];
            entries.push(wgpu::BindGroupEntry {
                binding: 10,
                resource: g.active.as_entire_binding(),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&g.half),
            });
            let evaluate = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Capsule half resolution input/output"),
                layout: &g.evaluate_layout,
                entries: &entries,
            });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Capsule tiled visibility"),
                    ..Default::default()
                });
                pass.set_pipeline(g.evaluate[slot].as_ref().unwrap());
                pass.set_bind_group(0, &evaluate, &[]);
                pass.dispatch_workgroups(end_x - origin[0], end_y - origin[1], 1);
            }
            entries.pop();
            entries.pop();
            entries.push(wgpu::BindGroupEntry {
                binding: 11,
                resource: g.active.as_entire_binding(),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&g.half),
            });
            let composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Capsule bilateral composite"),
                layout: &g.composite_layout,
                entries: &entries,
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Capsule depth-aware composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_scissor_rect(x, y, x1 - x, y1 - y);
            pass.set_pipeline(g.composite[slot].as_ref().unwrap());
            pass.set_bind_group(0, &composite, &[]);
            pass.draw_indirect(&g.active, 0);
        }
        if frame.debug && !frame.mesh {
            if g.debug_pipeline.is_none() {
                g.debug_pipeline =
                    Some(Gpu::create_debug_pipeline(device, format, &g.debug_layout, g.shader_input_mode));
            }
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Capsule debug"),
                layout: &g.debug_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: g.camera.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: g.capsules.as_entire_binding(),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Capsule debug wireframe"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(g.debug_pipeline.as_ref().unwrap());
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..136, 0..frame.capsules.len() as u32);
        }
    }
}

// Project the convex box clipped against the camera near plane. In reverse-Z
// WGPU clip space near is z=w. Do not turn a single behind-camera corner into
// an unconditional full-screen workload. Projection extrema occur at the
// surviving corners or near-plane edge intersections.
fn clipped_rect(
    lo: Vec3,
    hi: Vec3,
    view_proj: Mat4,
    width: u32,
    height: u32,
) -> Option<(f32, f32, f32, f32)> {
    let corners: [glam::Vec4; 8] = std::array::from_fn(|i| {
        view_proj
            * Vec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            )
            .extend(1.0)
    });
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    let mut include = |p: glam::Vec4| {
        if !p.is_finite() || p.w <= 1e-6 {
            return;
        }
        let x = (p.x / p.w * 0.5 + 0.5) * width as f32;
        let y = (0.5 - p.y / p.w * 0.5) * height as f32;
        min[0] = min[0].min(x);
        min[1] = min[1].min(y);
        max[0] = max[0].max(x);
        max[1] = max[1].max(y);
    };
    for i in 0..8 {
        let a = corners[i];
        let da = a.w - a.z;
        if da >= 0.0 {
            include(a);
        }
        for bit in [1, 2, 4] {
            if i & bit != 0 {
                continue;
            }
            let b = corners[i | bit];
            let db = b.w - b.z;
            if (da < 0.0) != (db < 0.0) {
                include(a.lerp(b, da / (da - db)));
            }
        }
    }
    min[0]
        .is_finite()
        .then_some((min[0], min[1], max[0], max[1]))
}

struct TileList {
    cols: u32,
    rows: u32,
    masks: Vec<[u32; 2]>,
    bounds: Option<[u32; 4]>,
}
impl TileList {
    fn new(frame: &CapsuleFrame, width: u32, height: u32) -> Self {
        let cols = width.div_ceil(TILE * 2);
        let rows = height.div_ceil(TILE * 2);
        let mut out = Self {
            cols,
            rows,
            masks: vec![[0; 2]; (cols * rows) as usize],
            bounds: None,
        };
        for (i, g) in frame.groups.iter().enumerate() {
            if g.params[0] < 0.001 {
                continue;
            }
            let x0 = ((g.rect[0] * 0.5 + 0.5) * width as f32).floor().max(0.0) as u32;
            let x1 = ((g.rect[2] * 0.5 + 0.5) * width as f32).ceil().max(0.0) as u32;
            let y0 = ((0.5 - g.rect[3] * 0.5) * height as f32).floor().max(0.0) as u32;
            let y1 = ((0.5 - g.rect[1] * 0.5) * height as f32).ceil().max(0.0) as u32;
            let b = [
                (x0 / (TILE * 2)).min(cols),
                (y0 / (TILE * 2)).min(rows),
                x1.div_ceil(TILE * 2).min(cols),
                y1.div_ceil(TILE * 2).min(rows),
            ];
            if b[0] >= b[2] || b[1] >= b[3] {
                continue;
            }
            for y in b[1]..b[3] {
                for x in b[0]..b[2] {
                    out.masks[(y * cols + x) as usize][i / 32] |= 1u32 << (i % 32);
                }
            }
            out.bounds = Some(out.bounds.map_or(b, |a| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            }));
        }
        out
    }
}
use crate::slang_runtime::Stage;
use crate::renderer::world::shader_input::{prepare_capsule_stage, log_slang_fallback, SlangFallback, record_compiler};

const RECEIVER_SLANG: &str = include_str!("../../shader_modules/slang/lighting/capsule_receiver.slang");
const CAPSULE_SLANG: &str = include_str!("../../shader_modules/slang/lighting/capsule_shadows.slang");
const DEBUG_SLANG: &str = include_str!("../../shader_modules/slang/lighting/capsule_shadows_debug.slang");
// Actual Gpu::new layouts. The last binding is different in each pass,
// and the debug layout deliberately omits binding 1.
const EVALUATE_BINDINGS: &[&[u32]] = &[&[0,1,2,3,4,5,6,8,9,10]];
const COMPOSITE_BINDINGS: &[&[u32]] = &[&[0,1,2,3,4,5,7,8,9,11]];
const DEBUG_BINDINGS: &[&[u32]] = &[&[0,2]];

// Native module validation and driver PSO validation are separate. A rejected
// PSO must not be installed in the live pass. No mixed stages on fallback.
fn native_pipeline<T>(device:&wgpu::Device, compute:bool, build:impl FnOnce()->T) -> Result<T,String> {
    use wgpu::hal::djk_shader_progress::{self as progress, Origin};
    let internal=device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result=if compute {
        progress::with_native_compute(Some(Origin::Slang),build)
    }else{
        progress::with_native_pair(Some((Origin::Slang,Origin::Slang)),build)
    };
    let validation=futures_lite::future::block_on(validation.pop());
    let internal=futures_lite::future::block_on(internal.pop());
    if let Some(error)=validation.or(internal) {return Err(error.to_string());}
    Ok(result)
}
fn select_pipeline<T>(mode:u8, label:&str, entries:&[(&str,&str)],
    native:impl FnOnce()->Result<T,String>, fallback:impl FnOnce()->T)->T {
    if mode==5 {
        match native() {
            Ok(pipeline)=>{
                for &(vs,fs) in entries { record_compiler(true,vs,fs,"capsule native Slang"); }
                eprintln!("[CAPSULE SHADER] {label}: Slang {entries:?}");
                return pipeline;
            }
            Err(error)=>log_slang_fallback(SlangFallback::Failed,&format!("capsule {label}: {error}")),
        }
    }
    let pipeline=fallback();
    if mode==5 {
        for &(vs,fs) in entries { record_compiler(false,vs,fs,"pipeline fallback"); }
        eprintln!("[CAPSULE SHADER] {label}: WGSL/Naga fallback {entries:?}");
    }
    pipeline
}

impl Gpu {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        samples: u32,
        width: u32,
        height: u32,
    ) -> Self {
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let camera = buffer(
            "capsule camera",
            std::mem::size_of::<CameraData>() as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        let capsules = buffer(
            "capsule shapes",
            (MAX_GROUPS * MAX_CAPSULES * std::mem::size_of::<Capsule>()) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let groups = buffer(
            "capsule groups",
            (MAX_GROUPS * std::mem::size_of::<Group>()) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let tiles = buffer(
            "capsule tile masks",
            u64::from(width.div_ceil(TILE * 2)) * u64::from(height.div_ceil(TILE * 2)) * 8,
            wgpu::BufferUsages::STORAGE,
        );
        let active = buffer(
            "capsule shadowed tiles",
            (4 + u64::from(width.div_ceil(TILE * 2)) * u64::from(height.div_ceil(TILE * 2))) * 4,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let receiver_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capsule model receiver normals"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let receiver = receiver_tex.create_view(&Default::default());
        let half_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capsule half-res visibility and distance"),
            size: wgpu::Extent3d {
                width: width.div_ceil(2),
                height: height.div_ceil(2),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let half = half_tex.create_view(&Default::default());
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let storage = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let sun_array = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let common = |stage| {
            vec![
                entry(0, stage, uniform),
                entry(
                    1,
                    stage,
                    texture(wgpu::TextureSampleType::Depth, samples > 1),
                ),
                entry(2, stage, storage),
                entry(3, stage, storage),
                entry(
                    4,
                    stage,
                    texture(
                        wgpu::TextureSampleType::Float { filterable: false },
                        samples > 1,
                    ),
                ),
                entry(5, stage, storage),
                entry(8, stage, sun_array),
                entry(9, stage, sun_array),
            ]
        };
        let mut evaluate_entries = common(wgpu::ShaderStages::COMPUTE);
        evaluate_entries.push(entry(
            6,
            wgpu::ShaderStages::COMPUTE,
            wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba16Float,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
        ));
        evaluate_entries.push(entry(
            10,
            wgpu::ShaderStages::COMPUTE,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        ));
        let evaluate_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("capsule evaluate layout"),
            entries: &evaluate_entries,
        });
        let mut composite_entries = common(wgpu::ShaderStages::FRAGMENT);
        composite_entries.push(entry(
            7,
            wgpu::ShaderStages::FRAGMENT,
            texture(wgpu::TextureSampleType::Float { filterable: false }, false),
        ));
        // The tile-quad vertex stage reads the camera (screen size) and list.
        composite_entries[0].visibility = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        composite_entries.push(entry(11, wgpu::ShaderStages::VERTEX, storage));
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("capsule composite layout"),
            entries: &composite_entries,
        });
        let debug_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("capsule debug layout"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX, uniform),
                entry(2, wgpu::ShaderStages::VERTEX, storage),
            ],
        });
        Self {
            shader_input_mode: 0,
            format,
            samples,
            width,
            height,
            evaluate_layout,
            composite_layout,
            debug_layout,
            evaluate: Default::default(),
            composite: Default::default(),
            debug_pipeline: None,
            camera,
            capsules,
            shape_capacity: MAX_GROUPS * MAX_CAPSULES,
            groups,
            tiles,
            active,
            _receiver: receiver_tex,
            receiver,
            _half: half_tex,
            half,
            receiver_pipelines: Default::default(),
        }
    }
    // Track the actual accepted vertex stage on the main PSO, including a
    // native compilation failure. Never independently select a vertex compiler
    // for this depth-tested redraw. Separate Source material instances too.
    fn ensure_mask(&mut self,device:&wgpu::Device,models:&DynamicModelRenderer,rt_models:Option<&crate::renderer::rt_models::RtModelReceivers>) {
        for family in 0..3 {
            let skin=family!=0;
            let source=family==2;
            for (i,mode) in [DynamicModelAlphaMode::Opaque,DynamicModelAlphaMode::Mask].into_iter().enumerate() {
                let slot=family*2+i;
                let needed=if skin {models.skin_draws.iter().any(|d|d.alpha_mode==mode && d.source_material==source && !d.portal_only && d.skin_gore.is_none())} else {models.draws.iter().any(|d|d.alpha_mode==mode && !d.portal_only)};
                if !needed {continue;}
                let ordinary=if family==0 {&models.model_vertices} else if family==1 {&models.skin_vertices} else {&models.skin_source_vertices};
                let Some(ordinary)=ordinary[mode.index()].as_ref() else {self.receiver_pipelines[slot]=None;continue;};
                let fixture=models.fixture_lighting.as_ref().filter(|f|(skin || !models.rt_prepared) && f.vertex(mode,skin,source).is_some());
                let (stage,raw)=if let Some(f)=fixture {(f.vertex(mode,skin,source).unwrap().clone(),if skin{0}else{1})}
                    else if !skin && models.rt_prepared && rt_models.is_some() {(rt_models.unwrap().vertex.clone(),2)}
                    else {(ordinary.clone(),0)};
                if self.receiver_pipelines[slot].as_ref().is_some_and(|p|p.stage==stage && p.raw==raw) {continue;}
                let layout=if skin {&models.skin_pipeline_layout}else{&models.pipeline_layout};
                let entry=if i==0 {"fs_capsule_receiver"}else{"fs_capsule_receiver_alpha"};
                let build=|fs:&wgpu::ShaderModule|crate::renderer::studio_entity_mask::capsule_pipeline(device,layout,&stage.module,fs,skin,self.samples,wgpu::ColorWrites::ALL,i!=0,if !stage.slang && skin{Some(stage.source_material)}else{None},raw!=0);
                let result=if stage.slang {
                    let recipe=native::model(skin,if fixture.is_some(){Variant::Fixture}else{Variant::Ordinary});
                    let receiver_source=format!("{}\n{RECEIVER_SLANG}",recipe.vertex);
                    prepare_capsule_stage(device,&receiver_source,entry,Stage::Fragment,&BTreeMap::new(),recipe.groups,(1,1,1)).and_then(|fs|native_pipeline(device,false,||build(&fs)))
                } else {
                    // The original accepted WGSL module contains the receiver
                    // entry as well; match its vertex overrides exactly.
                    let internal=device.push_error_scope(wgpu::ErrorFilter::Internal);
                    let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);
                    let p=build(&stage.module);
                    let v=futures_lite::future::block_on(validation.pop());
                    let e=futures_lite::future::block_on(internal.pop());
                    if let Some(err)=v.or(e){Err(err.to_string())}else{Ok(p)}
                };
                let pipeline=match result {
                    Ok(p)=>{
                        crate::renderer::world::shader_input::record_compiler(stage.slang,"vs_main",entry,if stage.slang {"shared accepted model vertex"}else{"pipeline fallback"});
                        Some(p)
                    },
                    Err(e)=>{eprintln!("[CAPSULE SHADER] matching receiver family {family} {entry} rejected: {e}");None}
                };
                self.receiver_pipelines[slot]=Some(ReceiverPipeline{stage,raw,pipeline});
            }
        }
    }
    fn draw_mask<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,models:&'a DynamicModelRenderer,camera:&'a wgpu::BindGroup) {
        let (vertices,indices)=models.prepared_dynamic_buffers();
        for family in 0..3 {
            let skin=family!=0;
            let source=family==2;
            for (i,mode) in [DynamicModelAlphaMode::Opaque,DynamicModelAlphaMode::Mask].into_iter().enumerate() {
                let needed=if skin {models.skin_draws.iter().any(|d|d.alpha_mode==mode && d.source_material==source && !d.portal_only && d.skin_gore.is_none())} else {models.draws.iter().any(|d|d.alpha_mode==mode && !d.portal_only)};
                if !needed {continue;}
                let Some(receiver)=self.receiver_pipelines[family*2+i].as_ref() else {continue;};
                let Some(pipeline)=receiver.pipeline.as_ref() else {continue;};
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0,camera,&[]);
                pass.set_bind_group(1,&models.fallback_bind_group,&[]);
                if !skin {
                    pass.set_vertex_buffer(0,vertices.slice(..));
                    pass.set_index_buffer(indices.slice(..),wgpu::IndexFormat::Uint32);
                    if receiver.raw!=0 {
                        let raw=if receiver.raw==1 {models.fixture_lighting.as_ref().and_then(|f|f.raw_buffer.as_ref())}else{models.rt_raw_color_buffer.as_ref()};
                        let Some(raw)=raw else{continue;};pass.set_vertex_buffer(1,raw.slice(..));
                    }
                    for d in models.draws.iter().filter(|d|d.alpha_mode==mode && !d.portal_only) {
                        if i==1 {pass.set_bind_group(1,d.texture_key.as_ref().and_then(|k|models.textures.get(k)).map_or(&models.fallback_bind_group,|t|&t.bind_group),&[]);}
                        pass.draw_indexed(d.first_index..d.first_index.saturating_add(d.index_count),d.base_vertex,0..1);
                    }
                } else {
                    pass.set_bind_group(2,&models.skin_bind_group,&[]);
                    for d in models.skin_draws.iter().filter(|d|d.alpha_mode==mode && d.source_material==source && !d.portal_only && d.skin_gore.is_none()) {
                        let Some(mesh)=models.ghoul2_meshes.get(&d.mesh_key) else{continue;};
                        if i==1 {pass.set_bind_group(1,d.texture_key.as_ref().and_then(|k|models.textures.get(k)).map_or(&models.fallback_bind_group,|t|&t.bind_group),&[]);}
                        pass.set_vertex_buffer(0,mesh.vertex_buffer.slice(..));pass.set_index_buffer(mesh.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..mesh.index_count,0,d.first_instance..d.first_instance.saturating_add(d.instance_count));
                    }
                }
            }
        }
    }
    fn ensure_mode(&mut self,device:&wgpu::Device,mesh:bool) {
        let slot=usize::from(mesh);if self.evaluate[slot].is_some(){return;}
        let defines=BTreeMap::from([
            ("DJK_SAMPLE_COUNT".into(), self.samples.to_string()),
            ("DJK_MESH_ENABLED".into(), mesh.to_string()),
            ("DJK_V4_REFERENCE".into(), (CAPSULE_DIRECT_REFERENCE_V4 && !mesh).to_string()),
        ]);
        // Create the legacy module only on the compatibility path. Do not
        // compile WGSL eagerly when all native stages succeed.
        let fallback=std::cell::OnceCell::new();
        let wgsl=||fallback.get_or_init(||{
            let mut src=include_str!("capsule_shadows.wgsl").to_string();
            if mesh { src=src.replace("const MESH_ENABLED:bool = false;", "const MESH_ENABLED:bool = true;"); }
            if CAPSULE_DIRECT_REFERENCE_V4 && !mesh { src=src.replace("const V4_REFERENCE:bool = false;", "const V4_REFERENCE:bool = true;"); }
            if self.samples>1 {
                src=src.replace("var depth_tex:texture_depth_2d;","var depth_tex:texture_depth_multisampled_2d;").replace("var receiver_tex: texture_2d<f32>","var receiver_tex: texture_multisampled_2d<f32>").replace("const SAMPLE_COUNT:u32 = 1u;",&format!("const SAMPLE_COUNT:u32 = {}u;",self.samples)).replace("textureLoad(depth_tex,q,0)","textureLoad(depth_tex,q,i32(i))").replace("textureLoad(receiver_tex,q,0)","textureLoad(receiver_tex,q,i32(i))");
            }
            device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("capsule tiled visibility WGSL fallback"),source:wgpu::ShaderSource::Wgsl(src.into())})
        });
        let evaluate_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("capsule evaluate pipeline layout"),bind_group_layouts:&[Some(&self.evaluate_layout)],immediate_size:0});
        let composite_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("capsule composite pipeline layout"),bind_group_layouts:&[Some(&self.composite_layout)],immediate_size:0});
        let build_evaluate=|shader:&wgpu::ShaderModule|{
            let layout=&evaluate_layout;
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some("capsule half-res visibility"),layout:Some(layout),module:shader,entry_point:Some("cs_evaluate"),compilation_options:Default::default(),cache:crate::pipeline_cache::get().as_ref()})
        };
        let evaluate=select_pipeline(self.shader_input_mode,"half-res evaluate",&[("(compute)","cs_evaluate")],||{
            let cs=prepare_capsule_stage(device,CAPSULE_SLANG,"cs_evaluate",Stage::Compute,&defines,EVALUATE_BINDINGS,(8,8,1))?;
            native_pipeline(device,true,||build_evaluate(&cs))
        },||build_evaluate(wgsl()));
        let build_composite=|vs:&wgpu::ShaderModule,fs:&wgpu::ShaderModule|{
            let layout=&composite_layout;
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("capsule depth-aware composite"),layout:Some(layout),vertex:wgpu::VertexState{module:vs,entry_point:Some("vs_tiles"),compilation_options:Default::default(),buffers:&[]},primitive:Default::default(),depth_stencil:None,multisample:Default::default(),fragment:Some(wgpu::FragmentState{module:fs,entry_point:Some("fs_composite"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:self.format,blend:Some(wgpu::BlendState{color:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::Zero,dst_factor:wgpu::BlendFactor::Src,operation:wgpu::BlendOperation::Add},alpha:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::Zero,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add}}),write_mask:wgpu::ColorWrites::COLOR})]}),multiview_mask:None,cache:crate::pipeline_cache::get().as_ref()})
        };
        let composite=select_pipeline(self.shader_input_mode,"bilateral composite",&[("vs_tiles","fs_composite")],||{
            // The tile-quad vertex has no mode specialization.
            let vs=prepare_capsule_stage(device,CAPSULE_SLANG,"vs_tiles",Stage::Vertex,&BTreeMap::new(),COMPOSITE_BINDINGS,(1,1,1))?;
            let fs=prepare_capsule_stage(device,CAPSULE_SLANG,"fs_composite",Stage::Fragment,&defines,COMPOSITE_BINDINGS,(1,1,1))?;
            native_pipeline(device,false,||build_composite(&vs,&fs))
        },||build_composite(wgsl(),wgsl()));
        self.evaluate[slot]=Some(evaluate);self.composite[slot]=Some(composite);
    }
    fn create_debug_pipeline(device:&wgpu::Device,format:wgpu::TextureFormat,layout:&wgpu::BindGroupLayout,mode:u8)->wgpu::RenderPipeline {
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("capsule debug layout"),bind_group_layouts:&[Some(layout)],immediate_size:0});
        let build=|vs:&wgpu::ShaderModule,fs:&wgpu::ShaderModule| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("capsule debug wireframe"),layout:Some(&pl),vertex:wgpu::VertexState{module:vs,entry_point:Some("vs_main"),compilation_options:Default::default(),buffers:&[]},primitive:wgpu::PrimitiveState{topology:wgpu::PrimitiveTopology::LineList,..Default::default()},depth_stencil:None,multisample:Default::default(),fragment:Some(wgpu::FragmentState{module:fs,entry_point:Some("fs_main"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::COLOR})]}),multiview_mask:None,cache:crate::pipeline_cache::get().as_ref()})
        };
        select_pipeline(mode,"debug wireframe",&[("vs_main","fs_main")],||{
            let defines=BTreeMap::new();
            let vs=prepare_capsule_stage(device,DEBUG_SLANG,"vs_main",Stage::Vertex,&defines,DEBUG_BINDINGS,(1,1,1))?;
            let fs=prepare_capsule_stage(device,DEBUG_SLANG,"fs_main",Stage::Fragment,&defines,DEBUG_BINDINGS,(1,1,1))?;
            native_pipeline(device,false,||build(&vs,&fs))
        },||{
            let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("capsule debug wireframe WGSL fallback"),source:wgpu::ShaderSource::Wgsl(include_str!("capsule_shadows_debug.wgsl").into())});
            build(&shader,&shader)
        })
    }
}
