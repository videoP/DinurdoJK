//! Tesseract HMM (heightmap meshing) for the static BSP world.
//!
//! Faithful port of Big-Onche/Tesseract-Sauerbraten
//! 2840c2bb35e992056b2c925011ec9089e4084575 src_sauerract/renderer/hmm.cpp:
//! source generation (hmm/source.rs), the source cache (hmm/cache.rs) and
//! boundary classification plus projection (hmm/project.rs).
//!
//! Map load classifies every boundary once (`prepare`). Projection is
//! streamed like upstream's regions: the renderer (renderer/world/hmm.rs)
//! asks `HmmBuilder` for the units within `hmmdistance`, keeps them inside
//! upstream's 192 MiB residency and fades them with upstream's distance
//! formula. A JKA BSP surface takes the place of upstream's octree region;
//! complete tiles are expanded instead of drawn as GPU instances.

pub mod algorithm;
pub mod cache;
pub mod normal;
pub mod project;
pub mod simplify;
pub mod source;

use super::{GpuVertex, HmmAlgorithm, HmmSettings, render_position};
use crate::materials::{MaterialStage, StageTexture, SurfaceMaterial, Textures};
use cache::{Options, Request, Resolver, SourceEntry};
use glam::Vec3;
use jka_assets::pk3::AssetSearchPath;
use jka_assets::shader::TcGen;
use project::{Corner, HmmBatch, Projected};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
/// Upstream `Slot::defaulthmmthreshold`.
const DEFAULT_THRESHOLD: f32 = 0.04;
/// Upstream `maxmeshquality`.
const MAX_QUALITY: u8 = 2;
/// world.cfg `parallaxscale` default (0.06, -0.03), times world units per UV.
const PARALLAX_SCALE: [f32; 2] = [0.06, -0.03];
/// Version of the generated-height synthesis, part of its cache key.
const GENERATED_HEIGHT_KIND: &str = "generated-rend2-v1";
/// Version of the normal-map integration (hmm/normal.rs), part of its cache key.
/// Bump with any change to its constants or algorithm; max_tex_size is already
/// in every settings hash, and the content hash covers the normal's pixels.
const AUTHORED_NORMAL_KIND: &str = "authored-normal-integrated-v1";

fn hash_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
    }
    hash
}

fn hash_word(hash: u64, word: u32) -> u64 {
    hash_bytes(hash, &word.to_le_bytes())
}

/// Upstream `currentoptions` for the default slot threshold.
fn options(settings: HmmSettings) -> Options {
    let quality = settings.quality.min(MAX_QUALITY);
    let divisor = 1_u32 << (MAX_QUALITY - quality);
    Options {
        // The error threshold also reduces refinement on sources that stop before the triangle cap.
        max_error: (DEFAULT_THRESHOLD * settings.threshold() * divisor as f32).min(1.0),
        max_triangles: (settings.max_tris / divisor) as i32,
        quality,
        hmm_max_tris: settings.max_tris,
        max_tex_size: settings.max_tex_size,
        threads: usize::from(settings.threads),
        algorithm: settings.algorithm,
    }
}

/// JKA equivalent of upstream `supportedmaterial`: one static base image whose
/// texture coordinates are the authored vertex UVs (no scroll or other tcMod),
/// drawn as an opaque surface. Lightmap modulation stages are allowed; a
/// multi-stage shader is meshed from its detail stage (see below).
fn base_stage(m: &SurfaceMaterial) -> Result<&MaterialStage, &'static str> {
    if m.hidden || m.sky || m.fog_volume || m.force_sight_only {
        return Err("hidden/sky/fog");
    }
    if m.water || m.water_deformed || m.acid_slime || m.thermal_lava {
        return Err("liquid");
    }
    if m.authored_translucent || m.offset || m.sort.is_some_and(|s| s >= 5.0) {
        return Err("translucent or polygonOffset");
    }
    if m.planar_reflection || m.glass_promotion {
        return Err("reflection or glass");
    }
    if m.auto_sprite || m.auto_sprite2 || !m.deforms.is_empty() || m.foliage_wind {
        return Err("deformVertexes");
    }
    if m.cull != crate::materials::CullMode::Back {
        return Err("two-sided or front-culled");
    }
    if m.grass.is_some() || !m.surface_sprite_effects.is_empty() {
        return Err("surface sprites");
    }
    // A standalone blended stage is not an opaque surface.
    if !m.stages.iter().any(|s| s.blend.is_none()) {
        return Err("no opaque stage");
    }
    let images = || m.stages.iter().filter(|s| matches!(s.texture, StageTexture::Image(_)));
    let image = if images().nth(1).is_none() {
        // One image: upstream's single diffuse slot.
        let image = images().next().ok_or("no image stage")?;
        if m.stages.iter().any(|s| s.glow || s.depth_test_disabled || matches!(s.texture, StageTexture::White)) {
            return Err("glow/depthFunc/white stage");
        }
        if m.stages.iter().any(|s| !matches!(s.tc_gen, TcGen::Base | TcGen::Lightmap)) {
            return Err("tcGen");
        }
        image
    } else {
        // JKA adaptation (upstream materials have one diffuse slot): a
        // multi-stage shader is meshed from the stage that carries its surface
        // detail, the same stage that gets parallax/PBR. Every other stage
        // draws on the same relief vertices, so its blend, tcGen, tcMod or glow
        // does not affect the mesh. Priority: the stage with an authored height
        // map, then the opaque base image, then the first base-UV image (the
        // `GL_DST_COLOR GL_ZERO` texture pass after a lightmap pass).
        let base_uv = |s: &&MaterialStage| s.tc_gen == TcGen::Base;
        images()
            .filter(base_uv)
            .find(|s| s.enhancements.height_texture.is_some())
            .or_else(|| images().filter(base_uv).find(|s| s.blend.is_none()))
            .or_else(|| images().find(base_uv))
            .ok_or("no base-UV image stage")?
    };
    if image.tc_gen != TcGen::Base {
        return Err("tcGen");
    }
    // The meshed stage's UVs must be the authored vertex UVs, unanimated and
    // without holes (the other stages are free).
    if image.animation.is_some() || (images().nth(1).is_none() && m.stages.iter().any(|s| s.animation.is_some())) {
        return Err("animMap");
    }
    if !image.tc_mods.is_empty() || (images().nth(1).is_none() && m.stages.iter().any(|s| !s.tc_mods.is_empty())) {
        return Err("tcMod");
    }
    if image.alpha_cutoff != 0.0 || (images().nth(1).is_none() && m.stages.iter().any(|s| s.alpha_cutoff != 0.0)) {
        return Err("alphaFunc");
    }
    Ok(image)
}

/// Height bytes of one source and its cache identity.
struct Height {
    resource: String,
    kind: &'static str,
    samples: Vec<u8>,
    width: u32,
    height: u32,
    alias: Option<(String, u64, u64)>,
}

enum Found {
    Ready(Arc<SourceEntry>),
    /// A mesh found through the in-memory alias of an integrated normal map.
    ReadyNormal(Arc<SourceEntry>),
    Height(Height),
    Missing(&'static str),
}

/// r_hmmHeightFromNormal state and its map-preparation counters.
#[derive(Default)]
struct NormalSource {
    enabled: bool,
    /// Largest integration grid edge: r_hmmMaxTexSize, capped by the integrator.
    max_size: u32,
    integrated: usize,
    flat: usize,
    /// Authored normal maps that were unreadable, undecodable or not normals.
    rejected: usize,
    /// Integration only (decode, scale, solve), separate from meshing.
    ms: f64,
}

/// Relief from an authored normal-only map (r_hmmHeightFromNormal, r_hmm 2).
/// `None` when the material has no usable authored normal, so the caller runs the
/// Rend2 fallback unchanged. Never uses a Rend2-generated normal: the bytes are
/// read from the asset providers, not from the registered textures.
fn height_from_normal(
    stage: &MaterialStage,
    base: usize,
    textures: &Textures,
    assets: &mut AssetSearchPath,
    resolver: &mut Resolver,
    normal: &mut NormalSource,
) -> Option<Found> {
    let (name, bytes) = textures.read_authored_normal(assets, base, stage.enhancements.authored_normal.as_deref())?;
    let (found, alias) = resolver.alias(&name, AUTHORED_NORMAL_KIND, &bytes);
    if let Some(entry) = found {
        rverbose!(1, "[HMM] normal source {name}: mesh cache hit, no integration");
        return Some(Found::ReadyNormal(entry));
    }
    let started = std::time::Instant::now();
    // Linear data: no sRGB decode, no mip chain.
    let Ok(image) = crate::materials::decode_texture_data_with_color_space(&name, &bytes, false, false, false) else {
        normal.rejected += 1;
        rverbose!(1, "[HMM] normal source {name}: undecodable, using the Rend2 height");
        return None;
    };
    let texels = image.width as usize * image.height as usize;
    let Some(rgba) = image.rgba.get(..texels.checked_mul(4)?) else {
        normal.rejected += 1;
        return None;
    };
    let plane = |channel: usize| rgba.chunks_exact(4).map(|pixel| pixel[channel]).collect::<Vec<u8>>();
    let limit = normal.max_size.min(normal::INTEGRATION_LIMIT);
    let (x_plane, width, height) = source::prepare_heightmap(plane(0), image.width, image.height, limit);
    let (y_plane, _, _) = source::prepare_heightmap(plane(1), image.width, image.height, limit);
    let Some(integrated) = normal::integrate(&x_plane, &y_plane, width, height) else {
        normal.rejected += 1;
        rverbose!(1, "[HMM] normal source {name}: not a usable normal map, using the Rend2 height");
        return None;
    };
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    normal.ms += ms;
    normal.integrated += 1;
    normal.flat += usize::from(integrated.flat);
    rverbose!(
        1,
        "[HMM] normal source {name}: integrated {}x{} -> {}x{} in {ms:.1} ms, peak {:.2} texels{}",
        image.width,
        image.height,
        width,
        height,
        integrated.peak_texels,
        if integrated.flat { " (flat)" } else { "" }
    );
    Some(Found::Height(Height {
        resource: name,
        kind: AUTHORED_NORMAL_KIND,
        samples: integrated.samples,
        width,
        height,
        alias: Some(alias),
    }))
}

/// Upstream `preparesourcemesh`: find the material's height image. JKA has no
/// TEX_DEPTH slot; heights come from the PBR material's height texture when
/// r_pbr loaded it, otherwise from the same `_nh` (alpha) / `_height` (red)
/// companions read here without registering them, otherwise (r_hmm 2 with
/// r_hmmHeightFromNormal) from the integrated authored normal map, otherwise
/// (r_hmm 2) from the Rend2 generated-normal height of the diffuse image.
fn find_height(
    stage: &MaterialStage,
    base: usize,
    textures: &Textures,
    assets: &mut AssetSearchPath,
    resolver: &mut Resolver,
    generate: bool,
    normal: &mut NormalSource,
) -> Found {
    if let Some(index) = stage.enhancements.height_texture {
        let (channel, kind) = if stage.enhancements.height_from_alpha { (3, "authored-alpha") } else { (0, "authored-red") };
        return match textures.image_channel(index, channel) {
            Some((samples, width, height)) => Found::Height(Height {
                resource: textures.images[index].label.clone(),
                kind,
                samples,
                width,
                height,
                alias: None,
            }),
            None => Found::Missing("height texture unreadable"),
        };
    }
    if let Some((name, bytes, alpha)) = textures.read_height_companion(assets, base) {
        let kind = if alpha { "authored-alpha" } else { "authored-red" };
        let (found, alias) = resolver.alias(&name, kind, &bytes);
        if let Some(entry) = found {
            return Found::Ready(entry);
        }
        let Ok(image) = crate::materials::decode_texture_data_with_color_space(&name, &bytes, false, false, false) else {
            return Found::Missing("height companion undecodable");
        };
        let texels = image.width as usize * image.height as usize;
        let channel = if alpha { 3 } else { 0 };
        let Some(rgba) = image.rgba.get(..texels * 4) else { return Found::Missing("height companion undecodable") };
        return Found::Height(Height {
            resource: name,
            kind,
            samples: rgba.chunks_exact(4).map(|pixel| pixel[channel]).collect(),
            width: image.width,
            height: image.height,
            alias: Some(alias),
        });
    }
    if !generate {
        return Found::Missing("no height map (r_hmm 2 generates one)");
    }
    if normal.enabled {
        if let Some(found) = height_from_normal(stage, base, textures, assets, resolver, normal) {
            return found;
        }
    }
    match textures.generated_height(base) {
        Some((samples, width, height)) => Found::Height(Height {
            resource: textures.images[base].label.clone(),
            kind: GENERATED_HEIGHT_KIND,
            samples,
            width,
            height,
            alias: None,
        }),
        None => Found::Missing("base image unreadable"),
    }
}

/// Source meshes per BSP shader, from cache, disk or generation.
pub(super) fn material_sources(
    root: &Path,
    materials: &[SurfaceMaterial],
    textures: &Textures,
    assets: &mut AssetSearchPath,
    settings: HmmSettings,
) -> Vec<Option<Arc<SourceEntry>>> {
    let options = options(settings);
    let mut resolver = Resolver::new(root, options);
    let mut rejected = BTreeMap::<&'static str, usize>::new();
    // Keyed by the diffuse, whether a PBR height was loaded, and (r_hmmHeightFromNormal
    // only) the stage's explicit normal path: two shaders can share a diffuse and
    // name different normal maps, and those must not share one relief mesh.
    let mut by_image = BTreeMap::<(usize, bool, Option<String>), Option<Request>>::new();
    let mut normal = NormalSource {
        enabled: settings.height_from_normal && settings.mode >= 2,
        max_size: settings.max_tex_size,
        ..NormalSource::default()
    };
    let (mut eligible, mut from_pbr, mut from_companion, mut generated) = (0, 0, 0, 0);
    let (mut from_normal, mut from_normal_cached) = (0, 0);
    let requests = materials
        .iter()
        .map(|material| {
            let stage = match base_stage(material) {
                Ok(stage) => stage,
                Err(reason) => {
                    *rejected.entry(reason).or_default() += 1;
                    return None;
                }
            };
            let StageTexture::Image(base) = stage.texture else { return None };
            let Some(image) = textures.images.get(base) else { return None };
            // JKA adaptation: a clamped image cannot repeat a periodic source.
            if image.clamp {
                *rejected.entry("clampMap").or_default() += 1;
                return None;
            }
            if textures.videos.iter().any(|video| video.texture == base) {
                *rejected.entry("video map").or_default() += 1;
                return None;
            }
            eligible += 1;
            let key = (
                base,
                stage.enhancements.height_texture.is_some(),
                normal.enabled.then(|| stage.enhancements.authored_normal.clone()).flatten(),
            );
            if let Some(request) = by_image.get(&key) {
                return request.as_ref().map(|request| match request {
                    Request::Ready(entry) => Request::Ready(Arc::clone(entry)),
                    Request::Queued(index) => Request::Queued(*index),
                    Request::Failed => Request::Failed,
                });
            }
            let request = match find_height(stage, base, textures, assets, &mut resolver, settings.mode >= 2, &mut normal) {
                Found::Ready(entry) => {
                    from_companion += 1;
                    Some(Request::Ready(entry))
                }
                Found::ReadyNormal(entry) => {
                    from_normal_cached += 1;
                    Some(Request::Ready(entry))
                }
                Found::Missing(reason) => {
                    *rejected.entry(reason).or_default() += 1;
                    None
                }
                Found::Height(height) => {
                    match height.kind {
                        GENERATED_HEIGHT_KIND => generated += 1,
                        AUTHORED_NORMAL_KIND => from_normal += 1,
                        _ if height.alias.is_some() => from_companion += 1,
                        _ => from_pbr += 1,
                    }
                    let (w, h) = (height.width, height.height);
                    if w == 0 || h == 0 || w > cache::MAX_HEIGHTMAP_DIMENSION || h > cache::MAX_HEIGHTMAP_DIMENSION {
                        *rejected.entry("height map larger than 8192").or_default() += 1;
                        None
                    } else {
                        let (samples, w, h) = source::prepare_heightmap(height.samples, w, h, settings.max_tex_size);
                        Some(resolver.request(&height.resource, height.kind, samples, w, h, height.alias))
                    }
                }
            };
            let copy = request.as_ref().map(|request| match request {
                Request::Ready(entry) => Request::Ready(Arc::clone(entry)),
                Request::Queued(index) => Request::Queued(*index),
                Request::Failed => Request::Failed,
            });
            by_image.insert(key, copy);
            request
        })
        .collect::<Vec<_>>();
    let generated_entries = resolver.generate();
    let sources = requests
        .into_iter()
        .map(|request| match request? {
            Request::Ready(entry) => Some(entry),
            Request::Queued(index) => generated_entries.get(index).cloned().flatten(),
            Request::Failed => None,
        })
        .collect::<Vec<_>>();

    let stats = &resolver.stats;
    println!(
        "[HMM] materials: {eligible} eligible / {} total; heights {from_pbr} PBR-loaded, {from_companion} companion, {generated} generated; {} with source meshes",
        materials.len(),
        sources.iter().flatten().count()
    );
    if normal.enabled {
        println!(
            "[HMM] height from normal: {from_normal} materials integrated from authored normals ({} unique maps, {} flat, {} rejected), {from_normal_cached} from the mesh cache; {:.0} ms integration",
            normal.integrated, normal.flat, normal.rejected, normal.ms
        );
    }
    if !rejected.is_empty() {
        println!("[HMM] materials skipped: {}", format_counts(&rejected));
    }
    if options.algorithm == HmmAlgorithm::Breaklines {
        let (mut strips, mut constrained, mut upstream) = (0, 0, 0);
        for entry in sources.iter().flatten() {
            match entry.stopped {
                source::StopReason::Profile => strips += 1,
                source::StopReason::Breaklines => constrained += 1,
                _ => upstream += 1,
            }
        }
        println!("[HMM] feature meshes: {strips} fitted strips, {constrained} constrained bevels, {upstream} upstream");
    } else if options.algorithm.structural() {
        let mut models = BTreeMap::new();
        for entry in sources.iter().flatten() {
            *models.entry(entry.stopped.name()).or_default() += 1;
        }
        println!("[HMM] structural meshes: {}", format_counts(&models));
    }
    println!(
        "[HMM] cache: {} heightmaps, {} mesh keys, {} hits ({} resident, {} disk), {} misses, {} generation jobs; {:.0} ms loading, {:.0} ms generation",
        stats.heightmaps.len(),
        stats.files.len(),
        stats.hits,
        stats.memory_hits,
        stats.hits - stats.memory_hits,
        stats.misses,
        stats.jobs,
        stats.loading_ms,
        stats.generating_ms
    );
    let mut listed = std::collections::BTreeSet::new();
    for entry in sources.iter().flatten() {
        if listed.insert(entry.id) {
            rverbose!(
                1,
                "[HMM] source {} {}x{}: {} vertices, {} triangles, stopped by {}, remaining error {:.4}",
                entry.resource,
                entry.width,
                entry.height,
                entry.geometry.vertices.len(),
                entry.geometry.indices.len() / 3,
                entry.stopped.name(),
                entry.geometry.remaining_error
            );
        }
    }
    sources
}

fn format_counts(counts: &BTreeMap<&'static str, usize>) -> String {
    counts.iter().map(|(reason, count)| format!("{reason} {count}")).collect::<Vec<_>>().join(", ")
}

/// One BSP batch selected for HMM by the map preparer.
pub(super) struct Candidate {
    pub batch: usize,
    pub surface: usize,
    pub source: Arc<SourceEntry>,
    /// Material relief weight (`relief_weight`).
    pub relief: f32,
}

/// Relief of a JKA material type (surfaceflags.h MATERIAL_*, the BSP surface
/// flags' low bits) relative to upstream's default parallaxscale. JKA
/// adaptation: upstream sets relief per texture slot (`parallaxscale`), which
/// JKA shaders do not carry; the material type is the per-surface property
/// they do carry. Loose, granular materials get more relief than hard,
/// machined ones; unset (0) stays at the upstream default.
fn material_relief(material: u8) -> f32 {
    match material {
        8 | 9 | 23 => 1.5,                        // sand, gravel, rock
        7 | 14 | 17 => 1.25,                      // dirt, snow, mud
        11 | 28 => 0.8,                           // concrete, plaster
        1 | 2 => 0.6,                             // solid / hollow wood
        15 | 21 | 22 | 24 | 26 | 27 => 0.5,       // ice, fabric, canvas, rubber, tiles, carpet
        12 => 0.4,                                // marble
        3 | 4 | 25 | 30 => 0.3,                   // solid / hollow metal, plastic, armor
        31 => 0.25,                               // computer
        10 | 13 | 18 | 29 => 0.0,                 // glass, water, bulletproof / shatter glass
        _ => 1.0,                                 // none, grass, leaves, flesh
    }
}

/// `r_hmmMaterialScale` blend between uniform upstream relief (0) and the
/// material table (1); 2 doubles the table's differences.
pub(super) fn relief_weight(material: u8, strength: f32) -> f32 {
    (1.0 + (material_relief(material) - 1.0) * strength).max(0.0)
}

/// One streamable HMM unit: a static BSP surface with a height source, its
/// classified boundary and its upstream displacement parameters.
pub struct HmmUnit {
    pub surface: u32,
    /// Authored render-space bounds (without relief).
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    /// Authored triangles, in the renderer's [0, 2, 1] batch order.
    pub triangles: usize,
    batch: HmmBatch,
}

/// Map-load HMM state for the renderer's streaming backend. Projection runs
/// on demand per unit (`HmmBuilder`), as upstream builds regions on demand.
pub struct PreparedHmm {
    pub units: Vec<HmmUnit>,
    /// BSP surface -> unit, `u32::MAX` if the surface is not streamed.
    pub surface_units: Vec<u32>,
    /// Upstream `displacementmargin` times `hmmglobalscale`.
    pub margin: f32,
    pub global_scale: f32,
    seam_fade: f32,
    algorithm: HmmAlgorithm,
    height_error: f32,
    /// Positions of drawn world faces that are not units, for reclassification.
    excluded: Vec<Vec<[Vec3; 3]>>,
}

/// One projected unit for one authored copy, indexed. `records` parallel
/// `vertices` and feed the distance fade (renderer/world/hmm.wgsl).
pub struct HmmMesh {
    pub vertices: Vec<GpuVertex>,
    pub records: Vec<HmmFadeRecord>,
    pub indices: Vec<u32>,
}

/// Undisplaced and full position plus octahedral-packed normals of one vertex.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct HmmFadeRecord {
    pub base: [f32; 3],
    pub base_normal: u32,
    pub full: [f32; 3],
    pub full_normal: u32,
}

fn triangles<'a>(mesh: &'a jka_assets::bsp::Mesh, batch: &jka_assets::bsp::DrawBatch) -> impl Iterator<Item = [&'a jka_assets::bsp::Vertex; 3]> {
    // Same [0, 2, 1] order as the renderer's batch geometry.
    mesh.indices[batch.indices.clone()]
        .chunks_exact(3)
        .map(|t| [&mesh.vertices[t[0] as usize], &mesh.vertices[t[2] as usize], &mesh.vertices[t[1] as usize]])
}

fn corners(mesh: &jka_assets::bsp::Mesh, batch: &jka_assets::bsp::DrawBatch) -> Vec<[Corner; 3]> {
    triangles(mesh, batch)
        .map(|t| {
            t.map(|v| Corner {
                pos: Vec3::from_array(render_position(v.position)),
                normal: Vec3::from_array(render_position(v.normal)),
                uv: v.texcoord,
            })
        })
        .collect()
}

fn positions(mesh: &jka_assets::bsp::Mesh, batch: &jka_assets::bsp::DrawBatch) -> Vec<[Vec3; 3]> {
    triangles(mesh, batch).map(|t| t.map(|v| Vec3::from_array(render_position(v.position)))).collect()
}

/// JKA replacement for upstream `displacementparams`: world units per texture
/// repeat measured on the face (area-weighted (|T|+|B|)/2), quantized to 1/16
/// so faces of one brush texture projection compare equal at seams.
fn displacement_params(triangles: &[[Corner; 3]]) -> Option<(f32, f32)> {
    let (mut total, mut weight) = (0.0_f64, 0.0_f64);
    for t in triangles {
        let area = source::uvarea(t[0].uv, t[1].uv, t[2].uv);
        if !area.is_finite() || area.abs() <= 1e-12 {
            continue;
        }
        let (ab, ac) = (t[1].pos - t[0].pos, t[2].pos - t[0].pos);
        let duv = [t[1].uv[0] - t[0].uv[0], t[1].uv[1] - t[0].uv[1]];
        let dv = [t[2].uv[0] - t[0].uv[0], t[2].uv[1] - t[0].uv[1]];
        let tangent = (ab * dv[1] - ac * duv[1]) / area as f32;
        let bitangent = (ac * duv[0] - ab * dv[0]) / area as f32;
        let world_area = f64::from(ab.cross(ac).length());
        let per_uv = f64::from(tangent.length() + bitangent.length()) * 0.5;
        if per_uv.is_finite() && world_area > 0.0 {
            total += per_uv * world_area;
            weight += world_area;
        }
    }
    if weight <= 0.0 {
        return None;
    }
    let world_per_uv = ((total / weight * 16.0).round() / 16.0) as f32;
    (world_per_uv > 0.0 && world_per_uv.is_finite())
        .then(|| (PARALLAX_SCALE[0] * world_per_uv, PARALLAX_SCALE[1] * world_per_uv))
}

/// Build the streamable units and classify every boundary once (upstream
/// `registerboundaries`). Projection itself is deferred to `HmmBuilder`.
pub(super) fn prepare(
    mesh: &jka_assets::bsp::Mesh,
    candidates: Vec<Candidate>,
    others: &[usize],
    settings: HmmSettings,
    skipped: &BTreeMap<&'static str, usize>,
    surface_count: usize,
) -> Option<PreparedHmm> {
    let started = std::time::Instant::now();
    if !skipped.is_empty() {
        println!("[HMM] batches skipped: {}", format_counts(skipped));
    }
    let mut excluded = others.iter().map(|&index| positions(mesh, &mesh.batches[index])).collect::<Vec<_>>();
    let mut failures = BTreeMap::<&'static str, usize>::new();
    // A unit is addressed by its BSP surface; a surface drawn by several
    // candidate batches stays authored.
    let mut uses = vec![0_u8; surface_count];
    for candidate in &candidates {
        if let Some(count) = uses.get_mut(candidate.surface) {
            *count = count.saturating_add(1);
        }
    }
    let mut batches = Vec::new();
    let mut surfaces = Vec::new();
    // The same tolerance the source meshes were refined to.
    let flat_tolerance = options(settings).max_error;
    for candidate in candidates {
        let batch = &mesh.batches[candidate.batch];
        let triangles = corners(mesh, batch);
        let reason = if uses.get(candidate.surface) != Some(&1) {
            Some("shared surface")
        } else if triangles.is_empty() {
            Some("no triangles")
        } else if candidate.relief <= 0.0 {
            Some("material relief 0")
        } else if candidate.source.geometry.max_height - candidate.source.geometry.min_height <= flat_tolerance {
            // JKA extension: upstream still draws a flat source as relief
            // instances. A height range within the refinement tolerance is a
            // plane; keep the authored face (neighbours seam against it).
            Some("flat height map")
        } else {
            None
        };
        // The material weight scales the slot's parallaxscale (scale and bias),
        // so seams between different materials attenuate like upstream slots.
        let params = if reason.is_none() { displacement_params(&triangles) } else { None }
            .map(|(scale, bias)| (scale * candidate.relief, bias * candidate.relief));
        let Some((scale, bias)) = params else {
            *failures.entry(reason.unwrap_or("UV scale")).or_default() += 1;
            excluded.push(triangles.iter().map(|t| [t[0].pos, t[1].pos, t[2].pos]).collect());
            continue;
        };
        surfaces.push(candidate.surface);
        batches.push(HmmBatch {
            triangles,
            source: candidate.source,
            scale,
            bias,
            // Upstream: opaque, unlayered, the slot's own projection.
            instanceable: true,
            edges: Vec::new(),
        });
    }
    if !failures.is_empty() {
        println!("[HMM] batches kept authored: {}", format_counts(&failures));
    }
    if batches.is_empty() {
        println!("[HMM] no BSP surface can be displaced");
        return None;
    }
    let seams = project::register_boundaries(&mut batches, &excluded);
    let global_scale = settings.global_scale();
    let mut margin = 0.0_f32;
    let mut surface_units = vec![u32::MAX; surface_count];
    let mut triangle_count = 0;
    let units = batches
        .into_iter()
        .zip(surfaces)
        .enumerate()
        .map(|(index, (batch, surface))| {
            let geometry = &batch.source.geometry;
            margin = margin.max(
                (geometry.min_height * batch.scale + batch.bias)
                    .abs()
                    .max((geometry.max_height * batch.scale + batch.bias).abs()),
            );
            let mut bounds_min = Vec3::splat(f32::INFINITY);
            let mut bounds_max = Vec3::splat(f32::NEG_INFINITY);
            for corner in batch.triangles.iter().flatten() {
                bounds_min = bounds_min.min(corner.pos);
                bounds_max = bounds_max.max(corner.pos);
            }
            surface_units[surface] = index as u32;
            triangle_count += batch.triangles.len();
            HmmUnit {
                surface: surface as u32,
                bounds_min: bounds_min.to_array(),
                bounds_max: bounds_max.to_array(),
                triangles: batch.triangles.len(),
                batch,
            }
        })
        .collect::<Vec<_>>();
    println!(
        "[HMM] {} streamable surfaces ({triangle_count} authored triangles), {seams} seam edges classified; relief margin {:.2}; {:.0} ms",
        units.len(),
        margin * global_scale,
        started.elapsed().as_secs_f64() * 1000.0
    );
    Some(PreparedHmm {
        units,
        surface_units,
        margin: margin * global_scale,
        global_scale,
        seam_fade: settings.seam_fade(),
        algorithm: settings.algorithm,
        height_error: flat_tolerance,
        excluded,
    })
}

/// Octahedral snorm16x2 normal, decoded by hmm.wgsl.
fn pack_normal(normal: Vec3) -> u32 {
    let n = normal / (normal.x.abs() + normal.y.abs() + normal.z.abs()).max(1e-20);
    let (x, y) = if n.z >= 0.0 {
        (n.x, n.y)
    } else {
        ((1.0 - n.y.abs()) * n.x.signum(), (1.0 - n.x.abs()) * n.y.signum())
    };
    let quantize = |v: f32| u32::from((v.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
    quantize(x) | (quantize(y) << 16)
}

fn push_projected(mesh: &mut HmmMesh, v: &project::ProjectedVertex, authored: &[GpuVertex], global_scale: f32) -> Option<()> {
    let first = v.triangle as usize * 3;
    let face = authored.get(first..first + 3)?;
    let w = v.weights;
    // Light-map coordinates, colour and the cached static AO of the authored
    // face, interpolated at the projected point.
    let lightmap_uv = std::array::from_fn(|k| face[0].lightmap_uv[k] * w[0] + face[1].lightmap_uv[k] * w[1] + face[2].lightmap_uv[k] * w[2]);
    let color = std::array::from_fn(|k| face[0].color[k] * w[0] + face[1].color[k] * w[1] + face[2].color[k] * w[2]);
    let alpha_cutoff = face[0].alpha_cutoff * w[0] + face[1].alpha_cutoff * w[1] + face[2].alpha_cutoff * w[2];
    let full = v.base + v.displacement * global_scale;
    mesh.vertices.push(GpuVertex {
        position: full.to_array(),
        uv: v.uv,
        lightmap_uv,
        normal: v.normal.to_array(),
        color,
        alpha_cutoff,
    });
    mesh.records.push(HmmFadeRecord {
        base: v.base.to_array(),
        base_normal: pack_normal(v.base_normal),
        full: full.to_array(),
        full_normal: pack_normal(v.normal),
    });
    Some(())
}

/// Expand one projection for one authored copy of the unit (3 vertices per
/// triangle, batch order): boundary geometry, complete tiles with upstream's
/// instance formulas, then the authored fallback faces.
fn expand(batch: &HmmBatch, projected: &Projected, global_scale: f32, authored: &[GpuVertex]) -> Option<HmmMesh> {
    if authored.len() != batch.triangles.len() * 3 {
        return None;
    }
    let source = &*batch.source;
    let tile_vertices = source.geometry.vertices.len();
    let vertex_count = projected.vertices.len() + projected.instances.len() * tile_vertices + projected.fallback.len() * 3;
    let index_count =
        projected.indices.len() + projected.instances.len() * source.geometry.indices.len() + projected.fallback.len() * 3;
    let mut mesh = HmmMesh {
        vertices: Vec::with_capacity(vertex_count),
        records: Vec::with_capacity(vertex_count),
        indices: Vec::with_capacity(index_count),
    };
    for v in &projected.vertices {
        push_projected(&mut mesh, v, authored, global_scale)?;
    }
    mesh.indices.extend_from_slice(&projected.indices);
    for tile in &projected.instances {
        let first = u32::try_from(mesh.vertices.len()).ok()?;
        for index in 0..tile_vertices {
            let v = project::instance_vertex(tile, source, index, batch.scale, batch.bias, global_scale);
            push_projected(&mut mesh, &v, authored, global_scale)?;
        }
        for triangle in source.geometry.indices.chunks_exact(3) {
            let [a, b, c] = [triangle[0] as u32, triangle[1] as u32, triangle[2] as u32];
            // Upstream draws a reversed instance group when the face winding is positive.
            let order = if tile.winding > 0.0 { [a, c, b] } else { [a, b, c] };
            mesh.indices.extend(order.map(|index| first + index));
        }
    }
    for &triangle in &projected.fallback {
        let start = triangle as usize * 3;
        let face = authored.get(start..start + 3)?;
        let first = u32::try_from(mesh.vertices.len()).ok()?;
        for vertex in face {
            let normal = pack_normal(Vec3::from_array(vertex.normal));
            mesh.vertices.push(*vertex);
            mesh.records.push(HmmFadeRecord { base: vertex.position, base_normal: normal, full: vertex.position, full_normal: normal });
        }
        mesh.indices.extend([first, first + 1, first + 2]);
    }
    Some(mesh)
}

/// Worker-side projection of streamed units: upstream `buildregion` for one
/// unit, plus the reclassification a failed unit forces on its neighbours.
pub struct HmmBuilder {
    prepared: Arc<PreparedHmm>,
    /// Boundary flags after the first failure, by unit.
    edges: Option<Vec<Vec<u16>>>,
    failed: Vec<bool>,
}

impl HmmBuilder {
    pub fn new(prepared: Arc<PreparedHmm>) -> Self {
        let failed = vec![false; prepared.units.len()];
        Self { prepared, edges: None, failed }
    }

    /// Triangulate one unit and expand it once per authored copy (light-style
    /// copies differ only in light-map coordinates and colour).
    pub fn build(&self, unit: usize, variants: &[Vec<GpuVertex>]) -> Result<Vec<HmmMesh>, &'static str> {
        let entry = self.prepared.units.get(unit).ok_or("unknown unit")?;
        if self.failed[unit] {
            return Err("excluded");
        }
        let owned;
        let batch = match self.edges.as_ref().map(|edges| &edges[unit]) {
            Some(edges) if *edges != entry.batch.edges => {
                owned = HmmBatch { edges: edges.clone(), ..entry.batch.clone() };
                &owned
            }
            _ => &entry.batch,
        };
        let projected = project::triangulate(batch, self.prepared.seam_fade)?;
        if crate::logging::renderer_verbose_enabled(3) {
            println!(
                "[HMM] surface {} built: {} tiles ({} partial), {} visited, {} corrected, {} inserted, {} seam tris, {} fallback tris, {} KiB",
                entry.surface, projected.instances.len(), projected.partial_tiles, projected.visited,
                projected.corrected, projected.inserted, projected.seam_triangles,
                projected.fallback.len(), projected.projected_bytes / 1024,
            );
        }
        let global_scale = self.prepared.global_scale;
        let mut reduction = None;
        variants.iter().enumerate().map(|(copy, authored)| {
            let mut mesh = expand(batch, &projected, global_scale, authored)
                .ok_or("authored geometry mismatch")?;
            if self.prepared.algorithm == HmmAlgorithm::Simplify {
                if copy == 0 {
                    let tolerance = (self.prepared.height_error * batch.scale.abs() * global_scale).min(0.35);
                    reduction = simplify::Reduction::new(&mesh, tolerance);
                    if let Some(reduction) = &reduction {
                        rverbose!(3, "[HMM] surface {} simplified: {} -> {} triangles",
                            entry.surface, mesh.indices.len() / 3, reduction.triangles());
                    }
                }
                if let Some(reduction) = &reduction {
                    reduction.apply(&mut mesh);
                }
            }
            Ok(mesh)
        }).collect()
    }

    /// Upstream reverts a region whose batch fails after its edges were
    /// classified compatible, since its neighbours would open a crack. Here the
    /// failed units are excluded and every boundary is classified again;
    /// returns the units whose boundary flags changed (they must be rebuilt).
    pub fn exclude(&mut self, failed: &[usize]) -> Vec<usize> {
        for &unit in failed {
            if let Some(flag) = self.failed.get_mut(unit) {
                *flag = true;
            }
        }
        let units = &self.prepared.units;
        let mut excluded = self.prepared.excluded.clone();
        let mut kept = Vec::new();
        let mut batches = Vec::new();
        for (index, unit) in units.iter().enumerate() {
            if self.failed[index] {
                excluded.push(unit.batch.triangles.iter().map(|t| [t[0].pos, t[1].pos, t[2].pos]).collect());
            } else {
                kept.push(index);
                batches.push(unit.batch.clone());
            }
        }
        project::register_boundaries(&mut batches, &excluded);
        let edges = self.edges.get_or_insert_with(|| units.iter().map(|unit| unit.batch.edges.clone()).collect());
        let mut changed = Vec::new();
        for (index, batch) in kept.into_iter().zip(batches) {
            if edges[index] != batch.edges {
                edges[index] = batch.edges;
                changed.push(index);
            }
        }
        changed
    }
}

/// Release unreferenced cached sources above upstream's 64 MiB limit.
pub(super) fn prune_cache() {
    cache::prune();
    // Upstream `listcache`.
    let (meshes, vertices, triangles, bytes) = cache::resident();
    println!(
        "[HMM] source cache: {meshes} meshes, {vertices} vertices, {triangles} triangles, {:.1} MiB",
        bytes as f64 / 1_048_576.0
    );
}
