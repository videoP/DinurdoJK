//! Camera-independent static sunlight in lightmap UV space. The existing AO
//! rasterizer supplies receivers; one cancellable worker traces static visibility.
//! The shared lightmap compositor owns the final subtraction/tone/sun result.
use crate::renderer::{
    Arc, DrawBatch, DrawClass, GpuImage, GpuVertex, Renderer, StaticAoBvh, StaticAoRenderTriangle,
    SunVisibilityMode, SunBakeStage, StaticAoTexelSample, TextureData, Vec3, scene,
};
use rayon::prelude::*;
use std::collections::HashMap;
use std::time::Instant;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc, OnceLock,
};

#[path = "sky_transport.rs"]
mod sky_transport;
use sky_transport::TransportBake;

#[path = "direct_bake_cache.rs"]
pub(super) mod direct_bake_cache;

#[path = "adaptive_sun.rs"]
pub(super) mod adaptive_sun;

#[path = "sun_penumbra.rs"]
mod sun_penumbra;

/// Choose a bake-only Rayon worker count without touching any of the game's
/// other thread pools. The automatic policy budgets for the main thread, the
/// render thread, one audio callback thread, this bake's coordinator(s), and
/// active background-game jobs, then reserves one more logical CPU's capacity.
/// This is a scheduling budget, not CPU affinity: the OS may still schedule
/// several threads on the same logical processor.
fn automatic_bake_workers(logical: usize, coordinators: usize, active_background: usize) -> usize {
    const MAIN_RENDER_AUDIO: usize = 3;
    const FREE_LOGICAL_CPU: usize = 1;
    logical.saturating_sub(
        MAIN_RENDER_AUDIO
            .saturating_add(coordinators)
            .saturating_add(active_background)
            .saturating_add(FREE_LOGICAL_CPU)
    ).max(1)
}

pub(super) fn bake_worker_count(requested: u8, coordinators: usize) -> usize {
    if requested != 0 {
        return usize::from(requested.min(32));
    }
    let logical = std::thread::available_parallelism().map_or(1, usize::from);
    // Main and render are already covered above, even if between tracked tasks.
    // Only count *active* additional game workers, not parked pool threads.
    let active_background = crate::thread_activity::snapshot().iter().filter(|entry| {
        entry.active && !matches!(
            entry.slot,
            crate::thread_activity::ThreadSlot::Main | crate::thread_activity::ThreadSlot::Render
        )
    }).count();
    automatic_bake_workers(logical, coordinators, active_background)
}

#[derive(Clone)]
pub(in crate::renderer) struct Geometry {
    vertices: Arc<Vec<GpuVertex>>,
    batches: Vec<DrawBatch>,
    textures: Arc<Vec<TextureData>>,
    receivers: Arc<Vec<crate::renderer::StaticAoLightmapTriangle>>,
    // Each immutable geometry revision shares its lazy receiver variants with
    // cloned bake jobs. World upload never smooths unused receiver modes.
    sun_receivers: Arc<OnceLock<Vec<crate::renderer::StaticAoLightmapTriangle>>>,
    auto_receivers: Arc<OnceLock<Vec<crate::renderer::StaticAoLightmapTriangle>>>,
    model_materials: Vec<bool>,
    /// The original world prefix has complete material stage lists. Inline
    /// instances currently copy only their selected lightmap/vertex receivers.
    world_batch_count: usize,
    /// For each immutable sun receiver vertex, the actual indexed draw vertex.
    /// Inline *N vertices live after the static-AO prefix.
    vertex_gpu_indices: Arc<Vec<u32>>,
    /// Map identity and cache folder for the per-map sky-openness file.
    /// None (tests, source maps) traces every time.
    disk_cache: Option<scene::StaticBspAoCacheInfo>,
    /// `lightmap_charts` started on a background thread during world upload,
    /// so the first frame's lightmap cache does not compute it inline.
    chart_prefetch: Arc<std::sync::Mutex<Option<ChartPrefetch>>>,
}

/// Background computation of `Geometry::lightmap_charts` for one size set.
pub(in crate::renderer) struct ChartPrefetch {
    sizes: Vec<[u32; 2]>,
    handle: std::thread::JoinHandle<Vec<Vec<u32>>>,
}

impl ChartPrefetch {
    /// `receivers` must be the same triangles `Geometry::new` collects for this
    /// geometry; a size mismatch at use simply recomputes inline.
    pub(in crate::renderer) fn spawn(
        receivers: Vec<crate::renderer::StaticAoLightmapTriangle>,
        sizes: Vec<[u32; 2]>,
    ) -> Option<Self> {
        let worker_sizes = sizes.clone();
        std::thread::Builder::new()
            .name("jka-lightmap-charts".into())
            .spawn(move || {
                let started = Instant::now();
                let charts = lightmap_charts_for(&receivers, &worker_sizes);
                rverbose!(2, "[SUN LIGHTMAP] lightmap charts prefetched: {} triangles, {} page(s), {:.1} ms",
                    receivers.len(), worker_sizes.len(), started.elapsed().as_secs_f64() * 1000.0);
                charts
            })
            .ok()
            .map(|handle| Self { sizes, handle })
    }
}

fn lightmap_charts_for(
    receivers: &[crate::renderer::StaticAoLightmapTriangle],
    sizes: &[[u32; 2]],
) -> Vec<Vec<u32>> {
    crate::renderer::static_ao::bvh::rasterize_lightmap_band(
        &charted_receivers(receivers), sizes, LIGHTMAP_GUTTER_REACH,
    ).1
}

/// Receivers with `owner` = 1-based lightmap chart (UV island).
fn charted_receivers(
    receivers: &[crate::renderer::StaticAoLightmapTriangle],
) -> Vec<crate::renderer::StaticAoLightmapTriangle> {
    let mut charted = receivers.to_vec();
    for (triangle, chart) in charted.iter_mut().zip(triangle_charts(receivers)) {
        triangle.owner = chart;
    }
    charted
}

impl Geometry {
    pub(in crate::renderer) fn new(
        vertices: Arc<Vec<GpuVertex>>,
        batches: Vec<DrawBatch>,
        textures: Arc<Vec<TextureData>>,
        materials: &scene::MaterialDebugInfo,
        world_batch_count: usize,
        vertex_gpu_indices: Vec<u32>,
    ) -> Self {
        debug_assert_eq!(vertices.len(), vertex_gpu_indices.len());
        let receivers = Arc::new(crate::renderer::collect_static_ao_lightmap_triangles(
            &vertices, &batches,
        ));
        let model_materials = batches
            .iter().enumerate()
            .map(|(index, b)| {
                // r_drawBSPModelSurfaces is a WORLD built-in-model switch.
                // Inline *N instances have their own entity visibility and
                // must not lose vertex sky illumination based on this flag.
                index < world_batch_count && materials
                    .entries
                    .get(b.material_debug_index as usize)
                    .is_some_and(|m| m.name.starts_with("models/"))
            })
            .collect();
        Self {
            vertices,
            batches,
            textures,
            receivers,
            sun_receivers: Arc::new(OnceLock::new()),
            auto_receivers: Arc::new(OnceLock::new()),
            model_materials,
            world_batch_count,
            vertex_gpu_indices: Arc::new(vertex_gpu_indices),
            disk_cache: None,
            chart_prefetch: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub(in crate::renderer) fn with_chart_prefetch(self, prefetch: Option<ChartPrefetch>) -> Self {
        if let Ok(mut slot) = self.chart_prefetch.lock() {
            *slot = prefetch;
        }
        self
    }

    pub(in crate::renderer) fn with_disk_cache(mut self, cache: Option<scene::StaticBspAoCacheInfo>) -> Self {
        self.disk_cache = cache;
        self
    }

    /// r_bakedSunNormals: 0 authored vertex normals, 1 shared-edge smoothing,
    /// 2 vertex-position auto-smooth. Casters always use the real triangles.
    fn sun_receivers(&self, mode: u8) -> &[crate::renderer::StaticAoLightmapTriangle] {
        let (cache, smooth): (_, fn(&mut [crate::renderer::StaticAoLightmapTriangle]) -> usize) =
            match mode {
                0 => return self.receivers.as_slice(),
                1 => (&self.sun_receivers, smooth_sun_receiver_normals),
                _ => (&self.auto_receivers, auto_smooth_sun_receiver_normals),
            };
        // Called by the sunlight/sky bake, rather than Geometry::new on the
        // render thread. Keep authored normals untouched for other consumers.
        cache.get_or_init(|| {
            let started = Instant::now();
            let mut receivers = self.receivers.as_ref().clone();
            let corners = smooth(&mut receivers);
            rverbose!(1, "[SUN LIGHTMAP] receiver normals mode={mode}: {corners} corners, {} triangles, {:.1} ms",
                receivers.len(), started.elapsed().as_secs_f64() * 1000.0);
            receivers
        }).as_slice()
    }

    /// Per-luxel lightmap chart IDs at the ORIGINAL lightmap resolution, for
    /// the compositor's chart-aware reconstruction. 0 = no chart. Gutter
    /// luxels belong to the NEAREST chart (not a dilation tie-break), matching
    /// the local lamp-sum bake's gutter samples exactly.
    pub(in crate::renderer) fn lightmap_charts(&self, sizes: &[[u32; 2]]) -> Vec<Vec<u32>> {
        // A prefetch is consumed once; later calls (other sizes) compute inline.
        let prefetch = self.chart_prefetch.lock().ok().and_then(|mut slot| slot.take());
        if let Some(prefetch) = prefetch.filter(|prefetch| prefetch.sizes == sizes) {
            if let Ok(charts) = prefetch.handle.join() {
                return charts;
            }
        }
        lightmap_charts_for(&self.receivers, sizes)
    }

    /// Receivers with `owner` = 1-based lightmap chart (UV island).
    fn charted_receivers(&self) -> Vec<crate::renderer::StaticAoLightmapTriangle> {
        charted_receivers(&self.receivers)
    }
}

/// Luxels within this UV distance of a chart are that chart's gutter: one
/// bilinear footprint past its edge, plus diagonal corners.
const LIGHTMAP_GUTTER_REACH: f32 = 1.5;

/// Lightmap charts are the connected components of lightmap-UV space: the
/// triangles of one BSP surface share UV vertices; separately packed atlas
/// islands never do. Returns a 1-based chart per triangle.
fn triangle_charts(triangles: &[crate::renderer::StaticAoLightmapTriangle]) -> Vec<u32> {
    fn root(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            parent[node] = parent[parent[node]];
            node = parent[node];
        }
        node
    }
    let mut parent: Vec<usize> = (0..triangles.len()).collect();
    let mut first: HashMap<(usize, [i64; 2]), usize> = HashMap::new();
    for (ti, triangle) in triangles.iter().enumerate() {
        for uv in triangle.uvs {
            let key = (triangle.texture, uv.map(|v| (f64::from(v) * 262144.0).round() as i64));
            let other = *first.entry(key).or_insert(ti);
            let a = root(&mut parent, other);
            let b = root(&mut parent, ti);
            if a != b { parent[b] = a; }
        }
    }
    let mut ids = HashMap::new();
    (0..triangles.len()).map(|ti| {
        let r = root(&mut parent, ti);
        let next = ids.len() as u32 + 1;
        *ids.entry(r).or_insert(next)
    }).collect()
}

/// q3map2-style smoothing angle: each corner averages the vertex normals of
/// every corner at the same welded position whose FACE normal lies within 45
/// degrees of its own face. No shared edge or material match is required, so
/// T-junctions, split charts and blended terrain shaders still smooth. There is
/// no transitive chaining: a 90-degree brush corner stays hard.
fn auto_smooth_sun_receiver_normals(
    triangles: &mut [crate::renderer::StaticAoLightmapTriangle],
) -> usize {
    let face_normals: Vec<Vec3> = triangles.iter().map(|t| {
        let p = t.positions.map(Vec3::from_array);
        let geometric = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let shading = t.normals.iter().fold(Vec3::ZERO, |s, &n| s + Vec3::from_array(n));
        if geometric.dot(shading) < 0.0 { -geometric } else { geometric }
    }).collect();
    let mut welded: HashMap<[i32; 3], Vec<(usize, usize)>> = HashMap::new();
    for (ti, triangle) in triangles.iter().enumerate() {
        if face_normals[ti].length_squared() < 0.5 { continue; }
        for corner in 0..3 {
            let key = triangle.positions[corner].map(|v| (v * 8.0).round() as i32);
            welded.entry(key).or_default().push((ti, corner));
        }
    }
    let corner_angle = |t: &crate::renderer::StaticAoLightmapTriangle, corner: usize| {
        let p = Vec3::from_array(t.positions[corner]);
        let u = (Vec3::from_array(t.positions[(corner + 1) % 3]) - p).normalize_or_zero();
        let v = (Vec3::from_array(t.positions[(corner + 2) % 3]) - p).normalize_or_zero();
        u.dot(v).clamp(-1.0, 1.0).acos()
    };
    let mut updates = Vec::new();
    for corners in welded.values() {
        if corners.len() < 2 { continue; }
        for &(ti, corner) in corners {
            let face = face_normals[ti];
            let mut sum = Vec3::ZERO;
            let mut members = 0;
            for &(other, other_corner) in corners {
                if face_normals[other].dot(face) < 0.707_106_77 { continue; }
                let n = Vec3::from_array(triangles[other].normals[other_corner]).normalize_or_zero();
                sum += n * corner_angle(&triangles[other], other_corner);
                members += 1;
            }
            let smooth = sum.normalize_or_zero();
            let original = Vec3::from_array(triangles[ti].normals[corner]).normalize_or_zero();
            if members >= 2 && smooth.is_finite() && smooth.length_squared() > 0.5
                && original.dot(smooth) < 0.999_99
            {
                updates.push((ti, corner, smooth));
            }
        }
    }
    for &(ti, corner, smooth) in &updates {
        triangles[ti].normals[corner] = smooth.to_array();
    }
    updates.len()
}

/// Hanika 2021 "Hacking the shadow terminator": move the ray origin from the
/// flat facet onto the curved surface implied by the shading normals. Without
/// this, a smoothed receiver on a coarse convex wall traces grazing sun rays
/// into its neighbouring facets and the self-shadow is faceted again.
fn terminator_origin(triangle: &crate::renderer::StaticAoLightmapTriangle, bary: [f32; 3]) -> Vec3 {
    let p = triangle.positions.map(Vec3::from_array);
    let position = p[0] * bary[0] + p[1] * bary[1] + p[2] * bary[2];
    let mut curved = Vec3::ZERO;
    for i in 0..3 {
        let n = Vec3::from_array(triangle.normals[i]).normalize_or_zero();
        curved += (position - n * (position - p[i]).dot(n).min(0.0)) * bary[i];
    }
    curved
}

/// A compiled BSP surface can reference a lightmap page even when its actual
/// authored shader never samples that page (e.g. an alpha-tested `rgbGen vertex`
/// seaweed patch). The draw stage, not the BSP's lightmap metadata or
/// LIGHTMAP_BY_VERTEX flag, determines whether the baked vertex RGB is visible.
/// Do not also tint a range that *does* consume a lightmap in another stage:
/// that would double-apply the cached sky gain to a lightmap-lit material.
/// The model-surface visibility switch still applies only to world models/*.
fn static_vertex_sky_receiver(
    is_model_material: bool,
    draw_model_surfaces: bool,
    rgb_gen: jka_assets::shader::RgbGen,
    class: DrawClass,
    additive_sky_stage: bool,
    has_lightmap_lighting: bool,
    world_or_compiled_vertex: bool,
) -> bool {
    (!is_model_material || draw_model_surfaces)
        && world_or_compiled_vertex
        && !has_lightmap_lighting
        && ((matches!(rgb_gen, jka_assets::shader::RgbGen::Vertex | jka_assets::shader::RgbGen::ExactVertex)
            && matches!(class, DrawClass::Opaque | DrawClass::Mask))
            || additive_sky_stage)
}

/// Valid bit 31, octahedral normal (2 x 10 bits), ambient sky visibility
/// (6 bits), and direct-light visibility (5 bits). Mode 1 stores both at 1;
/// mode 2 traces the two independent geometric visibility terms per luxel.
fn pack_sky_normal(normal: Vec3, ambient_open: f32, direct_open: f32) -> u32 {
    let n = normal / (normal.x.abs() + normal.y.abs() + normal.z.abs()).max(1e-6);
    let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
    let e = if n.z < 0.0 {
        [(1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y)]
    } else {
        [n.x, n.y]
    };
    let q = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 1023.0).round() as u32;
    let ambient = (ambient_open.clamp(0.0, 1.0) * 63.0).round() as u32;
    let direct = (direct_open.clamp(0.0, 1.0) * 31.0).round() as u32;
    (1 << 31) | (q(e[1]) << 21) | (q(e[0]) << 11) | (direct << 6) | ambient
}

/// Barycentrics of a lightmap UV in a receiver triangle, or None outside it.
fn lightmap_barycentric(t: &crate::renderer::StaticAoLightmapTriangle, uv: [f32; 2]) -> Option<[f32; 3]> {
    let p = t.uvs;
    let area = (p[1][0]-p[0][0])*(p[2][1]-p[0][1]) - (p[1][1]-p[0][1])*(p[2][0]-p[0][0]);
    if area.abs() < 1e-12 { return None; }
    let q = [uv[0]-p[0][0], uv[1]-p[0][1]];
    let b = (q[0]*(p[2][1]-p[0][1])-q[1]*(p[2][0]-p[0][0]))/area;
    let c = ((p[1][0]-p[0][0])*q[1]-(p[1][1]-p[0][1])*q[0])/area;
    let a = 1.0-b-c;
    (a >= -0.00001 && b >= -0.00001 && c >= -0.00001).then_some([a, b, c])
}

/// Reconstruct shading normals only across *shared geometric edges* of the
/// same BSP material, with a 45-degree crease limit. Separate lightmap charts
/// may still meet on a continuous cylinder, but intersecting/overlaid surfaces
/// and deliberate 90-degree brush corners are not joined.
///
/// All of this happens once as map geometry is uploaded. The original vertices,
/// shadow-caster BVH and AO receivers remain exactly as authored.
fn smooth_sun_receiver_normals(
    triangles: &mut [crate::renderer::StaticAoLightmapTriangle],
) -> usize {
    // A fine position quantization tolerates BSP floating-point seam noise.
    // Never match vertices on normal/position alone: require a real common edge.
    type Position = [i32; 3];
    type Edge = (u32, Position, Position);
    fn point(p: [f32; 3]) -> Position {
        p.map(|v| (v * 32.0).round() as i32)
    }
    fn root(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            let next = parent[node];
            parent[node] = parent[next];
            node = parent[node];
        }
        node
    }
    fn join(parent: &mut [usize], a: usize, b: usize) {
        let a = root(parent, a);
        let b = root(parent, b);
        if a != b { parent[b] = a; }
    }
    let count = triangles.len().saturating_mul(3);
    let mut parent: Vec<usize> = (0..count).collect();
    let mut edges: HashMap<Edge, Vec<(usize, usize, usize)>> = HashMap::new();
    let mut face_normals = Vec::with_capacity(triangles.len());
    for (ti, triangle) in triangles.iter().enumerate() {
        let n = triangle.normals.iter().fold(Vec3::ZERO, |sum, &n| {
            sum + Vec3::from_array(n)
        }).normalize_or_zero();
        face_normals.push(n);
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let pa = point(triangle.positions[a]);
            let pb = point(triangle.positions[b]);
            if pa == pb { continue; }
            let (first, last, ca, cb) = if pa < pb {
                (pa, pb, a, b)
            } else {
                (pb, pa, b, a)
            };
            edges.entry((triangle.material, first, last))
                .or_default().push((ti, ca, cb));
        }
    }
    let mut joined_edges = 0usize;
    for adjacent in edges.values() {
        // Non-manifold edges may represent overlapping surfaces or layers.
        if adjacent.len() != 2 { continue; }
        let (a, a0, a1) = adjacent[0];
        let (b, b0, b1) = adjacent[1];
        if a == b || face_normals[a].dot(face_normals[b]) < 0.707_106_77 {
            continue;
        }
        join(&mut parent, a * 3 + a0, b * 3 + b0);
        join(&mut parent, a * 3 + a1, b * 3 + b1);
        joined_edges += 1;
    }
    if joined_edges == 0 { return 0; }

    // Corner-angle weighting avoids triangulation bias: splitting a quad into
    // two triangles must not count as two independent curved-wall segments.
    let mut sums = vec![Vec3::ZERO; count];
    let mut weights = vec![0.0f32; count];
    let mut members = vec![0u32; count];
    for (ti, triangle) in triangles.iter().enumerate() {
        for corner in 0..3 {
            let p = Vec3::from_array(triangle.positions[corner]);
            let u = (Vec3::from_array(triangle.positions[(corner + 1) % 3]) - p)
                .normalize_or_zero();
            let v = (Vec3::from_array(triangle.positions[(corner + 2) % 3]) - p)
                .normalize_or_zero();
            let normal = Vec3::from_array(triangle.normals[corner]).normalize_or_zero();
            if normal.length_squared() < 0.5 || u.length_squared() < 0.5 || v.length_squared() < 0.5 {
                continue;
            }
            let weight = u.dot(v).clamp(-1.0, 1.0).acos();
            let group = root(&mut parent, ti * 3 + corner);
            sums[group] += normal * weight;
            weights[group] += weight;
            members[group] += 1;
        }
    }
    let mut changed = 0;
    for (ti, triangle) in triangles.iter_mut().enumerate() {
        for corner in 0..3 {
            let group = root(&mut parent, ti * 3 + corner);
            if members[group] < 2 || weights[group] <= f32::EPSILON { continue; }
            let smooth = sums[group].normalize_or_zero();
            let original = Vec3::from_array(triangle.normals[corner]).normalize_or_zero();
            if smooth.is_finite() && smooth.length_squared() > 0.5
                && original.dot(smooth) < 0.999_99
            {
                triangle.normals[corner] = smooth.to_array();
                changed += 1;
            }
        }
    }
    changed
}

#[derive(Clone, Debug, PartialEq)]
struct Key {
    cached_texel: u32,
    direction: [f32; 3],
    cloud_coverage_steps: u8,
    /// Quantized hundredths of a degree; 0 preserves legacy directional/cloud bake.
    angular_diameter_cdeg: u16,
    visibility: SunVisibilityMode,
    models: bool,
    tinted: bool,
    sizes: Vec<[u32; 2]>,
    bake_sun: bool,
    aa: u8,
    /// r_bakedSunNormals receiver set, r_bakedSunTerminator origins, and the
    /// r_lightmapSignal 7/8 debug layers (replace flux/cosine with IDs).
    normals: u8,
    terminator: bool,
    debug_layers: u8,
    /// Baked sky world illumination: 0 off, 1 smoothed normals, 2 normals and
    /// sky visibility traced at the original lightmap resolution (`sky_sizes`).
    sky: u8,
    sky_sizes: Vec<[u32; 2]>,
    /// Diagnostic transport is gated by authored-room protection (Blue Water).
    sky_transport: bool,
    local_sources: u32,
    /// Fitted rectangle/piece geometry is part of the lamp cache identity.
    lamp_shape_hash: u64,
    /// Per-light layers (moving-shadow correction) under the 64 MiB budget.
    local_sizes: Vec<[u32; 2]>,
    /// Chart-exact RGB lamp sum, normally at the original luxel resolution.
    local_total_sizes: Vec<[u32; 2]>,
    locals: Vec<(usize, scene::DynamicLight)>,
    local_shapes: Vec<Option<scene::LampShape>>,
}

/// An explicit Realtime sun is lit by live CSM; its static source is not
/// needed even if the general baked-sun-cache preference remains enabled for
/// authored-sun removal. Ordinary (non-relit) cache users are unchanged.
fn needs_static_replacement_sun(
    cache: bool, debug_mode: u32, csm: bool, relighting_mode: u8, sun_override: bool,
) -> bool {
    cache && debug_mode == 0 && csm && !(sun_override && relighting_mode >= 2)
}

/// Only replacement sunlight depends on the player's sun direction. Sky
/// openness, white-sky transport and local emitters are fixed in map space.
/// Never let time/yaw/pitch invalidate their cached geometry traces.
fn static_trace_direction(bake_sun: bool, current: [f32; 3]) -> [f32; 3] {
    if bake_sun { current } else { [0.0, -1.0, 0.0] }
}

/// A q3map LIGHTMAP_BY_VERTEX BSP receiver without a lightmap atlas coordinate.
/// Its authored colour stays immutable; the sky-only GPU composition consumes
/// this position-independent baked visibility using the same packed format as luxels.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct VertexSkySample {
    /// Direct draw-buffer address, including private inline BMODEL vertices.
    pub gpu_index: u32,
    /// Original compiled RGB for inline models (world RGB uses AO-adjusted source).
    pub authored_color: [f32; 4],
    pub packed: u32,
    /// Stable direct/bounced white-sky response; negative when protection is OFF.
    pub transport: [f32; 2],
}

struct BakeOutput {
    sun: Vec<Vec<f32>>,
    adaptive_sun: Vec<Vec<u32>>,
    local: Vec<Vec<f32>>,
    /// Per page: R, G, B lamp-sum layers at `Key::local_total_sizes`.
    local_totals: Vec<Vec<f32>>,
    local_disk_hit: bool,
    /// Per sun page: valid bit, octahedral normal, ambient and direct visibility.
    sky: Vec<Vec<u32>>,
    vertex_sky: Vec<VertexSkySample>,
    transport: Option<Arc<TransportBake>>,
}

/// Worker counts real completed receiver luxels.  The UI reserves 2% for the
/// render-thread upload/composition so 100% means the lightmap is actually ready.
#[derive(Default)]
struct BakeProgress {
    stage: AtomicU32,
    done: AtomicU32,
}
impl BakeProgress {
    fn set(&self, stage: u32, done: u32) {
        self.stage.store(stage, Ordering::Relaxed);
        self.done.fetch_max(done.min(980), Ordering::Relaxed);
    }
    fn fraction(&self, from: u32, span: u32, finished: u32, total: u32) {
        let done = from + (u64::from(span) * u64::from(finished.min(total))
            / u64::from(total.max(1))) as u32;
        self.done.fetch_max(done.min(980), Ordering::Relaxed);
    }
}

struct Pending {
    key: Key,
    reuse: Reuse,
    progress: Arc<BakeProgress>,
    rx: mpsc::Receiver<Result<BakeOutput, String>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(in crate::renderer) struct StaticSun {
    pub geometry: Option<Geometry>,
    pending: Option<Pending>,
    key: Option<Key>,
    resident: std::collections::VecDeque<direct_bake_cache::Resident>,
    pub flux: Vec<GpuImage>,
    pub(super) adaptive_sun: Vec<Arc<[u32]>>,
    pub local_flux: Vec<GpuImage>,
    /// Full-resolution RGB lamp sum (3 R32F layers) read by the compositor.
    pub local_totals: Vec<GpuImage>,
    /// R32Uint packed smoothed normal + sky visibility per sun page.
    pub sky_normals: Vec<GpuImage>,
    pub vertex_sky: Vec<VertexSkySample>,
    /// One original-resolution transport result per map/receiver configuration.
    /// Independent of celestial direction; replaced, never accumulated.
    transport: Option<Arc<TransportBake>>,
    pub sky_transport: Vec<GpuImage>,
    pub local_lights: Vec<(usize, scene::DynamicLight)>,
    /// Keys whose bake produced the installed lamp / sky-normal pages. A
    /// later bake with the same inputs for those pages reuses them.
    local_from: Option<Key>,
    sky_from: Option<Key>,
    pub generation: u64,
    failed: Option<Key>,
    source_sizes: Vec<[u32; 2]>,
    bake_started: Option<Instant>,
    bake_workers: usize,
}

/// Upsample sunlight independently of the authored indirect light. Half-float
/// colour plus the R32F incident-flux image share a bounded 128 MiB budget.
pub(super) fn output_sizes(base: &[[u32; 2]], limit: u32) -> Vec<[u32; 2]> {
    if base.iter().any(|s| s[0] > limit || s[1] > limit)
        || base
            .iter()
            .map(|s| u64::from(s[0]) * u64::from(s[1]) * 16)
            .sum::<u64>()
            > 128 * 1024 * 1024
    {
        return Vec::new();
    }
    let mut scale = 4u32;
    while scale > 1
        && (base
            .iter()
            .any(|s| s[0].saturating_mul(scale) > limit || s[1].saturating_mul(scale) > limit)
            || base
                .iter()
                .map(|s| u64::from(s[0]) * u64::from(s[1]) * u64::from(scale * scale) * 16)
                .sum::<u64>()
                > 128 * 1024 * 1024)
    {
        scale /= 2;
    }
    base.iter().map(|s| [s[0] * scale, s[1] * scale]).collect()
}

pub(in crate::renderer) fn moving_static_material(
    batch: &DrawBatch,
    visibility: SunVisibilityMode,
) -> bool {
    (batch.alpha_cutoff != 0.0
        || (visibility == SunVisibilityMode::Filtered
            && batch.pipeline.class == DrawClass::Transparent
            && translucent_sun_caster(batch)))
        && !fixed_uv(batch)
}

/// Filtered sun visibility: a translucent surface occludes the sun only when
/// it is alpha blended over what lies behind it (dst * (1 - src alpha)), or is
/// an authored q3map2 alphaShadow / lightFilter caster. Additive glows and
/// clouds (GL_ONE GL_ONE) and modulate filters add or tint light; their
/// texture alpha is not coverage, so they never cast sun shadows.
pub(in crate::renderer) fn translucent_sun_caster(batch: &DrawBatch) -> bool {
    batch.alpha_shadow || batch.light_filter || matches!(
        batch.pipeline.blend,
        crate::scene::BlendMode::Custom(_, crate::materials::BlendFactor::OneMinusSrcAlpha)
    )
}

fn fixed_uv(batch: &DrawBatch) -> bool {
    batch.animation.is_none()
        && !matches!(batch.alpha_gen, jka_assets::shader::AlphaGen::Wave(_))
        && matches!(
            batch.tc_gen,
            jka_assets::shader::TcGen::Base
                | jka_assets::shader::TcGen::Lightmap
                | jka_assets::shader::TcGen::Vector(..)
        )
        && batch.tc_mods.iter().all(|m| {
            matches!(
                m,
                jka_assets::shader::TcMod::Scale(..) | jka_assets::shader::TcMod::Transform(..)
            )
        })
}

fn alpha_at(
    batch: &DrawBatch,
    vertices: &[GpuVertex; 3],
    bary: [f32; 3],
    image: &TextureData,
) -> f32 {
    let mut uv = [0.0; 2];
    let p = (0..3).fold(Vec3::ZERO, |p, i| {
        p + Vec3::from_array(vertices[i].position) * bary[i]
    });
    for axis in 0..2 {
        uv[axis] = (0..3)
            .map(|i| {
                (if matches!(batch.tc_gen, jka_assets::shader::TcGen::Lightmap) {
                    vertices[i].lightmap_uv[axis]
                } else {
                    vertices[i].uv[axis]
                }) * bary[i]
            })
            .sum();
    }
    if let jka_assets::shader::TcGen::Vector(s, t) = batch.tc_gen {
        uv = [p.dot(Vec3::from_array(s)), p.dot(Vec3::from_array(t))];
    }
    for m in batch.tc_mods.iter().take(4) {
        match *m {
            jka_assets::shader::TcMod::Scale(s, t) => {
                uv[0] *= s;
                uv[1] *= t;
            }
            jka_assets::shader::TcMod::Transform(v) => {
                uv = [
                    uv[0] * v[0] + uv[1] * v[2] + v[4],
                    uv[0] * v[1] + uv[1] * v[3] + v[5],
                ];
            }
            _ => {}
        }
    }
    let coord = |v: f32, n: u32| -> usize {
        ((if image.clamp {
            v.clamp(0.0, 1.0 - f32::EPSILON)
        } else {
            v - v.floor()
        }) * n as f32) as usize
    };
    let pixel = (coord(uv[1], image.height) * image.width as usize + coord(uv[0], image.width)) * 4;
    let vertex_alpha = if matches!(batch.alpha_gen, jka_assets::shader::AlphaGen::Vertex) {
        (0..3).map(|i| vertices[i].color[3] * bary[i]).sum()
    } else {
        1.0
    };
    image.rgba.get(pixel + 3).copied().unwrap_or(255) as f32 / 255.0 * batch.color[3] * vertex_alpha
}

/// `fill_chart_border`, restricted to neighbours of the gap luxel's own chart
/// (`owners` = chart ids, dilated like the compositor's chart map).
fn fill_chart_border_owned(values: &mut [f32], size: [u32; 2], owners: &[u32]) {
    let original = values.to_vec();
    let width = size[0] as i32;
    let height = size[1] as i32;
    for (i, value) in values.iter_mut().enumerate().filter(|(_, v)| **v < 0.0) {
        let owner = owners.get(i).copied().unwrap_or(0);
        let (x, y) = ((i % width as usize) as i32, (i / width as usize) as i32);
        let mut sum = 0.0;
        let mut count = 0;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            let n = ny as usize * width as usize + nx as usize;
            if original[n] >= 0.0 && (owner == 0 || owners.get(n) == Some(&owner)) {
                sum += original[n];
                count += 1;
            }
        }
        *value = if count > 0 { sum / count as f32 } else { 0.0 };
    }
}

fn fill_chart_border(values: &mut [f32], size: [u32; 2]) {
    let original = values.to_vec();
    for (i, value) in values.iter_mut().enumerate().filter(|(_, v)| **v < 0.0) {
        let x = i % size[0] as usize;
        let y = i / size[0] as usize;
        let mut sum = 0.0;
        let mut count = 0;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx >= 0 && ny >= 0 && nx < size[0] as i32 && ny < size[1] as i32 {
                let v = original[ny as usize * size[0] as usize + nx as usize];
                if v >= 0.0 {
                    sum += v;
                    count += 1;
                }
            }
        }
        *value = if count > 0 { sum / count as f32 } else { 0.0 };
    }
}

/// Approximate the growing angular extent of light scattered by clouds.
/// Deterministic disk directions give actual penumbrae behind static casters;
/// blurring the composed lightmap would also blur texture/indirect detail.
/// The clear-sky path is exactly the historical single-ray path.
fn sun_sample_directions(toward: Vec3, coverage_steps: u8, diameter_cdeg: u16) -> Vec<Vec3> {
    if coverage_steps == 0 { return vec![toward]; }
    let coverage = f32::from(coverage_steps.min(20)) / 20.0;
    let count = if coverage < 0.35 { 5 } else if coverage < 0.70 { 9 } else { 13 };
    // ~23 degrees at full overcast: nearby roofs yield visibly broad edges.
    // We keep direct radiance separate, so the broad component is faint.
    let radius = (0.40 * coverage.powf(1.5)).tan().hypot((f32::from(diameter_cdeg)*0.005).to_radians().tan());
    let tangent = toward.cross(if toward.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
    let bitangent = toward.cross(tangent).normalize();
    let mut directions = Vec::with_capacity(count);
    directions.push(toward);
    for i in 1..count {
        let angle = i as f32 * 2.399_963_1; // golden angle
        let r = (((i as f32) - 0.5) / ((count - 1) as f32)).sqrt() * radius;
        directions.push((toward + r * (tangent * angle.cos() + bitangent * angle.sin())).normalize());
    }
    directions
}

/// Four deterministic disc taps for ambiguous contour estimates and vertex
/// receivers. Not run at every lightmap sample; legacy cloud rays stay separate.
fn sun_fallback_directions(toward: Vec3, half_tangent: f32) -> [Vec3;4] {
    let tangent=toward.cross(if toward.y.abs()<0.9 {Vec3::Y} else {Vec3::X}).normalize_or_zero();
    let bitangent=toward.cross(tangent).normalize_or_zero();
    let r=half_tangent*0.5; // diagonal radius sqrt(1/2), equal-area quadrature
    [(1.0,1.0),(-1.0,1.0),(-1.0,-1.0),(1.0,-1.0)].map(|(x,y)|
        (toward+r*(x*tangent+y*bitangent)).normalize_or_zero())
}

/// Recover a receiver triangle per *covered* luxel. Built only for the
/// edge-AA A/B modes. Unlike an atlas-space blur, each lookup remains tied to
/// its original brush/batch chart, so different lightmap islands never bleed.
fn receiver_triangles(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], page: usize, size: [u32; 2],
    samples: &[Option<StaticAoTexelSample>],
) -> Vec<usize> {
    let [w, h] = size;
    let mut ids = vec![usize::MAX; samples.len()];
    if w == 0 || h == 0 { return ids; }
    for (triangle_id, tri) in receivers.iter().enumerate() {
        if tri.texture != page { continue; }
        let p = tri.uvs.map(|uv| [uv[0] * w as f32 - 0.5, uv[1] * h as f32 - 0.5]);
        let edge = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
        let ab = [p[1][0]-p[0][0], p[1][1]-p[0][1]];
        let ac = [p[2][0]-p[0][0], p[2][1]-p[0][1]];
        let area = edge(ab, ac);
        if area.abs() < 1e-8 { continue; }
        let x0 = p.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min).floor().max(0.0) as u32;
        let y0 = p.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).floor().max(0.0) as u32;
        let x1 = p.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max).ceil().min(w.saturating_sub(1) as f32) as u32;
        let y1 = p.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max).ceil().min(h.saturating_sub(1) as f32) as u32;
        for y in y0..=y1 { for x in x0..=x1 {
            let idx = y as usize * w as usize + x as usize;
            if ids[idx] != usize::MAX || samples[idx].is_none() { continue; }
            let q = [x as f32 - p[0][0], y as f32 - p[0][1]];
            let b = edge(q, ac) / area;
            let c = edge(ab, q) / area;
            if b >= -0.001 && c >= -0.001 && b + c <= 1.001 {
                ids[idx] = triangle_id;
            }
        }}
    }
    ids
}

/// Sample the real receiver triangle at a sub-luxel position. Search the
/// 3x3 adjacent center-owner IDs to handle a mesh's diagonal triangle seam.
/// Reject other chart owners; an atlas seam must never create a false penumbra.
fn subluxel_receiver(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], size: [u32; 2],
    index: usize, dx: f32, dy: f32, terminator: bool,
) -> Option<StaticAoTexelSample> {
    subluxel_receiver_owned(receivers, ids, size, index, dx, dy, terminator, ids[index], false)
}

/// Refine an owned cell or its unambiguous gutter. UV positions outside the
/// actual chart are clamped to the nearest point on that same chart, never
/// extrapolated through solid geometry or sampled from another chart.
fn subluxel_receiver_owned(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], size: [u32; 2],
    index: usize, dx: f32, dy: f32, terminator: bool, reference: usize, pad: bool,
) -> Option<StaticAoTexelSample> {
    let [w, h] = size;
    let x = (index % w as usize) as i32;
    let y = (index / w as usize) as i32;
    let central = receivers.get(reference)?;
    let uv = [(x as f32 + 0.5 + dx) / w as f32,
              (y as f32 + 0.5 + dy) / h as f32];
    let mut visited = [usize::MAX; 10];
    let mut used = 0;
    let mut nearest = None::<(f32, usize, [f32; 3])>;
    for (ox, oy) in [(0, 0),(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1),(2,2)] {
        let nx = x + ox; let ny = y + oy;
        let id = if (ox,oy)==(2,2) { reference } else {
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 { continue; }
            ids[ny as usize * w as usize + nx as usize]
        };
        if visited[..used].contains(&id) { continue; }
        visited[used] = id;
        used += 1;
        let Some(t) = receivers.get(id) else { continue; };
        if t.owner != central.owner || t.texture != central.texture { continue; }
        if let Some(bary) = lightmap_barycentric(t, uv) {
            if let Some(hit)=receiver_at_barycentric(t, bary, terminator) { return Some(hit); }
            continue;
        }
        if pad {
            // Closest point on one of the three UV edges, in luxel units.
            for (a,b) in [(0,1),(1,2),(2,0)] {
                let p=t.uvs[a]; let q=t.uvs[b];
                let d=[(q[0]-p[0])*w as f32,(q[1]-p[1])*h as f32];
                let u=[(uv[0]-p[0])*w as f32,(uv[1]-p[1])*h as f32];
                let len=d[0]*d[0]+d[1]*d[1];
                if len<=1e-12 { continue; }
                let f=((u[0]*d[0]+u[1]*d[1])/len).clamp(0.0,1.0);
                let error=(u[0]-f*d[0]).powi(2)+(u[1]-f*d[1]).powi(2);
                if nearest.as_ref().is_none_or(|(best,_,_)| error<*best) {
                    let mut bary=[0.0;3]; bary[a]=1.0-f; bary[b]=f;
                    nearest=Some((error,id,bary));
                }
            }
        }
    }
    // Only extend the ordinary one-luxel filter footprint; leave wider gaps
    // and ambiguous chart ownership on the coarse fallback.
    let (distance,id,bary)=nearest?;
    if distance>2.25 { return None; }
    receiver_at_barycentric(receivers.get(id)?,bary,terminator)
}

fn receiver_at_barycentric(t: &crate::renderer::StaticAoLightmapTriangle, [a,b,c]: [f32;3], terminator: bool) -> Option<StaticAoTexelSample> {
        let position = if terminator {
            terminator_origin(t, [a, b, c])
        } else {
            Vec3::from_array(t.positions[0]) * a
                + Vec3::from_array(t.positions[1]) * b
                + Vec3::from_array(t.positions[2]) * c
        };
        let normal = (Vec3::from_array(t.normals[0]) * a
                    + Vec3::from_array(t.normals[1]) * b
                    + Vec3::from_array(t.normals[2]) * c).normalize_or_zero();
        if normal.length_squared() < 0.5 { return None; }
        Some(StaticAoTexelSample { position: position.to_array(), normal: normal.to_array() })
}

/// Only reconstruct discontinuities between luxels on a continuous receiving
/// surface. A shadow difference across unrelated atlased triangles is not an
/// edge to filter, even if the texels are adjacent in the lightmap texture.
fn continuous_neighbors(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], samples: &[Option<StaticAoTexelSample>],
    a: usize, b: usize,
) -> bool {
    let Some(a_id) = receivers.get(ids[a]) else { return false; };
    let Some(b_id) = receivers.get(ids[b]) else { return false; };
    if a_id.owner != b_id.owner { return false; }
    let (Some(pa), Some(pb)) = (samples[a], samples[b]) else { return false; };
    let na = Vec3::from_array(pa.normal);
    let nb = Vec3::from_array(pb.normal);
    let delta = Vec3::from_array(pa.position) - Vec3::from_array(pb.position);
    na.dot(nb) > 0.975 && na.dot(delta).abs() < 0.75
}

fn sun_edge_indices(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], samples: &[Option<StaticAoTexelSample>],
    flux: &[f32], size: [u32; 2], toward: Vec3, adaptive: bool,
) -> Vec<usize> {
    let w = size[0] as usize; let h = size[1] as usize;
    let mut out = Vec::new();
    for (i, sample) in samples.iter().enumerate() {
        let Some(sample) = sample else { continue; };
        let facing = Vec3::from_array(sample.normal).dot(toward).max(0.0);
        if facing < 0.03 || ids[i] == usize::MAX { continue; }
        let v = (flux[i]/facing).clamp(0.0, 1.0);
        let x = i%w; let y = i/w;
        let mut edge = false;
        let offsets=[(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)];
        for &(dx,dy) in &offsets[..if adaptive {8} else {4}] {
            let nx=x as i32+dx; let ny=y as i32+dy;
            if nx<0 || ny<0 || nx>=w as i32 || ny>=h as i32 { continue; }
            let ni=ny as usize*w+nx as usize;
            let same_owner=adaptive && samples[ni].is_some() && receivers.get(ids[i]).zip(receivers.get(ids[ni]))
                .is_some_and(|(a,b)| a.owner==b.owner && a.texture==b.texture);
            if !same_owner && !continuous_neighbors(receivers,ids,samples,i,ni) { continue; }
            let nf=Vec3::from_array(samples[ni].unwrap().normal).dot(toward).max(0.0);
            if nf>0.03 && (v-(flux[ni]/nf).clamp(0.0,1.0)).abs()>0.125 { edge=true; break; }
        }
        if edge { out.push(i); }
    }
    out
}

/// One coarse-luxel guard band around edge seeds (including diagonal taps).
/// A record is safe when all covered centers in its 3x3 filter neighborhood
/// belong to the same source owner. Uncovered centers can be chart gutters;
/// distinct owners still fall back rather than introducing cross-chart light.
fn adaptive_sun_work(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], size: [u32;2], edges: &[usize],
) -> Vec<(usize,Option<usize>)> {
    let [w,h]=size.map(|v|v as usize);
    let neighbors=|i:usize| {
        let x=(i%w) as i32; let y=(i/w) as i32;
        (-1i32..=1).flat_map(move |dy| (-1i32..=1).filter_map(move |dx| {
            let nx=x+dx; let ny=y+dy;
            (nx>=0 && ny>=0 && nx<w as i32 && ny<h as i32)
                .then(|| ny as usize*w+nx as usize)
        }))
    };
    let mut work: std::collections::BTreeMap<usize,Option<usize>> = edges.iter().map(|&i|(i,None)).collect();
    for &edge in edges {
        let Some(owner)=receivers.get(ids[edge]) else { continue; };
        let same=|id:usize| receivers.get(id).is_some_and(|t| t.owner==owner.owner && t.texture==owner.texture);
        for i in neighbors(edge) {
            if ids[i]!=usize::MAX && !same(ids[i]) { continue; }
            if neighbors(i).any(|j| ids[j]!=usize::MAX && !same(ids[j])) { continue; }
            let reference=if ids[i]!=usize::MAX { ids[i] } else { ids[edge] };
            work.insert(i,Some(reference));
        }
    }
    work.into_iter().collect()
}

/// Results already on the GPU whose inputs are unchanged. Only the sun/moon
/// direction (and other sun-only settings) moved: lamps and the packed sky
/// normals/openness are fixed in map space, so the worker skips them and the
/// install keeps the existing pages.
#[derive(Clone, Copy, Debug, Default)]
struct Reuse {
    local: bool,
    sky: bool,
}

/// Inputs of the local lamp pages (`BakeOutput::local`, `local_totals`).
fn same_local_inputs(a: &Key, b: &Key) -> bool {
    a.locals == b.locals && a.local_shapes == b.local_shapes && a.local_sizes == b.local_sizes && a.local_total_sizes == b.local_total_sizes
        && a.visibility == b.visibility && a.models == b.models && a.tinted == b.tinted
        && a.lamp_shape_hash == b.lamp_shape_hash
}

/// Inputs of the packed sky normal + openness pages (`BakeOutput::sky`).
/// Their direct-visibility bits are always 0; vertex sky (which does read
/// the sun) is not covered and is always rebuilt.
fn same_sky_inputs(a: &Key, b: &Key) -> bool {
    (a.cached_texel != 0) == (b.cached_texel != 0)
        && a.sky == b.sky && a.sizes == b.sizes && a.sky_sizes == b.sky_sizes && a.normals == b.normals
        && a.visibility == b.visibility && a.models == b.models && a.tinted == b.tinted
}

fn trace(geometry: &Geometry, key: &Key, cancel: &AtomicBool, progress: &BakeProgress,
    cached_transport: Option<&Arc<TransportBake>>) -> Result<BakeOutput, String> {
    trace_reusing(geometry, key, cancel, progress, cached_transport, Reuse::default())
}

struct SunTraceCasters {
    triangles: Vec<StaticAoRenderTriangle>,
    filters: Vec<Option<(usize, [GpuVertex; 3], bool)>>,
    bounce_normals: Vec<Vec3>,
    sky: Vec<StaticAoRenderTriangle>,
}

fn collect_sun_trace_casters(geometry: &Geometry, key: &Key) -> Result<SunTraceCasters, String> {
    let mut triangles = Vec::new();
    let mut filters = Vec::new();
    let mut bounce_normals = Vec::new();
    let mut sky = Vec::new();
    for (index, batch) in geometry.batches.iter().enumerate() {
        if !key.models && geometry.model_materials[index] {
            continue;
        }
        if batch.pipeline.depth_equal {
            continue;
        }
        let is_sky = batch.pipeline.class == DrawClass::Sky
            && !matches!(batch.tc_gen, jka_assets::shader::TcGen::SkyCloud(_));
        let masked = batch.alpha_cutoff != 0.0;
        let translucent = key.visibility == SunVisibilityMode::Filtered
            && batch.pipeline.class == DrawClass::Transparent
            && translucent_sun_caster(batch);
        if !is_sky && batch.pipeline.class != DrawClass::Opaque && !masked && !translucent {
            continue;
        }
        if (masked || translucent) && !fixed_uv(batch) {
            continue;
        }
        if key.tinted
            && crate::renderer::lighting::glass_transmission::classify_glass(
                batch,
                batch
                    .texture
                    .and_then(|t| geometry.textures.get(t))
                    .map(|i| i.label.as_str()),
                None,
                true,
            )
            .is_some()
        {
            return Err("a glass caster requires live coloured transmission".into());
        }
        for triangle in geometry.vertices
            [batch.vertices.start as usize..batch.vertices.end as usize]
            .chunks_exact(3)
        {
            let v = [triangle[0], triangle[1], triangle[2]];
            let triangle = StaticAoRenderTriangle {
                positions: v.map(|v| v.position),
            };
            if is_sky {
                sky.push(triangle);
            } else {
                triangles.push(triangle);
                if key.sky_transport {
                    let p = v.map(|v| Vec3::from_array(v.position));
                    let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                    let authored = v.iter().fold(Vec3::ZERO, |n, v| n + Vec3::from_array(v.normal));
                    if n.dot(authored) < 0.0 { n = -n; }
                    bounce_normals.push(n);
                }
                filters.push((masked || translucent).then_some((index, v, translucent)));
            }
        }
    }
    Ok(SunTraceCasters { triangles, filters, bounce_normals, sky })
}

fn trace_reusing(geometry: &Geometry, key: &Key, cancel: &AtomicBool, progress: &BakeProgress,
    cached_transport: Option<&Arc<TransportBake>>, reuse: Reuse) -> Result<BakeOutput, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    let mut stage_marks: Vec<(&'static str, Instant)> = vec![("", Instant::now())];
    progress.set(1, 5);
    let cached_transport = cached_transport.filter(|c| key.sky_transport && c.matches(key));
    let casters = collect_sun_trace_casters(geometry, key)?;
    let common_disk_key = direct_bake_cache::geometry_key(geometry, key, &casters);
    let sun_disk_key = common_disk_key.map(|hash| {
        let mut h = scene::FoldHasher::default();
        use std::hash::Hasher as _;
        h.write_u64(hash);
        h.write(b"celestial-distance-profile-shared-aa-v3");
        h.write(include_bytes!("sun_penumbra.rs"));
        h.write_u16(key.angular_diameter_cdeg);
        h.finish()
    });
    let sun_disk = direct_bake_cache::sun(geometry, sun_disk_key, key);
    let local_disk = direct_bake_cache::lamps(geometry, common_disk_key, key);
    let SunTraceCasters { triangles, filters, bounce_normals, sky } = casters;
    // Sky-openness disk-cache inputs: occluders, sky surfaces and the alpha /
    // translucent filters. Receivers and normals are hashed from the samples.
    let openness_inputs = (key.sky == 2 && geometry.disk_cache.is_some()).then(|| {
        use std::hash::Hasher;
        let mut hash = scene::FoldHasher::default();
        hash.write_u64(common_disk_key.unwrap_or(0));
        hash.write(&(triangles.len() as u64).to_le_bytes());
        for triangle in triangles.iter().chain(&sky) {
            hash.write(bytemuck::cast_slice(&triangle.positions));
        }
        for filter in &filters {
            let Some((index, v, translucent)) = filter else { hash.write_u8(0); continue; };
            let batch = &geometry.batches[*index];
            hash.write_u8(1 + u8::from(*translucent));
            hash.write(&batch.alpha_cutoff.to_bits().to_le_bytes());
            hash.write(batch.texture.and_then(|t| geometry.textures.get(t)).map_or("", |i| i.label.as_str()).as_bytes());
            hash.write(bytemuck::cast_slice(&v[..]));
        }
        hash.finish()
    });
    let solid = (!triangles.is_empty())
        .then(|| StaticAoBvh::build(Arc::new(triangles)))
        .transpose()?;
    let sky = (!sky.is_empty())
        .then(|| StaticAoBvh::build(Arc::new(sky)))
        .transpose()?;
    // Preserve the existing material/alpha acceptance policy; return the
    // closest accepted blocker distance from the same traversal, not a second ray.
    let visibility_hit = |origin: Vec3, toward: Vec3, distance: f32| {
        let mut transmission = 1.0;
        let blocker = solid
            .as_ref()
            .and_then(|bvh| {
                bvh.trace_filtered(origin, toward, (distance - 0.1).max(0.0), |index, bary| {
                    let Some((batch, v, translucent)) = &filters[index] else {
                        return true;
                    };
                    let batch = &geometry.batches[*batch];
                    let alpha = batch
                        .texture
                        .and_then(|t| geometry.textures.get(t))
                        .map_or(1.0, |image| alpha_at(batch, v, bary, image));
                    if *translucent {
                        transmission *= 1.0 - alpha.clamp(0.0, 1.0);
                        transmission <= 0.001
                    } else if batch.alpha_cutoff > 0.0 {
                        alpha >= batch.alpha_cutoff
                    } else {
                        alpha < -batch.alpha_cutoff
                    }
                })
            });
        (if blocker.is_some() { 0.0 } else { transmission }, blocker.unwrap_or(-1.0))
    };
    let visibility = |origin: Vec3, toward: Vec3, distance: f32| visibility_hit(origin,toward,distance).0;
    stage_marks.push(("casters+bvh", Instant::now()));
    progress.set(1, 25);
    let transport_surface = |index: usize, bary| {
        let Some((batch, v, translucent)) = &filters[index] else { return Some(0.0); };
        let batch = &geometry.batches[*batch];
        let alpha = batch.texture.and_then(|t| geometry.textures.get(t))
            .map_or(1.0, |image| alpha_at(batch, v, bary, image));
        if *translucent { return Some(1.0 - alpha.clamp(0.0, 1.0)); }
        let covered = if batch.alpha_cutoff > 0.0 { alpha >= batch.alpha_cutoff }
            else { alpha < -batch.alpha_cutoff };
        covered.then_some(0.0)
    };
    let receivers = geometry.sun_receivers(key.normals);
    // Sky irradiance and sky visibility must use the same selected Phong
    // receiver normals as the sun. Reconstructing geometric face normals here
    // reintroduces BSP facets and bypasses r_bakedSunNormals entirely.
    let mut samples = crate::renderer::static_ao::bvh::rasterize_lightmap_texels(
        receivers, &key.sizes, 1,
    );
    // Receiver triangle per covered luxel: terminator origins, edge AA and
    // the chart/normal debug layers. Owner-checked, so charts never mix.
    let page_ids: Vec<Vec<usize>> = if key.bake_sun && (key.terminator || key.aa != 0 || key.debug_layers != 0 || (key.angular_diameter_cdeg != 0 && key.cloud_coverage_steps == 0)) || key.sky != 0 {
        samples.par_iter().zip(&key.sizes).enumerate()
            .map(|(page, (texels, &size))| receiver_triangles(receivers, page, size, texels))
            .collect()
    } else {
        Vec::new()
    };
    if key.bake_sun && key.debug_layers != 0 {
        progress.set(2, 40);
        let charts = triangle_charts(receivers);
        let hash = |id: u32| 0.05 + 0.95 * (id as f32 * 0.618_034).fract();
        let pages = samples.par_iter().zip(&page_ids).zip(&key.sizes)
            .map(|((texels, ids), &[w, _])| {
                let mut first = vec![0.0f32; texels.len()];
                let mut second = vec![0.0f32; texels.len()];
                for (i, sample) in texels.iter().enumerate() {
                    let (Some(sample), Some(t)) = (sample, receivers.get(ids[i])) else { continue; };
                    second[i] = hash(ids[i] as u32 + 1);
                    first[i] = if key.debug_layers == 7 {
                        hash(charts[ids[i]])
                    } else {
                        // Angle between the bake normal and the authored
                        // vertex normal at this luxel: what smoothing changed.
                        let uv = [((i % w as usize) as f32 + 0.5) / w as f32,
                                  ((i / w as usize) as f32 + 0.5) / (texels.len() / w as usize) as f32];
                        let raw = &geometry.receivers[ids[i]];
                        lightmap_barycentric(t, uv).map_or(0.0, |b| {
                            let n = (0..3).fold(Vec3::ZERO, |n, k| n + Vec3::from_array(raw.normals[k]) * b[k])
                                .normalize_or_zero();
                            let angle = n.dot(Vec3::from_array(sample.normal)).clamp(-1.0, 1.0).acos();
                            (angle / 20f32.to_radians()).clamp(0.0, 1.0)
                        })
                    };
                }
                first.extend(second);
                first
            })
            .collect();
        progress.set(6, 955);
        return Ok(BakeOutput { sun: pages, adaptive_sun: Vec::new(), local: Vec::new(), local_totals: Vec::new(), local_disk_hit: false, sky: Vec::new(), vertex_sky: Vec::new(), transport: None });
    }
    if key.bake_sun && key.terminator {
        samples.par_iter_mut().zip(&page_ids).zip(&key.sizes)
            .for_each(|((texels, ids), &[w, h])| {
                for (i, sample) in texels.iter_mut().enumerate() {
                    let (Some(sample), Some(t)) = (sample.as_mut(), receivers.get(ids[i])) else { continue; };
                    let uv = [((i % w as usize) as f32 + 0.5) / w as f32,
                              ((i / w as usize) as f32 + 0.5) / h as f32];
                    if let Some(b) = lightmap_barycentric(t, uv) {
                        sample.position = terminator_origin(t, b).to_array();
                    }
                }
            });
    }
    let toward = -Vec3::from_array(key.direction).normalize_or_zero();
    let distance_profile = key.bake_sun && key.angular_diameter_cdeg != 0 && key.cloud_coverage_steps == 0;
    let shared_contours = key.bake_sun && key.cloud_coverage_steps == 0 && (distance_profile || key.aa == 3);
    let half_tangent=(f32::from(key.angular_diameter_cdeg)*0.005).to_radians().tan();
    let sun_directions=sun_sample_directions(toward,key.cloud_coverage_steps,key.angular_diameter_cdeg);
    let fallback_directions=sun_fallback_directions(toward,half_tangent);
    let trace_direction = |sample: StaticAoTexelSample, direction: Vec3| -> (f32,f32) {
        let normal=Vec3::from_array(sample.normal);
        if normal.dot(direction)<=0.0 || cancel.load(Ordering::Relaxed) {return (0.0,-1.0);}
        let origin=Vec3::from_array(sample.position)+normal*0.5;
        let distance=if key.visibility==SunVisibilityMode::Legacy {Some(131072.0)}
            else {sky.as_ref().and_then(|s|s.trace(origin,direction,131072.0))};
        // No-sky-hit is NOT an opaque blocker with a known distance.
        distance.map_or((0.0,-1.0),|d|visibility_hit(origin,direction,d))
    };
    let hard_sun=|sample:StaticAoTexelSample| -> (f32,f32) {
        let facing=Vec3::from_array(sample.normal).dot(toward).max(0.0);
        if facing<=0.0 {return (0.0,-1.0);}
        if sun_directions.len()==1 {
            let (v,d)=trace_direction(sample,toward);
            (facing*v.clamp(0.0,1.0),d)
        } else {
            let v=sun_directions.iter().map(|&d|trace_direction(sample,d).0).sum::<f32>()/sun_directions.len() as f32;
            (facing*v.clamp(0.0,1.0),-1.0)
        }
    };
    let sun_flux=|sample:StaticAoTexelSample| hard_sun(sample).0;
    let fallback_flux=|sample:StaticAoTexelSample| {
        let facing=Vec3::from_array(sample.normal).dot(toward).max(0.0);
        if facing<=0.0 {return 0.0;}
        facing*(fallback_directions.iter().map(|&d|trace_direction(sample,d).0).sum::<f32>()*0.25).clamp(0.0,1.0)
    };
    // Coarse and fine samples use exactly the same profile. A supplied hard
    // flux is reused (coarse); fine samples trace only one hard direction.
    let soften_flux=|profile:&sun_penumbra::Page, i:usize, reference:usize, sample:StaticAoTexelSample, hard:f32| {
        let facing=Vec3::from_array(sample.normal).dot(toward).max(0.0);
        let Some(owner)=receivers.get(reference).map(|t|t.owner) else {return hard;};
        if facing<=0.03 {return hard;}
        match profile.estimate(i,owner,sample,(hard/facing).clamp(0.0,1.0)) {
            Some(sun_penumbra::Estimate::Profile(v))=>facing*v,
            Some(sun_penumbra::Estimate::Ambiguous)=>fallback_flux(sample),
            None=>hard,
        }
    };
    stage_marks.push(("receiver raster+ids", Instant::now()));
    progress.set(2, 40);
    let sun_total: u32 = samples.iter().map(|v| v.len() as u32).sum::<u32>().max(1);
    let sun_done = AtomicU32::new(0);
    let retain_fine = adaptive_sun::enabled(key.cached_texel,key.aa,key.debug_layers) && key.bake_sun;
    let mut adaptive_pages = if retain_fine { vec![Vec::new(); key.sizes.len()] } else { Vec::new() };
    let cached_sun = sun_disk.as_ref().and_then(|disk| disk.read());
    let sun_disk_hit = cached_sun.is_some();
    // Keep a temporary f32 blocker distance per coarse receiver only while
    // constructing the sparse contour index; never store this in GPU/cache data.
    let (mut pages, blocker_pages): (Vec<Vec<f32>>, Vec<Vec<f32>>) = if let Some(mut pages) = cached_sun {
        if retain_fine {
            adaptive_pages = pages.split_off(key.sizes.len()).into_iter()
                .map(|p| p.into_iter().map(f32::to_bits).collect()).collect();
        }
        (pages, Vec::new())
    }
    else if key.bake_sun { samples
        .par_iter()
        .zip(&key.sizes)
        .map(|(samples, size)| {
            let (mut flux, blockers): (Vec<f32>, Vec<f32>) = samples
                .par_iter().enumerate()
                .map(|(i, sample)| {
                    if i % 128 == 0 {
                        let n = sun_done.fetch_add(128, Ordering::Relaxed) + 128;
                        progress.fraction(40, 560, n, sun_total);
                    }
                    if cancel.load(Ordering::Relaxed) { return (-1.0, -1.0); }
                    let Some(sample) = sample else { return (-1.0, -1.0); };
                    hard_sun(*sample)
                })
                .unzip();
            let mut cosine: Vec<_> = samples.iter()
                .map(|s| s.map_or(-1.0, |s| Vec3::from_array(s.normal).dot(toward).max(0.0)))
                .collect();
            fill_chart_border(&mut flux, *size);
            fill_chart_border(&mut cosine, *size);
            flux.extend(cosine);
            (flux, if shared_contours {blockers} else {Vec::new()})
        })
        .unzip() } else { (Vec::new(), Vec::new()) };
    stage_marks.push(("sun flux", Instant::now()));
    progress.set(2, 600);
    if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }

    // Contours come from the HARD first flux layer and original receivers,
    // before any softening; never rebuilt from cached final sun pages.
    let profiles: Vec<sun_penumbra::Page> = if shared_contours && !sun_disk_hit {
        samples.par_iter().zip(&pages).zip(&blocker_pages).zip(&key.sizes).zip(&page_ids)
            .map(|((((texels,flux),blockers),&size),ids)|
                sun_penumbra::Page::build(receivers,ids,size,texels,flux,blockers,toward,half_tangent,cancel,hard_sun))
            .collect()
    } else { Vec::new() };
    drop(blocker_pages);
    if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }
    if shared_contours && !sun_disk_hit {
        let (edges,probes,capped)=profiles.iter().map(|p|p.stats()).fold((0,0,0),|(a,b,c),(x,y,z)|(a+x,b+y,c+z));
        eprintln!("[WorldLighting] distance penumbra: {edges} contour segments, {probes} extra hard edge rays, {capped} width-capped segments (32 coarse luxels)");
    }
    // Apply before fine AA, but only AFTER detecting the original hard edges.
    // This also preserves wide penumbrae in coarse cells outside the fine band.
    let soften_page=|page:usize, flux:&mut Vec<f32>, receiver_samples:&[Option<StaticAoTexelSample>], ids:&[usize], size:[u32;2]| {
        if !distance_profile {return;}
        let Some(profile)=profiles.get(page) else { return; };
        flux[..receiver_samples.len()].par_iter_mut().enumerate().for_each(|(i,f)| {
            if cancel.load(Ordering::Relaxed) { return; }
            if let Some(sample)=receiver_samples[i] { *f=soften_flux(profile,i,ids[i],sample,*f); }
            else { *f=-1.0; }
        });
        fill_chart_border(&mut flux[..receiver_samples.len()],size);
    };
    if key.bake_sun && key.aa==0 && !sun_disk_hit && distance_profile {
        pages.par_iter_mut().zip(&samples).zip(&page_ids).zip(&key.sizes).enumerate()
            .for_each(|(page,(((flux,texels),ids),&size))| soften_page(page,flux,texels,ids,size));
    }

    let shared_cells=std::sync::atomic::AtomicU64::new(0);
    let shared_rays=std::sync::atomic::AtomicU64::new(0);
    let shared_saved=std::sync::atomic::AtomicU64::new(0);
    if key.bake_sun && key.aa != 0 && !sun_disk_hit {
        progress.set(3, 600);
        // Parallel by page; each update is gathered separately so no shared
        // GPU/CPU lightmap mutation or per-ray atomic overhead is introduced.
        let edge_pages: Vec<_> = samples.par_iter().zip(&pages).zip(&key.sizes).zip(&page_ids)
            .map(|(((receiver_samples, flux), &size), ids)| {
                let edges=sun_edge_indices(receivers, ids, receiver_samples, flux, size, toward, retain_fine);
                let work=if retain_fine { adaptive_sun_work(receivers,ids,size,&edges) }
                    else { edges.into_iter().map(|i|(i,None)).collect() };
                (ids, work)
            }).collect();
        let edge_total = edge_pages.iter().map(|(_, edges)| edges.len() as u32).sum::<u32>().max(1);
        let edge_done = AtomicU32::new(0);
        let adaptive_samples = std::sync::atomic::AtomicU64::new(0);
        let adaptive_leaves = std::sync::atomic::AtomicU64::new(0);
        let adaptive_cells = std::sync::atomic::AtomicU64::new(0);
        // Keep the leaf payload only for this bake, not a second geometry atlas.
        let mut fine_cells: Vec<Vec<adaptive_sun::Cell>> = vec![Vec::new(); pages.len()];
        pages.par_iter_mut().zip(&samples).zip(&key.sizes).zip(&edge_pages).zip(&mut fine_cells).enumerate()
            .for_each(|(page, ((((flux, receiver_samples), &size), (ids, edges)), fine_cells))| {
                if cancel.load(Ordering::Relaxed) { return; }
                // Edge work was selected from the unsoftened hard flux above;
                // soften the coarse layer first so fallbacks see the profile.
                soften_page(page,&mut *flux,receiver_samples,ids,size);
                // Every exact fine sample, gutter and fallback pilot uses the
                // same distance profile as the coarse centers.
                let fine_sun_flux=|i:usize, reference:usize, hit:StaticAoTexelSample| {
                    let hard=sun_flux(hit);
                    if distance_profile {profiles.get(page).map_or(hard,|p|soften_flux(p,i,reference,hit,hard))} else {hard}
                };
                if key.aa == 1 {
                    if distance_profile { return; } // avoid double filtering
                    // Small owner-aware visibility convolution only around true
                    // binary transitions. This changes neither ambient light nor
                    // the unoccluded cosine in the second flux layer.
                    let w = size[0] as usize; let h = size[1] as usize;
                    let updates: Vec<_> = edges.par_iter().enumerate().filter_map(|(ordinal, &(i,_))| {
                        if ordinal % 32 == 0 {
                            let n=edge_done.fetch_add(32,Ordering::Relaxed)+32;
                            progress.fraction(600, 185, n, edge_total);
                        }
                        if cancel.load(Ordering::Relaxed) { return None; }
                        let sample=receiver_samples[i]?;
                        let facing=Vec3::from_array(sample.normal).dot(toward).max(0.0);
                        if facing <= 0.0 { return None; }
                        let x=i%w; let y=i/w;
                        let mut sum=0.0; let mut weight_sum=0.0;
                        for dy in -1i32..=1 { for dx in -1i32..=1 {
                            let nx=x as i32+dx; let ny=y as i32+dy;
                            if nx<0 || ny<0 || nx>=w as i32 || ny>=h as i32 { continue; }
                            let ni=ny as usize*w+nx as usize;
                            if !continuous_neighbors(receivers,ids,receiver_samples,i,ni) { continue; }
                            let ns=receiver_samples[ni]?;
                            let nf=Vec3::from_array(ns.normal).dot(toward).max(0.0);
                            if nf <= 0.03 { continue; }
                            let weight=(if dx==0 {2.0} else {1.0}) * (if dy==0 {2.0} else {1.0});
                            sum+=(flux[ni]/nf).clamp(0.0,1.0)*weight;
                            weight_sum+=weight;
                        }}
                        (weight_sum>0.0).then_some((i, facing*(sum/weight_sum).clamp(0.0,1.0)))
                    }).collect();
                    for (i, value) in updates { flux[i]=value; }
                } else {
                    let subgrid = if key.aa == 2 { 2 } else { 4 };
                    let updates: Vec<_> = edges.par_iter().enumerate().filter_map(|(ordinal, &(i,reference))| {
                        if ordinal % 32 == 0 {
                            let n=edge_done.fetch_add(32,Ordering::Relaxed)+32;
                            progress.fraction(600, 185, n, edge_total);
                        }
                        if cancel.load(Ordering::Relaxed) { return None; }
                        if let Some(reference)=reference {
                            if key.aa==3 && receiver_samples[i].is_some() {
                                if let (Some(profile),Some(owner))=(profiles.get(page),receivers.get(reference).map(|t|t.owner)) {
                                    if let Some(resolved)=profile.resolve_grid(i,owner,8,cancel,
                                        |sx,sy| subluxel_receiver_owned(receivers,ids,size,i,
                                            (sx as f32+0.5)/8.0-0.5,(sy as f32+0.5)/8.0-0.5,
                                            key.terminator,reference,false),
                                        hard_sun,
                                        |hit,hard| if distance_profile {soften_flux(profile,i,reference,hit,hard)} else {hard}) {
                                        if cancel.load(Ordering::Relaxed) {return None;}
                                        shared_cells.fetch_add(u64::from(resolved.analytic),Ordering::Relaxed);
                                        shared_rays.fetch_add(resolved.hard_rays as u64,Ordering::Relaxed);
                                        shared_saved.fetch_add((64-resolved.hard_rays) as u64,Ordering::Relaxed);
                                        let mut fine=[0u8;64];
                                        let mut sum=0.0;
                                        for k in 0..64 {
                                            let v=resolved.flux[k].clamp(0.0,1.0);
                                            fine[k]=(v*255.0).round() as u8;
                                            sum+=v;
                                        }
                                        // Existing counters count output coverage samples,
                                        // not necessarily actual rays. New counters below
                                        // report the hard spatial rays saved separately.
                                        adaptive_samples.fetch_add(64,Ordering::Relaxed);
                                        adaptive_leaves.fetch_add(64,Ordering::Relaxed);
                                        return Some((i,sum/64.0,Some(fine)));
                                    }
                                }
                            }
                            // Runtime records represent real fine-grid samples, not
                            // repeated 4x4 pilot leaves. Include uniform guard cells
                            // so coarse bilinear light cannot leak back into an edge.
                            let traced = (|| {
                                let mut fine=[0u8;64];
                                let mut sum=0.0;
                                for sy in 0..8 { for sx in 0..8 {
                                    if cancel.load(Ordering::Relaxed) { return None; }
                                    let dx=(sx as f32+0.5)/8.0-0.5;
                                    let dy=(sy as f32+0.5)/8.0-0.5;
                                    let hit=subluxel_receiver_owned(receivers,ids,size,i,dx,dy,key.terminator,reference,true)?;
                                    let value=fine_sun_flux(i,reference,hit).clamp(0.0,1.0);
                                    fine[sy*8+sx]=(value*255.0).round() as u8;
                                    sum+=value;
                                }}
                                adaptive_samples.fetch_add(64,Ordering::Relaxed);
                                adaptive_leaves.fetch_add(64,Ordering::Relaxed);
                                // Also repair the coarse gutter for this unambiguous
                                // owner so the outer detail boundary has a matching base.
                                let coarse=sum/64.0;
                                Some((i,coarse,Some(fine)))
                            })();
                            if traced.is_some() { return traced; }
                            if cancel.load(Ordering::Relaxed) { return None; }
                        }
                        let sample=receiver_samples[i]?;
                        let facing=Vec3::from_array(sample.normal).dot(toward).max(0.0);
                        if facing <= 0.0 { return None; }
                        // Reconstruct true geometry on demand; never allocate a
                        // high-resolution page of positions or normals. The
                        // shared AO subdivision is retained as the dense
                        // fallback for ambiguous or incomplete chart cells.
                        if key.cached_texel != 0 && key.aa == 3 {
                            let center_visibility=(flux[i]/facing).clamp(0.0,1.0);
                            let (value, stats)=crate::renderer::static_ao::adaptive_density::refine_edge(
                                1.0/16.0, 0.0, |[dx,dy]| {
                                    if cancel.load(Ordering::Relaxed) { return [center_visibility]; }
                                    let Some(hit)=subluxel_receiver(receivers,ids,size,i,dx,dy,key.terminator) else {
                                        return [center_visibility];
                                    };
                                    let subf=Vec3::from_array(hit.normal).dot(toward).max(0.0);
                                    [if subf>0.0 {(fine_sun_flux(i,ids[i],hit)/subf).clamp(0.0,1.0)} else {0.0}]
                                }, |_,_| {},
                            );
                            adaptive_samples.fetch_add(u64::from(stats.samples),Ordering::Relaxed);
                            adaptive_leaves.fetch_add(u64::from(stats.leaves),Ordering::Relaxed);
                            adaptive_cells.fetch_add(u64::from(stats.refined),Ordering::Relaxed);
                            return Some((i,facing*value[0].clamp(0.0,1.0),None));
                        }
                        let mut sum=0.0;
                        for sy in 0..subgrid { for sx in 0..subgrid {
                            let dx=(sx as f32+0.5)/subgrid as f32-0.5;
                            let dy=(sy as f32+0.5)/subgrid as f32-0.5;
                            let hit=subluxel_receiver(receivers,ids,size,i,dx,dy,key.terminator).unwrap_or(sample);
                            let subf=Vec3::from_array(hit.normal).dot(toward).max(0.0);
                            sum+=if subf>0.0 { fine_sun_flux(i,ids[i],hit)/subf } else { 0.0 };
                        }}
                        Some((i,facing*(sum/(subgrid*subgrid) as f32).clamp(0.0,1.0),None))
                    }).collect();
                    for (i,value,fine) in updates {
                        flux[i]=value;
                        if let Some(fine)=fine { fine_cells.push((i,fine)); }
                    }
                }
            });
        if retain_fine && !cancel.load(Ordering::Relaxed) {
            let (packed,admitted,eligible)=adaptive_sun::pack_pages(&key.sizes,&pages,&fine_cells);
            let candidates=fine_cells.iter().map(Vec::len).sum::<usize>();
            let requested=edge_pages.iter().map(|(_,work)|work.iter().filter(|(_,r)|r.is_some()).count()).sum::<usize>();
            eprintln!("[WorldLighting] adaptive sun guard band: {candidates}/{requested} complete owned cells (including gutters; exact 8x8)");
            let bytes=packed.iter().map(|p|p.len()*4).sum::<usize>();
            adaptive_pages=packed;
            eprintln!("[WorldLighting] adaptive sun runtime tiles: {admitted}/{eligible} error-qualified cells retained ({candidates} candidates; 8x8; {:.2} MiB independent detail)",bytes as f64/1048576.0);
        }
        if key.cached_texel != 0 && key.aa == 3 && !cancel.load(Ordering::Relaxed) {
            eprintln!("[WorldLighting] adaptive sun AA: {} edge coverage samples, {} leaves, {} refined pilot cells (4x4 to 8x8 fallback; exact runtime guard cells)",
                adaptive_samples.load(Ordering::Relaxed), adaptive_leaves.load(Ordering::Relaxed), adaptive_cells.load(Ordering::Relaxed));
        }
        progress.set(3, 785);
    }
    // Use the shader stages actually consuming the original vertex RGB,
    // including alpha-tested textures/* foliage with a BSP lightmap reference
    // that none of their stages use. Keep explicit/implicit lightmap stages
    // authoritative: a vertex-colored sibling must not receive another sky
    // multiplier over an already composed lightmap. Stages share a geometry
    // range, so classify that range once before tracing any vertex.
    if key.aa==3 && shared_contours && !sun_disk_hit {
        eprintln!("[WorldLighting] shared AA/penumbra: {} analytic cells, {} hard validation/fallback rays, {} spatial hard rays avoided (excludes contour construction and other fallback work)",
            shared_cells.load(Ordering::Relaxed),shared_rays.load(Ordering::Relaxed),shared_saved.load(Ordering::Relaxed));
    }
    stage_marks.push(("sun AA/terminator", Instant::now()));
    if !sun_disk_hit {
        if let Some(disk) = sun_disk.as_ref() {
            let mut payload: Vec<&[f32]> = pages.iter().map(Vec::as_slice).collect();
            if retain_fine { payload.extend(adaptive_pages.iter().map(|p| bytemuck::cast_slice(p.as_slice()))); }
            disk.write(&payload, cancel);
        }
    }
    stage_marks.push(("sun cache save", Instant::now()));
    let vertex_sky: Vec<VertexSkySample> = if key.sky == 2 {
        let lightmap_lit_ranges: std::collections::BTreeSet<(u32, u32)> = geometry.batches.iter()
            .flat_map(|batch| std::iter::once(batch).chain(batch.additive_companions.iter()))
            .filter(|batch| batch.modulate_lightmap || batch.texture_is_lightmap || batch.lightstyle_slot != 0)
            .map(|batch| (batch.vertices.start, batch.vertices.end))
            .collect();
        let mut positions = std::collections::BTreeMap::<usize, Vec3>::new();
        for (batch_index, batch) in geometry.batches.iter().enumerate() {
            let range = (batch.vertices.start, batch.vertices.end);
            let lightmap_lit = batch.lightstyle_slot != 0 || lightmap_lit_ranges.contains(&range);
            // World stage lists include all siblings, so an unused BSP page
            // must not veto vertex RGB. Inline models currently retain only
            // selected bake stages; keep their old conservative eligibility
            // until their complete sibling stage lists are available here.
            let world_or_compiled_vertex = batch_index < geometry.world_batch_count
                || (batch.vertex_lit && batch.lightmap.is_none());
            if !static_vertex_sky_receiver(
                geometry.model_materials[batch_index], key.models,
                batch.rgb_gen, batch.pipeline.class,
                batch.baked_sky_additive_stage() && batch.additive_companions.iter()
                    .all(crate::scene::DrawBatch::baked_sky_additive_stage),
                lightmap_lit, world_or_compiled_vertex,
            ) {
                continue;
            }
            for (tri_index, triangle) in geometry.vertices
                [batch.vertices.start as usize..batch.vertices.end as usize]
                .chunks_exact(3).enumerate()
            {
                let p = [
                    Vec3::from_array(triangle[0].position),
                    Vec3::from_array(triangle[1].position),
                    Vec3::from_array(triangle[2].position),
                ];
                let mut normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let authored = triangle.iter().fold(Vec3::ZERO, |sum, v| sum + Vec3::from_array(v.normal));
                if normal.dot(authored) < 0.0 { normal = -normal; }
                if normal.length_squared() < 0.5 { normal = authored.normalize_or_zero(); }
                for corner in 0..3 {
                    let index = batch.vertices.start as usize + tri_index * 3 + corner;
                    // Preserve authored smooth patch/model normals. The face
                    // normal is only a fallback for invalid vertex data.
                    let authored = Vec3::from_array(triangle[corner].normal).normalize_or_zero();
                    let shading = if authored.is_finite() && authored.length_squared() > 0.5 {
                        authored
                    } else { normal };
                    positions.entry(index).or_insert(shading);
                }
            }
        }
        positions.into_par_iter().filter_map(|(source_index, normal)| {
            let gpu_index = *geometry.vertex_gpu_indices.get(source_index)?;
            if gpu_index == u32::MAX { return None; }
            let vertex = &geometry.vertices[source_index];
            let position = Vec3::from_array(vertex.position);
            let normal = normal.normalize_or_zero();
            if normal.length_squared() < 0.5 || cancel.load(Ordering::Relaxed) {
                return None;
            }
            let tangent = normal.cross(if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
            let bitangent = normal.cross(tangent);
            let origin = position + normal * 0.5;
            let mut open = 0.0;
            let rays: usize = if key.cached_texel != 0 {128} else {16};
            for i in 0..rays {
                let u = (i as f32 + 0.5) / rays as f32;
                let phi = i as f32 * 2.399_963_1;
                let radius = u.sqrt();
                let direction = (tangent * (radius * phi.cos()) + bitangent * (radius * phi.sin())
                    + normal * (1.0 - u).sqrt()).normalize();
                let distance = if key.visibility == SunVisibilityMode::Legacy {
                    Some(131072.0)
                } else { sky.as_ref().and_then(|s| s.trace(origin, direction, 131072.0)) };
                if let Some(distance) = distance { open += visibility(origin, direction, distance); }
            }
            let facing = normal.dot(toward).max(0.0);
            let direct = if key.bake_sun && facing > 0.0 {
                let sample=StaticAoTexelSample {position:position.to_array(),normal:normal.to_array()};
                // Vertex-lit models have no receiver chart; retain a small
                // finite-disc quadrature rather than borrowing a BSP contour.
                (if distance_profile {fallback_flux(sample)} else {sun_flux(sample)} / facing).clamp(0.0,1.0)
            } else { 0.0 };
            let transport = if key.sky_transport {
                cached_transport.and_then(|c| c.vertex_response(gpu_index)).unwrap_or_else(||
                    sky_transport::sample(position, normal, gpu_index, solid.as_ref(), sky.as_ref(),
                        &bounce_normals, &transport_surface, cancel))
            } else { [-1.0; 2] };
            Some(VertexSkySample { gpu_index, authored_color: vertex.color,
                packed: pack_sky_normal(normal, open / rays as f32, direct), transport })
        }).collect()
    } else { Vec::new() };
    if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }

    stage_marks.push(("vertex sky", Instant::now()));
    let mut transport = None;
    let sky_pages = if key.sky != 0 {
        // The previous 87% "EDGE AA" state hid all sky tracing time. Reserve
        // a measured interval for the sky's ambient hemisphere rays.
        // Direct visibility reuses the already completed sun/moon bake.
        progress.set(4, 785);
        let charts = triangle_charts(receivers);
        // Trace at key.sky_sizes, then resample within the same chart.
        // Only diffuse sky openness belongs on this lower-resolution grid.
        // The compositor reads direct visibility from the antialiased sun flux.
        // Sky openness uses the same gutter band as the chart map and
        // transport: seam luxels are traced for their own (nearest) chart.
        let (base_samples, base_band_charts) = if key.sky == 2 && !reuse.sky {
            let mut charted = receivers.to_vec();
            for (triangle, &chart) in charted.iter_mut().zip(&charts) { triangle.owner = chart; }
            crate::renderer::static_ao::bvh::rasterize_lightmap_band(&charted, &key.sky_sizes, LIGHTMAP_GUTTER_REACH)
        } else {
            (Vec::new(), Vec::new())
        };
        let rays: usize = if key.cached_texel != 0 {128} else {16};
        // Openness never depends on the sun/moon direction; keep resolution and sample-count variants.
        let openness_cache = openness_inputs.zip(geometry.disk_cache.as_ref()).map(|(inputs, cache)| {
            use std::hash::Hasher;
            let mut hash = scene::FoldHasher::default();
            hash.write(b"sky-openness-v1");
            hash.write(&cache.map_hash.to_le_bytes());
            hash.write(&inputs.to_le_bytes());
            hash.write(format!("{rays} {:?} {} {} {} {:?}", key.visibility, key.models, key.tinted, key.normals, key.sky_sizes).as_bytes());
            for sample in base_samples.iter().flatten() {
                let Some(sample) = sample else { hash.write_u8(0); continue; };
                hash.write(bytemuck::cast_slice(&sample.position));
                hash.write(bytemuck::cast_slice(&sample.normal));
            }
            let disk_key = hash.finish();
            (super::sky_openness_cache::path(cache, super::sky_openness_cache::OPENNESS, disk_key), disk_key, cache.map_name.clone())
        });
        let traced_visibility = || -> Vec<Vec<f32>> {
            let sky_total = base_samples.iter().map(|texels| texels.len() as u32).sum::<u32>().max(1);
            let sky_done = AtomicU32::new(0);
            base_samples.par_iter().map(|texels| texels.par_iter().enumerate().map(|(ordinal, sample)| {
                if ordinal % 64 == 0 {
                    let n = sky_done.fetch_add(64, Ordering::Relaxed) + 64;
                    progress.fraction(785, if key.sky_transport { 50 } else { 100 }, n, sky_total);
                }
                let Some(sample) = sample else { return -1.0; };
                if cancel.load(Ordering::Relaxed) { return -1.0; }
                let normal = Vec3::from_array(sample.normal);
                let tangent = normal.cross(if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
                let bitangent = normal.cross(tangent);
                let origin = Vec3::from_array(sample.position) + normal * 0.5;
                let mut open = 0.0;
                for i in 0..rays {
                    // Cosine-weighted golden-angle hemisphere: irradiance weighting.
                    let u = (i as f32 + 0.5) / rays as f32;
                    let phi = i as f32 * 2.399_963_1;
                    let radius = u.sqrt();
                    let direction = (tangent * (radius * phi.cos()) + bitangent * (radius * phi.sin())
                        + normal * (1.0 - u).sqrt()).normalize();
                    let distance = if key.visibility == SunVisibilityMode::Legacy {
                        Some(131072.0)
                    } else {
                        sky.as_ref().and_then(|s| s.trace(origin, direction, 131072.0))
                    };
                    if let Some(distance) = distance {
                        open += visibility(origin, direction, distance);
                    }
                }
                open / rays as f32
            }).collect()).collect()
        };
        let openness_started = Instant::now();
        let cached_visibility = openness_cache.as_ref()
            .and_then(|(path, disk_key, _)| super::sky_openness_cache::read(path, *disk_key, &key.sky_sizes, 1));
        let openness_hit = cached_visibility.is_some();
        if let (true, Some((path, _, map))) = (openness_hit, openness_cache.as_ref()) {
            super::sky_openness_cache::prune(path, map, super::sky_openness_cache::OPENNESS);
        }
        let base_visibility: Vec<Vec<f32>> = if key.sky != 2 || reuse.sky {
            Vec::new()
        } else if let Some(cached) = cached_visibility {
            cached
        } else {
            traced_visibility()
        };
        if key.sky == 2 && !reuse.sky {
            println!("[SUN LIGHTMAP] sky openness {} in {:.2}s",
                if openness_hit { "loaded from disk cache" } else { "traced" },
                openness_started.elapsed().as_secs_f64());
        }
        if key.sky == 2 && !reuse.sky && !openness_hit && !cancel.load(Ordering::Relaxed) {
            if let Some((path, disk_key, map)) = openness_cache.as_ref() {
                match super::sky_openness_cache::write(path, *disk_key, &key.sky_sizes, 1,
                    &base_visibility.iter().map(Vec::as_slice).collect::<Vec<_>>()) {
                    Ok(bytes) => {
                        let pruned = super::sky_openness_cache::prune(path, map, super::sky_openness_cache::OPENNESS);
                        println!("[SUN LIGHTMAP] sky openness cache saved: {:.2} MiB {} ({pruned} LRU entries evicted)",
                            bytes as f64 / 1048576.0, path.display());
                    }
                    Err(error) => eprintln!("[SUN LIGHTMAP] sky openness cache write failed: {error}"),
                }
            }
        }
        stage_marks.push(("sky band+openness", Instant::now()));
        // Sun-independent like openness: same geometry/filter inputs, keyed on
        // the receivers themselves (their gutter-band samples are derived).
        let transport_disk = openness_inputs.zip(geometry.disk_cache.as_ref()).map(|(inputs, cache)| {
            use std::hash::Hasher;
            let mut hash = scene::FoldHasher::default();
            hash.write(sky_transport::DISK_VERSION.as_bytes());
            hash.write(&cache.map_hash.to_le_bytes());
            hash.write(&inputs.to_le_bytes());
            hash.write(format!("{:?} {} {} {} {:?}", key.visibility, key.models, key.tinted, key.normals, key.sky_sizes).as_bytes());
            for triangle in receivers {
                hash.write(&(triangle.texture as u64).to_le_bytes());
                hash.write(bytemuck::cast_slice(&triangle.positions));
                hash.write(bytemuck::cast_slice(&triangle.normals));
                hash.write(bytemuck::cast_slice(&triangle.uvs));
            }
            let disk_key = hash.finish();
            (super::sky_openness_cache::path(cache, super::sky_openness_cache::TRANSPORT, disk_key), disk_key, cache.map_name.clone())
        });
        transport = sky_transport::bake(
            key, cached_transport, receivers, solid.as_ref(), sky.as_ref(), &bounce_normals,
            &transport_surface, cancel, progress, &vertex_sky,
            transport_disk.as_ref().map(|(path, disk_key, map)| (path.as_path(), *disk_key, map.as_str())),
        );
        stage_marks.push(("sky transport", Instant::now()));
        progress.set(4, 885);
        let base_charts: Vec<Vec<u32>> = base_band_charts;
        let pack_done = AtomicU32::new(0);
        let pack_total = samples.len() as u32;
        if reuse.sky { Vec::new() } else { samples.par_iter().zip(&page_ids).zip(&key.sizes).enumerate()
            .map(|(page, ((texels, ids), &[w, h]))| {
                let mut packed: Vec<u32> = texels.iter().enumerate().map(|(i, sample)| {
                    let Some(sample) = sample else { return 0; };
                    let exposure = if key.sky == 2 {
                        let chart = receivers.get(ids[i]).map_or(0, |_| charts[ids[i]]);
                        let [bw, bh] = key.sky_sizes[page];
                        let at = [((i % w as usize) as f32 + 0.5) * bw as f32 / w as f32 - 0.5,
                                  ((i / w as usize) as f32 + 0.5) * bh as f32 / h as f32 - 0.5];
                        let (x0, y0) = (at[0].floor(), at[1].floor());
                        let (fx, fy) = (at[0] - x0, at[1] - y0);
                        let mut sum = 0.0;
                        let mut weights = 0.0;
                        for (dx, dy, weight) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)),
                                                 (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                            let (x, y) = (x0 as i32 + dx, y0 as i32 + dy);
                            if x < 0 || y < 0 || x >= bw as i32 || y >= bh as i32 { continue; }
                            let index = y as usize * bw as usize + x as usize;
                            let value = base_visibility[page][index];
                            if value < 0.0 || base_charts[page][index] != chart { continue; }
                            sum += value * weight;
                            weights += weight;
                        }
                        if weights > 1e-4 { sum / weights } else if key.cached_texel != 0 { 0.0 } else { 1.0 }
                    } else {
                        1.0
                    };
                    let normal = Vec3::from_array(sample.normal);
                    // Luxel direct visibility stays in the existing R32F sun
                    // texture; these packed bits are only used by vertex sky.
                    pack_sky_normal(normal, exposure, 0.0)
                }).collect();
                // Border luxels take a covered neighbour so bilinear world
                // sampling at chart edges never sees an ungained texel. Edge
                // neighbours first; the diagonal one is the only covered
                // neighbour of the luxel outside a chart CORNER, which the
                // bilinear footprint there still reads (an unset luxel keeps
                // neutral gain: a full-daylight dot at night).
                let original = packed.clone();
                for (i, value) in packed.iter_mut().enumerate().filter(|(_, v)| **v == 0) {
                    let (x, y) = ((i % w as usize) as i32, (i / w as usize) as i32);
                    *value = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter()
                        .filter(|(dx, dy)| x + dx >= 0 && y + dy >= 0 && x + dx < w as i32 && y + dy < h as i32)
                        .map(|(dx, dy)| original[(y + dy) as usize * w as usize + (x + dx) as usize])
                        .find(|v| *v != 0)
                        .unwrap_or(0);
                }
                let completed = pack_done.fetch_add(1, Ordering::Relaxed) + 1;
                progress.fraction(885, 30, completed, pack_total);
                packed
            })
            .collect() }
    } else {
        Vec::new()
    };
    stage_marks.push(("sky pack", Instant::now()));
    progress.set(5, 915);
    let cached_lamps = if reuse.local { None } else { local_disk.as_ref().and_then(|disk| disk.read()) };
    let lamp_disk_hit = cached_lamps.is_some();
    let (local, local_totals): (Vec<_>, Vec<_>) = if reuse.local { (Vec::new(), Vec::new()) }
    else if let Some(mut pages) = cached_lamps {
        let totals = pages.split_off(key.local_sizes.len());
        (pages, totals)
    } else {
    let local_samples = crate::renderer::static_ao::bvh::rasterize_lightmap_texels(
        &geometry.receivers,
        &key.local_sizes,
        1,
    );
    // Chart ids per texel at both resolutions. Owners use the same coverage
    // rule and triangle order as the texel rasterizer, so ids match samples.
    let (local_charts, full_samples, full_charts) = if key.locals.is_empty() {
        (Vec::new(), Vec::new(), Vec::new())
    } else {
        let charted = geometry.charted_receivers();
        use crate::renderer::static_ao::bvh::{rasterize_lightmap_band, rasterize_lightmap_owners};
        // Full resolution: every gutter luxel is lit by its nearest chart at
        // the closest point on that chart (same ownership as the compositor).
        let (full_samples, full_charts) =
            rasterize_lightmap_band(&charted, &key.local_total_sizes, LIGHTMAP_GUTTER_REACH);
        (
            rasterize_lightmap_owners(&charted, &key.local_sizes, 1),
            full_samples,
            full_charts,
        )
    };
    let lights = key.locals.len();
    let fixture = |li: usize, light: &scene::DynamicLight, position: Vec3, normal: Vec3| {
        let origin = position + normal * 0.5;
        super::lightmap_local::fixture_irradiance(light, key.local_shapes.get(li).and_then(Option::as_ref),
            position, normal, |target| {
                let delta = target-origin;
                visibility(origin,delta.normalize_or_zero(),delta.length())
            })
    };
    let local_done=AtomicU32::new(0);
    let local_total=key.local_sizes.len() as u32;
    local_samples
        .par_iter()
        .zip(&key.local_sizes)
        .zip(&local_charts)
        .zip(full_samples.par_iter().zip(&key.local_total_sizes).zip(&full_charts))
        .map(|(((samples, size), charts), ((full, full_size), full_charts))| {
            let n = samples.len();
            let mut page = Vec::with_capacity(n * (lights + 3));
            let mut totals = vec![[0.0f32; 3]; n];
            // Traced visibility per (light, low-res texel); -1 = not traced.
            let mut low_visibility = vec![-1.0f32; n * lights];
            for (li, (_, light)) in key.locals.iter().enumerate() {
                let traced: Vec<(f32, f32)> = samples
                    .par_iter()
                    .map(|sample| {
                        if cancel.load(Ordering::Relaxed) {
                            return (-1.0, -1.0);
                        }
                        let Some(sample) = sample else {
                            return (-1.0, -1.0);
                        };
                        let position = Vec3::from_array(sample.position);
                        let normal = Vec3::from_array(sample.normal);
                        let (incident, lit) = fixture(li,light,position,normal);
                        (lit, if incident > 0.0 {lit/incident} else {-1.0})
                    })
                    .collect();
                let mut layer: Vec<f32> = traced.iter().map(|t| t.0).collect();
                for (slot, t) in low_visibility[li * n..(li + 1) * n].iter_mut().zip(&traced) {
                    *slot = t.1;
                }
                fill_chart_border(&mut layer, *size);
                for (total, value) in totals.iter_mut().zip(&layer) {
                    for c in 0..3 { total[c] += value * light.color[c]; }
                }
                page.extend(layer);
            }
            // Low-res sum stays for the world shader's moving-shadow terms.
            for c in 0..3 { page.extend(totals.iter().map(|total| total[c])); }
            let done=local_done.fetch_add(1,Ordering::Relaxed)+1;
            progress.fraction(915, 15, done, local_total);
            // Chart-exact RGB sum at full resolution. Irradiance is analytic;
            // visibility reuses the low-res result only when all four bilinear
            // taps are in this texel's own chart and agree for that light.
            // Chart borders, thin charts and shadow edges are traced exactly.
            let [lw, lh] = *size;
            let [fw, fh] = *full_size;
            let scale = [lw as f32 / fw.max(1) as f32, lh as f32 / fh.max(1) as f32];
            let full_rgb: Vec<[f32; 3]> = full
                .par_iter()
                .enumerate()
                .map(|(i, sample)| {
                    if cancel.load(Ordering::Relaxed) {
                        return [-1.0; 3];
                    }
                    let Some(sample) = sample else {
                        return [-1.0; 3];
                    };
                    let (x, y) = ((i % fw as usize) as f32, (i / fw as usize) as f32);
                    let at = [(x + 0.5) * scale[0] - 0.5, (y + 0.5) * scale[1] - 0.5];
                    let base = [at[0].floor() as i32, at[1].floor() as i32];
                    let chart = full_charts[i];
                    let mut taps = [0usize; 4];
                    let mut trusted = chart != 0;
                    for (tap, (dx, dy)) in taps.iter_mut().zip([(0, 0), (1, 0), (0, 1), (1, 1)]) {
                        let tx = (base[0] + dx).clamp(0, lw as i32 - 1) as usize;
                        let ty = (base[1] + dy).clamp(0, lh as i32 - 1) as usize;
                        *tap = ty * lw as usize + tx;
                        trusted &= samples[*tap].is_some() && charts[*tap] == chart;
                    }
                    let position = Vec3::from_array(sample.position);
                    let normal = Vec3::from_array(sample.normal);
                    let mut rgb = [0.0f32; 3];
                    for (li, (_, light)) in key.locals.iter().enumerate() {
                        // A finite fixture cannot reuse one centroid visibility.
                        // Trace weighted visibility on the actual receiver chart.
                        if key.local_shapes.get(li).and_then(Option::as_ref).is_some_and(|s|
                            super::lightmap_local::bake_quad(light,Some(s)).is_some()
                                || (light.falloff == scene::DynamicLightFalloff::InverseSquare && !s.pieces.is_empty())) {
                            let (_,lit) = fixture(li,light,position,normal);
                            for c in 0..3 { rgb[c] += lit*light.color[c]; }
                            continue;
                        }
                        let incident = super::lightmap_local::irradiance(light, position, normal);
                        if incident <= 0.0 {
                            continue;
                        }
                        let known = &low_visibility[li * n..(li + 1) * n];
                        let first = known[taps[0]];
                        let reuse = trusted
                            && first >= 0.0
                            && taps[1..].iter().all(|&t| (known[t] - first).abs() < 1.0e-3);
                        let v = if reuse { first } else { fixture(li,light,position,normal).1/incident };
                        for c in 0..3 { rgb[c] += incident * v * light.color[c]; }
                    }
                    rgb
                })
                .collect();
            // Gutter luxels already hold their own chart's light. Anything
            // left (beyond every chart's gutter) is filled from same-chart
            // neighbours only; averaging across charts let a lamp-lit island
            // elsewhere in the map tint an unrelated wall's edge.
            let mut full_page = Vec::with_capacity(full_rgb.len() * 3);
            for c in 0..3 {
                let mut layer: Vec<f32> = full_rgb.iter().map(|rgb| rgb[c]).collect();
                fill_chart_border_owned(&mut layer, *full_size, full_charts);
                full_page.extend(layer);
            }
            progress.fraction(930, 20, done, local_total);
            (page, full_page)
        })
        .unzip()
    };
    stage_marks.push(("local lamps", Instant::now()));
    if !reuse.local && !lamp_disk_hit {
        if let Some(disk) = local_disk.as_ref() {
            let pages = local.iter().chain(&local_totals).map(Vec::as_slice).collect::<Vec<_>>();
            disk.write(&pages, cancel);
        }
    }
    stage_marks.push(("lamp cache save", Instant::now()));
    progress.set(6, 955);
    if cancel.load(Ordering::Relaxed) {
        Err("cancelled".into())
    } else {
        println!("[SUN LIGHTMAP] bake stages: {}", stage_marks.windows(2)
            .map(|w| format!("{} {:.2}s", w[1].0, (w[1].1 - w[0].1).as_secs_f64()))
            .collect::<Vec<_>>().join(", "));
        Ok(BakeOutput { sun: pages, adaptive_sun: adaptive_pages, local, local_totals, local_disk_hit: lamp_disk_hit, sky: sky_pages, vertex_sky, transport })
    }
}

// Flux pages share a storage format; sky normals and transport deliberately do not.
fn upload_sun_flux_page(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    [width, height, depth_or_array_layers]: [u32; 3],
    dimension: Option<wgpu::TextureViewDimension>,
    pixels: &[u8],
) -> GpuImage {
    use wgpu::util::DeviceExt;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width, height, depth_or_array_layers },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        pixels,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension, ..Default::default() });
    GpuImage::new(texture, view)
}

impl Renderer {
    /// Common frame-boundary entry: commands only change inputs. Old results
    /// cannot be used after a sun/material change, even while a worker finishes.
    pub(in crate::renderer) fn sync_static_sun_lightmaps(&mut self) {
        // The cached static illumination needs flux/occlusion from the same
        // direction as the runtime CSM. Only its DIRECTION is part of the key;
        // moving the intensity slider must not re-raytrace static geometry.
        let sun = if self.sun_override {
            self.relit_celestial()
        } else {
            self.authored_sun()
        };
        // Realtime CSM already shades the replacement sun. In that mode a
        // static directional bake adds no information and retraces the BSP on
        // every time/yaw/pitch change. Keep Baked's directional bake intact.
        let realtime_relight = self.sun_override && self.relighting_mode == 2;
        let fully_realtime = self.fully_realtime_world();
        let bake_sun = needs_static_replacement_sun(
            self.baked_sun_cache, self.baked_sun_debug_mode, self.cascaded_shadow_mode.is_csm(),
            self.relighting_mode, self.sun_override,
        );
        let cached_texel = if self.sun_override && self.relighting_mode == 1 { crate::renderer::cached_world_texel() } else { 0 };
        // Do not resample the authored lightmap merely by selecting Cached
        // mode when all replacement sunlight/shadow/sky effects are disabled.
        let bake_sun = bake_sun && (cached_texel == 0 || self.baked_sun_debug_mode != 0
            || self.sun_lighting || (self.sun_override && self.blue_water_night())
            || self.sun_shadow_strength > 0.0 || (self.sky_world_bake_ab != 0 && self.sky_world_lighting_strength > 0.0));
        let cloud_coverage_steps = if bake_sun { self.relight_cloud_coverage_steps() } else { 0 };
        let angular_diameter_cdeg = if bake_sun && cached_texel != 0 {
            (self.baked_sun_angular_diameter.clamp(0.0,4.0)*100.0).round() as u16
        } else {0};
        let light_sources = self.added_map_light_sources();
        let bake_local = light_sources != 0 && self.baked_sun_debug_mode == 0 && !fully_realtime;
        let debug_layers = if bake_sun && matches!(self.lightmap_signal, 7 | 8) {
            self.lightmap_signal
        } else { 0 };
        // Protected rooms still need a one-shot *direction-independent* sky
        // openness/transport bake in Realtime. The dynamic sun itself remains
        // live CSM. Do not couple sky receiver preparation to sun tracing.
        let sky = if self.baked_sun_cache && self.baked_sun_debug_mode == 0
            && self.sun_override && self.sky_world_bake_ab != 0
            && self.sky_world_lighting_strength > 0.0
            && (bake_sun || (realtime_relight && self.sky_world_light_isolation)) {
            2
        } else { 0 };
        let sky_transport = sky == 2 && self.sky_world_light_isolation;
        let trace_direction = static_trace_direction(bake_sun, sun.direction);
        let aa = if bake_sun { self.baked_sun_aa } else { 0 };
        let terminator = bake_sun && self.sun_terminator;
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let state = &mut world.static_sun;
        if (!bake_sun && sky == 0 && !bake_local) || world.source_map || state.geometry.is_none() {
            direct_bake_cache::remember(state);
            state.transport = None;
            state.sky_transport.clear();
            state.pending = None;
            state.key = None;
            state.bake_started = None;
            state.flux.clear();
            state.adaptive_sun.clear();
            state.local_flux.clear();
            state.local_totals.clear();
            state.sky_normals.clear();
            state.local_from = None;
            state.sky_from = None;
            state.vertex_sky.clear();
            state.local_lights.clear();
            return;
        }
        let images = world
            .baked_sun_cache
            .as_ref()
            .map_or(&world.lightmaps, |c| &c.original);
        let images = &images[..world.baked_sun_lightmap_count];
        let same_sizes =
            state.source_sizes.len() == images.len()
                && state.source_sizes.iter().zip(images).all(|(size, image)| {
                    *size == [image._texture.width(), image._texture.height()]
                });
        let requested = state
            .key
            .as_ref()
            .or_else(|| state.pending.as_ref().map(|p| &p.key))
            .or(state.failed.as_ref());
        let same_request = same_sizes
            && requested.is_some_and(|k| {
                k.cached_texel == cached_texel && k.direction == trace_direction
                    && k.cloud_coverage_steps == cloud_coverage_steps
                    && k.angular_diameter_cdeg == angular_diameter_cdeg
                    && k.bake_sun == bake_sun
                    && k.aa == aa
                    && k.normals == self.sun_receiver_normals
                    && k.terminator == terminator
                    && k.debug_layers == debug_layers
                    && k.sky == sky
                    && k.sky_transport == sky_transport
                    && k.local_sources
                        == if bake_local {
                            light_sources
                        } else {
                            0
                        }
                    && k.visibility == self.sun_visibility
                    && k.models == self.draw_bsp_model_surfaces
                    && k.tinted == self.tinted_glass_enabled
            });
        if self.sun_bake_deferred {
            // Slider drags defer new direction-dependent work, but must not
            // cancel an in-flight job whose key is still valid (intensity,
            // Time of Day in Realtime, or unrelated menu interaction).
            if !same_request && state.pending.take().is_some() {
                state.bake_started = None;
            }
            return;
        }
        let outcome = if same_request {
            state.pending.as_ref().and_then(|p| match p.rx.try_recv() {
                Ok(value) => Some(value),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("static sunlight worker disconnected".into()))
                }
            })
        } else {
            None
        };
        if same_request && outcome.is_none() {
            return;
        }
        let locals: Vec<_> = if bake_local {
            world
                .static_bake_sources
                .iter()
                .copied()
                .filter(|(_, light)| super::lightmap_local::source_enabled(light, light_sources))
                .take(super::lightmap_local::MAX_SOURCES.min(self.device.limits().max_texture_array_layers.saturating_sub(3) as usize))
                .collect()
        } else {
            Vec::new()
        };
        // Only computed on a changed bake request, not every render frame.
        let lamp_shape_hash = {
            use std::hash::Hasher;
            let mut hash = scene::FoldHasher::default();
            for (index, _) in &locals {
                hash.write_usize(*index);
                if let Some(shape) = world.lamp_pieces.get(index) {
                    hash.write_u8(1);
                    hash.write_usize(shape.pieces.len());
                    hash.write(bytemuck::cast_slice(&shape.pieces));
                    if let Some(quad) = shape.quad {
                        hash.write_u8(1); hash.write(bytemuck::cast_slice(&quad.center));
                        hash.write(bytemuck::cast_slice(&quad.axis_x)); hash.write_u32(quad.half_y.to_bits());
                    } else { hash.write_u8(0); }
                } else { hash.write_u8(0); }
            }
            hash.finish()
        };
        let base: Vec<_> = images
            .iter()
            .map(|i| [i._texture.width(), i._texture.height()])
            .collect();
        state.source_sizes = base.clone();
        let generated = if cached_texel != 0 {
            let triangles = world.static_ao_source.as_ref().map_or(state.geometry.as_ref().unwrap().receivers.as_slice(), |source| source.lightmap_triangles.as_slice());
            super::cached_world_layout::direct_sizes(triangles, &base, cached_texel, &self.device.limits())
        } else { base.clone() };
        let key = Key {
            cached_texel,
            direction: trace_direction,
            cloud_coverage_steps,
            angular_diameter_cdeg,
            visibility: self.sun_visibility,
            models: self.draw_bsp_model_surfaces,
            tinted: self.tinted_glass_enabled,
            sizes: if cached_texel != 0 {
                generated.clone()
            } else if bake_sun {
                output_sizes(&base, self.device.limits().max_texture_dimension_2d / 2)
            } else {
                base.clone()
            },
            bake_sun,
            aa,
            normals: self.sun_receiver_normals,
            terminator,
            debug_layers,
            sky,
            sky_sizes: if sky == 2 { generated.clone() } else { Vec::new() },
            sky_transport,
            lamp_shape_hash,
            local_sources: if bake_local {
                light_sources
            } else {
                0
            },
            local_sizes: super::lightmap_local::output_sizes(
                &generated,
                locals.len(),
                self.device.limits().max_texture_dimension_2d,
            ),
            local_total_sizes: super::lightmap_local::total_sizes(
                &generated,
                locals.len(),
                self.device.limits().max_texture_dimension_2d,
            ),
            local_shapes: locals.iter().map(|(index,_)| world.lamp_pieces.get(index).cloned()).collect(),
            locals,
        };
        if key.sizes.is_empty() {
            if state.failed.as_ref() != Some(&key) {
                println!(
                    "[SUN LIGHTMAP] output exceeds the lightmap budget or device limit; retaining live CSM"
                );
            }
            direct_bake_cache::remember(state);
            state.failed = Some(key);
            state.pending = None;
            state.key = None;
            state.bake_started = None;
            state.flux.clear();
            state.adaptive_sun.clear();
            return;
        }
        if state.key.as_ref() == Some(&key) { return; }
        if state.pending.as_ref().is_some_and(|p| p.key != key) {
            state.pending = None;
        }
        // Archive before clearing any old sun, lamp or sky pages. A mode
        // switch selects a different immutable result, not a cache flush.
        if direct_bake_cache::restore(state, &key) {
            state.pending = None;
            return;
        }
        if !sky_transport {
            state.transport = None;
            state.sky_transport.clear();
        }
        state.key = None;
        // A new sun direction invalidates only directional flux. Keep the
        // compatible independent lamp and sky products visible during the
        // replacement bake (and after a direction-only bake failure).
        let mut invalidated_independent = false;
        if !state.local_from.as_ref().is_some_and(|from| same_local_inputs(from, &key))
            || key.debug_layers != 0 || key.locals.is_empty() {
            invalidated_independent |= state.local_from.take().is_some();
            state.local_lights.clear();
        }
        if !state.sky_from.as_ref().is_some_and(|from| same_sky_inputs(from, &key))
            || key.debug_layers != 0 || key.sky == 0 {
            invalidated_independent |= state.sky_from.take().is_some();
        }
        if invalidated_independent {
            // The compositor key includes this generation. A dropped local
            // or sky product must not leave its previous contribution active.
            state.generation = state.generation.wrapping_add(1).max(1);
        }
        if state.failed.as_ref() == Some(&key) { return; }
        if let Some(outcome) = outcome {
            let reuse = state.pending.as_ref().map_or_else(Reuse::default, |p| p.reuse);
            state.pending = None;
            match outcome {
                Ok(pages) => {
                    if let Some(transport) = pages.transport {
                        if !state.transport.as_ref().is_some_and(|old| Arc::ptr_eq(old, &transport)) {
                            use wgpu::util::DeviceExt;
                            state.sky_transport = transport.pages.iter().zip(&key.sky_sizes).map(|(pixels, size)| {
                                let texture = self.device.create_texture_with_data(
                                    &self.queue,
                                    &wgpu::TextureDescriptor {
                                        label: Some("diagnostic direct and bounced white-sky transport"),
                                        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                                        mip_level_count: 1, sample_count: 1,
                                        dimension: wgpu::TextureDimension::D2,
                                        format: wgpu::TextureFormat::Rg32Float,
                                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                                        view_formats: &[],
                                    },
                                    wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(pixels),
                                );
                                let view = texture.create_view(&Default::default());
                                GpuImage::new(texture, view)
                            }).collect();
                        }
                        state.transport = Some(transport);
                    } else if key.debug_layers == 0 {
                        state.transport = None;
                        state.sky_transport.clear();
                    }
                    state.flux = pages.sun.iter().zip(&key.sizes).map(|(pixels, size)| {
                        upload_sun_flux_page(
                            &self.device, &self.queue, "static sunlight incident flux",
                            [size[0], size[1] * 2, 1], None, bytemuck::cast_slice(pixels),
                        )
                    }).collect();
                    state.adaptive_sun = pages.adaptive_sun.into_iter().zip(&key.sizes)
                        .map(|(p,&size)| if adaptive_sun::valid(size,&p) { Arc::<[u32]>::from(p) } else { Arc::<[u32]>::from(Vec::new()) }).collect();
                    // Reused pages stay installed (their inputs are unchanged).
                    if !reuse.local {
                        state.local_flux = pages.local.iter().zip(&key.local_sizes).map(|(pixels, size)| {
                            upload_sun_flux_page(
                                &self.device, &self.queue, "baked per-light local irradiance",
                                [size[0], size[1], (key.locals.len() + 3) as u32],
                                Some(wgpu::TextureViewDimension::D2Array), bytemuck::cast_slice(pixels),
                            )
                        }).collect();
                        state.local_totals = pages.local_totals.iter().zip(&key.local_total_sizes).map(|(pixels, size)| {
                            upload_sun_flux_page(
                                &self.device, &self.queue, "baked local irradiance RGB sum",
                                [size[0], size[1], 3],
                                Some(wgpu::TextureViewDimension::D2Array), bytemuck::cast_slice(pixels),
                            )
                        }).collect();
                        state.local_from = Some(key.clone());
                    }
                    if !reuse.sky {
                    state.sky_normals = pages.sky.iter().zip(&key.sizes).map(|(packed, size)| {
                        use wgpu::util::DeviceExt;
                        let texture = self.device.create_texture_with_data(
                            &self.queue,
                            &wgpu::TextureDescriptor {
                                label: Some("static sun bake normals and sky visibility"),
                                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D2,
                                format: wgpu::TextureFormat::R32Uint,
                                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                                view_formats: &[],
                            },
                            wgpu::util::TextureDataOrder::LayerMajor,
                            bytemuck::cast_slice(packed),
                        );
                        let view = texture.create_view(&Default::default());
                        GpuImage::new(texture, view)
                    }).collect();
                    state.sky_from = Some(key.clone());
                    }
                    state.vertex_sky = pages.vertex_sky;
                    state.local_lights = key.locals.clone();
                    if key.sky == 2 {
                        println!("[SUN LIGHTMAP] B static BSP vertex-lit sky receivers: {}", state.vertex_sky.len());
                    }
                    if let Some(started) = state.bake_started {
                        println!(
                            "[SUN LIGHTMAP] tracing + texture upload: {:.2}s ({} workers, AA {})",
                            started.elapsed().as_secs_f64(), state.bake_workers, key.aa
                        );
                    }
                    println!(
                        "[LOCAL LIGHTMAP] {} {} static emitters into {} page(s), per-light sizes {:?}, RGB sum sizes {:?}",
                        if reuse.local { "reused" } else if pages.local_disk_hit { "loaded" } else { "baked" },
                        key.locals.len(),
                        state.local_flux.len(),
                        key.local_sizes,
                        key.local_total_sizes
                    );
                    if key.angular_diameter_cdeg != 0 && key.cloud_coverage_steps == 0 {
                        eprintln!("[WorldLighting] distance-aware sun/moon penumbra: {:.2} degrees, single hard ray + sparse contour profile", f32::from(key.angular_diameter_cdeg)/100.0);
                    }
                    state.key = Some(key);
                    state.generation = state.generation.wrapping_add(1).max(1);
                    println!(
                        "[SUN LIGHTMAP] static visibility ready, {} page(s), sizes {:?}, relit cloud coverage {}% ({} sun rays/receiver); camera movement does not rebake",
                        state.flux.len(),
                        state
                            .flux
                            .iter()
                            .map(|i| [i._texture.width(), i._texture.height() / 2])
                            .collect::<Vec<_>>(),
                        state.key.as_ref().unwrap().cloud_coverage_steps as u32 * 5,
                        if state.key.as_ref().unwrap().angular_diameter_cdeg != 0 && state.key.as_ref().unwrap().cloud_coverage_steps == 0 { "1 + sparse edge fallback".to_string() } else {
                            sun_sample_directions(-Vec3::from_array(state.key.as_ref().unwrap().direction).normalize_or_zero(), state.key.as_ref().unwrap().cloud_coverage_steps,state.key.as_ref().unwrap().angular_diameter_cdeg).len().to_string()
                        },
                    );
                }
                Err(e) => {
                    let elapsed = state.bake_started.take().map_or(0.0, |start| start.elapsed().as_secs_f64());
                    eprintln!("[SUN LIGHTMAP] bake failed after {elapsed:.2}s: {e}");
                    state.failed = Some(key);
                }
            }
            return;
        }
        if state.pending.is_none() {
            direct_bake_cache::reuse_components(state, &key);
            // Drop superseded pages before starting a different configuration.
            // StaticSun::replace_geometry also drops this cache on map/remap changes.
            if state.transport.as_ref().is_some_and(|transport| !transport.matches(&key)) {
                state.transport = None;
                state.sky_transport.clear();
            }
            let geometry = state.geometry.clone().unwrap();
            let transport = state.transport.as_ref().map(Arc::clone);
            let reuse = Reuse {
                local: key.debug_layers == 0 && !key.locals.is_empty() && !state.local_flux.is_empty()
                    && state.local_from.as_ref().is_some_and(|from| same_local_inputs(from, &key)),
                sky: key.debug_layers == 0 && key.sky != 0 && !state.sky_normals.is_empty()
                    && state.sky_from.as_ref().is_some_and(|from| same_sky_inputs(from, &key)),
            };
            let worker_key = key.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            let worker_cancel = Arc::clone(&cancel);
            let progress = Arc::new(BakeProgress::default());
            let worker_progress = Arc::clone(&progress);
            let (tx, rx) = mpsc::channel();
            let workers = bake_worker_count(self.bake_threads, 1);
            let started = Instant::now();
            match std::thread::Builder::new()
                .name("static-sun-lightmap".into())
                .spawn(move || {
                    let pool = rayon::ThreadPoolBuilder::new()
                        .num_threads(workers)
                        .build();
                    let result = pool.map_err(|e| e.to_string()).and_then(|pool| {
                        pool.install(|| trace_reusing(&geometry, &worker_key, &worker_cancel, &worker_progress, transport.as_ref(), reuse))
                    });
                    let _ = tx.send(result);
                }) {
                Ok(_) => {
                    state.bake_started = Some(started);
                    state.bake_workers = workers;
                    println!("[SUN LIGHTMAP] bake started: {} workers, AA {}, normals {}, terminator {}, debug layers {}, sky {}, reusing lamps {} sky normals {}", workers, key.aa, key.normals, u8::from(key.terminator), key.debug_layers, key.sky, reuse.local, reuse.sky);
                    state.pending = Some(Pending { key, reuse, rx, cancel, progress });
                }
                Err(e) => {
                    state.bake_started = None;
                    eprintln!("[SUN LIGHTMAP] could not start worker: {e}");
                    state.failed = Some(key);
                }
            }
        }
    }
}

impl Renderer {
    /// Poll only: never starts a bake or blocks on worker/GPU completion.
    /// Called after each render so Ready means the GPU lightmap was composed.
    pub(in crate::renderer) fn static_sun_bake_status(&mut self) -> (u32, SunBakeStage) {
        if self.sun_bake_deferred { return (0, SunBakeStage::Off); }
        let Some(world) = self.world.as_mut() else { return (0, SunBakeStage::Off); };
        let state = &mut world.static_sun;
        if let Some(pending) = state.pending.as_ref() {
            let stage = match pending.progress.stage.load(Ordering::Relaxed) {
                2 => SunBakeStage::Tracing,
                3 => SunBakeStage::Refining,
                4 => SunBakeStage::SkyVisibility,
                5 => SunBakeStage::Local,
                6 => SunBakeStage::Uploading,
                _ => SunBakeStage::Preparing,
            };
            return (pending.progress.done.load(Ordering::Relaxed).min(980), stage);
        }
        if state.key.is_some() {
            let composed = world.baked_sun_cache.as_ref().is_some_and(|c| c.active && c.has_composition());
            if composed {
                if let Some(started) = state.bake_started.take() {
                    println!(
                        "[SUN LIGHTMAP] BAKE READY in {:.2}s total (AA {}, {} workers, {} sun pages, {} local pages); GPU composition submitted",
                        started.elapsed().as_secs_f64(),
                        state.key.as_ref().map_or(0, |k| k.aa),
                        state.bake_workers,
                        state.flux.len(),
                        state.local_flux.len()
                    );
                }
                return (1000, SunBakeStage::Ready);
            }
            return (1000, SunBakeStage::Fallback);
        }
        if state.failed.is_some() { return (0, SunBakeStage::Failed); }
        (0, SunBakeStage::Off)
    }
}

impl StaticSun {
    pub(in crate::renderer) fn new(geometry: Option<Geometry>) -> Self {
        Self {
            geometry,
            ..Default::default()
        }
    }
    pub(in crate::renderer) fn replace_geometry(&mut self, geometry: Geometry) {
        *self = Self::new(Some(geometry));
    }
    pub(in crate::renderer) fn capture_pending(&self) -> bool {
        self.pending.is_some()
    }
    pub(in crate::renderer) fn local_ready(&self) -> bool {
        self.local_from.is_some() && !self.local_flux.is_empty() && !self.local_totals.is_empty()
            && !self.local_lights.is_empty()
    }
    pub(in crate::renderer) fn ready(&self) -> bool {
        self.key.as_ref().is_some_and(|k| k.bake_sun) && !self.flux.is_empty()
    }
    pub(in crate::renderer) fn sky_ready(&self) -> bool {
        self.sky_from.as_ref().is_some_and(|k| k.sky != 0)
            && (!self.sky_normals.is_empty() || !self.vertex_sky.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_and_local_cache_keys_ignore_live_sun_edits_but_baked_sun_does_not() {
        assert!(needs_static_replacement_sun(true, 0, true, 1, true),
            "Baked relighting recomputes replacement sunlight when its direction changes");
        assert!(!needs_static_replacement_sun(true, 0, true, 2, true),
            "Realtime relighting uses live CSM even when r_bakedSunCache is enabled");
        assert!(needs_static_replacement_sun(true, 0, true, 2, false),
            "ordinary non-relit users of the cache are not affected by Environment mode");
        assert!(!needs_static_replacement_sun(false, 0, true, 1, true));
        assert!(!needs_static_replacement_sun(true, 1, true, 1, true));
        let sunrise = [0.0, -0.1, -0.995];
        let midnight = [0.0, 1.0, 0.0];
        assert_eq!(static_trace_direction(false, sunrise), static_trace_direction(false, midnight),
            "Realtime sky transport and fixed local sources must survive time/yaw/pitch edits");
        assert_ne!(static_trace_direction(true, sunrise), static_trace_direction(true, midnight),
            "Baked replacement-sun visibility must follow edited sun direction");
    }

    #[test]
    fn vertex_sky_bake_uses_world_stage_lighting_not_bsp_lightmap_metadata() {
        use jka_assets::shader::RgbGen;
        let eligible = |model, draw_model, lightmap_lit, world_or_vertex, rgb, class| {
            static_vertex_sky_receiver(model, draw_model, rgb, class,
                false, lightmap_lit, world_or_vertex)
        };
        // seph_seaweed3: BSP references lm_0026, but the masked base is
        // rgbGen vertex and no stage samples the lightmap. Its world receiver
        // is eligible even without an original LIGHTMAP_BY_VERTEX flag.
        assert!(eligible(false, true, false, true, RgbGen::Vertex, DrawClass::Mask));
        assert!(eligible(false, false, false, true, RgbGen::Vertex, DrawClass::Mask));
        // The compiled models/* receiver remains supported, but honors the
        // built-in world model visibility switch.
        assert!(eligible(true, true, false, true, RgbGen::ExactVertex, DrawClass::Opaque));
        assert!(!eligible(true, false, false, true, RgbGen::Vertex, DrawClass::Mask));
        // Do not multiply a stage already lit by an implicit or explicit
        // lightmap (including a lightmap-consuming sibling in that range).
        assert!(!eligible(false, true, true, true, RgbGen::Vertex, DrawClass::Opaque));
        assert!(!eligible(false, true, false, true, RgbGen::Identity, DrawClass::Opaque));
        assert!(!eligible(false, true, false, true, RgbGen::Vertex, DrawClass::Transparent));
        // Constant/wave additive stages can also receive a cached sky gain:
        // their authored RGB must remain unchanged, and the shader applies
        // this gain *after* rgbGen wave evaluation. Alpha is never modified.
        assert!(static_vertex_sky_receiver(false, true, RgbGen::Const,
            DrawClass::Transparent, true, false, true));
        assert!(static_vertex_sky_receiver(false, true, RgbGen::Wave(jka_assets::shader::Wave {
            func: jka_assets::shader::WaveFunc::Sin, base: 1.0,
            amplitude: 0.0, phase: 0.0, frequency: 0.0,
        }), DrawClass::Transparent, true, false, true));
        assert!(!static_vertex_sky_receiver(false, true, RgbGen::Const,
            DrawClass::Transparent, true, true, true));
        // Inline models with no compiled vertex lighting keep their previous
        // conservative behavior until complete material stages are retained.
        assert!(!eligible(false, true, false, false, RgbGen::Vertex, DrawClass::Mask));
    }
    #[test]
    fn curved_bsp_receivers_smooth_only_matching_shared_edges() {
        use crate::renderer::StaticAoLightmapTriangle;
        let a = StaticAoLightmapTriangle {
            material: 7,
            texture: 0,
            owner: 1,
            positions: [[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]],
            normals: [[0.0, 1.0, 0.0]; 3],
            uvs: [[0.1, 0.1], [0.2, 0.1], [0.1, 0.2]],
        };
        let b = StaticAoLightmapTriangle {
            material: 7,
            texture: 1, // Different chart is fine if geometry/material connect.
            owner: 2,
            positions: [[0.0, 0.0, 2.0], [0.0, 0.0, 0.0], [-1.0, 0.0, 1.0]],
            normals: [[0.5, 0.866_025_4, 0.0]; 3],
            uvs: [[0.7, 0.7], [0.8, 0.7], [0.8, 0.8]],
        };
        let mut curved = vec![a.clone(), b.clone()];
        assert!(smooth_sun_receiver_normals(&mut curved) >= 4);
        // Both ends of the *shared* edge get a gradual lighting normal.
        assert!(curved[0].normals[0][0] > 0.05);
        assert!(curved[1].normals[1][0] < 0.5);
        // Vertices outside the shared edge retain their flat normals.
        assert_eq!(curved[0].normals[2], a.normals[2]);

        let mut different_material = vec![a.clone(), StaticAoLightmapTriangle {
            material: 8, ..b.clone()
        }];
        assert_eq!(smooth_sun_receiver_normals(&mut different_material), 0);
        assert_eq!(different_material[0].normals, a.normals);

        let mut hard_corner = vec![a.clone(), StaticAoLightmapTriangle {
            normals: [[1.0, 0.0, 0.0]; 3], ..b
        }];
        assert_eq!(smooth_sun_receiver_normals(&mut hard_corner), 0);
        assert_eq!(hard_corner[0].normals, a.normals);
    }

    #[test]
    fn auto_smooth_welds_by_position_without_chaining_hard_corners() {
        use crate::renderer::StaticAoLightmapTriangle;
        let facet = |positions: [[f32; 3]; 3], material, uv: f32| {
            let p = positions.map(Vec3::from_array);
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
            StaticAoLightmapTriangle {
                material, texture: 0, owner: material,
                positions, normals: [n.to_array(); 3],
                uvs: [[uv, uv], [uv + 0.1, uv], [uv, uv + 0.1]],
            }
        };
        // Two facets 30 degrees apart (different materials, no shared edge
        // record needed) and a wall at 90 degrees sharing the same vertex.
        let s = 30f32.to_radians();
        let a = facet([[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]], 1, 0.1);
        let b = facet([[0.0, 0.0, 2.0], [0.0, 0.0, 0.0], [-2.0 * s.cos(), -2.0 * s.sin(), 1.0]], 2, 0.5);
        let wall = facet([[0.0, 0.0, 0.0], [0.0, -2.0, 0.0], [0.0, 0.0, 2.0]], 3, 0.8);
        let mut triangles = vec![a.clone(), b, wall.clone()];
        assert!(auto_smooth_sun_receiver_normals(&mut triangles) >= 4);
        let smoothed = Vec3::from_array(triangles[0].normals[0]);
        let flat = Vec3::from_array(a.normals[0]);
        assert!(smoothed.dot(flat) < 0.999 && smoothed.dot(flat) > 0.9);
        // The 90-degree wall is not joined to either facet.
        assert_eq!(triangles[2].normals, wall.normals);
        // Unconnected UV islands are separate charts.
        let charts = triangle_charts(&triangles);
        assert_eq!(charts.len(), 3);
        assert!(charts[0] != charts[1] && charts[1] != charts[2]);
        // The curved origin rises above the flat facet's interior.
        let mut bent = a.clone();
        bent.normals = [[0.3, 1.0, 0.0], [0.0, 1.0, 0.3], [-0.3, 1.0, 0.0]]
            .map(|n| Vec3::from_array(n).normalize().to_array());
        let origin = terminator_origin(&bent, [1.0 / 3.0; 3]);
        assert!(origin.y > 0.0);
        assert_eq!(terminator_origin(&a, [1.0 / 3.0; 3]).y, 0.0);
    }

    #[test]
    fn output_resolution_is_independent_and_bounded() {
        assert_eq!(output_sizes(&[[128, 128]], 8192), vec![[512, 512]]);
        assert_eq!(output_sizes(&[[2048, 2048]], 8192), vec![[2048, 2048]]);
        assert_eq!(output_sizes(&[[1024, 1024]], 2048), vec![[2048, 2048]]);
    }
    #[test]
    fn lightmap_sun_traces_static_roofs_and_cancels_obsolete_bakes() {
        let text = r#"{
"classname" "worldspawn"
{
( 0 0 0 ) ( 0 64 0 ) ( 0 0 64 ) test/wall 0 0 0 1 1
( 64 0 0 ) ( 64 0 64 ) ( 64 64 0 ) test/wall 0 0 0 1 1
( 0 0 0 ) ( 0 0 64 ) ( 64 0 0 ) test/wall 0 0 0 1 1
( 0 64 0 ) ( 64 64 0 ) ( 0 64 64 ) test/wall 0 0 0 1 1
( 0 0 0 ) ( 64 0 0 ) ( 0 64 0 ) test/floor 0 0 0 1 1
( 0 0 64 ) ( 0 64 64 ) ( 64 0 64 ) test/ceiling 0 0 0 1 1
}
}"#;
        let map = scene::prepare_source(
            &std::env::temp_dir().join("sun-lightmap-test"),
            None,
            &scene::MapSource::MapEditPreview {
                path: "sun.map".into(),
                text: text.into(),
            },
        )
        .unwrap();
        let mut floor = map.batches[0].clone();
        floor.vertices = 0..3;
        floor.lightmap = Some(0);
        floor.pipeline.class = DrawClass::Opaque;
        floor.pipeline.depth_equal = false;
        floor.alpha_cutoff = 0.0;
        let mut roof = floor.clone();
        roof.vertices = 3..6;
        roof.lightmap = None;
        let mut sky = roof.clone();
        sky.vertices = 6..9;
        sky.pipeline.class = DrawClass::Sky;
        sky.tc_gen = jka_assets::shader::TcGen::Base;
        let positions = [
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 0.0, 100.0],
            [0.0, 50.0, 0.0],
            [50.0, 50.0, 0.0],
            [0.0, 50.0, 50.0],
            [-100.0, 100.0, -100.0],
            [300.0, 100.0, -100.0],
            [-100.0, 100.0, 300.0],
        ];
        let vertices: Arc<Vec<GpuVertex>> = Arc::new(
            positions
                .into_iter()
                .enumerate()
                .map(|(i, position)| GpuVertex {
                    position,
                    normal: [0.0, 1.0, 0.0],
                    uv: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]][i % 3],
                    lightmap_uv: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]][i % 3],
                    color: [1.0; 4],
                    alpha_cutoff: 0.0,
                })
                .collect(),
        );
        let mapping = (0..vertices.len() as u32).collect();
        let geometry = Geometry::new(
            vertices,
            vec![floor.clone(), roof, sky],
            Arc::new(vec![]),
            &map.material_debug,
            3,
            mapping,
        );
        let key = Key {
            cached_texel: 0,
            direction: [0.0, -1.0, 0.0],
            cloud_coverage_steps: 0,
            angular_diameter_cdeg: 0,
            visibility: SunVisibilityMode::SkyPortals,
            models: true,
            tinted: false,
            sizes: vec![[32, 32]],
            bake_sun: true,
            aa: 0,
            normals: 1,
            terminator: false,
            debug_layers: 0,
            sky: 0,
            sky_sizes: Vec::new(),
            sky_transport: false,
            local_sources: 0,
            lamp_shape_hash: 0,
            local_sizes: Vec::new(),
            local_total_sizes: Vec::new(),
            locals: Vec::new(),
            local_shapes: Vec::new(),
        };
        assert_eq!(bake_worker_count(1, 1), 1);
        assert_eq!(bake_worker_count(8, 1), 8);
        assert_eq!(bake_worker_count(32, 2), 32);
        assert_eq!(automatic_bake_workers(16, 1, 0), 11);
        assert_eq!(automatic_bake_workers(16, 2, 0), 10);
        assert_eq!(automatic_bake_workers(16, 1, 3), 8);
        assert_eq!(automatic_bake_workers(4, 1, 0), 1);
        assert_eq!(automatic_bake_workers(1, 2, 8), 1);
        assert!(bake_worker_count(0, 1) >= 1);
        assert!(bake_worker_count(0, 2) >= 1);
        let cancel = AtomicBool::new(false);
        let progress = BakeProgress::default();
        assert!(geometry.sun_receivers.get().is_none());
        assert!(geometry.auto_receivers.get().is_none());
        let _ = geometry.sun_receivers(0);
        assert!(geometry.sun_receivers.get().is_none());
        let pages = trace(&geometry, &key, &cancel, &progress, None).unwrap().sun;
        assert!(geometry.sun_receivers.get().is_some());
        assert!(geometry.auto_receivers.get().is_none());
        let shared_geometry = geometry.clone();
        assert!(std::ptr::eq(geometry.sun_receivers(1), shared_geometry.sun_receivers(1)));
        let _ = shared_geometry.sun_receivers(2);
        assert!(geometry.auto_receivers.get().is_some());
        assert!(std::ptr::eq(geometry.sun_receivers(2), shared_geometry.sun_receivers(2)));
        let realtime_key = Key {
            direction: static_trace_direction(false, [0.5, -0.5, 0.7]),
            bake_sun: false, sky: 2, sky_sizes: vec![[32, 32]],
            ..key.clone()
        };
        let sky_only = trace(&geometry, &realtime_key, &cancel, &progress, None).unwrap();
        assert!(sky_only.sun.is_empty(), "Realtime must not trace replacement sunlight");
        assert_eq!(sky_only.sky.len(), 1, "Realtime protection retains sky-openness receivers");
        assert_eq!(sky_only.sky[0].len(), 32 * 32);
        assert!(sky_only.sky[0].iter().any(|packed| *packed != 0));
        assert!(sky_only.vertex_sky.iter().all(|vertex| (vertex.packed >> 6) & 31 == 0),
            "sky-only receivers must not carry a stale directional sun trace");
        assert_eq!(pages[0][4 * 32 + 4], 0.0, "roof blocks the sun");
        assert_eq!(pages[0][4 * 32 + 24], 1.0, "open floor receives the sun");
        let cloudy_key = Key { cloud_coverage_steps: 20, ..key.clone() };
        let cloudy = trace(&geometry, &cloudy_key, &cancel, &progress, None).unwrap().sun;
        assert!(
            cloudy[0].iter().zip(&cloudy[0][32 * 32..]).all(|(flux, facing)| flux <= &(facing + 1e-6)),
            "angular visibility cannot exceed the unoccluded central cosine"
        );
        assert!(
            cloudy[0][4 * 32 + 12] > 0.0 && cloudy[0][4 * 32 + 12] < 1.0,
            "an overcast roof must produce a geometric penumbra near its edge"
        );
        // Exercise the actual sky trace/packing path, not just smoothing:
        // geometric re-flattening used to discard the selected receiver set.
        let mut sky_geometry = geometry.clone();
        let edge_normal = Vec3::new(0.5, 0.866_025_4, 0.0).normalize();
        let auto_normal = Vec3::new(-0.5, 0.866_025_4, 0.0).normalize();
        // Inject independent variants for this synthetic geometry only; do
        // not mutate the shared immutable caches of the original fixture.
        let mut edge_receivers = sky_geometry.sun_receivers(1).to_vec();
        for triangle in &mut edge_receivers {
            triangle.normals = [edge_normal.to_array(); 3];
        }
        sky_geometry.sun_receivers = Arc::new(OnceLock::from(edge_receivers));
        let mut auto_receivers = sky_geometry.sun_receivers(2).to_vec();
        for triangle in &mut auto_receivers {
            triangle.normals = [auto_normal.to_array(); 3];
        }
        sky_geometry.auto_receivers = Arc::new(OnceLock::from(auto_receivers));
        // A vertex-lit curved patch has its own authored smooth normals.
        let vertex_batch = &mut sky_geometry.batches[1];
        vertex_batch.rgb_gen = jka_assets::shader::RgbGen::Vertex;
        vertex_batch.modulate_lightmap = false;
        vertex_batch.texture_is_lightmap = false;
        vertex_batch.lightstyle_slot = 0;
        vertex_batch.additive_companions.clear();
        for vertex in &mut Arc::make_mut(&mut sky_geometry.vertices)[3..6] {
            vertex.normal = edge_normal.to_array();
        }
        let normal_bits = !2047u32; // Ignore the two independently traced visibility fields.
        for (mode, expected) in [(0, Vec3::Y), (1, edge_normal), (2, auto_normal)] {
            let sky_key = Key {
                sky: 2, sky_sizes: vec![[16, 16]], normals: mode, ..key.clone()
            };
            let output = trace(&sky_geometry, &sky_key, &cancel, &progress, None).unwrap();
            assert_eq!(
                output.sky[0][4 * 32 + 24] & normal_bits,
                pack_sky_normal(expected, 0.0, 0.0) & normal_bits,
                "sky luxels must retain receiver-normal mode {mode}"
            );
            let patch: Vec<_> = output.vertex_sky.iter()
                .filter(|sample| (3..6).contains(&sample.gpu_index)).collect();
            assert_eq!(patch.len(), 3);
            for sample in patch {
                assert_eq!(
                    sample.packed & normal_bits,
                    pack_sky_normal(edge_normal, 0.0, 0.0) & normal_bits,
                    "vertex-lit patches must retain authored shading normals"
                );
            }
        }
        let transport_key = Key { sky: 2, sky_sizes: vec![[16, 16]], sky_transport: true, ..key.clone() };
        let diagnostic = trace(&geometry, &transport_key, &cancel, &progress, None).unwrap();
        let transport = diagnostic.transport.as_ref().unwrap();
        let legacy_key = Key { sky_transport: false, ..transport_key.clone() };
        let legacy = trace(&geometry, &legacy_key, &cancel, &progress, None).unwrap();
        assert!(legacy.transport.is_none(), "protection OFF does not bake transport");
        assert_eq!(diagnostic.sun, legacy.sun, "diagnostics must not change celestial light");
        assert_eq!(diagnostic.sky, legacy.sky, "diagnostics must not change the existing sky blend");
        let moved_sun = Key { direction: [1.0, 0.0, 0.0], cloud_coverage_steps: 20, ..transport_key.clone() };
        assert!(transport.matches(&moved_sun), "transport is independent of live celestial lighting");
        assert!(!transport.matches(&Key { normals: 2, ..transport_key.clone() }));
        assert!(!transport.matches(&Key { models: !transport_key.models, ..transport_key.clone() }));
        let reused = trace(&geometry, &moved_sun, &cancel, &progress, Some(transport)).unwrap();
        assert!(Arc::ptr_eq(transport, reused.transport.as_ref().unwrap()));
        assert!(sky_transport::bake(&legacy_key, Some(transport), &[], None, None, &[],
            &|_, _| Some(0.0), &cancel, &progress, &[], None).is_none(), "OFF never reuses transport");
        assert!(
            pages[0][..32 * 32]
                .iter()
                .zip(&pages[0][32 * 32..])
                .all(|(incident, cosine)| incident <= &(cosine + 1e-6)),
            "chart padding must not add sunlight above its unoccluded cosine"
        );
        assert_eq!(
            pages[0][32 * 32 + 4 * 32 + 4],
            1.0,
            "unoccluded cosine survives shadowing"
        );
        let lamp = scene::DynamicLight {
            position: [10.0, 75.0, 10.0],
            color: [1.0, 0.0, 0.0],
            radius: 200.0,
            intensity: 1.0,
            shadow_power: 0.0,
            falloff: scene::DynamicLightFalloff::Smooth,
            surface_lighting: true,
            emitter_normal: [0.0; 3],
            emitter_two_sided: false,
            angle_attenuation: true,
            angle_scale: 0.0,
            extra_distance: 0.0,
            shader_promotion_mask: 1,
        };
        let mut local_key = key.clone();
        local_key.local_sizes = vec![[32, 32]];
        local_key.local_total_sizes = vec![[32, 32]];
        local_key.locals = vec![
            (0, lamp),
            (
                1,
                scene::DynamicLight {
                    position: [10.0, 25.0, 10.0],
                    ..lamp
                },
            ),
        ];
        let local = trace(&geometry, &local_key, &cancel, &progress, None).unwrap().local;
        let receiver = 4 * 32 + 4;
        assert_eq!(local[0][receiver], 0.0, "roof blocks the upper lamp");
        assert!(
            local[0][32 * 32 + receiver] > 0.0,
            "lower lamp reaches the receiver independently"
        );
        assert_eq!(local[0].len(),32*32*5);
        assert_eq!(local[0][32*32*2+receiver],local[0][32*32+receiver],"aggregate red irradiance is baked once");
        assert_eq!(local[0][32*32*3+receiver],0.0,"red lights add no green irradiance");
        floor.alpha_cutoff = -0.5;
        floor.animation = None;
        floor.tc_mods = vec![jka_assets::shader::TcMod::Scale(2.0, 2.0)];
        assert!(!moving_static_material(
            &floor,
            SunVisibilityMode::SkyPortals
        ));
        floor.tc_mods = vec![jka_assets::shader::TcMod::Scroll(1.0, 0.0)];
        assert!(
            moving_static_material(&floor, SunVisibilityMode::SkyPortals),
            "negative alphaFunc must stay live too"
        );
        cancel.store(true, Ordering::Relaxed);
        assert!(trace(&geometry, &key, &cancel, &progress, None).is_err());
    }
}
