//! Realistic character shadows: per-character shadow-map tiles (Godot
//! proposal #5841 per-object shadows) with image-space-gathered penumbrae
//! (HPG 2009), half-resolution tiled visibility and a depth-tested receiver
//! mask. Cached capsule fits only bound each character (tile fit, screen tiles).
use crate::renderer::world::types::WorldGpu;
use crate::renderer::{
    DynamicModelAlphaMode, DynamicModelRenderer, DynamicModelSurface, EntityDlight, EntitySunRelight,
    Ghoul2GpuSkinning, GpuPass, GpuProfiler, Mat4, ModelGeometrySource, Vec3, sample_entity_classic_light, scene,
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
// Former capsule shape defaults; now they only size each character's bounds.
const FIT_INFLATE: f32 = 1.15;
const FIT_EXTEND: f32 = 0.2;
const MIN_SOFTNESS: f32 = 0.75;
const DIRECT_RANGE: f32 = 128.0; // lightgrid + lamp light
const SUN_RANGE: f32 = 512.0;
// Cone growth per unit along each light (penumbra). The sun is nearly a
// point with slow growth; a configurable softness floor hides proxy edges.
// The grid/lamp light is a wider estimate.
// Restore the local-light profile from the original combined integrator.
const GRID_CONE: f32 = 0.12;
const CONE_GROWTH_LIMIT: f32 = DIRECT_RANGE;
const MAX_DIRECT_LIGHTS: usize = 4;
const CACHE_VERSION: u32 = 2; // Dominant-bone V3 fit layout is unchanged.
const TILE: u32 = 8; // 8x8 half-res pixels = 16x16 full-res.
// One atlas of square full-size slots (r_playerShadowMaxTiles). A slot
// holds one full tile, four 1/2 tiles or sixteen 1/4 tiles (buddy split).
pub(in crate::renderer) const MAX_MAP_TILES: usize = 64;
// Most tile draws per frame: 64 characters (the shader's 64-bit group mask)
// times their selected lights. Sizes the tile buffer and light cameras.
pub(in crate::renderer) const MAX_MAP_DRAWS: usize = MAX_GROUPS * MAX_DIRECT_LIGHTS;
/// Quadtree (buddy) packing of the slots: level 0 is a whole slot, level 1 a
/// quarter of one (1/2 resolution), level 2 a sixteenth (1/4 resolution).
/// Rebuilt every frame from the same nearest-first order, so a stable scene
/// keeps stable tile positions.
struct SlotPacker {
    tile: u32,
    free: [Vec<[u32; 2]>; 3],
}
impl SlotPacker {
    fn new(config: MapConfig) -> Self {
        let columns = config.columns();
        // Reversed so pop() hands out slots in row-major order.
        let slots = (0..config.budget() as u32).rev()
            .map(|i| [(i % columns) * config.tile, (i / columns) * config.tile]).collect();
        Self { tile: config.tile, free: [slots, Vec::new(), Vec::new()] }
    }
    fn alloc(&mut self, level: usize) -> Option<[u32; 2]> {
        if let Some(origin) = self.free[level].pop() { return Some(origin); }
        if level == 0 { return None; }
        let parent = self.alloc(level - 1)?;
        let step = self.tile >> level;
        // Keep child 0; queue the other three in pop order 1, 2, 3.
        for child in (1..4u32).rev() {
            self.free[level].push([parent[0] + (child & 1) * step, parent[1] + (child >> 1) * step]);
        }
        Some(parent)
    }
}
/// r_playerShadowMapSize / Softness / MaxTiles / BlurQuality.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::renderer) struct MapConfig {
    pub tile: u32,
    pub max_tiles: usize,
    pub softness: f32,
    pub quality: u8,
}
impl MapConfig {
    fn budget(self) -> usize { self.max_tiles.clamp(1, MAX_MAP_TILES) }
    fn columns(self) -> u32 { (self.budget() as f32).sqrt().ceil() as u32 }
    /// Sized from the cvars, never from the live tile count, so players
    /// joining or leaving never reallocate the atlas (no create_texture hitch).
    fn atlas(self) -> [u32; 2] {
        let columns = self.columns();
        [columns * self.tile, (self.budget() as u32).div_ceil(columns) * self.tile]
    }
    /// Concentric-grid side for the parameter search and the gather.
    fn taps(self) -> [f32; 2] {
        match self.quality { 0 => [3.0, 4.0], 1 => [4.0, 5.0], _ => [4.0, 6.0] }
    }
}
// Penumbra radius per unit of occluder distance (ISG eq. 8 with D >> d):
// the capsule path's sun cone, and its wide lamp/lightgrid cone.
const MAP_SUN_GROWTH: f32 = 0.03;
const MAP_LOCAL_GROWTH: f32 = GRID_CONE;
// World padding around the fitted caster bounds (capsules are a fit, not a hull).
const MAP_PAD: f32 = 4.0;
// Image-space gathering: parameter-search radius in world units and the
// largest kernel radius in half-resolution pixels.
const ISG_SEARCH_WORLD: f32 = 16.0;
const ISG_MAX_RADIUS: f32 = 32.0;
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
    // xyz = direction (0/2/3) or position (1); w = type (2 = mapped sun,
    // 3 = lightgrid light only where the detected sun is blocked).
    source: [f32; 4],
    // weight, maximum reach, positional cutoff, reserved.
    params: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Group {
    rect: [f32; 4],    // NDC lower left / upper right
    light: [f32; 4],   // toward the sun (grid light without one), unused
    params: [f32; 4],  // any direct, darkest overlap, sun range, mesh instance mask
    span: [u32; 4],    // first record, capsule/node/RT vertex count; z = V4 direct reference, w = independent direct-light count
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
    screen: [f32; 4], // width, height, relit-world flag, reserved
    csm_view_proj: [[[f32; 4]; 4]; 4],
    csm_texel_sizes: [f32; 4],
    csm_splits: [f32; 4],
    csm_forward: [f32; 4],
    csm_params: [f32; 4], // valid, sky admission, depth bias, normal bias
}

/// One character tile. params: near, far, perspective (0/1), penumbra growth.
/// atlas: texel origin x/y, size, world texel size (per unit of view depth
/// when perspective).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MapTile {
    view_proj: [[f32; 4]; 4],
    params: [f32; 4],
    atlas: [f32; 4],
}
/// region: dispatched half-res rectangle; params: search world radius,
/// maximum kernel radius (half-res pixels), search and gather grid sides.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct IsgParams {
    region: [u32; 4],
    params: [f32; 4],
}
/// This frame's character shadow-map tiles.
pub(in crate::renderer) struct MapFrame {
    tiles: Vec<MapTile>,
    /// Per group, tile index + 1 for each of its lights (0 = capsules).
    group_tiles: Vec<[u32; 4]>,
    /// Entity drawn into each tile, with that tile's light view-projection.
    casters: Vec<(u16, Mat4)>,
    config: MapConfig,
}

/// Existing static world CSM only: never schedule a new shadow pass for capsules.
pub(in crate::renderer) struct CapsuleSunCascades {
    pub matrices: [Mat4; 4],
    pub texel_sizes: [f32; 4],
    pub splits: [f32; 4],
    pub forward: Vec3,
    pub toward: Vec3,
    pub sky_admission: bool,
}

pub(in crate::renderer) struct CapsuleFrame {
    groups: Vec<Group>,
    capsules: Vec<Capsule>,
    pub(in crate::renderer) direct_caster_entities: HashSet<u16>,
    contact_lights: HashMap<u16, ([DirectLight; MAX_DIRECT_LIGHTS], usize)>,
    mode: u8,
    group_entities: Vec<u16>,
    group_growth: Vec<[f32; MAX_DIRECT_LIGHTS]>,
    maps: Option<MapFrame>,
}
impl CapsuleFrame {
    pub(in crate::renderer) fn has_draws(&self) -> bool { !self.groups.is_empty() }
    pub(in crate::renderer) fn map_tiles(&self) -> usize { self.maps.as_ref().map_or(0, |m| m.tiles.len()) }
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
    format: wgpu::TextureFormat,
    samples: u32,
    width: u32,
    height: u32,
    camera: wgpu::Buffer,
    groups: wgpu::Buffer,
    tiles: wgpu::Buffer,
    // Indirect draw args (6 vertices, shadowed-tile count) followed by the
    // packed tiles the evaluate pass found shadowed; the composite draws
    // only those tiles.
    active: wgpu::Buffer,
    targets: Option<ReceiverTargets>,
    receiver_pipelines: [Option<ReceiverPipeline>; 6],
    maps: Option<MapsGpu>,
    maps_failed: bool,
}
pub(in crate::renderer) struct CapsuleShadows {
    directory: PathBuf,
    assets: HashMap<(Vec<Arc<str>>, u64), Asset>,
    shape_scratch: Vec<Capsule>,
    gpu: Option<Gpu>,
    // Contact opacity only: no temporal filtering of the actual sun shadow.
    contact_history: HashMap<u16, ContactHistory>,
    // Lamp PVS facts reused across frames; self-validating (see the type).
    lamp_memo: super::local_shadows::LampSelectMemo,
    /// Last `prepare` breakdown, for render_perf_capture.
    pub(in crate::renderer) stats: CapsulePrepareStats,
}
#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct CapsulePrepareStats {
    pub casters: u32,
    pub geometry: u8,
    pub mesh_triangles: u32,
    pub mesh_builds: u32,
    pub query_casters: u32,
    pub mesh_ms: f64,
    pub fit_misses: u32,
    pub fit_ms: f64,
    pub light_ms: f64,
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
/// Godot proposal #5841 / UE inset shadows: each nearby character gets one
/// tight tile per selected light, drawn once, instead of entering every
/// overlapping cascade or lamp face. Characters are tiled nearest first and
/// their lights (sunlight first, then by weight) take the remaining slots.
/// The tile draw covers every pose group of the entity (weapons), so those
/// groups fold into the primary one. A character past the budget, and a light
/// without a tile (a lamp inside the character), cast no character shadow.
fn assign_map_tiles(
    frame: &mut CapsuleFrame, eye: Vec3, config: MapConfig, view_proj: Mat4, width: u32, height: u32,
) -> Option<MapFrame> {
    let mut entities: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for (i, (&entity, g)) in frame.group_entities.iter().zip(&frame.groups).enumerate() {
        if g.span[3] > 0 && g.params[0] >= 0.001 { entities.entry(entity).or_default().push(i); }
    }
    let mut order: Vec<(f32, u16, Vec<usize>, Vec3, Vec3)> = entities.into_iter().map(|(entity, groups)| {
        let (lo, hi) = groups.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), &i| {
                let g = &frame.groups[i];
                (lo.min(Vec3::new(g.low[0], g.low[1], g.low[2])), hi.max(Vec3::new(g.high[0], g.high[1], g.high[2])))
            });
        (((lo + hi) * 0.5).distance_squared(eye), entity, groups, lo - Vec3::splat(MAP_PAD), hi + Vec3::splat(MAP_PAD))
    }).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = MapFrame { tiles: Vec::new(), group_tiles: vec![[0; 4]; frame.groups.len()], casters: Vec::new(), config };
    let mut packer = SlotPacker::new(config);
    for (_, entity, groups, lo, hi) in order {
        let primary = groups.iter().copied()
            .max_by(|&a, &b| frame.groups[a].params[0].total_cmp(&frame.groups[b].params[0]))
            .unwrap();
        let g = frame.groups[primary];
        let count = if lo.is_finite() && hi.is_finite() { g.span[3] as usize } else { 0 };
        let wanted = tile_level(config, lo, hi, view_proj, width, height);
        let mut slots = [0u32; 4];
        for k in 0..count {
            let index = out.tiles.len();
            if index >= MAX_MAP_DRAWS { break; }
            // Full slots exhausted: fall back to a smaller tile, then none.
            let Some((level, origin)) = (wanted..=max_level(config))
                .find_map(|level| packer.alloc(level).map(|o| (level, o))) else { break };
            let growth = frame.group_growth[primary][k] * config.softness;
            let res = config.tile >> level;
            if let Some(tile) = map_tile(g.lights[k], lo, hi, origin, growth, res) {
                out.casters.push((entity, Mat4::from_cols_array_2d(&tile.view_proj)));
                out.tiles.push(tile);
                slots[k] = index as u32 + 1;
            } else {
                // Lamp inside the character: return the space.
                packer.free[level].push(origin);
            }
        }
        if slots == [0; 4] {
            // No tile: no tile-list bits, no lights, no shadow.
            for &i in &groups {
                frame.groups[i].params[0] = 0.0;
                frame.groups[i].span[3] = 0;
            }
            continue;
        }
        let mut rect = g.rect;
        for &i in &groups {
            if i == primary { continue; }
            let other = &mut frame.groups[i];
            rect = [rect[0].min(other.rect[0]), rect[1].min(other.rect[1]), rect[2].max(other.rect[2]), rect[3].max(other.rect[3])];
            // Covered by the primary's tiles: no tile-list bits, no lights.
            other.params[0] = 0.0;
            other.span[3] = 0;
        }
        let p = &mut frame.groups[primary];
        p.span[3] = count as u32;
        p.rect = rect;
        p.low = lo.extend(p.low[3]).to_array();
        p.high = hi.extend(p.high[3]).to_array();
        out.group_tiles[primary] = slots;
    }
    (!out.tiles.is_empty()).then_some(out)
}

/// Distance LOD: whole steps of the slot (level 0, 1, 2 = 1, 1/2, 1/4
/// resolution) by the character's projected height, so its texel grid only
/// changes at a step. Smaller tiles share a slot (SlotPacker).
fn tile_level(config: MapConfig, lo: Vec3, hi: Vec3, view_proj: Mat4, width: u32, height: u32) -> usize {
    let px = clipped_rect(lo, hi, view_proj, width, height).map_or(0.0, |(_, y0, _, y1)| (y1 - y0).max(0.0));
    let tile = config.tile as f32;
    let level = if px >= tile * 0.5 { 0 } else if px >= tile * 0.25 { 1 } else { 2 };
    level.min(max_level(config))
}
/// Smallest tile kept at 16 texels or more (r_playerShadowMapSize 32: 1/2).
fn max_level(config: MapConfig) -> usize {
    (0..=2).rev().find(|&level| config.tile >> level >= 16).unwrap_or(0)
}

/// Light camera fitted to one character. Directional: orthographic, a
/// world-anchored light view with a quantized square extent and a texel-
/// snapped center, so animation does not swim the texel grid. Positional:
/// a perspective cone around the bounding sphere; none if the lamp is inside.
fn map_tile(light: DirectLight, lo: Vec3, hi: Vec3, origin: [u32; 2], growth: f32, res: u32) -> Option<MapTile> {
    let center = (lo + hi) * 0.5;
    let radius = ((hi - lo) * 0.5).length().max(1.0);
    let res = res as f32;
    let origin = origin.map(|o| o as f32);
    let up = |forward: Vec3| if forward.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
    let source = Vec3::new(light.source[0], light.source[1], light.source[2]);
    if light.source[3] == 1.0 {
        let to = center - source;
        let dist = to.length();
        if !dist.is_finite() || dist <= radius * 1.05 + 1.0 { return None; }
        let forward = to / dist;
        let half = (radius / dist).asin();
        let near = (dist - radius).max(1.0);
        let far = dist + radius;
        let view = Mat4::look_to_rh(source, forward, up(forward));
        let proj = Mat4::perspective_rh(2.0 * half, 1.0, near, far);
        return Some(MapTile {
            view_proj: (proj * view).to_cols_array_2d(),
            params: [near, far, 1.0, growth],
            atlas: [origin[0], origin[1], res, 2.0 * half.tan() / res],
        });
    }
    let toward = source.try_normalize()?;
    let forward = -toward;
    let view = Mat4::look_to_rh(Vec3::ZERO, forward, up(forward));
    let (mut a, mut b) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for i in 0..8 {
        let corner = Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        );
        let v = view.transform_point3(corner);
        a = a.min(v);
        b = b.max(v);
    }
    let extent = ((b.x - a.x).max(b.y - a.y) / 8.0).ceil() * 8.0 + 2.0;
    let texel = extent / res;
    let cx = ((a.x + b.x) * 0.5 / texel).round() * texel;
    let cy = ((a.y + b.y) * 0.5 / texel).round() * texel;
    // View space looks down -Z: the caster spans [-b.z, -a.z] in front.
    let near = -b.z - 1.0;
    let far = -a.z + 1.0;
    let half = extent * 0.5;
    let proj = Mat4::orthographic_rh(cx - half, cx + half, cy - half, cy + half, near, far);
    Some(MapTile {
        view_proj: (proj * view).to_cols_array_2d(),
        params: [near, far, 0.0, growth],
        atlas: [origin[0], origin[1], res, texel],
    })
}

impl CapsuleShadows {
    pub(in crate::renderer) fn new(base: &Path) -> Self {
        Self {
            directory: jka_assets::pk3::dinurdojk_cache_directory(base).join("capsule_ao"),
            assets: HashMap::new(),
            shape_scratch: Vec::new(),
            gpu: None,
            contact_history: HashMap::new(),
            lamp_memo: Default::default(),
            stats: CapsulePrepareStats::default(),
        }
    }
    pub(in crate::renderer) fn reset_world(&mut self) {
        self.shape_scratch = Vec::new();
        self.lamp_memo = Default::default();
        self.contact_history.clear();
        self.stats = Default::default();
    }

    // A non-Realistic mode never samples these attachments. Keep pipelines
    // and cached topology warm for a subsequent switch back.
    pub(in crate::renderer) fn release_targets(&mut self) {
        self.shape_scratch = Vec::new();
        if let Some(gpu) = &mut self.gpu {
            gpu.targets = None;
            if let Some(maps) = &mut gpu.maps { maps.atlas = None; maps.filtered = None; }
        }
    }

    /// False once the Slang-only character-map pipelines were rejected; the
    /// renderer then stops preparing, so no casters are excluded.
    pub(in crate::renderer) fn maps_usable(&self) -> bool {
        self.gpu.as_ref().is_none_or(|g| !g.maps_failed)
    }

    // Called only after the last frame consumer and queue.write_buffer's
    // staging copy. Do not pin a crowd-sized upload for a whole map.
    pub(in crate::renderer) fn recycle(&mut self, mut frame: CapsuleFrame) {
        if frame.capsules.capacity() <= 4 * 1024 * 1024 / std::mem::size_of::<Capsule>() {
            frame.capsules.clear();
            self.shape_scratch = frame.capsules;
        }
    }

    pub(in crate::renderer) fn unload(&mut self) {
        self.reset_world();
        self.gpu = None;
        self.assets.clear();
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
            self.stats.fit_misses += 1;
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
        relit_world: bool,
        sun: Option<Vec3>,
        detected_sun: bool,
        dlights: &[EntityDlight],
        transient_count: usize,
        lamp_sources: u32,
        mapped_sun: Option<Vec3>,
        max_lights: u8,
        mode: u8,
        direct_strength: f32,
        maps: MapConfig,
        eye: Vec3,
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
            capsules: std::mem::take(&mut self.shape_scratch),
            direct_caster_entities: HashSet::new(),
            contact_lights: HashMap::new(),
            mode,
            group_entities: Vec::new(),
            group_growth: Vec::new(),
            maps: None,
        };
        // Per-light BSP/PVS facts shared by every character and frame.
        let mut lamp_memo = std::mem::take(&mut self.lamp_memo);
        self.stats = CapsulePrepareStats::default();
        let (mut casters, mut fit_ms, mut light_ms) = (0u32, 0.0f64, 0.0f64);
        for ((entity_num, _, _), mut skins) in poses {
            if frame.groups.len() >= MAX_GROUPS {
                break;
            }
            casters += 1;
            skins.sort_unstable_by(|a, b| a.mesh_key.cmp(&b.mesh_key));
            skins.dedup_by(|a, b| a.mesh_key == b.mesh_key);
            // Use authored LOD 0 independent of camera distance. Unsupported
            // presenters retain their actual submitted geometry as fallback.
            let s = skins[0];
            let fit_sources: Vec<FitSource<'_>> = if let Some(proxy) = skins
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
                        key: s.mesh_key.name(),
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
            {
                let fit_started = std::time::Instant::now();
                let fits = self.asset(&fit_sources, s.bones.len());
                fit_ms += fit_started.elapsed().as_secs_f64() * 1000.0;
                for f in fits {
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
                    let r = base_r * FIT_INFLATE;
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
                    let delta = (b - a).try_normalize().unwrap_or(Vec3::ZERO) * (base_r * FIT_EXTEND);
                    let (a, b) = (a - delta, b + delta);
                    low = low.min(a.min(b) - Vec3::splat(r));
                    high = high.max(a.max(b) + Vec3::splat(r));
                    // CPU only: the fits bound the character (tile fit, screen tiles).
                    frame.capsules.push(Capsule {
                        a: a.extend(r).to_array(),
                        b: b.extend(base_r).to_array(),
                    });
                }
            }
            if start == frame.capsules.len() {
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
            // Contact grounding uses the same light selection at a fixed reference
            // strength. The user's direct-shadow multiplier must not darken it.
            let base = if mode != 0 { 0.65 } else { 0.0 };
            let mut lights = [DirectLight::zeroed(); MAX_DIRECT_LIGHTS];
            let mut growth = [MAP_LOCAL_GROWTH; MAX_DIRECT_LIGHTS];
            let mut light_count = 0usize;
            let light_started = std::time::Instant::now();
            if base > 0.0 {
                let (mut sun_dir, mut sun_l, grid_dir, grid_l, ambient_l, coherence) = classic_light.map_or(
                    (sun.unwrap_or(Vec3::Y), if sun.is_some() { 0.65 } else { 0.0 }, Vec3::Y, 0.0, 0.35, 0.0),
                    |l| (Vec3::from_array(l.sun_direction), luma(l.sun_directed), Vec3::from_array(l.direction),
                        luma(l.directed), luma(l.ambient), l.direction_coherence.clamp(0.0, 1.0)),
                );
                if relit_world {
                    // The lightgrid may still describe the authored direction in
                    // Baked mode. The world uses the current celestial key.
                    sun_dir = sun.unwrap_or(Vec3::ZERO);
                    if sun.is_none() { sun_l = 0.0; }
                }
                // Where the receiver map admits a detected sun, it stands for all the
                // probe's directed light, split (`sync_detected_entity_sun`) or not;
                // elsewhere the lightgrid direction keeps that same light.
                let detected = detected_sun && !relit_world;
                let direct_l = if detected {
                    if let Some(dir) = sun { sun_dir = dir; }
                    sun_l += grid_l;
                    sun_l
                } else { sun_l + grid_l };
                let total = (direct_l + ambient_l).max(1e-6);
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
                        for index in super::local_shadows::select_relevant_shadow_lights_memo(w, center, false, false, false, 0, lamp_sources, &mut lamp_memo) {
                            if index >= w.dynamic_lights.len() { continue; }
                            let lamp = w.lamp_shadow_light(index);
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
                        source: dir.extend(if mapped || relit_world { 2.0 } else { 0.0 }).to_array(),
                        params: [weight, SUN_RANGE, 0.0, 0.0],
                    }));
                }
                // A residual baked lightgrid vector is not a separately identified
                // lamp. In relit mode it belongs to the retained indirect term,
                // not a second projected direct shadow. Explicit lamps/FX remain.
                if let Some(dir) = grid_dir.try_normalize().filter(|_| !relit_world) {
                    // The blended residual is only a fallback. Fade it away
                    // as explicit lamps become reliable, rather than producing
                    // a second competing artificial shadow from the grid.
                    let weight = base * grid_l / denominator * coherence * elevation(dir)
                        * (1.0 - smoothstep(0.0, 0.35, lamp_budget));
                    candidates.push((grid_l, usize::MAX, DirectLight {
                        source: dir.extend(if detected { 3.0 } else { 0.0 }).to_array(), params: [weight, DIRECT_RANGE, 0.0, 0.0],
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
                for (_, index, light) in candidates.into_iter().take(budget) {
                    lights[light_count] = light;
                    if index == usize::MAX - 1 { growth[light_count] = MAP_SUN_GROWTH; }
                    light_count += 1;
                }
            }
            light_ms += light_started.elapsed().as_secs_f64() * 1000.0;
            if mode & 1 != 0 {
                frame.contact_lights.insert(entity_num, (lights, light_count));
            }
            for light in &mut lights[..light_count] {
                light.params[0] *= direct_strength;
            }
            let direct = lights[..light_count].iter().map(|l| l.params[0]).sum::<f32>();
            if direct < 0.001 {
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
                    let pad = Vec3::splat(20.0f32.max(MIN_SOFTNESS).max(range.min(CONE_GROWTH_LIMIT)*GRID_CONE));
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
            frame.groups.push(Group {
                rect,
                light: [0.0; 4],
                // No light's weight exceeds this, so overlapping shadows stop here too.
                params: [direct, (base * direct_strength).clamp(0.0, 1.0), 0.0, 0.0],
                span: [start as u32, (frame.capsules.len() - start) as u32, 0, light_count as u32],
                low: low.extend(MIN_SOFTNESS).to_array(),
                high: high.extend(0.0).to_array(),
                grid: [0.0; 4],
                weights: [0.0; 4],
                lights,
            });
            frame.group_entities.push(entity_num);
            frame.group_growth.push(growth);
        }
        frame.maps = assign_map_tiles(&mut frame, eye, maps, view_proj, width, height);
        self.lamp_memo = lamp_memo;
        self.stats.casters = casters;
        self.stats.fit_ms = fit_ms;
        self.stats.light_ms = light_ms;
        if frame.groups.is_empty() && frame.direct_caster_entities.is_empty() {
            self.recycle(frame);
            None
        } else {
            Some(frame)
        }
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
        // Keep a subtle ambient contact mark even in full celestial shadow.
        // The presenter supplies a 3x contact opacity; never restore that full
        // multiplier when direct shadows disappear. Classic Blob is separate.
        let target = 0.15 - 0.10 * smoothstep(0.04, 0.65, effective);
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
        profiler: &mut GpuProfiler,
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
        rt_models: Option<&crate::renderer::rt_models::RtModelReceivers>,
        sun_map: Option<(Mat4, Vec3)>,
        current_csm: Option<&CapsuleSunCascades>,
        relit_world: bool,
        sun_depth: &wgpu::TextureView,
        sun_sky: &wgpu::TextureView,
        map_cameras: Option<&crate::renderer::lighting::entity_shadows::EntityShadowState>,
        deep_snow: &crate::renderer::deep_snow::DeepSnowBinding,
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
        let current_csm = current_csm.filter(|_| frame.groups.iter().any(|g| g.lights[..g.span[3] as usize].iter().any(|l| l.source[3] >= 2.0 && l.params[0] > 0.001)));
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
            sun: if let Some(csm) = current_csm { csm.toward.extend(1.0).to_array() } else {
                sun_map.map_or([0.0; 4], |(_, toward)| toward.extend(1.0).to_array())
            },
            screen: [width as f32, height as f32, if relit_world { 1.0 } else { 0.0 }, 0.0],
            csm_view_proj: current_csm.map_or([Mat4::IDENTITY.to_cols_array_2d(); 4], |c| c.matrices.map(|m| m.to_cols_array_2d())),
            csm_texel_sizes: current_csm.map_or([0.0; 4], |c| c.texel_sizes),
            csm_splits: current_csm.map_or([0.0; 4], |c| c.splits),
            csm_forward: current_csm.map_or([0.0; 4], |c| c.forward.extend(0.0).to_array()),
            csm_params: current_csm.map_or([0.0; 4], |c| [1.0, if c.sky_admission { 1.0 } else { 0.0 }, crate::renderer::BEVY_CSM_SHADOW_DEPTH_BIAS, crate::renderer::BEVY_CSM_SHADOW_NORMAL_BIAS]),
        };
        queue.write_buffer(&g.camera, 0, bytemuck::bytes_of(&camera));
        if let Some(b) = tiles.bounds.filter(|_| frame.mode != 0) {
            // Tiles are the only occluder. A rejected Slang pipeline turns
            // `maps_usable` off; the next frame keeps no exclusion list.
            let Some((mf, cameras)) = frame.maps.as_ref().zip(map_cameras).filter(|_| g.ensure_maps(device)) else { return; };
            g.ensure_mask(device, models, rt_models);
            if g.targets.is_none() {
                g.targets = Some(ReceiverTargets::new(device, samples, width, height));
            }
            // Draw each tiled character once per light into its own atlas
            // tile (entity-filtered depth-only model draws).
            {
                let m = g.maps.as_mut().unwrap();
                m.ensure_targets(device, width, height, mf.config.atlas());
                queue.write_buffer(&m.tiles, 0, bytemuck::cast_slice(&mf.tiles));
                queue.write_buffer(&m.group_tiles, 0, bytemuck::cast_slice(&mf.group_tiles));
                for (i, (_, view_proj)) in mf.casters.iter().enumerate() {
                    cameras.write_camera(queue, i, *view_proj);
                }
                profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleMapAtlas, false);
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Character shadow-map atlas"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &m.atlas.as_ref().unwrap().1,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        ..Default::default()
                    });
                    for (i, (entity, _)) in mf.casters.iter().enumerate() {
                        let tile = &mf.tiles[i];
                        pass.set_viewport(tile.atlas[0], tile.atlas[1], tile.atlas[2], tile.atlas[2], 0.0, 1.0);
                        pass.set_scissor_rect(tile.atlas[0] as u32, tile.atlas[1] as u32, tile.atlas[2] as u32, tile.atlas[2] as u32);
                        let only = HashSet::from([*entity]);
                        models.draw_character_map_shadow(&mut pass, &cameras.cameras[i].1, &only);
                    }
                }
                profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleMapAtlas, true);
            }
            let targets = g.targets.as_ref().unwrap();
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
            profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleReceivers, false);
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Capsule receiver normals"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &targets.receiver,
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
            profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleReceivers, true);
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
                    binding: 3,
                    resource: g.groups.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&targets.receiver),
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
            // Tile matrices, per-group tile slots and the atlas feed both
            // passes, with an image-space gather in between.
            let m = g.maps.as_ref().unwrap();
            {
                entries.push(wgpu::BindGroupEntry { binding: 12, resource: m.tiles.as_entire_binding() });
                entries.push(wgpu::BindGroupEntry { binding: 13, resource: m.group_tiles.as_entire_binding() });
                entries.push(wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(&m.atlas.as_ref().unwrap().1),
                });
            }
            entries.extend(deep_snow.receiver_entries(19));
            let mut evaluate_entries = entries.clone();
            evaluate_entries.push(wgpu::BindGroupEntry {
                binding: 10,
                resource: g.active.as_entire_binding(),
            });
            evaluate_entries.push(wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&targets.half),
            });
            let evaluate = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Capsule half resolution input/output"),
                layout: &m.evaluate_layout,
                entries: &evaluate_entries,
            });
            profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleEvaluate, false);
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Capsule tiled visibility"),
                    ..Default::default()
                });
                pass.set_pipeline(&m.evaluate);
                pass.set_bind_group(0, &evaluate, &[]);
                pass.dispatch_workgroups(end_x - origin[0], end_y - origin[1], 1);
            }
            profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleEvaluate, true);
            // The composite reads the gathered result in place of the raw one.
            let composite_half;
            {
                let filtered = &m.filtered.as_ref().unwrap().1;
                let [search_n, gather_n] = mf.config.taps();
                let (half_w, half_h) = (width.div_ceil(2), height.div_ceil(2));
                let params = IsgParams {
                    region: [origin[0] * TILE, origin[1] * TILE, (end_x * TILE).min(half_w), (end_y * TILE).min(half_h)],
                    params: [ISG_SEARCH_WORLD, ISG_MAX_RADIUS, search_n, gather_n],
                };
                queue.write_buffer(&m.params, 0, bytemuck::bytes_of(&params));
                let gather = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Character map image-space gather"),
                    layout: &m.gather_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: g.camera.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 10, resource: g.active.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 15, resource: wgpu::BindingResource::TextureView(&targets.half) },
                        wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::Sampler(&m.sampler) },
                        wgpu::BindGroupEntry { binding: 17, resource: wgpu::BindingResource::TextureView(filtered) },
                        wgpu::BindGroupEntry { binding: 18, resource: m.params.as_entire_binding() },
                    ],
                });
                profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleGather, false);
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("Character map image-space gather"),
                        ..Default::default()
                    });
                    pass.set_pipeline(&m.gather);
                    pass.set_bind_group(0, &gather, &[]);
                    pass.dispatch_workgroups(end_x - origin[0], end_y - origin[1], 1);
                }
                profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleGather, true);
                composite_half = filtered;
            }
            entries.push(wgpu::BindGroupEntry {
                binding: 11,
                resource: g.active.as_entire_binding(),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(composite_half),
            });
            let composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Capsule bilateral composite"),
                layout: &m.composite_layout,
                entries: &entries,
            });
            profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleComposite, false);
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
            pass.set_pipeline(&m.composite);
            pass.set_bind_group(0, &composite, &[]);
            pass.draw_indirect(&g.active, 0);
            drop(pass);
            profiler.write_encoder_timestamp(encoder, GpuPass::CapsuleComposite, true);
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
use crate::renderer::world::shader_input::{prepare_capsule_stage, record_compiler};

const RECEIVER_SLANG: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/capsule_receiver.slang"));
const CAPSULE_SLANG: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/capsule_shadows.slang"));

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
struct ReceiverTargets {
    _receiver: wgpu::Texture,
    receiver: wgpu::TextureView,
    _half: wgpu::Texture,
    half: wgpu::TextureView,
}

impl ReceiverTargets {
    fn new(device: &wgpu::Device, samples: u32, width: u32, height: u32) -> Self {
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
        Self { _receiver: receiver_tex, receiver, _half: half_tex, half }
    }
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
        Self {
            format,
            samples,
            width,
            height,
            camera,
            groups,
            tiles,
            active,
            targets: None,
            receiver_pipelines: Default::default(),
            maps: None,
            maps_failed: false,
        }
    }
    /// The pipelines are native Slang only. On any rejection the session
    /// stops excluding characters from the ordinary entity casters.
    fn ensure_maps(&mut self, device: &wgpu::Device) -> bool {
        if self.maps.is_some() { return true; }
        if self.maps_failed { return false; }
        match MapsGpu::new(device, self.format, self.samples, self.width, self.height) {
            Ok(maps) => {
                eprintln!("[CAPSULE SHADER] character shadow maps: Slang evaluate/gather/composite");
                self.maps = Some(maps);
                true
            }
            Err(error) => {
                eprintln!("[CAPSULE SHADER] character shadow maps unavailable, using ordinary entity shadow casters: {error}");
                self.maps_failed = true;
                false
            }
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
                let (stage,raw)=if !skin && models.rt_prepared && rt_models.is_some() {(rt_models.unwrap().vertex.clone(),2)}
                    else {(ordinary.clone(),0)};
                if self.receiver_pipelines[slot].as_ref().is_some_and(|p|p.stage==stage && p.raw==raw) {continue;}
                let layout=if skin {&models.lit_skin_pipeline_layout}else{&models.lit_pipeline_layout};
                let entry=if i==0 {"fs_capsule_receiver"}else{"fs_capsule_receiver_alpha"};
                let build=|fs:&wgpu::ShaderModule|crate::renderer::studio_entity_mask::capsule_pipeline(device,layout,&stage.module,fs,skin,self.samples,wgpu::ColorWrites::ALL,i!=0,if !stage.slang && skin{Some(stage.source_material)}else{None},raw!=0);
                let result=if stage.slang {
                    let recipe=native::model(skin,Variant::Ordinary);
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
                // The shared accepted vertex stage may read the tidewater receiver.
                pass.set_bind_group(4,&models.lighting_bind_group,&[]);
                if !skin {
                    pass.set_vertex_buffer(0,vertices.slice(..));
                    pass.set_index_buffer(indices.slice(..),wgpu::IndexFormat::Uint32);
                    if receiver.raw!=0 {
                        let raw=models.rt_raw_color_buffer.as_ref();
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
}

const MAPS_EVALUATE_BINDINGS: &[u32] = &[0,1,3,4,5,6,8,9,10,12,13,14,19,20,21,22];
const MAPS_COMPOSITE_BINDINGS: &[u32] = &[0,1,3,4,5,7,8,9,11,12,13,14,19,20,21,22];
const MAPS_GATHER_BINDINGS: &[u32] = &[0,10,15,16,17,18];

/// Character shadow-map GPU state: layouts, the evaluate/gather/composite
/// pipelines, and the lazily allocated atlas and gathered half-res result.
struct MapsGpu {
    evaluate_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    gather_layout: wgpu::BindGroupLayout,
    evaluate: wgpu::ComputePipeline,
    composite: wgpu::RenderPipeline,
    gather: wgpu::ComputePipeline,
    tiles: wgpu::Buffer,
    group_tiles: wgpu::Buffer,
    params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    atlas: Option<(wgpu::Texture, wgpu::TextureView)>,
    filtered: Option<(wgpu::Texture, wgpu::TextureView)>,
}

impl MapsGpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32, width: u32, height: u32) -> Result<Self, String> {
        let _ = (width, height);
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let storage = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let read_write = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled };
        let sun_array = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
        let half_write = wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension: wgpu::TextureViewDimension::D2,
        };
        let common = |stage| vec![
            entry(0, stage, uniform),
            entry(1, stage, texture(wgpu::TextureSampleType::Depth, samples > 1)),
            entry(3, stage, storage),
            entry(4, stage, texture(wgpu::TextureSampleType::Float { filterable: false }, samples > 1)),
            entry(5, stage, storage),
            entry(8, stage, sun_array),
            entry(9, stage, sun_array),
            entry(12, stage, storage),
            entry(13, stage, storage),
            entry(14, stage, texture(wgpu::TextureSampleType::Depth, false)),
            entry(19, stage, uniform),
            entry(20, stage, texture(wgpu::TextureSampleType::Float { filterable: false }, false)),
            entry(21, stage, texture(wgpu::TextureSampleType::Float { filterable: false }, false)),
            entry(22, stage, texture(wgpu::TextureSampleType::Float { filterable: false }, false)),
        ];
        let compute = wgpu::ShaderStages::COMPUTE;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let mut evaluate_entries = common(compute);
        evaluate_entries.push(entry(6, compute, half_write));
        evaluate_entries.push(entry(10, compute, read_write));
        let evaluate_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("character map evaluate layout"), entries: &evaluate_entries,
        });
        let mut composite_entries = common(fragment);
        composite_entries[0].visibility = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        composite_entries.push(entry(7, fragment, texture(wgpu::TextureSampleType::Float { filterable: false }, false)));
        composite_entries.push(entry(11, wgpu::ShaderStages::VERTEX, storage));
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("character map composite layout"), entries: &composite_entries,
        });
        let gather_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("character map gather layout"),
            entries: &[
                entry(0, compute, uniform),
                entry(10, compute, read_write),
                entry(15, compute, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
                entry(16, compute, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(17, compute, half_write),
                entry(18, compute, uniform),
            ],
        });
        let defines = BTreeMap::from([
            ("DJK_SAMPLE_COUNT".into(), samples.to_string()),
        ]);
        let cache = crate::pipeline_cache::get();
        let layout = |label, group: &wgpu::BindGroupLayout| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label), bind_group_layouts: &[Some(group)], immediate_size: 0,
        });
        let evaluate_pipeline_layout = layout("character map evaluate pipeline layout", &evaluate_layout);
        let gather_pipeline_layout = layout("character map gather pipeline layout", &gather_layout);
        let composite_pipeline_layout = layout("character map composite pipeline layout", &composite_layout);
        let compute_pipeline = |label, layout: &wgpu::PipelineLayout, entry: &str, bindings: &[u32]| -> Result<wgpu::ComputePipeline, String> {
            let cs = prepare_capsule_stage(device, CAPSULE_SLANG, entry, Stage::Compute, &defines, &[bindings], (8, 8, 1))?;
            let pipeline = native_pipeline(device, true, || device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label), layout: Some(layout), module: &cs, entry_point: Some(entry),
                compilation_options: Default::default(), cache: cache.as_ref(),
            }))?;
            record_compiler(true, "(compute)", entry, "capsule native Slang");
            Ok(pipeline)
        };
        let evaluate = compute_pipeline("character map half-res visibility", &evaluate_pipeline_layout, "cs_evaluate", MAPS_EVALUATE_BINDINGS)?;
        let gather = compute_pipeline("character map image-space gather", &gather_pipeline_layout, "cs_gather", MAPS_GATHER_BINDINGS)?;
        let vs = prepare_capsule_stage(device, CAPSULE_SLANG, "vs_tiles", Stage::Vertex, &defines, &[MAPS_COMPOSITE_BINDINGS], (1, 1, 1))?;
        let fs = prepare_capsule_stage(device, CAPSULE_SLANG, "fs_composite", Stage::Fragment, &defines, &[MAPS_COMPOSITE_BINDINGS], (1, 1, 1))?;
        let composite = native_pipeline(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("character map depth-aware composite"),
            layout: Some(&composite_pipeline_layout),
            vertex: wgpu::VertexState { module: &vs, entry_point: Some("vs_tiles"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("fs_composite"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
                        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: cache.as_ref(),
        }))?;
        record_compiler(true, "vs_tiles", "fs_composite", "capsule native Slang");
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        Ok(Self {
            evaluate_layout,
            composite_layout,
            gather_layout,
            evaluate,
            composite,
            gather,
            tiles: buffer("character map tiles", (MAX_MAP_DRAWS * std::mem::size_of::<MapTile>()) as u64, wgpu::BufferUsages::STORAGE),
            group_tiles: buffer("character map group tiles", (MAX_GROUPS * 16) as u64, wgpu::BufferUsages::STORAGE),
            params: buffer("character map gather params", std::mem::size_of::<IsgParams>() as u64, wgpu::BufferUsages::UNIFORM),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("character map gather bilinear"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            atlas: None,
            filtered: None,
        })
    }

    /// Caster atlas (Depth16Unorm: 8 MiB at the default 8x8 grid of 256
    /// slots) and one half-resolution RGBA16F target; both are released with
    /// the capsule targets. The atlas is rebuilt only when its cvar-derived
    /// size changes.
    fn ensure_targets(&mut self, device: &wgpu::Device, width: u32, height: u32, atlas: [u32; 2]) {
        let texture = |label, size: wgpu::Extent3d, format, usage| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label), size, mip_level_count: 1, sample_count: 1,
                dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            (texture, view)
        };
        if self.atlas.as_ref().is_none_or(|(t, _)| [t.width(), t.height()] != atlas) {
            self.atlas = Some(texture("character shadow-map atlas",
                wgpu::Extent3d { width: atlas[0], height: atlas[1], depth_or_array_layers: 1 },
                wgpu::TextureFormat::Depth16Unorm,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING));
        }
        if self.filtered.is_none() {
            self.filtered = Some(texture("character map gathered visibility",
                wgpu::Extent3d { width: width.div_ceil(2), height: height.div_ceil(2), depth_or_array_layers: 1 },
                wgpu::TextureFormat::Rgba16Float,
                wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING));
        }
    }
}
