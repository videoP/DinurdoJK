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
pub mod sky_transport;
use sky_transport::TransportBake;

#[path = "weather_light_sky.rs"]
pub mod weather_light_sky;

#[path = "direct_bake_cache.rs"]
pub mod direct_bake_cache;

#[path = "adaptive_sun.rs"]
pub mod adaptive_sun;

#[path = "local_photons.rs"]
pub mod local_photons;

#[path = "direct_gpu.rs"]
pub mod direct_gpu;

#[path = "sky_visibility_gpu.rs"]
pub mod sky_visibility_gpu;

#[path = "sun_penumbra.rs"]
pub mod sun_penumbra;

#[path = "buried_luxels.rs"]
pub mod buried_luxels;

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
    patch_groups: Vec<(std::ops::Range<u32>, u32)>,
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
    /// `buried_luxels` by what they depend on, for the next sun direction. The last few.
    buried: Arc<std::sync::Mutex<Vec<(u64, Arc<buried_luxels::Moves>)>>>,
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
        receivers: Arc<Vec<crate::renderer::StaticAoLightmapTriangle>>,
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

/// Source ranges come from PreparedPatchDraw, not from material names. Brush
/// faces and MD3 triangles cannot be mistaken for a reversed cloth patch.
pub(in crate::renderer) fn reversed_patch_groups(vertices: &[GpuVertex], mut ranges: Vec<std::ops::Range<u32>>) -> Vec<(std::ops::Range<u32>, u32)> {
    struct Patch { range: std::ops::Range<u32>, min: Vec3, max: Vec3, normal: Vec3 }
    ranges.sort_by_key(|r| (r.start, r.end));
    ranges.dedup();
    let mut patches: Vec<_> = ranges.into_iter().filter_map(|range| {
        let v = vertices.get(range.start as usize..range.end as usize)?;
        if v.is_empty() { return None; }
        let (mut min, mut max, mut normal) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY), Vec3::ZERO);
        for vertex in v {
            let p = Vec3::from_array(vertex.position);
            min = min.min(p); max = max.max(p);
            normal += Vec3::from_array(vertex.normal);
        }
        Some(Patch { range, min, max, normal: normal.normalize_or_zero() })
    }).collect();
    // Same-sheet bounds should agree even when the reversed tessellation is
    // different. A tighter pairing tolerance than the AO ray tolerance avoids
    // treating nearby independent curved geometry as a twin.
    const BOUNDS_TOLERANCE: f32 = 2.0;
    patches.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    // Require a reciprocal, unique match. If there are multiple possible
    // reverse sheets, leave all of them alone instead of guessing.
    let mut count = vec![0usize; patches.len()];
    let mut mate = vec![0usize; patches.len()];
    for i in 0..patches.len() {
        let a = &patches[i];
        for j in i + 1..patches.len() {
            let b = &patches[j];
            if b.min.x - a.min.x > BOUNDS_TOLERANCE { break; }
            if a.normal.dot(b.normal) >= -0.9
                || (a.min - b.min).abs().max_element() > BOUNDS_TOLERANCE
                || (a.max - b.max).abs().max_element() > BOUNDS_TOLERANCE { continue; }
            count[i] += 1; count[j] += 1;
            mate[i] = j; mate[j] = i;
        }
    }
    let mut result = Vec::new();
    for i in 0..patches.len() {
        let j = mate[i];
        if count[i] != 1 || j <= i || count[j] != 1 || mate[j] != i { continue; }
        // Odd/even tags identify the individual sides; group 0 is never
        // eligible. Even a sharply folded patch cannot ignore its own hits.
        let side = result.len() as u32 + 1;
        result.push((patches[i].range.clone(), side));
        result.push((patches[j].range.clone(), side + 1));
    }
    result.sort_by_key(|(range, _)| range.start);
    result
}

fn patch_group_at(groups: &[(std::ops::Range<u32>, u32)], vertex: u32) -> u32 {
    let end = groups.partition_point(|(range, _)| range.start <= vertex);
    if end == 0 { return 0; }
    let (range, group) = &groups[end - 1];
    if range.contains(&vertex) { *group } else { 0 }
}

pub(in crate::renderer) fn collect_relight_receivers(
    vertices: &[GpuVertex], batches: &[DrawBatch], groups: &[(std::ops::Range<u32>, u32)],
) -> Vec<crate::renderer::StaticAoLightmapTriangle> {
    let (mut receivers, first_vertices) = crate::renderer::static_ao::bake::collect_static_ao_lightmap_triangles_with_vertices(vertices, batches);
    for (triangle, first) in receivers.iter_mut().zip(first_vertices) {
        triangle.patch_group = patch_group_at(groups, first);
    }
    receivers
}

impl Geometry {
    pub(in crate::renderer) fn new(
        vertices: Arc<Vec<GpuVertex>>,
        batches: Vec<DrawBatch>,
        textures: Arc<Vec<TextureData>>,
        materials: &scene::MaterialDebugInfo,
        world_batch_count: usize,
        vertex_gpu_indices: Vec<u32>,
        patch_groups: Vec<(std::ops::Range<u32>, u32)>,
        // `collect_relight_receivers` of these vertices, batches and groups.
        receivers: Arc<Vec<crate::renderer::StaticAoLightmapTriangle>>,
    ) -> Self {
        debug_assert_eq!(vertices.len(), vertex_gpu_indices.len());
        if !patch_groups.is_empty() {
            rverbose!(2, "[SUN LIGHTMAP] isolated {} reverse-patch pair(s)", patch_groups.len() / 2);
        }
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
            patch_groups,
            world_batch_count,
            vertex_gpu_indices: Arc::new(vertex_gpu_indices),
            disk_cache: None,
            chart_prefetch: Arc::new(std::sync::Mutex::new(None)),
            buried: Arc::default(),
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
    let mut first: HashMap<(usize, [i64; 2], u32), usize> = HashMap::new();
    for (ti, triangle) in triangles.iter().enumerate() {
        for uv in triangle.uvs {
            // Opposite sides of matched patches never share an ownership
            // island, even if their UV boundaries meet. Tags are stable
            // across smoothing, gutter rasterization and chart prefetch.
            let key = (triangle.texture, uv.map(|v| (f64::from(v) * 262144.0).round() as i64), triangle.patch_group);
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

/// GPU vertex, its source vertex, shading normal and "physical" (fully relit) flag of every static
/// receiver without a lightmap that `key` lights.
fn vertex_sky_receivers(
    geometry: &Geometry, key: &Key, lamps_only: bool, excluded: &dyn Fn(&[[f32; 3]]) -> bool,
) -> Vec<(u32, (usize, Vec3, bool))> {
    let lightmap_lit_ranges: std::collections::BTreeSet<(u32, u32)> = geometry.batches.iter()
        .flat_map(|batch| std::iter::once(batch).chain(batch.additive_companions.iter()))
        .filter(|batch| batch.modulate_lightmap || batch.texture_is_lightmap || batch.lightstyle_slot != 0)
        .map(|batch| (batch.vertices.start, batch.vertices.end))
        .collect();
    let mut positions = std::collections::BTreeMap::<usize, (Vec3, bool)>::new();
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
        // Physical cached RGB is limited to genuine static vertex-only opaque/masked
        // receivers. Inline movers and legacy additive sky stages retain their old path.
        // A sky-only key with no directional bake is Realtime; its
        // genuine static vertex receivers also need independent diffuse RGB.
        let physical = (key.cached_texel != 0 || lamps_only || (key.sky == 2 && !key.bake_sun))
            && batch_index < geometry.world_batch_count
            && batch.vertex_lit && batch.lightmap.is_none()
            && matches!(batch.rgb_gen, jka_assets::shader::RgbGen::Vertex | jka_assets::shader::RgbGen::ExactVertex)
            && batch.pipeline.blend == scene::BlendMode::Opaque
            && matches!(batch.pipeline.class, DrawClass::Opaque | DrawClass::Mask);
        if !physical && key.sky != 2 { continue; }
        for (tri_index, triangle) in geometry.vertices
            [batch.vertices.start as usize..batch.vertices.end as usize]
            .chunks_exact(3).enumerate()
        {
            let p = [
                Vec3::from_array(triangle[0].position),
                Vec3::from_array(triangle[1].position),
                Vec3::from_array(triangle[2].position),
            ];
            if excluded(&[p[0].to_array(), p[1].to_array(), p[2].to_array()]) { continue; }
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
                positions.entry(index).and_modify(|entry| entry.1 |= physical).or_insert((shading, physical));
            }
        }
    }
    // The upload interns identical vertices. Trace each actual GPU receiver once.
    let mut unique = std::collections::BTreeMap::new();
    for (source_index, (normal, physical)) in positions {
        let gpu_index = geometry.vertex_gpu_indices[source_index];
        if gpu_index == u32::MAX { continue; }
        unique.entry(gpu_index).and_modify(|entry: &mut (usize, Vec3, bool)| {
            if physical && !entry.2 { *entry = (source_index, normal, physical); }
        }).or_insert((source_index, normal, physical));
    }
    unique.into_iter().collect()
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
    run: u64, // session-only cold benchmark/rebuild generation; never a disk filename
    cached_texel: u32,
    /// Lamp density in units per texel (0 = authored lightmap pages, no fine tiles).
    /// Equals `cached_texel` in Baked; Live densifies its lamps only.
    local_texel: u32,
    direction: [f32; 3],
    cloud_coverage_steps: u8,
    /// Quantized hundredths of a degree; 0 preserves legacy directional/cloud bake.
    angular_diameter_cdeg: u16,
    visibility: SunVisibilityMode,
    models: bool,
    tinted: bool,
    sizes: Vec<[u32; 2]>,
    bake_sun: bool,
    /// The baked sun is the map's authored sun (disk retention only: the
    /// authored entry and the latest other direction are kept per map).
    sun_authored: bool,
    aa: u8,
    /// r_bakedSunNormals receiver set, r_bakedSunTerminator origins, and the
    /// r_lightmapSignal 7/8 debug layers (replace flux/cosine with IDs).
    normals: u8,
    terminator: bool,
    debug_layers: u8,
    /// Baked sky world illumination: 0 off, 1 smoothed normals, 2 normals and
    /// sky visibility traced at the original lightmap resolution (`sky_sizes`).
    sky: u8,
    sky_method: u8,
    sky_sizes: Vec<[u32; 2]>,
    /// Diagnostic transport is gated by authored-room protection (Blue Water).
    sky_transport: bool,
    local_sources: u32,
    local_strengths: [u8; 4],
    /// r_glowLightEstimate mode and, in mode 3, the fit generation.
    local_estimate: (u8, u32),
    local_method: u8,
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
    cache && debug_mode == 0
        && (csm || (sun_override && relighting_mode == 1))
        && !(sun_override && relighting_mode >= 2)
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
    /// RGB fixture irradiance and direct sun flux (negative W = legacy sky-only receiver).
    pub lamp_flux: [f32; 4],
}

struct BakeOutput {
    sun: Vec<Vec<f32>>,
    adaptive_sun: Vec<Vec<u32>>,
    adaptive_local: Vec<Vec<u32>>,
    local: Vec<Vec<f32>>,
    /// Per page: the RGB lamp sum at `Key::local_total_sizes`, one RGB9E5 word per texel.
    local_totals: Vec<Vec<u32>>,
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
    done: Arc<AtomicU32>,
    parallel: AtomicBool,
    parallel_sky_done: Arc<AtomicU32>,
    parallel_local_done: Arc<AtomicU32>,
    // Zero outside a lamp bake. Otherwise one plus the completed fraction in
    // thousandths, so the HUD can report this stage independently of its weight.
    local_work: AtomicU32,
}
impl BakeProgress {
    fn combined_done(&self) -> u32 {
        self.done.load(Ordering::Relaxed)
            .saturating_add(self.parallel_sky_done.load(Ordering::Relaxed).saturating_sub(785).min(100))
            .saturating_add(self.parallel_local_done.load(Ordering::Relaxed).saturating_sub(915).min(35)).min(950)
    }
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
    pub(super) adaptive_local: Vec<Arc<[u32]>>,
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
    /// Sky share of the lightmap for the snow/sand Weather light; independent of every bake above.
    pub(in crate::renderer) weather_light: weather_light_sky::WeatherLightSky,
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

/// Mode 3 full RGB layers are consumed immediately, not stored as dense
/// per-light textures. Only nonzero samples and their one-step chart gutters
/// can affect the sum. Return all written indices for scratch restoration.
/// Match fill_chart_border_owned's original (immutable)
/// neighbor rule, including zero-valued valid neighbors in the denominator.
fn local_sparse_gutters(values:&mut [f32],size:[u32;2],owners:&[u32],mut touched:Vec<usize>)->Vec<usize> {
    touched.sort_unstable();touched.dedup();
    let [w,h]=size.map(|v|v as usize);
    let neighbors=|i:usize| {
        let x=i%w;let y=i/w;
        [if x>0 {Some(i-1)}else{None},if x+1<w {Some(i+1)}else{None},
         if y>0 {Some(i-w)}else{None},if y+1<h {Some(i+w)}else{None}]
    };
    let mut gaps=Vec::new();
    for &i in touched.iter().filter(|&&i|values[i]>0.0) {for j in neighbors(i).into_iter().flatten() {
        if values[j]<0.0 {gaps.push(j);}
    }}
    gaps.sort_unstable();gaps.dedup();
    let updates:Vec<_>=gaps.into_iter().filter_map(|i| {
        let owner=owners.get(i).copied().unwrap_or(0);let mut sum=0.0;let mut count=0;
        for j in neighbors(i).into_iter().flatten() {
            if values[j]>=0.0 && (owner==0 || owners.get(j)==Some(&owner)) {sum+=values[j];count+=1;}
        }
        (count>0 && sum>0.0).then(||(i,sum/count as f32))
    }).collect();
    let original_touched=touched.len();
    for (i,v) in updates {
        values[i]=v;
        if touched[..original_touched].binary_search(&i).is_err(){touched.push(i);}
    }
    touched
}

#[cfg(test)]
#[test]
fn sparse_local_gutters_match_dense_rgb_accumulation() {
    let size=[5,3];
    let owners=[1,1,1,2,2, 1,1,1,2,2, 1,1,1,2,0];
    let input=[0.0,1.0,-1.0,0.0,2.0, -1.0,0.0,-1.0,-1.0,0.0, 3.0,-1.0,-1.0,4.0,-1.0];
    let mut dense=input.to_vec();fill_chart_border_owned(&mut dense,size,&owners);
    let mut sparse=input.to_vec();
    let affected=local_sparse_gutters(&mut sparse,size,&owners,vec![1,4,10,13,1]);
    let mut sum=vec![0.0;input.len()];
    for i in affected {if sparse[i]>0.0 {sum[i]+=sparse[i];}}
    assert_eq!(sum,dense);
    for (a,b) in sparse.iter().zip(dense) {assert_eq!(a.max(0.0),b);}
}

#[cfg(test)]
#[test]
fn sparse_local_scratch_resets_centers_and_gutters() {
    let size=[4,2];let owners=[1;8];
    let template=[0.0,-1.0,0.0,-1.0,0.0,-1.0,0.0,-1.0];
    let mut layer=template.to_vec();
    for (i,value) in [(0,2.0),(2,1.0),(4,0.0)] {layer[i]=value;}
    let written=local_sparse_gutters(&mut layer,size,&owners,vec![0,2,4,1]);
    // A gutter can also be in the incoming touched list. No double count.
    assert_eq!(written.iter().filter(|&&i|i==1).count(),1);
    assert!(layer[1]>0.0);
    for i in written {layer[i]=template[i];}
    assert_eq!(layer,template);
}

fn fill_chart_border(values: &mut [f32], size: [u32; 2]) {
    let original = values.to_vec();
    for (i, value) in values.iter_mut().enumerate().filter(|(_, v)| **v < 0.0) {
        let x = i % size[0] as usize;
        let y = i / size[0] as usize;
        let mut sum = 0.0;
        let mut count = 0;
        // The corner of a bilinear footprint may only touch its chart diagonally.
        for ring in [[(-1, 0), (1, 0), (0, -1), (0, 1)], [(-1, -1), (1, -1), (-1, 1), (1, 1)]] {
            if count > 0 { break; }
            for (dx, dy) in ring {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && nx < size[0] as i32 && ny < size[1] as i32 {
                    let v = original[ny as usize * size[0] as usize + nx as usize];
                    if v >= 0.0 {
                        sum += v;
                        count += 1;
                    }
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
        if t.owner != central.owner || t.texture != central.texture || t.patch_group != central.patch_group { continue; }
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
        Some(StaticAoTexelSample { patch_group: t.patch_group, position: position.to_array(), normal: normal.to_array() })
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
    if a_id.owner != b_id.owner || a_id.patch_group != b_id.patch_group { return false; }
    let (Some(pa), Some(pb)) = (samples[a], samples[b]) else { return false; };
    let na = Vec3::from_array(pa.normal);
    let nb = Vec3::from_array(pb.normal);
    let delta = Vec3::from_array(pa.position) - Vec3::from_array(pb.position);
    na.dot(nb) > 0.975 && na.dot(delta).abs() < 0.75
}

fn direct_edge_indices(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], samples: &[Option<StaticAoTexelSample>],
    size: [u32; 2], adaptive: bool, threshold: f32, indices: impl Iterator<Item=usize>,
    visibility: impl Fn(usize, bool) -> Option<f32>,
) -> Vec<usize> {
    let w = size[0] as usize; let h = size[1] as usize;
    let mut out = Vec::new();
    for i in indices {
        if samples[i].is_none() || ids[i] == usize::MAX { continue; }
        let Some(v) = visibility(i, false) else { continue; };
        let x = i%w; let y = i/w;
        let offsets=[(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)];
        for &(dx,dy) in &offsets[..if adaptive {8} else {4}] {
            let nx=x as i32+dx; let ny=y as i32+dy;
            if nx<0 || ny<0 || nx>=w as i32 || ny>=h as i32 { continue; }
            let ni=ny as usize*w+nx as usize;
            let same_owner=adaptive && samples[ni].is_some() && receivers.get(ids[i]).zip(receivers.get(ids[ni]))
                .is_some_and(|(a,b)| a.owner==b.owner && a.texture==b.texture && a.patch_group==b.patch_group);
            if !same_owner && !continuous_neighbors(receivers,ids,samples,i,ni) { continue; }
            if visibility(ni, true).is_some_and(|other| (v-other).abs()>threshold) {
                out.push(i); break;
            }
        }
    }
    out
}

fn sun_edge_indices(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize], samples: &[Option<StaticAoTexelSample>],
    flux: &[f32], size: [u32; 2], toward: Vec3, adaptive: bool,
) -> Vec<usize> {
    direct_edge_indices(receivers,ids,samples,size,adaptive,0.125,0..samples.len(),|i,neighbor| {
        let facing=Vec3::from_array(samples[i]?.normal).dot(toward).max(0.0);
        (if neighbor {facing>0.03} else {facing>=0.03}).then(|| (flux[i]/facing).clamp(0.0,1.0))
    })
}

/// Prepare the same smoothed receiver normals and optional curved origins as
/// the directional baker, but keep the chart IDs required by the lamp sum.
/// Gutter-only samples retain the rasterizer's exact nearest-chart position.
fn local_receiver_ids(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], page: usize, size: [u32;2],
    samples: &mut [Option<StaticAoTexelSample>], owners: &[u32], terminator: bool,
) -> Vec<usize> {
    let mut ids=receiver_triangles(receivers,page,size,samples);
    let [w,h]=size;
    for (i,sample) in samples.iter_mut().enumerate() {
        let Some(sample)=sample else {continue;};
        let Some(t)=receivers.get(ids[i]) else {continue;};
        if t.owner!=owners[i] || t.patch_group!=sample.patch_group {ids[i]=usize::MAX; continue;}
        if terminator {
            let uv=[((i%w as usize) as f32+0.5)/w as f32,((i/w as usize) as f32+0.5)/h as f32];
            if let Some(b)=lightmap_barycentric(t,uv) {sample.position=terminator_origin(t,b).to_array();}
        }
    }
    ids
}

/// Map-space receiver buckets built once per atlas resolution. The emitter
/// queries the buckets intersecting its exact influence envelope. Visibility
/// still uses the reference BVH (including alpha and receiver self rejection).
struct LocalReceiverIndex {
    buckets: Vec<(Vec3, Vec3, Vec<usize>)>,
    zero_layer: Vec<f32>,
}
impl LocalReceiverIndex {
    fn new(samples: &[Option<StaticAoTexelSample>]) -> Self {
        let mut cells=HashMap::<[i32;3],(Vec3,Vec3,Vec<usize>)>::new();
        let mut zero_layer=vec![-1.0;samples.len()];
        for (i,sample) in samples.iter().enumerate() {
            let Some(sample)=sample else {continue;};
            let p=Vec3::from_array(sample.position);
            let key=(p/128.0).floor().as_ivec3().to_array();
            let cell=cells.entry(key).or_insert_with(|| (p,p,Vec::new()));
            cell.0=cell.0.min(p); cell.1=cell.1.max(p); cell.2.push(i);
            zero_layer[i]=0.0;
        }
        Self {buckets:cells.into_values().collect(),zero_layer}
    }
    fn has_candidates(&self,lo:Vec3,hi:Vec3,samples:&[Option<StaticAoTexelSample>])->bool {
        self.buckets.iter().any(|(a,b,ids)| {
            if a.x>hi.x || a.y>hi.y || a.z>hi.z || b.x<lo.x || b.y<lo.y || b.z<lo.z {return false;}
            ids.iter().any(|&i| {let p=Vec3::from_array(samples[i].unwrap().position);p.x>=lo.x && p.y>=lo.y && p.z>=lo.z && p.x<=hi.x && p.y<=hi.y && p.z<=hi.z})
        })
    }
    fn candidates(&self,lo:Vec3,hi:Vec3,samples:&[Option<StaticAoTexelSample>])->Vec<usize> {
        let mut indices=Vec::new();
        for (a,b,ids) in &self.buckets {
            if (a.x>hi.x || a.y>hi.y || a.z>hi.z) || (b.x<lo.x || b.y<lo.y || b.z<lo.z) {continue;}
            for &i in ids {
                let p=Vec3::from_array(samples[i].unwrap().position);
                if p.x>=lo.x && p.y>=lo.y && p.z>=lo.z && p.x<=hi.x && p.y<=hi.y && p.z<=hi.z {indices.push(i);}
            }
        }
        indices.sort_unstable();
        indices
    }
}

// A bounded center-pilot group. Refinement and RGB accumulation still run in
// original fixture order, because they share a page-wide fine-detail budget.
// Never retain several dense fixture layers or build a map-wide pair list.
type PathPilot = (Vec<usize>, Option<Vec<(f32,f32)>>);
fn path_pilot_group(key:&Key,gpu:&direct_gpu::GpuTrace,start:usize,index:&LocalReceiverIndex,
    samples:&[Option<StaticAoTexelSample>],bounds:&[(Vec3,Vec3)],cancel:&AtomicBool,
    fallback:&(impl Fn(StaticAoTexelSample,Vec3)->f32+Sync)) -> std::collections::VecDeque<PathPilot> {
    let mut candidates=Vec::new();let mut points=Vec::new();let mut total=0;
    for li in start..key.locals.len().min(start+direct_gpu::PATH_MAX_SOURCES) {
        if cancel.load(Ordering::Relaxed)||gpu.failed.load(Ordering::Relaxed){break;}
        let ids=index.candidates(bounds[li].0,bounds[li].1,samples);
        // Large fixtures already fill batches on their own. Leave them on the
        // streaming path rather than growing the pilot scratch allocation.
        if total+ids.len()>direct_gpu::PATH_RECEIVER_BATCH {
            if candidates.is_empty(){return std::collections::VecDeque::from([(ids,None)]);}
            break;
        }
        total+=ids.len();
        points.push(ids.iter().map(|&i|samples[i].unwrap()).collect::<Vec<_>>());
        candidates.push(ids);
    }
    if candidates.is_empty(){return std::collections::VecDeque::new();}
    let jobs:Vec<_>=points.iter().enumerate().map(|(i,points)| {
        let li=start+i;
        (&key.locals[li].1,key.local_shapes.get(li).and_then(Option::as_ref),points.as_slice())
    }).collect();
    let values=direct_gpu::path_fixture_group(gpu,&jobs,key.aa,cancel,fallback);
    candidates.into_iter().zip(values.into_iter().map(Some)).collect()
}

// Dense random-access arrays are needed for chart-neighbor tests, but a
// full-resolution mode-3 fixture only writes its candidates and guard cells.
// Reuse them per page rather than initialize 12 bytes/luxel for every fixture.
struct LocalPathScratch {
    traced: Vec<(f32,f32)>,
    layer: Vec<f32>,
}
impl LocalPathScratch {
    fn new(index:&LocalReceiverIndex)->Self {
        Self{traced:vec![(0.0,0.0);index.zero_layer.len()],layer:index.zero_layer.clone()}
    }
}

/// Deterministic centered integration points; shared by CPU evaluation and
/// GPU receiver prefetch so cache keys use identical floating-point offsets.
fn aa_offset(index:usize, grid:usize) -> f32 {
    (index as f32 + 0.5) / grid as f32 - 0.5
}

/// Bake one fixture at one resolution. Irradiance (including emitter shape,
/// falloff and normal response) is distinct from visibility. Only a bounded,
/// contribution-ranked set of cells is allowed to generate retained detail.
fn bake_local_layer(
    receivers: &[crate::renderer::StaticAoLightmapTriangle], ids: &[usize],
    samples: &[Option<StaticAoTexelSample>], index:&LocalReceiverIndex, size: [u32;2], aa: u8, terminator: bool,
    cancel: &AtomicBool, retain_fine: bool, path_mode:bool, existing:&adaptive_sun::RgbFine, fine_cap:usize, new_cell_cap:usize,
    bounds:(Vec3,Vec3), color:[f32;3], budget:&mut adaptive_sun::LocalFineBudget, fixture: impl Fn(StaticAoTexelSample) -> (f32,f32) + Sync,
    batch: Option<&(dyn Fn(&[StaticAoTexelSample])->Vec<(f32,f32)>+Sync)>,
    prefetched:Option<PathPilot>, mut scratch:Option<&mut LocalPathScratch>, report: impl Fn(u32) + Sync,
) -> (Vec<f32>,Vec<(usize,[f32;64])>,Vec<usize>) {
    let (mut candidates,prefetched_values)=prefetched.unwrap_or_else(||(index.candidates(bounds.0,bounds.1,samples),None));
    let count=candidates.len();
    let evaluated=if let Some(values)=prefetched_values {vec![values]} else {
    let pilot_done=AtomicU32::new(0);
    let evaluated:Vec<_>=candidates.par_chunks(if batch.is_some(){131072}else{256}).map(|chunk| {
        let values:Vec<_>=if let Some(batch)=batch {let points:Vec<_>=chunk.iter().map(|&i|samples[i].unwrap()).collect();batch(&points)} else {chunk.iter().map(|&i| {
            if cancel.load(Ordering::Relaxed) {return (0.0,0.0);}
            samples[i].map_or((0.0,0.0),&fixture)
        }).collect()};
        let done=pilot_done.fetch_add(chunk.len() as u32,Ordering::Relaxed)+chunk.len() as u32;
        report((40*u64::from(done)/count.max(1) as u64) as u32);
        values
    }).collect();
    evaluated
    };
    let (mut traced,mut layer)=if let Some(s)=scratch.as_deref_mut() {
        (std::mem::take(&mut s.traced),std::mem::take(&mut s.layer))
    } else {(vec![(0.0f32,0.0f32);samples.len()],index.zero_layer.clone())};
    for (&i,value) in candidates.iter().zip(evaluated.into_iter().flatten()) {traced[i]=value;layer[i]=value.1;}
    report(40);
    if aa==0 || cancel.load(Ordering::Relaxed) {
        if let Some(s)=scratch.as_deref_mut() {
            for &i in &candidates {traced[i]=(0.0,0.0);}
            s.traced=traced;
        }
        report(100);return (layer,Vec::new(),if path_mode {candidates}else{Vec::new()});
    }
    let visibility=|i:usize| {
        let (incident,lit)=traced[i];
        (incident>1e-8).then(|| (lit/incident).clamp(0.0,1.0))
    };
    let edges=direct_edge_indices(receivers,ids,samples,size,aa>=2,0.0625,candidates.iter().copied(),|i,_| visibility(i));
    let mut edge_priority=HashMap::<usize,f32>::new();
    if path_mode && retain_fine {
        let [w,h]=size.map(|v|v as usize);
        let color_max=color.into_iter().fold(0.0f32,f32::max);
        for &i in &edges {
            let Some(v)=visibility(i) else {continue;};
            let x=i%w;let y=i/w;let mut error=0.0f32;
            for yy in y.saturating_sub(1)..=(y+1).min(h-1) {for xx in x.saturating_sub(1)..=(x+1).min(w-1) {
                let j=yy*w+xx;
                let same=receivers.get(ids[i]).zip(receivers.get(ids[j])).is_some_and(|(a,b)|a.owner==b.owner && a.texture==b.texture && a.patch_group==b.patch_group);
                if !same && !continuous_neighbors(receivers,ids,samples,i,j) {continue;}
                if let Some(other)=visibility(j) {error=error.max((v-other).abs()*traced[i].0.max(traced[j].0)*color_max);}
            }}
            // Preserve the supporting guard cells around the actual edge.
            for yy in y.saturating_sub(1)..=(y+1).min(h-1) {for xx in x.saturating_sub(1)..=(x+1).min(w-1) {
                let e=edge_priority.entry(yy*w+xx).or_default();*e=(*e).max(error);
            }}
        }
    }
    let mut work=if retain_fine {adaptive_sun_work(receivers,ids,size,&edges)} else {edges.into_iter().map(|i|(i,None)).collect()};
    // Rank by possible RGB correction, including neighboring edge seeds for
    // the guard band. Reuse existing RGB slots without consuming new budget.
    let [w,h]=size.map(|v|v as usize);
    let color_max=color.into_iter().fold(0.0f32,f32::max);
    let score=|i:usize| {
        let x=i%w;let y=i/w;
        let mut v=0.0f32;
        for ny in y.saturating_sub(1)..=(y+1).min(h-1) {for nx in x.saturating_sub(1)..=(x+1).min(w-1) {
            v=v.max(traced[ny*w+nx].0);
        }}
        v*color_max
    };
    if retain_fine {
        // Sorting cached scores rather than recalculating in every comparison.
        let mut ranked:Vec<_>=work.into_iter().map(|(i,r)|(i,r,if path_mode {edge_priority.get(&i).copied().unwrap_or(0.0)}else{score(i)})).collect();
        ranked.sort_unstable_by(|a,b|b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        // Avoid letting the first large fixture claim all RGB detail before
        // later strip/area emitters are evaluated. Existing cells are free.
        let mut remaining=fine_cap.saturating_sub(existing.len()).min(new_cell_cap);
        work=ranked.into_iter().map(|(i,r,_)| {
            if r.is_some() && !existing.contains_key(&i) {
                if remaining==0 || !budget.admit(i) {return (i,None);}
                remaining-=1;
            }
            (i,r)
        }).collect();
    }
    let detailed=work.iter().filter(|(_,r)|r.is_some()).count();
    let resolved_grid = super::cached_world_layout::resolved_aa_grid(aa);
    let work_len=work.len();
    let refine_done=AtomicU32::new(0);
    // Bound each dense AA batch to at most 32768 receiver sub-samples;
    // keep the old paths' chunk policy and GPU batch behavior unchanged.
    let chunk_size = if let Some(grid) = resolved_grid {
        if batch.is_some() { 32768 / (grid * grid) } else { 32 }
    } else if path_mode && batch.is_some(){8192}else if batch.is_some(){2048}else{32};
    let updates: Vec<_>=work.par_chunks(chunk_size).map(|chunk| {
        let mut cached=HashMap::<(usize,u32,u32),(f32,f32)>::new();
        if let Some(batch)=batch {
            let phases = if resolved_grid.is_some() {1} else {2};
            for phase in 0..phases {
                let mut points=Vec::new();let mut keys=Vec::new();
                for &(i,reference) in chunk {
                    if resolved_grid.is_some() && cancel.load(Ordering::Relaxed) {break;}
                    let mut sample=|dx:f32,dy:f32,reference:usize| {
                        let k=(i,dx.to_bits(),dy.to_bits());
                        if let Some(&v)=cached.get(&k){return v.1;}
                        if let Some(hit)=subluxel_receiver_owned(receivers,ids,size,i,dx,dy,terminator,reference,true) {
                            points.push(hit);keys.push(k);
                        }
                        traced[i].1.max(0.0)
                    };
                    if let Some(reference)=reference {
                        if phase==0 {for y in 0..4 {for x in 0..4 {sample((x as f32+0.5)*0.25-0.5,(y as f32+0.5)*0.25-0.5,reference);}}}
                        else {crate::renderer::static_ao::adaptive_density::refine_edge((score(i)/color_max.max(1e-8)*0.015625).max(1e-8),0.015625,|[dx,dy]|[sample(dx,dy,reference)],|_,_|{});}
                    } else if phase==0 && aa>=2 && visibility(i).is_some() {
                        let grid = resolved_grid.unwrap_or(2);
                        for y in 0..grid { for x in 0..grid {
                            sample(aa_offset(x,grid),aa_offset(y,grid),ids[i]);
                        }}
                    }
                }
                for (k,v) in keys.into_iter().zip(batch(&points)){cached.insert(k,v);}
            }
        }
        let eval=|i:usize,dx:f32,dy:f32,hit:StaticAoTexelSample| cached.get(&(i,dx.to_bits(),dy.to_bits())).copied().unwrap_or_else(||fixture(hit));
        let values:Vec<_>=chunk.iter().filter_map(|&(i,reference)| {
            if cancel.load(Ordering::Relaxed) {return None;}
            if let Some(reference)=reference {
                let mut fine=[0.0f32;64];
                let fallback=traced[i].1.max(0.0);
                // Refine the actual received energy, not just the scalar
                // visibility; resolved RGB thus preserves color and falloff.
                let (average,_)=crate::renderer::static_ao::adaptive_density::refine_edge(
                    (score(i)/color_max.max(1e-8)*0.015625).max(1e-8),0.015625,
                    |[dx,dy]| {
                        let value=if cancel.load(Ordering::Relaxed) {fallback} else {
                            subluxel_receiver_owned(receivers,ids,size,i,dx,dy,terminator,reference,true)
                                .map_or(fallback,|hit|eval(i,dx,dy,hit).1.max(0.0))
                        };
                        [value]
                    },|cell,[value]| {
                        for y in cell.y0..cell.y1 {for x in cell.x0..cell.x1 {fine[(y*8+x) as usize]=value;}}
                    });
                return Some((i,average[0],Some(Box::new(fine))));
            }
            let center=visibility(i)?;
            let incident=traced[i].0;
            if let Some(grid)=resolved_grid {
                // The dense lightmap owns the complete answer. Integrate actual
                // fixture energy (visibility, distance, cosine and falloff)
                // on the final texel footprint rather than emitting an RGB tile.
                let fallback=traced[i].1.max(0.0);
                let mut sum=0.0;
                for y in 0..grid { for x in 0..grid {
                    if cancel.load(Ordering::Relaxed) {return None;}
                    let dx=aa_offset(x,grid); let dy=aa_offset(y,grid);
                    sum+=subluxel_receiver_owned(receivers,ids,size,i,dx,dy,terminator,ids[i],true)
                        .map_or(fallback,|hit|eval(i,dx,dy,hit).1.max(0.0));
                }}
                return Some((i,sum/(grid*grid) as f32,None));
            }
            let value=if aa==1 {
                let [w,h]=size.map(|s|s as usize);
                let x=(i%w) as i32; let y=(i/w) as i32;
                let mut sum=0.0; let mut weights=0.0;
                for dy in -1i32..=1 {for dx in -1i32..=1 {
                    let nx=x+dx; let ny=y+dy;
                    if nx<0 || ny<0 || nx>=w as i32 || ny>=h as i32 {continue;}
                    let j=ny as usize*w+nx as usize;
                    if !continuous_neighbors(receivers,ids,samples,i,j) {continue;}
                    if let Some(v)=visibility(j) {
                        let weight=(if dx==0 {2.0} else {1.0})*(if dy==0 {2.0} else {1.0});
                        sum+=v*weight; weights+=weight;
                    }
                }}
                if weights>0.0 {sum/weights} else {center}
            } else {
                // Non-admitted fine cells still receive AA, but do not spend
                // 16-80 samples on detail that cannot be kept.
                let mut sum=0.0;
                for dy in [-0.25,0.25] {for dx in [-0.25,0.25] {
                    let v=if cancel.load(Ordering::Relaxed) {center} else {
                        subluxel_receiver_owned(receivers,ids,size,i,dx,dy,terminator,ids[i],true).map_or(center,|hit| {
                            let (inc,lit)=eval(i,dx,dy,hit);
                            if inc>1e-8 {(lit/inc).clamp(0.0,1.0)} else {center}
                        })
                    };
                    sum+=v;
                }}
                sum*0.25
            };
            Some((i,incident*value.clamp(0.0,1.0),None))
        }).collect();
        let done=refine_done.fetch_add(chunk.len() as u32,Ordering::Relaxed)+chunk.len() as u32;
        report(40+(55*u64::from(done)/work_len.max(1) as u64) as u32);
        values
    }).collect();
    if let Some(s)=scratch.as_deref_mut() {
        // All reads of traced have ended; only center candidates wrote it.
        for &i in &candidates {traced[i]=(0.0,0.0);}
        s.traced=traced;
    }
    let mut fine=Vec::with_capacity(detailed);
    for (i,value,detail) in updates.into_iter().flatten() {layer[i]=value;if path_mode {candidates.push(i);}if let Some(v)=detail {fine.push((i,*v));}}
    if count>10000 || detailed>1000 {
        rverbose!(2, "[WorldLighting] local receiver work: {count}/{} centers, {work_len} edge/guard cells, {detailed} admitted detail cells",samples.len());
    }
    report(95);
    (layer,fine,if path_mode {candidates}else{Vec::new()})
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
        let same=|id:usize| receivers.get(id).is_some_and(|t| t.owner==owner.owner && t.texture==owner.texture && t.patch_group==owner.patch_group);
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
    a.run == b.run && a.locals == b.locals && a.local_shapes == b.local_shapes && a.local_sizes == b.local_sizes && a.local_total_sizes == b.local_total_sizes
        && a.visibility == b.visibility && a.models == b.models && a.tinted == b.tinted
        && a.lamp_shape_hash == b.lamp_shape_hash && a.local_method == b.local_method
        && a.aa == b.aa && a.normals == b.normals && a.terminator == b.terminator
        && adaptive_sun::enabled(a.local_texel,a.aa,a.debug_layers)==adaptive_sun::enabled(b.local_texel,b.aa,b.debug_layers)
}

/// Inputs of the packed sky normal + openness pages (`BakeOutput::sky`).
/// Their direct-visibility bits are always 0; vertex sky (which does read
/// the sun) is not covered and is always rebuilt.
fn same_sky_inputs(a: &Key, b: &Key) -> bool {
    a.run == b.run && (a.cached_texel != 0) == (b.cached_texel != 0)
        && a.sky == b.sky && a.sky_method == b.sky_method && a.sizes == b.sizes && a.sky_sizes == b.sky_sizes && a.normals == b.normals
        && a.visibility == b.visibility && a.models == b.models && a.tinted == b.tinted
}

fn trace(geometry: &Geometry, key: &Key, cancel: &AtomicBool, progress: &BakeProgress,
    cached_transport: Option<&Arc<TransportBake>>) -> Result<BakeOutput, String> {
    trace_reusing(geometry, key, cancel, progress, cached_transport, Reuse::default(), None)
}

struct SunTraceCasters {
    triangles: Vec<StaticAoRenderTriangle>,
    filters: Vec<Option<(usize, [GpuVertex; 3], bool)>>,
    bounce_normals: Vec<Vec3>,
    facing: Vec<[f32; 3]>,
    /// The visible side of one-sided surfaces, zero for the others (`buried_luxels`).
    outward: Vec<[f32; 3]>,
    patch_groups: Vec<u32>,
    sky: Vec<StaticAoRenderTriangle>,
}

fn collect_sun_trace_casters(geometry: &Geometry, key: &Key) -> Result<SunTraceCasters, String> {
    let mut triangles = Vec::new();
    let mut filters = Vec::new();
    let mut bounce_normals = Vec::new();
    let mut facing = Vec::new();
    let mut outward = Vec::new();
    let mut patch_groups = Vec::new();
    let mut sky = Vec::new();
    // World only, like q3map2: inline *N batches are here to receive light. Their
    // compiled pose is often not where they rest (a START_OPEN lift), and the live
    // shadow maps draw them where they are.
    for (index, batch) in geometry.batches.iter().enumerate().take(geometry.world_batch_count) {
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
        for (tri_index, triangle) in geometry.vertices
            [batch.vertices.start as usize..batch.vertices.end as usize]
            .chunks_exact(3).enumerate()
        {
            let v = [triangle[0], triangle[1], triangle[2]];
            let triangle = StaticAoRenderTriangle {
                positions: v.map(|v| v.position),
            };
            if is_sky {
                sky.push(triangle);
            } else {
                triangles.push(triangle);
                let patch = patch_group_at(&geometry.patch_groups, batch.vertices.start + tri_index as u32 * 3);
                patch_groups.push(patch);
                let p = v.map(|v| Vec3::from_array(v.position));
                let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let authored = v.iter().fold(Vec3::ZERO, |n, v| n + Vec3::from_array(v.normal));
                let dot = n.dot(authored);
                if dot < 0.0 { n = -n; }
                let known = dot.abs() >= 1.0e-3;
                if key.sky_transport { bounce_normals.push(n); }
                facing.push(if patch != 0 && known { n } else { Vec3::ZERO }.to_array());
                let one_sided = patch == 0 && known && !masked && !translucent
                    && batch.pipeline.cull != crate::materials::CullMode::None;
                outward.push(if one_sided { n } else { Vec3::ZERO }.to_array());
                filters.push((masked || translucent).then_some((index, v, translucent)));
            }
        }
    }
    Ok(SunTraceCasters { triangles, filters, bounce_normals, facing, outward, patch_groups, sky })
}

/// White-sky transport surface test: None = cutout, Some(t) = hit with transmission t.
fn alpha_transmission(
    geometry: &Geometry, filters: &[Option<(usize, [GpuVertex; 3], bool)>], index: usize, bary: [f32; 3],
) -> Option<f32> {
    let Some((batch, v, translucent)) = &filters[index] else { return Some(0.0); };
    let batch = &geometry.batches[*batch];
    let alpha = batch.texture.and_then(|t| geometry.textures.get(t))
        .map_or(1.0, |image| alpha_at(batch, v, bary, image));
    if *translucent { return Some(1.0 - alpha.clamp(0.0, 1.0)); }
    let covered = if batch.alpha_cutoff > 0.0 { alpha >= batch.alpha_cutoff }
        else { alpha < -batch.alpha_cutoff };
    covered.then_some(0.0)
}

fn trace_reusing(geometry: &Geometry, key: &Key, cancel: &AtomicBool, progress: &BakeProgress,
    cached_transport: Option<&Arc<TransportBake>>, reuse: Reuse, gpu_context: Option<(&wgpu::Device,&wgpu::Queue)>) -> Result<BakeOutput, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    let mut stage_marks: Vec<(&'static str, Instant)> = vec![("", Instant::now())];
    progress.set(1, 5);
    let cached_transport = cached_transport.filter(|c| key.run == 0 && key.sky_transport && c.matches(key));
    let casters = collect_sun_trace_casters(geometry, key)?;
    let common_disk_key = direct_bake_cache::geometry_key(geometry, key, &casters);
    let sun_disk_key = common_disk_key.map(|hash| {
        let mut h = scene::FoldHasher::default();
        use std::hash::Hasher as _;
        h.write_u64(hash);
        h.write(b"celestial-distance-profile-shared-aa-v3");
        h.write(include_bytes!("sun_penumbra.rs"));
        h.write_u16(key.angular_diameter_cdeg);
        if key.local_method==2 {h.write(b"gpu-coarse-sun-v1");h.write(include_bytes!("direct_gpu.rs"));h.write(include_bytes!("../../shader_modules/slang/lighting/direct_bake_rays.slang"));}
        h.finish()
    });
    let sun_disk = direct_bake_cache::sun(geometry, sun_disk_key, key).filter(|_|key.run&1==0);
    let local_disk = direct_bake_cache::lamps(geometry, common_disk_key, key).filter(|_|key.run&1==0);
    let cached_sun = sun_disk.as_ref().filter(|_|key.run==0).and_then(|disk| disk.read());
    let cached_lamps = if reuse.local {None} else {local_disk.as_ref().filter(|_|key.run==0).and_then(|disk| disk.read())};
    let SunTraceCasters { triangles, filters, bounce_normals, facing, outward, patch_groups, sky } = casters;
    // Sky-openness disk-cache inputs: occluders, sky surfaces and the alpha /
    // translucent filters. Receivers and normals are hashed from the samples.
    let openness_inputs = (key.run&1 == 0 && key.sky == 2 && geometry.disk_cache.is_some()).then(|| {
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
    // Build once per job, only if hardware work will actually be needed.
    let gpu=if matches!(key.local_method,2|3|7) && !triangles.is_empty() && key.debug_layers==0 && ((key.local_method==2 && key.bake_sun && cached_sun.is_none()) || (!key.locals.is_empty() && !reuse.local && cached_lamps.is_none())) {
        let (device,queue)=gpu_context.ok_or("GPU direct bake context unavailable")?;
        let gpu_special:Vec<_>=filters.iter().zip(&patch_groups).map(|(f,p)|f.is_some()||*p!=0).collect();
        Some(direct_gpu::GpuTrace::new(device,queue,&triangles,&gpu_special,key.local_method==3,key.local_method==7)?)
    } else {None};
    // Retain exact source vertices only for a requested GPU sky job. Build its
    // hardware BVH lazily after the openness disk-cache lookup.
    let sky_gpu_geometry = (key.sky == 2 && key.sky_method != 0 && !reuse.sky).then(|| (
        triangles.clone(), filters.iter().zip(&patch_groups).map(|(f,p)|f.is_some() || *p != 0).collect::<Vec<_>>(), sky.clone()
    ));
    let solid = (!triangles.is_empty())
        .then(|| StaticAoBvh::build(Arc::new(triangles)).map(|bvh| bvh.with_facing(&facing).with_relight_patches(patch_groups)))
        .transpose()?;
    let sky = (!sky.is_empty())
        .then(|| StaticAoBvh::build(Arc::new(sky)))
        .transpose()?;
    // Preserve the existing material/alpha acceptance policy; return the
    // closest accepted blocker distance from the same traversal, not a second ray.
    let visibility_hit = |surface: Vec3, normal: Vec3, patch_group: u32, origin: Vec3, toward: Vec3, distance: f32| {
        let mut transmission = 1.0;
        let blocker = solid
            .as_ref()
            .and_then(|bvh| {
                bvh.trace_filtered(origin, toward, (distance - 0.1).max(0.0), |index, bary| {
                    if bvh.is_relight_twin(surface, normal, patch_group, index, bary) { return false; }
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
    let visibility = |surface: Vec3, normal: Vec3, patch_group: u32, origin: Vec3, toward: Vec3, distance: f32| visibility_hit(surface,normal,patch_group,origin,toward,distance).0;
    stage_marks.push(("casters+bvh", Instant::now()));
    progress.set(1, 25);
    let transport_surface = |index: usize, bary| alpha_transmission(geometry, &filters, index, bary);
    let scope = if key.run & 1 != 0 && key.run == crate::renderer::direct_bake_request() {crate::renderer::light_bench::scope()} else {None};
    let mask = |pages: &mut Vec<Vec<Option<StaticAoTexelSample>>>| {
        if let Some(scope)=scope {for page in pages {page.par_iter_mut().for_each(|sample| {if sample.as_ref().is_some_and(|s|!scope.includes(&[s.position])){*sample=None;}});}}
    };
    let unbury = |pages: &mut [Vec<Option<StaticAoTexelSample>>], sizes: &[[u32; 2]], band: bool, curved: bool| {
        let Some(bvh) = solid.as_ref().filter(|_| pages.iter().any(|page| !page.is_empty())) else { return; };
        use std::hash::Hasher as _;
        let mut hash = scene::FoldHasher::default();
        hash.write(format!("{sizes:?} {:?} {band} {curved}", (key.normals, key.models, key.visibility)).as_bytes());
        let id = hash.finish();
        let known = scope.is_none().then(|| geometry.buried.lock().ok()?.iter()
            .find(|(other, _)| *other == id).map(|(_, moves)| Arc::clone(moves))).flatten();
        let moves = known.unwrap_or_else(|| {
            let started = Instant::now();
            let mut moves = Vec::new();
            for (page, (samples, size)) in pages.iter().zip(sizes).enumerate() {
                if cancel.load(Ordering::Relaxed) { return Arc::default(); }
                moves.extend(buried_luxels::find(page as u32, samples, size[0] as usize, bvh, &outward,
                    |index, bary| transport_surface(index, bary) == Some(0.0)));
            }
            rverbose!(1, "[WorldLighting] {} of {} luxels are behind walls ({:.1} ms)", moves.len(),
                pages.iter().flatten().flatten().count(), started.elapsed().as_secs_f64() * 1000.0);
            let moves = Arc::new(moves);
            if let (None, Ok(mut buried)) = (&scope, geometry.buried.lock()) {
                if buried.len() >= 4 { buried.remove(0); }
                buried.push((id, Arc::clone(&moves)));
            }
            moves
        });
        buried_luxels::apply(pages, &moves);
    };
    let receivers = geometry.sun_receivers(key.normals);
    // Sky irradiance and sky visibility must use the same selected Phong
    // receiver normals as the sun. Reconstructing geometric face normals here
    // reintroduces BSP facets and bypasses r_bakedSunNormals entirely.
    let mut samples = crate::renderer::static_ao::bvh::rasterize_lightmap_texels(
        receivers, &key.sizes, 1,
    );
    mask(&mut samples);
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
        return Ok(BakeOutput { sun: pages, adaptive_sun: Vec::new(), adaptive_local: Vec::new(), local: Vec::new(), local_totals: Vec::new(), local_disk_hit: false, sky: Vec::new(), vertex_sky: Vec::new(), transport: None });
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
    if key.bake_sun && cached_sun.is_none() { unbury(&mut samples, &key.sizes, false, key.terminator); }
    let toward = -Vec3::from_array(key.direction).normalize_or_zero();
    let distance_profile = key.bake_sun && key.angular_diameter_cdeg != 0 && key.cloud_coverage_steps == 0;
    let resolved_grid = super::cached_world_layout::resolved_aa_grid(key.aa);
    let shared_contours = key.bake_sun && key.cloud_coverage_steps == 0
        && (distance_profile || key.aa == 3 || resolved_grid.is_some());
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
        distance.map_or((0.0,-1.0),|d|visibility_hit(Vec3::from_array(sample.position),normal,sample.patch_group,origin,direction,d))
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
    let prepare_sky = |progress: &BakeProgress| {
        let started = Instant::now();
        let charts = triangle_charts(receivers);
        // Trace at key.sky_sizes, then resample within the same chart.
        // Only diffuse sky openness belongs on this lower-resolution grid.
        // The compositor reads direct visibility from the antialiased sun flux.
        // Sky openness uses the same gutter band as the chart map and
        // transport: seam luxels are traced for their own (nearest) chart.
        let (mut base_samples, base_band_charts) = if key.sky == 2 && !reuse.sky {
            let mut charted = receivers.to_vec();
            for (triangle, &chart) in charted.iter_mut().zip(&charts) { triangle.owner = chart; }
            crate::renderer::static_ao::bvh::rasterize_lightmap_band(&charted, &key.sky_sizes, LIGHTMAP_GUTTER_REACH)
        } else {
            (Vec::new(), Vec::new())
        };
        mask(&mut base_samples);
        let rays: usize = if key.cached_texel != 0 {128} else {16};
        // Openness never depends on the sun/moon direction; keep resolution and sample-count variants.
        let openness_cache = openness_inputs.zip(geometry.disk_cache.as_ref()).filter(|_|key.sky_method != 2).map(|(inputs, cache)| {
            use std::hash::Hasher;
            let mut hash = scene::FoldHasher::default();
            hash.write(b"sky-openness-v2");
            // The samples below are hashed before `unbury` moves them.
            hash.write(include_bytes!("buried_luxels.rs"));
            hash.write_u8(key.sky_method);
            if key.sky_method != 0 { hash.write(include_bytes!("../../shader_modules/slang/lighting/sky_visibility_bake.slang")); hash.write(include_bytes!("sky_visibility_gpu.rs")); }
            hash.write(&cache.map_hash.to_le_bytes());
            hash.write(&inputs.to_le_bytes());
            hash.write(format!("{rays} {:?} {} {} {} {:?}", key.visibility, key.models, key.tinted, key.normals, key.sky_sizes).as_bytes());
            for sample in base_samples.iter().flatten() {
                let Some(sample) = sample else { hash.write_u8(0); continue; };
                hash.write(bytemuck::cast_slice(&sample.position));
                hash.write(bytemuck::cast_slice(&sample.normal));
                hash.write_u32(sample.patch_group);
            }
            let disk_key = hash.finish();
            (super::sky_openness_cache::path(cache, super::sky_openness_cache::OPENNESS, disk_key), disk_key, cache.map_name.clone())
        });
        let sky_ray = |sample: StaticAoTexelSample, normal: Vec3, tangent: Vec3, bitangent: Vec3, i: usize, ray_count:usize| {
            let u = (i as f32 + 0.5) / ray_count as f32;
            let phi = i as f32 * 2.399_963_1;
            let radius = u.sqrt();
            let direction = (tangent * (radius * phi.cos()) + bitangent * (radius * phi.sin())
                + normal * (1.0-u).sqrt()).normalize();
            let position = Vec3::from_array(sample.position);
            let origin = position + normal * 0.5;
            let distance = if key.visibility == SunVisibilityMode::Legacy { Some(131072.0) }
                else { sky.as_ref().and_then(|s|s.trace(origin,direction,131072.0)) };
            distance.map_or(0.0,|d|visibility(position,normal,sample.patch_group,origin,direction,d))
        };
        let sky_basis = |sample: StaticAoTexelSample| {
            let normal = Vec3::from_array(sample.normal);
            let tangent = normal.cross(if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
            (normal,tangent,normal.cross(tangent))
        };
        let reference_ray = |sample: StaticAoTexelSample, i: usize| {
            let (n,t,b)=sky_basis(sample);sky_ray(sample,n,t,b,i,rays)
        };
        let sky_span=if key.sky_transport {50}else{100};
        let openness_started = Instant::now();
        let cached_visibility = openness_cache.as_ref().filter(|_|key.run==0)
            .and_then(|(path, disk_key, _)| super::sky_openness_cache::read(path, *disk_key, &key.sky_sizes, 1));
        let openness_hit = cached_visibility.is_some();
        if !openness_hit { unbury(&mut base_samples, &key.sky_sizes, true, false); }
        let traced_visibility = |from:u32,span:u32| -> Vec<Vec<f32>> {
            let sky_total = base_samples.iter().map(|texels| texels.len() as u32).sum::<u32>().max(1);
            let sky_done = AtomicU32::new(0);
            base_samples.par_iter().map(|texels| texels.par_iter().enumerate().map(|(ordinal, sample)| {
                if ordinal % 64 == 0 {
                    let n = sky_done.fetch_add(64, Ordering::Relaxed) + 64;
                    progress.fraction(from, span, n, sky_total);
                }
                let Some(sample) = sample else { return -1.0; };
                if cancel.load(Ordering::Relaxed) { return -1.0; }
                let (normal,tangent,bitangent)=sky_basis(*sample);
                let mut open=0.0;
                for i in 0..rays {open+=sky_ray(*sample,normal,tangent,bitangent,i,rays);}
                open / rays as f32
            }).collect()).collect()
        };
        if let (true, Some((path, _, map))) = (openness_hit, openness_cache.as_ref()) {
            super::sky_openness_cache::prune(path, map, super::sky_openness_cache::OPENNESS);
        }
        let mut sky_gpu_ok = key.sky_method == 0;
        let mut sky_report = Vec::new();
        let base_visibility: Vec<Vec<f32>> = if key.sky != 2 || reuse.sky {
            Vec::new()
        } else if let Some(cached) = cached_visibility {
            cached
        } else if key.sky_method == 0 {
            traced_visibility(785,sky_span)
        } else {
            let mut report=vec![format!("[SKY BENCH] visibility={:?}, cached texel={}, sky sizes={:?}, rays={}, run={}",key.visibility,key.cached_texel,key.sky_sizes,rays,key.run)];
            let passes=6;
            let portion=sky_span/passes;
            let cpu = if key.sky_method == 2 {
                let started=Instant::now();let data=traced_visibility(785,portion);
                sky_visibility_gpu::record(&mut report,format!("[SKY BENCH] CPU reference: {:.3}s, {} rays/receiver, {} valid receivers",started.elapsed().as_secs_f64(),rays,data.iter().flatten().filter(|v|**v>=0.0).count()));
                Some(data)
            } else {None};
            let gpu_result = (|| -> Result<Vec<Vec<f32>>,String> {
                if cancel.load(Ordering::Relaxed) {return Err("cancelled".into());}
                let (device,queue)=gpu_context.ok_or("no GPU context")?;
                let (solid,special,sky)=sky_gpu_geometry.as_ref().ok_or("no sky GPU geometry")?;
                let backend=sky_visibility_gpu::Backend::new(device,queue,solid,special,sky,&mut report)?;
                let legacy=key.visibility==SunVisibilityMode::Legacy;
                let update=|n,total|if key.sky_method==2 {progress.fraction(785+portion,portion,n,total)} else {progress.fraction(785,sky_span,n,total)};
                let output=backend.bake(&base_samples,rays,legacy,sky_visibility_gpu::DEFAULT_BATCH,cancel,&reference_ray,update,&mut report)?;
                if let Some(cpu)=cpu.as_ref() {
                    sky_visibility_gpu::compare(&format!("GPU {} vs CPU",sky_visibility_gpu::DEFAULT_BATCH),cpu,&output,rays,&mut report);
                    for (index,batch) in [2048usize,4096,16384,32768].into_iter().enumerate() {
                        let start=785+(2+index as u32)*portion;
                        let other=backend.bake(&base_samples,rays,legacy,batch,cancel,&reference_ray,|n,total|progress.fraction(start,portion,n,total),&mut report)?;
                        sky_visibility_gpu::compare(&format!("GPU {batch} vs CPU"),cpu,&other,rays,&mut report);
                        sky_visibility_gpu::compare(&format!("GPU {batch} vs GPU {}",sky_visibility_gpu::DEFAULT_BATCH),&output,&other,rays,&mut report);
                    }
                }
                Ok(output)
            })();
            if key.sky_method==2 {
                if let Err(e)=&gpu_result {report.push(format!("[SKY BENCH] FAILED: {e}"));}
                crate::renderer::light_bench::write_sky_report(key.run,&report);
            }
            sky_report=report;
            match gpu_result {
                Ok(output)=>{sky_gpu_ok=true;output},
                Err(e)=>{
                    if cancel.load(Ordering::Relaxed){return Err("cancelled".into());}
                    if key.sky_method==2 {return Err(format!("sky benchmark failed: {e}"));}
                    let message=format!("[SKY GPU] FALLBACK to CPU reference (GPU result not cached): {e}");
                    eprintln!("{message}");sky_report.push(message);
                    cpu.unwrap_or_else(||traced_visibility(785,sky_span))
                }
            }
        };
        if key.sky == 2 && !reuse.sky {
            println!("[SUN LIGHTMAP] sky openness {} in {:.2}s",
                if openness_hit { "loaded from disk cache" } else { "traced" },
                openness_started.elapsed().as_secs_f64());
        }
        if key.sky == 2 && !reuse.sky && !openness_hit && sky_gpu_ok && !cancel.load(Ordering::Relaxed) {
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
        progress.fraction(785, sky_span, 1, 1);
        Ok::<_, String>((charts, base_band_charts, base_visibility, started.elapsed(), sky_report))
    };
    let gpu_lamps_work = matches!(key.local_method,3|7) && gpu.is_some() && !reuse.local && cached_lamps.is_none() && !key.locals.is_empty();
    let photon_stats=local_photons::CpuPhotonStats::default();
    let bake_local = |branch_progress: &BakeProgress| {
    let started=Instant::now();
    let lamp_disk_hit = cached_lamps.is_some();
    let retain_local=!local_photons::is_photon(key.local_method) && adaptive_sun::enabled(key.local_texel,key.aa,key.debug_layers);
    let (local, local_totals, adaptive_local): (Vec<_>, Vec<_>, Vec<_>) = if reuse.local { (Vec::new(), Vec::new(), Vec::new()) }
    else if let Some(mut pages) = cached_lamps {
        let fine=if retain_local {pages.split_off(key.local_sizes.len()+key.local_total_sizes.len()).into_iter()
            .map(|p|bytemuck::cast_slice::<f32,u32>(&p).to_vec()).collect()} else {Vec::new()};
        let totals = pages.split_off(key.local_sizes.len());
        (pages, totals,fine)
    } else if key.locals.is_empty() || key.local_sizes.len()!=key.local_total_sizes.len() {
        (Vec::new(),Vec::new(),Vec::new())
    } else {
    progress.local_work.store(1, Ordering::Relaxed);
    // Use the selected sun receiver set for both direct-light products. Keep
    // chart topology and the existing gutter rule; only normals/ray origins
    // and visibility integration change. Fine detail shares the celestial binding.
    let charted=charted_receivers(receivers);
    use crate::renderer::static_ao::bvh::rasterize_lightmap_band;
    let (mut full_samples,full_charts)=rasterize_lightmap_band(&charted,&key.local_total_sizes,LIGHTMAP_GUTTER_REACH);
    let same_sizes=key.local_sizes==key.local_total_sizes;
    let (mut low_samples,low_charts)=if same_sizes {(Vec::new(),Vec::new())} else {
        rasterize_lightmap_band(&charted,&key.local_sizes,LIGHTMAP_GUTTER_REACH)
    };
    mask(&mut full_samples);mask(&mut low_samples);
    unbury(&mut full_samples,&key.local_total_sizes,true,false);unbury(&mut low_samples,&key.local_sizes,true,false);
    let lights=key.locals.len();
    // Every lamp enters the RGB sums; only the first ones keep their own layer.
    let layers=lights.min(super::lightmap_local::MAX_LAYERS);
    let fixture_hits=AtomicU32::new(0);
    let fixture_misses=AtomicU32::new(0);
    if key.run == 0 { direct_bake_cache::maintain_fixtures(geometry); }
    let fixture=|li:usize,light:&scene::DynamicLight,sample:StaticAoTexelSample| {
        let position=Vec3::from_array(sample.position);
        let normal=Vec3::from_array(sample.normal);
        let origin=position+normal*0.5;
        let (a,b)=super::lightmap_local::fixture_irradiance(light,key.local_shapes.get(li).and_then(Option::as_ref),
            position,normal,key.aa,|target| {
                if cancel.load(Ordering::Relaxed) {return 0.0;}
                let delta=target-origin;
                visibility(position,normal,sample.patch_group,origin,delta.normalize_or_zero(),delta.length())
            });
        let w=if matches!(key.local_method,2|3) {super::lightmap_local::gpu_cutoff_weight(light,a)}else{1.0};(a*w,b*w)
    };
    // Source transport uses ordered intersections (the receiver visibility callback
    // visits BVH candidates out of order). Preserve material alpha acceptance and
    // attenuate through translucent layers before depositing at the opaque hit.
    let photon_hit=|origin:Vec3, direction:Vec3, range:f32| -> Option<local_photons::Hit> {
        let bvh=solid.as_ref()?;
        let mut at=origin;
        let mut left=range;
        let mut transmission=1.0;
        for _ in 0..16 {
            if cancel.load(Ordering::Relaxed) || left<=0.1 {return None;}
            let (distance,id,bary)=bvh.trace_hit_filtered(at,direction,left,|i,b|transport_surface(i,b).is_some())?;
            let position=at+direction*distance;
            let through=transport_surface(id,bary).unwrap_or(1.0).clamp(0.0,1.0);
            if through<=0.001 {
                let t=bvh.triangles[id];
                let mut n=t.edge1.cross(t.edge2).normalize_or_zero();
                if n.dot(direction)>0.0 {n=-n;}
                return Some(local_photons::Hit {position, normal:n, transmission, patch:bvh.relight_patch(id)});
            }
            transmission*=through;
            if transmission<=0.001 {return None;}
            let step=distance+0.1;
            at+=direction*step; left-=step;
        }
        None
    };
    // Count completed fixture layers rather than pages: a single large atlas
    // with many lamps now advances progress during the local pass.
    let local_done=AtomicU32::new(0);
    let local_total=(key.local_sizes.len()*lights*(if same_sizes {1} else {2})).max(1) as u32;
    let local_work_total = local_total.saturating_mul(100);
    let advance=|prior:&AtomicU32, amount:u32| {
        let old=prior.fetch_max(amount,Ordering::Relaxed);
        if amount>old {
            let done=local_done.fetch_add(amount-old,Ordering::Relaxed)+amount-old;
            branch_progress.fraction(915, 35, done, local_work_total);
            let fraction = (1000 * u64::from(done.min(local_work_total))
                / u64::from(local_work_total)) as u32;
            progress.local_work.fetch_max(1 + fraction, Ordering::Relaxed);
        }
    };
    if key.local_method==3 {rverbose!(1, "[DIRECT PATH] direct-only GPU next-event estimator, source pilot samples={} (AA 2/3 mixed strata add one sample), max receiver batch={}, no indirect bounces",match key.aa {0=>4,1=>8,2=>16,_=>32},direct_gpu::PATH_RECEIVER_BATCH);}
    let bounds:Vec<_>=key.locals.iter().enumerate().map(|(li,(_,light))| {
        let shape=key.local_shapes.get(li).and_then(Option::as_ref);
        if matches!(key.local_method,2|3) {super::lightmap_local::gpu_fixture_bounds(light,shape)} else {super::lightmap_local::fixture_bounds(light,shape)}
    }).collect();
    if matches!(key.local_method,2|3) {
        let promoted=key.locals.iter().filter(|(_,l)|super::lightmap_local::gpu_promoted(l)).count();
        rverbose!(1, "[DIRECT GPU] {} promoted fixtures: peak RGB cutoff {:.6}, smooth fade to twice cutoff; authored-only fixtures unchanged",promoted,super::lightmap_local::GPU_LOCAL_CUTOFF);
    }
    let fallback=|sample:StaticAoTexelSample,target:Vec3| {
        let position=Vec3::from_array(sample.position);let normal=Vec3::from_array(sample.normal);let origin=position+normal*0.5;
        let delta=target-origin;visibility(position,normal,sample.patch_group,origin,delta.normalize_or_zero(),delta.length())
    };
    let batch_fixture=|li:usize,light:&scene::DynamicLight, samples:&[StaticAoTexelSample]| {
        let shape=key.local_shapes.get(li).and_then(Option::as_ref);
        if let Some(gpu)=gpu.as_ref() {
            if key.local_method==3 {direct_gpu::path_fixtures(gpu,light,shape,key.aa,samples,cancel,&fallback)}
            else {direct_gpu::fixtures(gpu,light,shape,key.aa,samples,cancel,&fallback)}
        } else {samples.iter().map(|&sample| {
            fixture(li,light,sample)
        }).collect()}
    };
    let photon_low=local_photons::is_photon(key.local_method) && !same_sizes;
    // Photon receivers do not need terminator displacement; the same first-hit
    // distribution can be reconstructed on both grids before dropping it.
    let photon_low_indices:Vec<_>=if photon_low {low_samples.iter().map(|s|LocalReceiverIndex::new(s)).collect()}else{Vec::new()};
    let results: Vec<_>=full_samples.par_iter_mut().zip(&full_charts).zip(&key.local_total_sizes).enumerate()
        .map(|(page_index,((full,charts),&full_size))| {
            let ids=local_receiver_ids(&charted,page_index,full_size,full,charts,key.terminator && !local_photons::is_photon(key.local_method));
            let index=LocalReceiverIndex::new(full);
            let low_size=key.local_sizes[page_index];
            let n=(low_size[0] as usize)*(low_size[1] as usize);
            let mut page=if same_sizes || photon_low {Vec::with_capacity(n*(layers+3))} else {Vec::new()};
            let mut photon_low_rgb=if photon_low {vec![[0.0f32;3];n]}else{Vec::new()};
            let mut full_rgb=vec![[0.0f32;3];full.len()];
            let mut fine_rgb=adaptive_sun::RgbFine::new();
            let fine_cap=65536/key.local_total_sizes.len().max(1);
            let active_lights=if retain_local {bounds.iter().filter(|&&(lo,hi)|index.has_candidates(lo,hi,full)).count().max(1)}else{1};
            let new_cell_cap=fine_cap.div_ceil(active_lights).saturating_mul(2).max(4096).min(fine_cap);
            let mut budget=adaptive_sun::LocalFineBudget::new(full_size,key.local_total_sizes.len());
            // Only one full-resolution fixture layer exists at a time. The
            // final RGB sum retains the existing bounded three-layer format.
            let mut path_pilots=std::collections::VecDeque::new();
            let mut path_scratch=(key.local_method==3 && !same_sizes).then(||LocalPathScratch::new(&index));
            for (li,(_,light)) in key.locals.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) || gpu.as_ref().is_some_and(|g|g.failed.load(Ordering::Relaxed)) {break;}
                let layer_progress=AtomicU32::new(0);
                let started=Instant::now();
                // A fixture with no receivers on this page is a zero layer
                // that costs nothing to recompute; never spend a cache file on it.
                let reaches=index.has_candidates(bounds[li].0,bounds[li].1,full)
                    || (photon_low && photon_low_indices[page_index].has_candidates(bounds[li].0,bounds[li].1,&low_samples[page_index]));
                let disk=if !retain_local && reaches {
                    let sizes=if photon_low {vec![full_size,low_size]} else {vec![full_size]};
                    direct_bake_cache::fixture(geometry,common_disk_key,key,li,page_index,&sizes,if key.local_method==3 && !same_sizes {"full-sparse"}else{"full"},gpu.is_some())
                } else {None};
                if let Some(cached)=disk.as_ref().and_then(|d|d.read_layer()) {
                    fixture_hits.fetch_add(1,Ordering::Relaxed);
                    // A previous miss may already have prefetched this pilot.
                    if key.local_method==3 {path_pilots.pop_front();}
                    let mut cached=cached.into_iter();
                    let layer=cached.next().expect("validated fixture page");
                    for (rgb,&v) in full_rgb.iter_mut().zip(&layer) {
                        if key.local_method!=3 || same_sizes || v>0.0 {
                            for c in 0..3 {rgb[c]+=v*light.color[c];}
                        }
                    }
                    if same_sizes && li<layers {page.extend(layer);}
                    if photon_low {
                        let low=cached.next().expect("validated low fixture page");
                        for (rgb,&v) in photon_low_rgb.iter_mut().zip(&low) {for c in 0..3 {rgb[c]+=v*light.color[c];}}
                        if li<layers {page.extend(low);}
                        advance(&AtomicU32::new(0),100);
                    }
                    advance(&layer_progress,100);
                    continue;
                }
                if disk.is_some() {fixture_misses.fetch_add(1,Ordering::Relaxed);}
                let mut cached_low=None;
                if key.local_method==3 && path_pilots.is_empty() {
                    if let Some(g)=gpu.as_ref(){path_pilots=path_pilot_group(key,g,li,&index,full,&bounds,cancel,&fallback);}
                }
                let prefetched=path_pilots.pop_front();
                let gpu_batch=|samples:&[StaticAoTexelSample]|batch_fixture(li,light,samples);
                let batch:Option<&(dyn Fn(&[StaticAoTexelSample])->Vec<(f32,f32)>+Sync)> = if matches!(key.local_method,2|3) {Some(&gpu_batch)}else{None};
                let (mut layer,fine,touched)=if local_photons::is_photon(key.local_method) {
                    let shape=key.local_shapes.get(li).and_then(Option::as_ref);
                    let low_progress=AtomicU32::new(0);
                    let has_full=index.has_candidates(bounds[li].0,bounds[li].1,full);
                    let has_low=photon_low && photon_low_indices[page_index].has_candidates(bounds[li].0,bounds[li].1,&low_samples[page_index]);
                    let map=(has_full||has_low).then(||local_photons::build(light,shape,bounds[li],local_photons::Model::from_method(key.local_method),cancel,&photon_hit,&photon_stats,gpu.as_ref().filter(|_|key.local_method==7),|v|advance(&layer_progress,v)));
                    let layer=map.as_ref().map_or_else(||index.zero_layer.clone(),|map|local_photons::reconstruct(map,light,shape,full,&index,bounds[li],cancel,&photon_stats,gpu.as_ref().filter(|_|key.local_method==7),|v|advance(&layer_progress,v)));
                    if photon_low {
                        let low_index=&photon_low_indices[page_index];
                        let mut low=map.as_ref().map_or_else(||low_index.zero_layer.clone(),|map|local_photons::reconstruct(map,light,shape,&low_samples[page_index],low_index,bounds[li],cancel,&photon_stats,gpu.as_ref().filter(|_|key.local_method==7),|v|advance(&low_progress,v)));
                        fill_chart_border_owned(&mut low,low_size,&low_charts[page_index]);
                        for (sum,&v) in photon_low_rgb.iter_mut().zip(&low){for c in 0..3 {sum[c]+=v*light.color[c];}}
                        if disk.is_some() {cached_low=Some(low.clone());}
                        if li<layers {page.extend(low);}
                        advance(&low_progress,100);
                    }
                    (layer,Vec::new(),Vec::new())
                } else {bake_local_layer(&charted,&ids,full,&index,full_size,key.aa,key.terminator,cancel,retain_local,key.local_method==3,&fine_rgb,fine_cap,new_cell_cap,bounds[li],light.color,&mut budget,|sample|fixture(li,light,sample),batch,prefetched,path_scratch.as_mut(),|v|advance(&layer_progress,v))};
                if started.elapsed().as_secs_f32()>1.0 || li==0 {
                    rverbose!(2, "[WorldLighting] local lamp {}/{} page {}: {} retained cells, {:.2}s",li+1,lights,page_index,fine.len(),started.elapsed().as_secs_f32());
                }
                if key.local_method==3 && !same_sizes {
                    let affected=local_sparse_gutters(&mut layer,full_size,charts,touched);
                    adaptive_sun::add_local_fine(full_size,&layer,light.color,fine,&mut fine_rgb,fine_cap);
                    if let Some(d)=disk.as_ref().filter(|_|gpu.as_ref().is_none_or(|g|!g.failed.load(Ordering::Relaxed))) {
                        d.write_layer(&[&layer],cancel);
                    }
                    for i in affected {
                        if layer[i]>0.0 {for c in 0..3 {full_rgb[i][c]+=layer[i]*light.color[c];}}
                        // Reset even zero/negative touched cells and all written
                        // gutters, including invalid-texel sentinel values.
                        layer[i]=index.zero_layer[i];
                    }
                    if let Some(s)=path_scratch.as_mut(){s.layer=std::mem::take(&mut layer);}
                } else {
                    fill_chart_border_owned(&mut layer,full_size,charts);
                    if let Some(d)=disk.as_ref().filter(|_|gpu.as_ref().is_none_or(|g|!g.failed.load(Ordering::Relaxed))) {
                        if let Some(low)=cached_low.as_ref() {d.write_layer(&[&layer,low],cancel);}
                        else {d.write_layer(&[&layer],cancel);}
                    }
                    adaptive_sun::add_local_fine(full_size,&layer,light.color,fine,&mut fine_rgb,fine_cap);
                    for (rgb,&v) in full_rgb.iter_mut().zip(&layer) {
                        for c in 0..3 {rgb[c]+=v*light.color[c];}
                    }
                }
                if same_sizes && li<layers {
                    // Exact same receiver grid: no duplicate rays and moving
                    // shadow correction uses the exact same per-light flux.
                    page.extend(layer);
                }
                advance(&layer_progress,100);
            }
            let mut full_page=Vec::with_capacity(full_rgb.len()*3);
            for c in 0..3 {full_page.extend(full_rgb.iter().map(|rgb|rgb[c]));}
            if same_sizes {page.extend_from_slice(&full_page);} else if photon_low {for c in 0..3 {page.extend(photon_low_rgb.iter().map(|v|v[c]));}}
            (page,(full_page,fine_rgb))
        }).collect();
    let (mut local,totals_and_fine):(Vec<_>,Vec<_>)=results.into_iter().unzip();
    let (local_totals,fine):(Vec<_>,Vec<_>)=totals_and_fine.into_iter().unzip();
    let adaptive_local=if retain_local && !cancel.load(Ordering::Relaxed) {adaptive_sun::pack_local_pages(&key.local_total_sizes,&local_totals,fine)} else {Vec::new()};
    if !same_sizes && !photon_low && !cancel.load(Ordering::Relaxed) {
        // The per-light textures are often much smaller than the composed
        // RGB atlas. Bake their own receiver footprint, not another dense
        // full-resolution array per light.
        local=low_samples.par_iter_mut().zip(&low_charts).zip(&key.local_sizes).enumerate()
            .map(|(page_index,((samples,charts),&size))| {
                let ids=local_receiver_ids(&charted,page_index,size,samples,charts,key.terminator && !local_photons::is_photon(key.local_method));
                let index=LocalReceiverIndex::new(samples);
                let no_fine=adaptive_sun::RgbFine::new();
                let mut budget=adaptive_sun::LocalFineBudget::new(size,key.local_sizes.len());
                let mut page=Vec::with_capacity(samples.len()*(layers+3));
                let mut rgb=vec![[0.0f32;3];samples.len()];
                let mut path_pilots=std::collections::VecDeque::new();
                for (li,(_,light)) in key.locals.iter().enumerate() {
                    if cancel.load(Ordering::Relaxed) || gpu.as_ref().is_some_and(|g|g.failed.load(Ordering::Relaxed)) {break;}
                    let layer_progress=AtomicU32::new(0);
                    let disk=index.has_candidates(bounds[li].0,bounds[li].1,samples).then(||direct_bake_cache::fixture(geometry,common_disk_key,key,li,page_index,&[size],"low",gpu.is_some())).flatten();
                    if let Some(mut cached)=disk.as_ref().and_then(|d|d.read_layer()) {
                        fixture_hits.fetch_add(1,Ordering::Relaxed);
                        if key.local_method==3 {path_pilots.pop_front();}
                        let layer=cached.pop().expect("validated fixture page");
                        for (sum,&v) in rgb.iter_mut().zip(&layer) {for c in 0..3 {sum[c]+=v*light.color[c];}}
                        if li<layers {page.extend(layer);}
                        advance(&layer_progress,100);continue;
                    }
                    if disk.is_some() {fixture_misses.fetch_add(1,Ordering::Relaxed);}
                    if key.local_method==3 && path_pilots.is_empty() {
                        if let Some(g)=gpu.as_ref(){path_pilots=path_pilot_group(key,g,li,&index,samples,&bounds,cancel,&fallback);}
                    }
                    let prefetched=path_pilots.pop_front();
                    let gpu_batch=|samples:&[StaticAoTexelSample]|batch_fixture(li,light,samples);
                    let batch:Option<&(dyn Fn(&[StaticAoTexelSample])->Vec<(f32,f32)>+Sync)> = if matches!(key.local_method,2|3) {Some(&gpu_batch)}else{None};
                    let (mut layer,_,_)= bake_local_layer(&charted,&ids,samples,&index,size,key.aa,key.terminator,cancel,false,key.local_method==3,&no_fine,0,0,bounds[li],light.color,&mut budget,|sample|fixture(li,light,sample),batch,prefetched,None,|v|advance(&layer_progress,v));
                    fill_chart_border_owned(&mut layer,size,charts);
                    if let Some(d)=disk.as_ref().filter(|_|gpu.as_ref().is_none_or(|g|!g.failed.load(Ordering::Relaxed))) {d.write_layer(&[&layer],cancel);}
                    for (sum,&v) in rgb.iter_mut().zip(&layer) {
                        for c in 0..3 {sum[c]+=v*light.color[c];}
                    }
                    if li<layers {page.extend(layer);}
                    advance(&layer_progress,100);
                }
                for c in 0..3 {page.extend(rgb.iter().map(|sum|sum[c]));}
                page
            }).collect();
    }
    if key.run == 0 {
        direct_bake_cache::maintain_fixtures(geometry);
        println!("[DIRECT FIXTURE CACHE] {} page hits, {} misses (adaptive full grids retain aggregate bake)",fixture_hits.load(Ordering::Relaxed),fixture_misses.load(Ordering::Relaxed));
    }
    (local,local_totals,adaptive_local)

    };
    if let Some(gpu)=gpu.as_ref(){gpu.report();if gpu.failed.load(Ordering::Relaxed){return Err("hardware direct-light queries failed; select receiver mode 0 or retry".into());}}
    let lamp_elapsed = started.elapsed();
    let save_started = Instant::now();
    if !reuse.local && !lamp_disk_hit {
        if let Some(disk) = local_disk.as_ref() {
            let mut pages = local.iter().chain(&local_totals).map(Vec::as_slice).collect::<Vec<_>>();
            pages.extend(adaptive_local.iter().map(|p|bytemuck::cast_slice::<u32,f32>(p)));
            disk.write(&pages, cancel);
        }
    }
    let save_elapsed = save_started.elapsed();
    branch_progress.fraction(915,35,1,1);
    progress.local_work.store(0, Ordering::Relaxed);
    Ok::<_,String>((local, local_totals, adaptive_local, lamp_disk_hit, lamp_elapsed, save_elapsed))
    };
    // The sky and lamp jobs have no dependency on the celestial result. Keep
    // GPU sky and GPU lamps on one branch (one hardware queue); mode 2's
    // coarse celestial GPU queries retain serial scheduling. CPU lamps share
    // the CPU branch. Rayon joins on the existing bounded worker pool.
    let overlap = ((key.sky == 2 && key.sky_method == 1 && !reuse.sky) || gpu_lamps_work)
        && (key.sky == 0 || key.sky_method == 1 || reuse.sky) && key.sky_method != 2 && key.local_method != 2 && gpu_context.is_some_and(|(d,_)|d.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY))
        && rayon::current_num_threads() > 1;
    let sky_parallel_progress = BakeProgress { done: Arc::clone(&progress.parallel_sky_done), ..Default::default() };
    let local_parallel_progress = BakeProgress { done: Arc::clone(&progress.parallel_local_done), ..Default::default() };
    let (mut cpu_local, mut gpu_local, mut serial_local) = if !overlap {(None,None,Some(bake_local))}
        else if matches!(key.local_method,3|7) {(None,Some(bake_local),None)}
        else {(Some(bake_local),None,None)};
    let cpu_work = || {
    let sun_total: u32 = samples.iter().map(|v| v.len() as u32).sum::<u32>().max(1);
    let sun_done = AtomicU32::new(0);
    let retain_fine = adaptive_sun::enabled(key.cached_texel,key.aa,key.debug_layers) && key.bake_sun;
    let mut adaptive_pages = if retain_fine { vec![Vec::new(); key.sizes.len()] } else { Vec::new() };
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
            let (mut flux, blockers): (Vec<f32>, Vec<f32>) = if let Some(gpu)=gpu.as_ref().filter(|_|key.local_method==2) {
                let batches:Vec<Vec<(f32,f32)>>=samples.par_chunks(131072).map(|chunk| {
                    let mut values=vec![(-1.0f32,-1.0f32);chunk.len()];
                    let mut requests=Vec::new();let mut owners=Vec::new();
                    for (i,sample) in chunk.iter().enumerate() {
                        if cancel.load(Ordering::Relaxed){break;}
                        let Some(sample)=sample else {continue;};
                        let normal=Vec3::from_array(sample.normal);let origin=Vec3::from_array(sample.position)+normal*0.5;
                        let facing=normal.dot(toward).max(0.0);values[i]=(0.0,-1.0);
                        if facing<=0.0 {continue;}
                        for &direction in &sun_directions {
                            if normal.dot(direction)<=0.0 {continue;}
                            let distance=if key.visibility==SunVisibilityMode::Legacy {Some(131072.0)} else {sky.as_ref().and_then(|s|s.trace(origin,direction,131072.0))};
                            let Some(distance)=distance else {continue;};
                            requests.push(direct_gpu::ray(origin,direction,distance));owners.push((i,*sample,direction,distance,facing));
                        }
                    }
                    let hits=gpu.trace(&requests,cancel);
                    for ((i,sample,direction,distance,facing),hit) in owners.into_iter().zip(hits) {
                        let (v,d)=if hit == -2.0 {
                            let normal=Vec3::from_array(sample.normal);let p=Vec3::from_array(sample.position);
                            visibility_hit(p,normal,sample.patch_group,p+normal*0.5,direction,distance)
                        } else if hit<0.0 {(1.0,-1.0)} else {(0.0,hit)};
                        values[i].0+=facing*v.clamp(0.0,1.0)/sun_directions.len() as f32;
                        if sun_directions.len()==1 {values[i].1=d;}
                    }
                    let done=sun_done.fetch_add(chunk.len() as u32,Ordering::Relaxed)+chunk.len() as u32;
                    progress.fraction(40,560,done,sun_total);
                    values
                }).collect();
                batches.into_iter().flatten().unzip()
            } else { samples.par_iter().enumerate()
                .map(|(i, sample)| {
                    if i % 128 == 0 {
                        let n = sun_done.fetch_add(128, Ordering::Relaxed) + 128;
                        progress.fraction(40, 560, n, sun_total);
                    }
                    if cancel.load(Ordering::Relaxed) { return (-1.0, -1.0); }
                    let Some(sample) = sample else { return (-1.0, -1.0); };
                    hard_sun(*sample)
                })
                .unzip()};
            let mut cosine: Vec<_> = samples.iter()
                .map(|s| s.map_or(-1.0, |s| Vec3::from_array(s.normal).dot(toward).max(0.0)))
                .collect();
            fill_chart_border(&mut flux, *size);
            fill_chart_border(&mut cosine, *size);
            flux.extend(cosine);
            (flux, if shared_contours {blockers} else {Vec::new()})
        })
        .unzip() } else { (Vec::new(), Vec::new()) };
    if gpu.as_ref().is_some_and(|g|g.failed.load(Ordering::Relaxed)){return Err("hardware sun visibility failed; select receiver mode 0 or retry".into());}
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
        rverbose!(2, "[WorldLighting] distance penumbra: {edges} contour segments, {probes} extra hard edge rays, {capped} width-capped segments (32 coarse luxels)");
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
                let edges=sun_edge_indices(receivers, ids, receiver_samples, flux, size, toward, retain_fine || resolved_grid.is_some());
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
                        if let Some(grid)=resolved_grid {
                            // Use the validated straight-contour solver where
                            // available. Corners, thin occluders and ambiguous
                            // geometry fall back to the true sub-texel rays.
                            // Both paths collapse the samples to one visibility
                            // integral on the final lightmap grid.
                            let reference=ids[i];
                            if let (Some(profile),Some(owner))=(profiles.get(page),receivers.get(reference).map(|t|t.owner)) {
                                if let Some(resolved)=profile.resolve_grid(i,owner,grid,cancel,
                                    |sx,sy| subluxel_receiver_owned(receivers,ids,size,i,
                                        aa_offset(sx,grid),aa_offset(sy,grid),key.terminator,reference,false),
                                    hard_sun,
                                    |hit,hard| if distance_profile {soften_flux(profile,i,reference,hit,hard)} else {hard}) {
                                    if cancel.load(Ordering::Relaxed) {return None;}
                                    shared_cells.fetch_add(u64::from(resolved.analytic),Ordering::Relaxed);
                                    shared_rays.fetch_add(resolved.hard_rays as u64,Ordering::Relaxed);
                                    shared_saved.fetch_add((grid*grid-resolved.hard_rays) as u64,Ordering::Relaxed);
                                    return Some((i,facing*resolved.mean_visibility.clamp(0.0,1.0),None));
                                }
                            }
                            let fallback=(flux[i]/facing).clamp(0.0,1.0);
                            let mut sum=0.0;
                            for sy in 0..grid { for sx in 0..grid {
                                if cancel.load(Ordering::Relaxed) {return None;}
                                let hit=subluxel_receiver_owned(receivers,ids,size,i,
                                    aa_offset(sx,grid),aa_offset(sy,grid),key.terminator,reference,true);
                                sum+=hit.map_or(fallback,|hit| {
                                    let subf=Vec3::from_array(hit.normal).dot(toward).max(0.0);
                                    if subf>0.0 {(fine_sun_flux(i,reference,hit)/subf).clamp(0.0,1.0)} else {0.0}
                                });
                            }}
                            return Some((i,facing*(sum/(grid*grid) as f32).clamp(0.0,1.0),None));
                        }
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
                    if resolved_grid.is_some() {
                        // Fill the original one-luxel gutter *after* the final
                        // resolve, rather than filtering stale pilot values.
                        for (i,sample) in receiver_samples.iter().enumerate() {
                            if sample.is_none() { flux[i]=-1.0; }
                        }
                        fill_chart_border(&mut flux[..receiver_samples.len()],size);
                    }
                }
            });
        if retain_fine && !cancel.load(Ordering::Relaxed) {
            let (packed,admitted,eligible)=adaptive_sun::pack_pages(&key.sizes,&pages,&fine_cells);
            let candidates=fine_cells.iter().map(Vec::len).sum::<usize>();
            let requested=edge_pages.iter().map(|(_,work)|work.iter().filter(|(_,r)|r.is_some()).count()).sum::<usize>();
            rverbose!(2, "[WorldLighting] adaptive sun guard band: {candidates}/{requested} complete owned cells (including gutters; exact 8x8)");
            let bytes=packed.iter().map(|p|p.len()*4).sum::<usize>();
            adaptive_pages=packed;
            rverbose!(2, "[WorldLighting] adaptive sun runtime tiles: {admitted}/{eligible} error-qualified cells retained ({candidates} candidates; 8x8; {:.2} MiB independent detail)",bytes as f64/1048576.0);
        }
        if key.cached_texel != 0 && key.aa == 3 && !cancel.load(Ordering::Relaxed) {
            rverbose!(2, "[WorldLighting] adaptive sun AA: {} edge coverage samples, {} leaves, {} refined pilot cells (4x4 to 8x8 fallback; exact runtime guard cells)",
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
    if (key.aa==3 || resolved_grid.is_some()) && shared_contours && !sun_disk_hit {
        rverbose!(2, "[WorldLighting] shared AA/penumbra: {} analytic cells, {} hard validation/fallback rays, {} spatial hard rays avoided (excludes contour construction and other fallback work)",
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
    // Live without sky light: vertex-lit props still need the traced lamps.
    let lamps_only = key.sky == 0 && !key.bake_sun && !key.locals.is_empty();
    let vertex_sky: Vec<VertexSkySample> = if key.sky == 2 || key.cached_texel != 0 || lamps_only {
        let unique = vertex_sky_receivers(geometry, key, lamps_only, &|p| scope.is_some_and(|s| !s.includes(p)));
        let rays: usize = if key.cached_texel != 0 {128} else {16};
        // Static receiver identity for the vertex disk caches. Lamp scalars and
        // the sky record are cached separately: a light-strength or category
        // edit reuses the sky rays and every unchanged fixture; a sun edit
        // reuses both. Sun flux stays live (it depends on direction/time).
        let receiver_hash = (key.run == 0 && key.debug_layers == 0 && !unique.is_empty()).then(|| {
            use std::hash::Hasher;
            let mut h = scene::FoldHasher::default();
            for (gpu_index, (source_index, normal, physical)) in &unique {
                h.write_u32(*gpu_index); h.write_usize(*source_index); h.write_u8(u8::from(*physical));
                h.write(bytemuck::cast_slice(&geometry.vertices[*source_index].position));
                h.write(bytemuck::cast_slice(&normal.to_array()));
                h.write_u32(patch_group_at(&geometry.patch_groups, *source_index as u32));
            }
            h.finish()
        });
        let receiver_normal = |normal: Vec3| { let n = normal.normalize_or_zero(); (n.length_squared() >= 0.5).then_some(n) };
        // Sky openness sum and sky transport response per receiver.
        let sky_disk = receiver_hash.filter(|_| key.sky == 2 || key.sky_transport)
            .and_then(|h| direct_bake_cache::vertex_sky(geometry, common_disk_key, key, unique.len(), h, rays));
        let sky_hit = sky_disk.as_ref().and_then(|d| d.read_layer()).and_then(|mut p| p.pop());
        let vertex_sky_hit = sky_hit.is_some();
        let sky_records: Vec<f32> = sky_hit.unwrap_or_else(|| {
            let records: Vec<[f32; 3]> = unique.par_iter().map(|&(gpu_index, (source_index, normal, _))| {
                let Some(normal) = receiver_normal(normal) else { return [0.0; 3]; };
                if cancel.load(Ordering::Relaxed) { return [0.0; 3]; }
                let patch_group = patch_group_at(&geometry.patch_groups, source_index as u32);
                let position = Vec3::from_array(geometry.vertices[source_index].position);
                let tangent = normal.cross(if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
                let bitangent = normal.cross(tangent);
                let origin = position + normal * 0.5;
                let mut open = 0.0;
                for i in 0..if key.sky == 2 { rays } else { 0 } {
                    let u = (i as f32 + 0.5) / rays as f32;
                    let phi = i as f32 * 2.399_963_1;
                    let radius = u.sqrt();
                    let direction = (tangent * (radius * phi.cos()) + bitangent * (radius * phi.sin())
                        + normal * (1.0 - u).sqrt()).normalize();
                    let distance = if key.visibility == SunVisibilityMode::Legacy {
                        Some(131072.0)
                    } else { sky.as_ref().and_then(|s| s.trace(origin, direction, 131072.0)) };
                    if let Some(distance) = distance { open += visibility(position, normal, patch_group, origin, direction, distance); }
                }
                let transport = if key.sky_transport {
                    cached_transport.and_then(|c| c.vertex_response(gpu_index)).unwrap_or_else(||
                        sky_transport::sample(position, normal, patch_group, gpu_index, false, solid.as_ref(), sky.as_ref(),
                            &bounce_normals, &transport_surface, cancel))
                } else { [-1.0; 2] };
                [open, transport[0], transport[1]]
            }).collect();
            let flat: Vec<f32> = records.into_iter().flatten().collect();
            if let Some(d) = sky_disk.as_ref() { d.write_layer(&[&flat], cancel); }
            flat
        });
        // Per-fixture scalar (lit * cutoff weight) at physical receivers. RGB is
        // summed in fixture order exactly as the former per-vertex loop did.
        let mut lamp_rgb = vec![[0.0f32; 3]; unique.len()];
        let (mut vertex_hits, mut vertex_misses) = (0u32, 0u32);
        if unique.iter().any(|(_, (_, _, physical))| *physical) {
            for (li, (_, light)) in key.locals.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) { break; }
                let shape = key.local_shapes.get(li).and_then(Option::as_ref);
                // Bounds only decide whether a cache file is worth keeping;
                // the trace itself still visits every receiver as before.
                let (lo, hi) = if matches!(key.local_method, 2 | 3) { super::lightmap_local::gpu_fixture_bounds(light, shape) } else { super::lightmap_local::fixture_bounds(light, shape) };
                let reaches = unique.iter().any(|(_, (source_index, _, physical))| *physical && {
                    let p = Vec3::from_array(geometry.vertices[*source_index].position);
                    p.cmpge(lo).all() && p.cmple(hi).all()
                });
                let disk = receiver_hash.filter(|_| reaches)
                    .and_then(|h| direct_bake_cache::vertex_fixture(geometry, common_disk_key, key, li, unique.len(), h));
                let scalar = match disk.as_ref().and_then(|d| d.read_layer()).and_then(|mut p| p.pop()) {
                    Some(scalar) => { vertex_hits += 1; scalar }
                    None => {
                        if disk.is_some() { vertex_misses += 1; }
                        let scalar: Vec<f32> = unique.par_iter().map(|&(_, (source_index, normal, physical))| {
                            let Some(normal) = receiver_normal(normal) else { return 0.0; };
                            if !physical || cancel.load(Ordering::Relaxed) { return 0.0; }
                            let position = Vec3::from_array(geometry.vertices[source_index].position);
                            let patch_group = patch_group_at(&geometry.patch_groups, source_index as u32);
                            let origin = position + normal * 0.5;
                            let weight=if matches!(key.local_method,2|3) {
                                super::lightmap_local::gpu_cutoff_weight(light,super::lightmap_local::fixture_unoccluded(light,shape,position,normal))
                            } else {1.0};
                            if weight<=0.0 {return 0.0;}
                            let (_, lit) = super::lightmap_local::fixture_irradiance(
                                light, shape, position, normal, key.aa,
                                |target| { let delta = target - origin; visibility(position, normal, patch_group, origin, delta.normalize_or_zero(), delta.length()) });
                            lit * weight
                        }).collect();
                        if let Some(d) = disk.as_ref() { d.write_layer(&[&scalar], cancel); }
                        scalar
                    }
                };
                for (rgb, &v) in lamp_rgb.iter_mut().zip(&scalar) { for c in 0..3 { rgb[c] += v * light.color[c]; } }
            }
        }
        if receiver_hash.is_some() {
            println!("[DIRECT FIXTURE CACHE] vertex receivers {}: sky {}, fixtures {vertex_hits} hits, {vertex_misses} misses",
                unique.len(), if sky_disk.is_none() { "unused" } else if vertex_sky_hit { "hit" } else { "miss" });
        }
        unique.into_par_iter().zip(lamp_rgb.into_par_iter()).enumerate().filter_map(|(slot, ((gpu_index, (source_index, normal, physical)), rgb))| {
            let vertex = &geometry.vertices[source_index];
            let patch_group = patch_group_at(&geometry.patch_groups, source_index as u32);
            let position = Vec3::from_array(vertex.position);
            let normal = receiver_normal(normal)?;
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let open = sky_records[slot * 3];
            let transport = [sky_records[slot * 3 + 1], sky_records[slot * 3 + 2]];
            let facing = normal.dot(toward).max(0.0);
            let direct_flux = if key.bake_sun && facing > 0.0 {
                let sample=StaticAoTexelSample {patch_group,position:position.to_array(),normal:normal.to_array()};
                // Vertex-lit models have no receiver chart; retain a small
                // finite-disc quadrature rather than borrowing a BSP contour.
                if distance_profile { fallback_flux(sample) } else { sun_flux(sample) }
            } else { 0.0 };
            let direct = if facing > 0.0 { (direct_flux / facing).clamp(0.0, 1.0) } else { 0.0 };
            let lamp_flux = [rgb[0], rgb[1], rgb[2], if physical { direct_flux.max(0.0) } else { -1.0 }];
            Some(VertexSkySample { gpu_index, authored_color: vertex.color,
                packed: pack_sky_normal(normal, open / rays as f32, direct), transport, lamp_flux })
        }).collect()
    } else { Vec::new() };
    if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }

    stage_marks.push(("vertex sky", Instant::now()));
    if overlap {progress.set(3,785);}
    let early_local = cpu_local.take().map(|bake| bake(&local_parallel_progress));
    Ok::<_,String>((pages, adaptive_pages, vertex_sky, early_local))
    };
    let (cpu_result, prepared_sky, gpu_local_result) = if overlap {
        println!("[DIRECT BAKE] overlap: CPU celestial/vertex{} | GPU sky{}", if matches!(key.local_method,3|7) {""} else {" + lamps"}, if matches!(key.local_method,3|7) {" then GPU lamps"} else {""});
        let start = Instant::now();
        progress.parallel.store(true,Ordering::Relaxed);
        let (cpu, (sky, lamps)) = rayon::join(cpu_work, || {
            let sky=prepare_sky(&sky_parallel_progress);
            let lamps=if sky.is_ok() && !cancel.load(Ordering::Relaxed) {gpu_local.take().map(|bake|bake(&local_parallel_progress))} else {None};
            (sky,lamps)
        });
        // Preserve monotonically increasing overall progress across the join.
        progress.done.fetch_max(progress.combined_done(),Ordering::Relaxed);
        progress.parallel.store(false,Ordering::Relaxed);
        println!("[DIRECT BAKE] parallel branch wall {:.3}s",start.elapsed().as_secs_f64());
        (cpu,Some(sky),lamps)
    } else {(cpu_work(),None,None)};
    let (pages, adaptive_pages, vertex_sky, cpu_local_result) = cpu_result?;
    if cancel.load(Ordering::Relaxed) {return Err("cancelled".into());}
    let early_local=cpu_local_result.or(gpu_local_result);
    if overlap {stage_marks.push(("parallel join (overlapping work; see individual wall times)",Instant::now()));}
    let mut transport = None;
    let mut sky_wall = std::time::Duration::ZERO;
    let mut sky_diagnostics = Vec::new();
    let sky_pages = if key.sky != 0 {
        // The previous 87% "EDGE AA" state hid all sky tracing time. Reserve
        // a measured interval for the sky's ambient hemisphere rays.
        // Direct visibility reuses the already completed sun/moon bake.
        progress.set(4, 785);
        let (charts, base_band_charts, base_visibility, sky_elapsed, sky_report) = match prepared_sky {
            Some(result) => result?,
            None => prepare_sky(progress)?,
        };
        sky_wall = sky_elapsed;
        sky_diagnostics=sky_report;
        println!("[DIRECT BAKE] sky preparation + openness wall: {:.3}s", sky_elapsed.as_secs_f64());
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
                hash.write_u32(triangle.patch_group);
                hash.write(bytemuck::cast_slice(&triangle.uvs));
            }
            let disk_key = hash.finish();
            (super::sky_openness_cache::path(cache, super::sky_openness_cache::TRANSPORT, disk_key), disk_key, cache.map_name.clone())
        });
        transport = sky_transport::bake(
            key, false, cached_transport, receivers, solid.as_ref(), sky.as_ref(), &bounce_normals,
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
    let (local, local_totals, adaptive_local, lamp_disk_hit, lamp_elapsed, save_elapsed) = match early_local {
        Some(result) => result?,
        None => {let bake=serial_local.take().ok_or("local bake did not complete")?;bake(progress)?},
    };
    println!("[DIRECT BAKE] local lamps wall {:.3}s, lamp cache save {:.3}s",lamp_elapsed.as_secs_f64(),save_elapsed.as_secs_f64());
    if !overlap {
        let end=Instant::now();
        stage_marks.push(("local lamps",end-save_elapsed));
        stage_marks.push(("lamp cache save",end));
    } else {stage_marks.push(("local lamps (already overlapped)",Instant::now()));}
    progress.set(6, 955);
    if cancel.load(Ordering::Relaxed) {
        Err("cancelled".into())
    } else {
        let stages=stage_marks.windows(2).map(|w|format!("{} {:.3}s",w[1].0,(w[1].1-w[0].1).as_secs_f64())).collect::<Vec<_>>();
        println!("[SUN LIGHTMAP] bake stages: {}",stages.join(", "));
        let photon_summary=photon_stats.summary(local_photons::Model::from_method(key.local_method));
        if let Some(summary)=&photon_summary {println!("{summary}");}
        if key.run&1!=0 {
            let mut report=vec![format!("direct method={}, sky method={}, AA={}, overlapping={}, worker wall={:.3}s",key.local_method,key.sky_method,key.aa,overlap,stage_marks[0].1.elapsed().as_secs_f64()),
                format!("sky preparation + openness wall: {:.3}s",sky_wall.as_secs_f64()),
                format!("local lamps wall: {:.3}s, cache save: {:.3}s",lamp_elapsed.as_secs_f64(),save_elapsed.as_secs_f64()),
                "Stage intervals (overlapping branches must not be summed as independent wall times):".into()];
            report.extend(stages);
            report.extend(photon_summary);
            report.extend(sky_diagnostics);
            if let Some(gpu)=gpu.as_ref(){report.push(gpu.timing_summary());}
            crate::renderer::light_bench::write_direct_report(key.run,&report);
        }
        let local_totals = local_totals.iter().map(|planes| pack_lamp_sum(planes)).collect();
        Ok(BakeOutput { sun: pages, adaptive_sun: adaptive_pages, adaptive_local, local, local_totals, local_disk_hit: lamp_disk_hit, sky: sky_pages, vertex_sky, transport })
    }
}

/// One lamp-sum page (R, G, B planes) as shared-exponent RGB: a third of the GPU memory, and off by
/// at most 1/512 of the brightest channel.
fn pack_lamp_sum(planes: &[f32]) -> Vec<u32> {
    let texels = planes.len() / 3;
    if texels == 0 { return Vec::new(); }
    let (red, rest) = planes.split_at(texels);
    let (green, blue) = rest.split_at(texels);
    (red, green, blue).into_par_iter().map(|(&r, &g, &b)| rgb9e5([r, g, b])).collect()
}

/// The `Rgb9e5Ufloat` encoding; negative and NaN channels become 0.
fn rgb9e5(rgb: [f32; 3]) -> u32 {
    const MAX: f32 = 65408.0;
    let rgb = rgb.map(|v| if v > 0.0 { v.min(MAX) } else { 0.0 });
    let brightest = rgb[0].max(rgb[1]).max(rgb[2]);
    // floor(log2) from the float's own exponent bits.
    let log2 = (brightest.to_bits() >> 23) as i32 - 127;
    let mut exponent = log2.max(-16) + 16;
    let scale = |exponent: i32| 2f32.powi(24 - exponent);
    if (brightest * scale(exponent)).round() >= 512.0 { exponent += 1; }
    let [r, g, b] = rgb.map(|v| (v * scale(exponent)).round() as u32);
    r | g << 9 | b << 18 | (exponent as u32) << 27
}

// Flux pages share a storage format; sky normals and transport deliberately do not.
fn upload_sun_flux_page(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    [width, height, depth_or_array_layers]: [u32; 3],
    dimension: Option<wgpu::TextureViewDimension>,
    format: wgpu::TextureFormat,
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
            format,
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
        self.poll_glow_fit();
        // Cached static illumination needs flux/occlusion even when moving
        // shadows are Off or Blob. Only its DIRECTION is part of the key;
        // moving the intensity slider must not re-raytrace static geometry.
        let sun = if self.sun_override {
            self.relit_celestial()
        } else {
            self.authored_sun()
        };
        let fully_realtime = self.fully_realtime_world();
        let bake_sun = needs_static_replacement_sun(
            self.baked_sun_cache, self.baked_sun_debug_mode, self.cascaded_shadow_mode.is_csm(),
            self.relighting_mode, self.sun_override,
        );
        // Disk retention only; read before `self.world` is borrowed mutably.
        let sun_authored = bake_sun && sun.direction == self.authored_sun().direction;
        let cached_texel = if self.sun_override && self.relighting_mode == 1 { crate::renderer::cached_world_texel() } else { 0 };
        // Do not resample the authored lightmap merely by selecting Cached
        // mode when all replacement sunlight/shadow/sky effects are disabled.
        let bake_sun = bake_sun && (cached_texel == 0 || self.baked_sun_debug_mode != 0
            || self.sun_lighting || (self.sun_override && self.blue_water_night())
            || self.sun_shadow_strength > 0.0 || (self.sky_world_bake_ab != 0 && self.sky_world_lighting_strength > 0.0));
        // Cloud cover no longer widens the traced sun cone: a 5-13 ray cone
        // reproduces each caster as stacked hard edges. Overcast instead dims
        // the direct sun (relight_direct_fraction) so shadows read brighter,
        // and the clear-sky penumbra path is kept. No rebake on cloud edits.
        let cloud_coverage_steps = 0u8;
        let angular_diameter_cdeg = if bake_sun && cached_texel != 0 {
            let (stored, size) = if self.sun_override && self.blue_water_night() {
                (self.baked_moon_angular_diameter, self.blue_water_environment.moon_size)
            } else {
                (self.baked_sun_angular_diameter, self.blue_water_environment.sun_size)
            };
            let diameter = crate::ui::VideoSettings::shadow_diameter(stored, size);
            (diameter.clamp(0.0,4.0)*100.0).round() as u16
        } else {0};
        let light_sources = self.added_map_light_sources();
        let light_strengths = self.added_map_light_strengths;
        // Live too: map lamps do not move, so their traced light is the same there.
        let bake_local = light_sources != 0 && self.baked_sun_debug_mode == 0;
        // Live keeps its sky receivers at the authored size: only the lamps get
        // the cached density and its fine edge tiles.
        let local_texel = if fully_realtime && bake_local { crate::renderer::cached_world_texel() } else { cached_texel };
        let light_estimate = if bake_local { self.glow_estimate_key() } else { (0, 0) };
        let estimate_mode = self.glow_light_estimate;
        let debug_layers = if bake_sun && matches!(self.lightmap_signal, 7 | 8) {
            self.lightmap_signal
        } else { 0 };
        // Protected rooms still need a one-shot *direction-independent* sky
        // openness/transport bake in Realtime. The dynamic sun itself remains
        // live CSM. Do not couple sky receiver preparation to sun tracing.
        let sky = if (self.baked_sun_cache || self.relighting_mode == 1 || fully_realtime) && self.baked_sun_debug_mode == 0
            && self.sun_override && self.sky_world_bake_ab != 0
            && self.sky_world_lighting_strength > 0.0
            && (bake_sun || self.relighting_mode == 1 || fully_realtime) {
            2
        } else { 0 };
        let sky_transport = sky == 2 && self.sky_world_light_isolation && !fully_realtime;
        let sky_method = if sky == 2 {
            if self.baked_sky_method == 1 && !self.device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {0}
            else {self.baked_sky_method}
        } else { 0 };
        let trace_direction = static_trace_direction(bake_sun, sun.direction);
        let aa = if bake_sun || bake_local { self.baked_sun_aa } else { 0 };
        let requested_local_method = if bake_local || (bake_sun && self.baked_local_method==2) { self.baked_local_method } else {0};
        // Key the actual backend, not the requested GPU mode on unsupported adapters.
        let local_method = if matches!(requested_local_method, 2 | 3 | 7)
            && !self.device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
            0
        } else { requested_local_method };
        let run=crate::renderer::direct_bake_request();
        let terminator = (bake_sun || bake_local) && self.sun_terminator;
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let state = &mut world.static_sun;
        if (!bake_sun && sky == 0 && !bake_local && (cached_texel == 0 || (self.baked_indirect_scale == 1.0 && self.relight_ambient_auto))) || world.source_map || state.geometry.is_none() {
            direct_bake_cache::remember(state);
            state.transport = None;
            state.sky_transport.clear();
            state.pending = None;
            state.key = None;
            state.bake_started = None;
            state.flux.clear();
            state.adaptive_sun.clear();
            state.local_flux.clear();
            state.adaptive_local.clear();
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
                k.run == run && k.cached_texel == cached_texel && k.local_texel == local_texel && k.direction == trace_direction
                    && k.cloud_coverage_steps == cloud_coverage_steps
                    && k.angular_diameter_cdeg == angular_diameter_cdeg
                    && k.bake_sun == bake_sun
                    && k.aa == aa
                    && k.normals == self.sun_receiver_normals
                    && k.terminator == terminator
                    && k.debug_layers == debug_layers
                    && k.sky == sky
                    && k.sky_method == sky_method
                    && k.sky_transport == sky_transport
                    && k.local_method == local_method
                    && k.local_sources
                        == if bake_local {
                            light_sources
                        } else {
                            0
                        }
                    && k.local_strengths == if bake_local { light_strengths } else { [0; 4] }
                    && k.local_estimate == light_estimate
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
                .map(|(index, light)| (index, super::lightmap_local::scaled_bake_source(light, light_sources, light_strengths,
                    super::glow_estimate::fixture_gain(estimate_mode, &world.glow_grid_gains, &world.glow_fit.gains, index, &light))))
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
            super::cached_world_layout::direct_sizes(triangles, &base, cached_texel, aa, &self.device.limits())
        } else { base.clone() };
        let generated_local = if local_texel != cached_texel {
            let triangles = world.static_ao_source.as_ref().map_or(state.geometry.as_ref().unwrap().receivers.as_slice(), |source| source.lightmap_triangles.as_slice());
            super::cached_world_layout::direct_sizes(triangles, &base, local_texel, aa, &self.device.limits())
        } else { generated.clone() };
        let key = Key {
            run,
            cached_texel,
            local_texel,
            sun_authored,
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
            sky_method,
            sky_sizes: if sky == 2 { generated.clone() } else { Vec::new() },
            sky_transport,
            lamp_shape_hash,
            local_method,
            local_sources: if bake_local {
                light_sources
            } else {
                0
            },
            local_strengths: if bake_local { light_strengths } else { [0; 4] },
            local_estimate: light_estimate,
            local_sizes: super::lightmap_local::output_sizes(
                &generated_local,
                locals.len(),
                self.device.limits().max_texture_dimension_2d,
            ),
            local_total_sizes: super::lightmap_local::total_sizes(
                &generated_local,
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
        if key.run==0 && direct_bake_cache::restore(state, &key) {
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
                    // Rebuild is a one-shot request. Retain the completed pages
                    // as ordinary cache products; a benchmark stays cold until
                    // the user explicitly leaves it, for same-view capture.
                    let mut key=key;
                    if key.run!=0 && key.run&1==0 && crate::renderer::finish_direct_rebuild(key.run) {key.run=0;}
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
                            [size[0], size[1] * 2, 1], None, wgpu::TextureFormat::R32Float, bytemuck::cast_slice(pixels),
                        )
                    }).collect();
                    state.adaptive_sun = pages.adaptive_sun.into_iter().zip(&key.sizes)
                        .map(|(p,&size)| if adaptive_sun::valid(size,&p) { Arc::<[u32]>::from(p) } else { Arc::<[u32]>::from(Vec::new()) }).collect();
                    // Reused pages stay installed (their inputs are unchanged).
                    if !reuse.local {
                        state.adaptive_local=pages.adaptive_local.into_iter().zip(&key.local_total_sizes)
                            .map(|(p,&size)|if adaptive_sun::valid_local(size,&p){Arc::<[u32]>::from(p)}else{Arc::<[u32]>::from(Vec::new())}).collect();
                        state.local_flux = pages.local.iter().zip(&key.local_sizes).map(|(pixels, size)| {
                            upload_sun_flux_page(
                                &self.device, &self.queue, "baked per-light local irradiance",
                                [size[0], size[1], (key.locals.len().min(super::lightmap_local::MAX_LAYERS) + 3) as u32],
                                Some(wgpu::TextureViewDimension::D2Array), wgpu::TextureFormat::R32Float, bytemuck::cast_slice(pixels),
                            )
                        }).collect();
                        state.local_totals = pages.local_totals.iter().zip(&key.local_total_sizes).map(|(pixels, size)| {
                            upload_sun_flux_page(
                                &self.device, &self.queue, "baked local irradiance RGB sum",
                                [size[0], size[1], 1],
                                Some(wgpu::TextureViewDimension::D2Array), wgpu::TextureFormat::Rgb9e5Ufloat, bytemuck::cast_slice(pixels),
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
                    if !state.vertex_sky.is_empty() {
                        rverbose!(1, "[SUN LIGHTMAP] static BSP vertex receivers: {} ({} cached relit)", state.vertex_sky.len(), state.vertex_sky.iter().filter(|v| v.lamp_flux[3] >= 0.0).count());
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
                        rverbose!(1, "[WorldLighting] distance-aware sun/moon penumbra: {:.2} degrees, single hard ray + sparse contour profile", f32::from(key.angular_diameter_cdeg)/100.0);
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
            let transport = state.transport.as_ref().filter(|_|key.run==0).map(Arc::clone);
            let gpu_device=self.device.clone();let gpu_queue=self.queue.clone();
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
            let workers = bake_worker_count(0, 1);
            let started = Instant::now();
            match std::thread::Builder::new()
                .name("static-sun-lightmap".into())
                .spawn(move || {
                    let pool = rayon::ThreadPoolBuilder::new()
                        .num_threads(workers)
                        .build();
                    let result = pool.map_err(|e| e.to_string()).and_then(|pool| {
                        pool.install(|| trace_reusing(&geometry, &worker_key, &worker_cancel, &worker_progress, transport.as_ref(), reuse, Some((&gpu_device,&gpu_queue))))
                    });
                    let _ = tx.send(result);
                }) {
                Ok(_) => {
                    state.bake_started = Some(started);
                    state.bake_workers = workers;
                    println!("[SUN LIGHTMAP] bake started: {} workers, AA {}, normals {}, terminator {}, debug layers {}, sky {}, local method {}, cold request {}, reusing lamps {} sky normals {}", workers, key.aa, key.normals, u8::from(key.terminator), key.debug_layers, key.sky, key.local_method, key.run, reuse.local, reuse.sky);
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
            let local_work = pending.progress.local_work.load(Ordering::Relaxed);
            if local_work != 0 {
                return (local_work - 1, SunBakeStage::Local);
            }
            if pending.progress.parallel.load(Ordering::Relaxed) {
                return (pending.progress.combined_done(), SunBakeStage::Parallel);
            }
            let stage = match pending.progress.stage.load(Ordering::Relaxed) {
                2 => SunBakeStage::Tracing,
                3 => SunBakeStage::Refining,
                4 => SunBakeStage::SkyVisibility,
                5 => return (0, SunBakeStage::Local),
                6 => SunBakeStage::Uploading,
                _ => SunBakeStage::Preparing,
            };
            return (pending.progress.done.load(Ordering::Relaxed).min(980), stage);
        }
        if state.key.is_some() {
            let composed = world.baked_sun_cache.as_ref().is_some_and(|c| c.active && c.has_composition());
            if composed {
                if let Some(key)=state.key.as_ref().filter(|k|k.run&1!=0 && k.run==crate::renderer::direct_bake_request()) {crate::renderer::light_bench::ready(key.run);}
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
        if let Some(key)=state.failed.as_ref() { if key.run&1!=0 && key.run==crate::renderer::direct_bake_request() {crate::renderer::light_bench::fail(key.run);} return (0, SunBakeStage::Failed); }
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
    // Stable lighting dependency, never the session generation/benchmark nonce.
    pub(in crate::renderer) fn gi_direct_ready(&self)->bool {
        self.pending.is_none() && self.key.as_ref().is_some_and(|k|k.debug_layers==0&&k.sky!=0) && !self.sky_normals.is_empty()
    }
    pub(in crate::renderer) fn gi_direct_key(&self, local: bool, sun: bool) -> Option<u64> {
        if !self.gi_direct_ready(){return None;}
        let mut key=self.key.as_ref()?.clone();
        key.run=0;
        // The adapter consumes completed RGB/flux pages, not menu switches.
        // Effective lights already include enabled-source precedence and gain.
        key.local_sources=0; key.local_strengths=[0;4]; key.local_estimate=(0,0);
        if !local {key.locals.clear();key.local_shapes.clear();key.local_sizes.clear();key.local_total_sizes.clear();key.lamp_shape_hash=0;}
        if !sun {key.bake_sun=false;key.sun_authored=false;key.direction=[0.0,-1.0,0.0];key.cloud_coverage_steps=0;key.angular_diameter_cdeg=0;}
        // Keep local_method even for sun-only inputs: method 2 changes the sun estimator.
        let mut h=scene::FoldHasher::default();
        use std::hash::Hasher;
        h.write_u64(direct_bake_cache::version());
        h.write_u8(u8::from(local));h.write_u8(u8::from(sun));
        h.write(format!("{key:?}").as_bytes());
        Some(h.finish())
    }
    pub(in crate::renderer) fn gi_direct_components(&self)->(bool,bool) {
        let Some(key)=self.key.as_ref() else{return (false,false)};
        // Do not substitute a differently filtered lamp population.
        let local=key.local_method==3 && self.local_ready()
            && key.locals.iter().all(|(_,l)|l.surface_lighting && matches!(l.falloff,scene::DynamicLightFalloff::Smooth|scene::DynamicLightFalloff::InverseSquare));
        (local,key.bake_sun && self.ready())
    }
    pub(in crate::renderer) fn capture_pending(&self) -> bool {
        self.pending.is_some()
    }
    pub(in crate::renderer) fn local_ready(&self) -> bool {
        self.local_from.is_some() && !self.local_flux.is_empty() && !self.local_totals.is_empty()
            && !self.local_lights.is_empty()
    }
    pub(in crate::renderer) fn bake_pending(&self) -> bool {
        self.pending.is_some()
    }
    pub(in crate::renderer) fn bake_failed(&self) -> bool {
        self.failed.is_some()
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
    #[test]
    fn concurrent_bake_progress_does_not_count_unstarted_stages() {
        let p=super::BakeProgress::default();
        use std::sync::atomic::Ordering;
        p.done.store(40,Ordering::Relaxed);
        assert_eq!(p.combined_done(),40);
        p.parallel_sky_done.store(835,Ordering::Relaxed);
        p.parallel_local_done.store(930,Ordering::Relaxed);
        assert_eq!(p.combined_done(),105);
        p.done.store(785,Ordering::Relaxed);
        p.parallel_sky_done.store(885,Ordering::Relaxed);
        p.parallel_local_done.store(950,Ordering::Relaxed);
        assert_eq!(p.combined_done(),920);
    }
    use super::*;

    #[test]
    fn sky_and_local_cache_keys_ignore_live_sun_edits_but_baked_sun_does_not() {
        assert!(needs_static_replacement_sun(true, 0, false, 1, true),
            "Baked static sunlight must not depend on player shadows");
        assert!(!needs_static_replacement_sun(true, 0, false, 2, true));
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
    fn reversed_patch_tags_require_unique_opposite_source_ranges() {
        let mut vertices = Vec::new();
        for (height, normal) in [(0.0, Vec3::Y), (1.0, -Vec3::Y), (1.0, -Vec3::Y)] {
            for position in [[0.0, height, 0.0], [4.0, height, 0.0], [0.0, height, 4.0]] {
                vertices.push(GpuVertex { position, normal: normal.to_array(), uv: [0.0; 2],
                    lightmap_uv: [0.0; 2], color: [1.0; 4], alpha_cutoff: 0.0 });
            }
        }
        let groups = reversed_patch_groups(&vertices, vec![0..3, 3..6]);
        assert_eq!(groups.len(), 2);
        assert_eq!(patch_group_at(&groups, 0), 1);
        assert_eq!(patch_group_at(&groups, 3), 2);
        assert_eq!(patch_group_at(&groups, 6), 0, "unlisted brush geometry stays solid");
        assert!(reversed_patch_groups(&vertices, vec![0..3, 3..6, 6..9]).is_empty());
    }

    #[test]
    fn curved_bsp_receivers_smooth_only_matching_shared_edges() {
        use crate::renderer::StaticAoLightmapTriangle;
        let a = StaticAoLightmapTriangle {
            material: 7,
            texture: 0,
            owner: 1,
            patch_group: 0,
            positions: [[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]],
            normals: [[0.0, 1.0, 0.0]; 3],
            uvs: [[0.1, 0.1], [0.2, 0.1], [0.1, 0.2]],
        };
        let b = StaticAoLightmapTriangle {
            material: 7,
            texture: 1, // Different chart is fine if geometry/material connect.
            owner: 2,
            patch_group: 0,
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
                material, texture: 0, owner: material, patch_group: 0,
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
        let batches = vec![floor.clone(), roof, sky];
        let receivers = Arc::new(collect_relight_receivers(&vertices, &batches, &[]));
        let geometry = Geometry::new(
            vertices,
            batches,
            Arc::new(vec![]),
            &map.material_debug,
            3,
            mapping,
            Vec::new(),
            receivers,
        );
        let key = Key {
            run:0,
            cached_texel: 0,
            local_texel: 0,
            sun_authored: false,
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
            sky_method: 0,
            sky_sizes: Vec::new(),
            sky_transport: false,
            local_method: 0,
            local_sources: 0,
            local_strengths: [0; 4],
            local_estimate: (0, 0),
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
        let mut mover_geometry = geometry.clone();
        mover_geometry.batches.swap(1, 2);
        mover_geometry.world_batch_count = 2;
        let mover = trace(&mover_geometry, &key, &cancel, &progress, None).unwrap().sun;
        assert_eq!(mover[0][4 * 32 + 4], 1.0, "a mover's compiled pose casts no baked shadow");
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
        assert!(sky_transport::bake(&legacy_key, false, Some(transport), &[], None, None, &[],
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
        assert!(same_local_inputs(&local_key, &Key { direction: [1.0, 0.0, 0.0], ..local_key.clone() }));
        assert!(!same_local_inputs(&local_key, &Key { local_method: 1, ..local_key.clone() }));
        assert!(!same_local_inputs(&local_key, &Key { aa: (local_key.aa+1)%4, ..local_key.clone() }));
        assert!(!same_local_inputs(&local_key, &Key { normals: (local_key.normals+1)%3, ..local_key.clone() }));
        assert!(!same_local_inputs(&local_key, &Key { terminator: !local_key.terminator, ..local_key.clone() }));
        let baked = trace(&geometry, &local_key, &cancel, &progress, None).unwrap();
        assert_eq!(pack_lamp_sum(&baked.local[0][32*32*2..]), baked.local_totals[0],
            "matching-resolution moving-shadow and composed RGB use identical flux");
        let local = baked.local;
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
