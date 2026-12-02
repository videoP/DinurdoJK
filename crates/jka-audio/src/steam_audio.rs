pub mod benchmark;

use audionimbus::{
    BakedDataIdentifier, BakedDataVariation, Context, DefaultRayTracer, Material, Matrix4,
    PathBakeParams, PathBaker, Point, ProbeArray, ProbeBatch, ProbeGenerationParams,
    ProgressCallback, Scene, SerializedObject, StaticMesh, StaticMeshSettings, Triangle,
};
use jka_assets::bsp::AcousticMesh;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        Arc,
    },
    time::Instant,
};

/// Steam Audio works in meters. A Quake/JKA unit is taken as one inch
/// (0.0254 m), the convention of the idTech community and its tools; probe
/// spacing, occlusion radius and path ranges are all in these meters.
pub const JKA_UNITS_PER_METER: f32 = 1.0 / 0.0254;

const CACHE_SCHEMA_VERSION: u32 = 1;
// p3: centered probe volume, probe-count cap, paths-only bake. Older caches
// covered one corner of the map. p4: inch units, clip-map scene with the
// absorbing sky, unpadded probe box.
const BAKE_PROFILE_VERSION: u32 = 4;
const PROBE_SPACING_M: f32 = 3.0;
const PROBE_HEIGHT_M: f32 = 1.5;
/// A large level gets its probes further apart
/// (spacing x1.5 per retry) until no more than this many remain. Path-bake
/// work and memory grow with the square of the probe count: racepack4 had
/// 32k probes at 3 m (~1e9 probe pairs, the 17 GB bake); capped it is ~3k.
const MAX_PROBES: usize = 4_000;
const PROBE_SPACING_GROWTH: f32 = 1.5;
/// Stop growing past this; a level that still has too many is refused.
const MAX_PROBE_SPACING_M: f32 = 100.0;
const PROBE_POINTS_FILE: &str = "probe_points.bin";
// Bake memory is bounded by MAX_PROBES, not by a budget. PathBaker
// (path_data.cpp) holds an n x n Array<ProbePath> (~40 bytes plus a node
// vector each) and n x n SoundPathRefs while it runs: ~2 GB transient at
// 3.8k probes, so a process-memory budget below that discards legitimate
// bakes, while racepack4's former 32k probes (64x the pairs) reached 17 GB.

/// Bumped when the map that queued a bake is no longer current. Its result is
/// discarded when the bake ends; Steam Audio's own cancel is not used.
static BAKE_CANCEL_GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn cancel_background_bake() {
    BAKE_CANCEL_GENERATION.fetch_add(1, Ordering::AcqRel);
}

// Only the paths are baked. No runtime consumer of baked reflections exists
// yet, so the former 4096x128x32 reflections bake bought nothing audible; a
// baked echo returns with the reverb path.
//
// Valve's Unity plugin path-bake numbers (Baker.cs).
const PATH_NUM_SAMPLES: u32 = 4;
const PATH_RADIUS_M: f32 = 1.0;
const PATH_VISIBILITY_THRESHOLD: f32 = 0.1;
const PATH_VISIBILITY_RANGE_M: f32 = 1000.0;
const PATH_RANGE_M: f32 = 1000.0;

pub type SteamAudioBakeProgress = Arc<dyn Fn(f32) + Send + Sync + 'static>;

#[derive(Debug, Clone)]
pub struct SteamAudioBakeCacheInfo {
    authored: Option<Arc<crate::eal::EalMap>>,
    pub directory: PathBuf,
    pub map_name: String,
    pub map_hash: u64,
}

#[derive(Debug, Clone)]
pub struct SteamAudioBakeRequest {
    pub mesh: Arc<AcousticMesh>,
    pub cache: SteamAudioBakeCacheInfo,
    pub num_threads: usize,
}

#[derive(Debug, Clone)]
pub struct SteamAudioBakeData {
    pub guided_probe_count: usize,
    pub scene_bytes: Arc<[u8]>,
    pub probe_batch_bytes: Arc<[u8]>,
    pub probe_count: usize,
    /// Probe spacing the bake settled on after the probe-count cap.
    pub probe_spacing_m: f32,
    /// Probe centers in JKA world units, for `s_steamAudioDebug` only.
    pub probe_points: Arc<[[f32; 3]]>,
    pub reflection_data_bytes: usize,
    pub pathing_data_bytes: usize,
    /// The level's cache folder: the precalculated echo is kept there too.
    pub cache_dir: PathBuf,
    pub cache_hit: bool,
    /// The serialized scene and probe batch were deserialized through Steam
    /// Audio successfully after loading/baking. This is deliberately stronger
    /// than merely checking that the cache files exist.
    pub runtime_validated: bool,
}

impl SteamAudioBakeData {
    pub fn serialized_bytes(&self) -> usize {
        self.scene_bytes.len() + self.probe_batch_bytes.len()
    }
}

pub fn cache_info(
    root: &Path,
    _game: Option<&Path>,
    map_name: &str,
    map_hash: u64,
) -> SteamAudioBakeCacheInfo {
    let safe_name = sanitize_map_name(map_name);
    SteamAudioBakeCacheInfo {
        authored: None,
        directory: jka_assets::pk3::dinurdojk_cache_directory(root)
            .join("steam-audio")
            .join(format!(
                "{safe_name}-{map_hash:016x}-v{CACHE_SCHEMA_VERSION}-p{BAKE_PROFILE_VERSION}"
            )),
        map_name: map_name.to_owned(),
        map_hash,
    }
}

impl SteamAudioBakeCacheInfo {
    /// Authored probe placement must never overwrite the BSP-only bake.
    pub fn with_eal(mut self, map: Arc<crate::eal::EalMap>) -> Self {
        if !map.has_guide_points() {
            return self;
        }
        let hash = map.raw_data().iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
        let directory_name = self.directory.file_name().unwrap_or_default().to_string_lossy();
        let suffix = format!("{directory_name}-eal-{hash:016x}-g1");
        self.directory.set_file_name(suffix);
        self.authored = Some(map);
        self
    }
}

/// Benchmark-only cache namespace. The host computes a SHA256 of a canonical
/// input manifest including actual acoustic mesh/BSP, optional EAL bytes and
/// probe-placement flag, SDK binary, bake profile and echo settings. Never
/// reuse ordinary gameplay caches or use a run ID alone as input identity.
/// `root` must be a benchmark-owned cache directory (fresh for cold runs).
/// `eal_for_probes` is the effective input, not merely the selected data cvar.
pub fn benchmark_cache_info(
    root: &Path,
    map_name: &str,
    map_hash: u64,
    input_sha256: &str,
    eal_for_probes: Option<Arc<crate::eal::EalMap>>,
) -> Result<SteamAudioBakeCacheInfo, String> {
    if !benchmark::valid_sha256(input_sha256) {
        return Err("Steam benchmark cache requires lowercase SHA256 input identity".into());
    }
    let mut cache = cache_info(root, None, map_name, map_hash);
    cache.directory = root.join("audiobench-steam-v1").join(input_sha256)
        .join(format!("{}-{map_hash:016x}-v{CACHE_SCHEMA_VERSION}-p{BAKE_PROFILE_VERSION}", sanitize_map_name(map_name)));
    if let Some(map) = eal_for_probes { cache = cache.with_eal(map); }
    Ok(cache)
}

/// Do this in the preparation phase, not while capturing. Warm mode never
/// calls load_or_bake. Cold mode refuses a preexisting manifest, and the
/// caller must exclusively own the directory until preparation finishes.
/// Return actual data plus preparation telemetry (wall, not CPU time).
pub fn prepare_benchmark_bake(
    mesh: &Arc<AcousticMesh>,
    cache: &SteamAudioBakeCacheInfo,
    num_threads: usize,
    cold: bool,
    progress: Option<SteamAudioBakeProgress>,
) -> Result<(SteamAudioBakeData, Value), String> {
    if !cache.directory.ancestors().any(|path| path.file_name().is_some_and(|name| name == "audiobench-steam-v1")) {
        return Err("Steam benchmark must use isolated cache_info".into());
    }
    let start = Instant::now();
    let data = if cold {
        if cache.directory.exists() {
            return Err("Steam benchmark cold cache directory already exists".into());
        }
        let data = load_or_bake(mesh, cache, num_threads, progress)?;
        if data.cache_hit { return Err("Steam benchmark cold bake unexpectedly hit cache".into()); }
        data
    } else {
        load_cached_bake(cache)?.ok_or_else(|| "Steam benchmark warm path cache absent or invalid".to_owned())?
    };
    let elapsed = benchmark::micros(start.elapsed());
    if !data.runtime_validated || data.pathing_data_bytes == 0 || data.probe_count < 2 {
        return Err("Steam benchmark path bake not ready".into());
    }
    // Validate that manifest data sizes match the serialized native data, not
    // just that the files exist. Ordinary cache loading is unchanged.
    let checked = validate_serialized_bake(&data)?;
    if data.pathing_data_bytes != checked.pathing_data_bytes || data.reflection_data_bytes != checked.reflection_data_bytes {
        return Err("Steam benchmark bake manifest data size mismatch".into());
    }
    // A fresh in-memory bake may succeed even if disk persistence failed.
    // Do not label it ready for a subsequent warm run in that case.
    let persisted = load_cached_bake(cache)?.is_some();
    if !persisted { return Err("Steam benchmark bake cache not persisted/validated".into()); }
    let info = json!({"cache_hit":data.cache_hit,"runtime_validated":data.runtime_validated,
        "prepare_wall_us":elapsed,"cold_path_bake_wall_us":if cold { Some(elapsed) } else { None },
        "probe_count":data.probe_count,"guided_probe_count":data.guided_probe_count,
        "pathing_data_bytes":data.pathing_data_bytes,"reflection_data_bytes":data.reflection_data_bytes,
        "bake_signature":bake_signature(),"cache_directory":&cache.directory,
        "audionimbus_version":"0.16.0","audionimbus_sys_version":"4.8.2-rc.3",
        "runtime_sdk_version":null,"runtime_dll_sha256":null});
    Ok((data, info))
}

/// Fast path used during map preparation. It only reads and validates an
/// existing cache; it never starts an expensive bake. First-time bakes are
/// deliberately scheduled after CPU map preparation so the prepared-map handoff is not
/// held hostage by an offline-quality reflections/pathing job.
pub fn load_cached_bake(
    cache: &SteamAudioBakeCacheInfo,
) -> Result<Option<SteamAudioBakeData>, String> {
    let Some(mut cached) = load_cache(cache)? else {
        return Ok(None);
    };
    let validation = validate_serialized_bake(&cached)?;
    cached.runtime_validated = true;
    devprintln!(
        1,
        "{}: Steam Audio bake cache HIT: {} probes, {:.2} MiB serialized; runtime validation OK (reflections {:.2} MiB, pathing {:.2} MiB)",
        cache.map_name,
        validation.probe_count,
        cached.serialized_bytes() as f64 / (1024.0 * 1024.0),
        validation.reflection_data_bytes as f64 / (1024.0 * 1024.0),
        validation.pathing_data_bytes as f64 / (1024.0 * 1024.0),
    );
    Ok(Some(cached))
}

pub fn load_or_bake(
    mesh: &Arc<AcousticMesh>,
    cache: &SteamAudioBakeCacheInfo,
    num_threads: usize,
    progress: Option<SteamAudioBakeProgress>,
) -> Result<SteamAudioBakeData, String> {
    match load_cached_bake(cache) {
        Ok(Some(cached)) => {
            if let Some(progress) = &progress {
                progress(1.0);
            }
            return Ok(cached);
        }
        Ok(None) => {
            devprintln!(
                1,
                "{}: Steam Audio bake cache MISS: preparing scene/probes",
                cache.map_name
            );
        }
        Err(error) => {
            // A damaged/stale cache must never make a map unloadable. The
            // background baker will reconstruct it from BSP geometry.
            eprintln!("{}: Steam Audio cache ignored: {error}", cache.map_name);
        }
    }

    // A bake gets at most half the logical cores (Valve's plugins: 50 %).
    let half_cores = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
    let threads = num_threads.clamp(1, half_cores) as u32;
    let started = Instant::now();
    let cancel_generation = BAKE_CANCEL_GENERATION.load(Ordering::Acquire);
    let cancelled = || BAKE_CANCEL_GENERATION.load(Ordering::Acquire) != cancel_generation;
    let context = Context::default();
    let scene = build_scene_from_acoustic_mesh(&context, mesh)?;
    let vertices = mesh
        .vertices
        .iter()
        .copied()
        .map(jka_to_steam_point)
        .collect::<Vec<_>>();
    let (min, max) = point_bounds(&vertices)?;
    let transform = probe_volume_transform(min, max);

    // Regenerate with the spacing grown by half until the level has no more
    // than MAX_PROBES. Generation is cheap next to the O(n^2) path bake it bounds.
    let mut spacing = PROBE_SPACING_M;
    let probe_array = loop {
        let mut array = ProbeArray::try_new(&context)
            .map_err(|error| format!("could not create Steam Audio probe array: {error}"))?;
        array.generate_probes(
            &scene,
            &ProbeGenerationParams::UniformFloor { spacing, height: PROBE_HEIGHT_M, transform },
        );
        let count = array.num_probes();
        if count <= MAX_PROBES {
            break array;
        }
        if spacing * PROBE_SPACING_GROWTH > MAX_PROBE_SPACING_M {
            return Err(format!(
                "Steam Audio generated {count} probes even at {spacing:.1} m spacing, over the limit of {MAX_PROBES}"
            ));
        }
        devprintln!(
            1,
            "{}: Steam Audio {count} probes at {spacing:.1} m is over {MAX_PROBES}; spacing x{PROBE_SPACING_GROWTH}",
            cache.map_name,
        );
        spacing *= PROBE_SPACING_GROWTH;
    };
    let floor_count = probe_array.num_probes();
    // A simulator given a batch of fewer than two probes crashes on lookup
    // (SimulationManager::lookupBakedReflections has no tree to ask).
    if floor_count < 2 {
        return Err(format!("Steam Audio generated {floor_count} floor probes for this BSP; no paths"));
    }
    let mut probe_points: Vec<[f32; 3]> = probe_array
        .probes()
        .map(|sphere| steam_to_jka_point(sphere.center))
        .collect();

    let mut probe_batch = ProbeBatch::try_new(&context)
        .map_err(|error| format!("could not create Steam Audio probe batch: {error}"))?;
    probe_batch.add_probe_array(&probe_array);
    let guided = cache.authored.as_ref().map_or_else(Vec::new, |map| {
        crate::audio::steam_eal::bake_points(
            mesh, map, &probe_points, spacing, (MAX_PROBES - floor_count).min(128), &cancelled,
        )
    });
    if cancelled() {
        return Err(format!("{}: Steam Audio bake superseded", cache.map_name));
    }
    let guided_probe_count = guided.len();
    for &point in &guided {
        probe_batch.add_probe(audionimbus::geometry::Sphere { center: jka_to_steam_point(point), radius: spacing });
    }
    probe_points.extend(guided);
    let probe_count = probe_batch.num_probes();
    let probe_points: Arc<[[f32; 3]]> = Arc::from(probe_points);
    probe_batch.commit();
    devprintln!(
        1,
        "{}: Steam Audio probes ready: {} floor probes @ {:.1} m spacing / {:.1} m height, {} EAL-guided probes; {} bake thread(s)",
        cache.map_name, floor_count, spacing, PROBE_HEIGHT_M, guided_probe_count, threads,
    );

    // iplPathBakerCancelBake of Steam Audio 4.8.1 can leave the bake threads
    // waiting on each other forever or crash them, and PathBaker::bake keeps
    // half-made paths when stopped. So nothing here cancels inside Steam
    // Audio: a stale bake runs to its end (bounded by MAX_PROBES) and its
    // result is thrown away.
    devprintln!(1, "{}: Steam Audio pathing bake starting", cache.map_name);
    PathBaker::<DefaultRayTracer>::new()
        .bake_with_progress_callback(
            &context,
            &mut probe_batch,
            &scene,
            PathBakeParams {
                identifier: path_identifier(),
                num_samples: PATH_NUM_SAMPLES,
                radius: PATH_RADIUS_M,
                threshold: PATH_VISIBILITY_THRESHOLD,
                visibility_range: PATH_VISIBILITY_RANGE_M,
                path_range: PATH_RANGE_M,
                num_threads: threads,
            },
            bake_progress_callback(cache.map_name.clone(), "pathing", 0.0, 1.0, progress.clone()),
        )
        .map_err(|error| format!("Steam Audio pathing bake failed: {error}"))?;
    if BAKE_CANCEL_GENERATION.load(Ordering::Acquire) != cancel_generation {
        return Err("Steam Audio bake discarded: its map is no longer current".into());
    }

    let reflection_data_bytes = probe_batch.data_size(reverb_identifier());
    let pathing_data_bytes = probe_batch.data_size(path_identifier());
    // Keep both scene and probe serialization on AudioNimbus' public Steam
    // Audio serialization APIs. This lets runtime validation exercise exactly
    // the bytes that will be cached and later consumed by the DSP layer.
    let scene_bytes = scene
        .try_save(&context)
        .map_err(|error| format!("could not serialize Steam Audio scene: {error}"))?
        .to_vec();
    let probe_batch_bytes = probe_batch
        .try_save(&context)
        .map_err(|error| format!("could not serialize Steam Audio probe batch: {error}"))?
        .to_vec();

    let mut data = SteamAudioBakeData {
        guided_probe_count,
        scene_bytes: Arc::from(scene_bytes),
        probe_batch_bytes: Arc::from(probe_batch_bytes),
        probe_count,
        probe_spacing_m: spacing,
        probe_points,
        cache_dir: cache.directory.clone(),
        reflection_data_bytes,
        pathing_data_bytes,
        cache_hit: false,
        runtime_validated: false,
    };
    let validation = validate_serialized_bake(&data)
        .map_err(|error| format!("fresh Steam Audio bake failed runtime validation: {error}"))?;
    data.runtime_validated = true;
    devprintln!(
        1,
        "{}: Steam Audio runtime assets validated: scene + {} probes; reflections {:.2} MiB, pathing {:.2} MiB",
        cache.map_name,
        validation.probe_count,
        validation.reflection_data_bytes as f64 / (1024.0 * 1024.0),
        validation.pathing_data_bytes as f64 / (1024.0 * 1024.0),
    );
    if let Err(error) = write_cache(cache, &data) {
        // The freshly baked bytes are still usable for this session. Treat cache
        // persistence as an optimization, not a requirement for map loading.
        eprintln!("{}: Steam Audio bake cache write failed: {error}", cache.map_name);
    }
    if let Some(progress) = &progress {
        progress(1.0);
    }
    devprintln!(
        1,
        "{}: Steam Audio bake complete in {:.1} s: {} probes @ {:.1} m, pathing {:.2} MiB, serialized {:.2} MiB",
        cache.map_name,
        started.elapsed().as_secs_f64(),
        probe_count,
        spacing,
        pathing_data_bytes as f64 / (1024.0 * 1024.0),
        data.serialized_bytes() as f64 / (1024.0 * 1024.0),
    );
    Ok(data)
}

#[derive(Debug, Clone, Copy)]
struct RuntimeValidation {
    probe_count: usize,
    reflection_data_bytes: usize,
    pathing_data_bytes: usize,
}

/// Prove that the exact bytes we will hand to the runtime are accepted by
/// Steam Audio itself. A JSON manifest and non-empty files are not enough: a
/// partial/corrupt cache can otherwise look valid until the first DSP setup.
fn validate_serialized_bake(data: &SteamAudioBakeData) -> Result<RuntimeValidation, String> {
    let context = Context::default();

    let serialized_scene = SerializedObject::try_with_buffer(&context, data.scene_bytes.to_vec())
        .map_err(|error| format!("could not wrap serialized scene: {error}"))?;
    let _scene = Scene::<DefaultRayTracer>::load(&context, &serialized_scene)
        .map_err(|error| format!("could not deserialize scene: {error}"))?;

    let mut serialized_probes =
        SerializedObject::try_with_buffer(&context, data.probe_batch_bytes.to_vec())
            .map_err(|error| format!("could not wrap serialized probe batch: {error}"))?;
    let probe_batch = ProbeBatch::load(&context, &mut serialized_probes)
        .map_err(|error| format!("could not deserialize probe batch: {error}"))?;

    let probe_count = probe_batch.num_probes();
    if probe_count == 0 || probe_count > MAX_PROBES {
        return Err(format!("deserialized invalid probe count {probe_count}"));
    }
    if probe_count != data.probe_count {
        return Err(format!(
            "probe count mismatch after deserialize: manifest/bake {} vs Steam Audio {}",
            data.probe_count, probe_count
        ));
    }

    let reflection_data_bytes = probe_batch.data_size(reverb_identifier());
    let pathing_data_bytes = probe_batch.data_size(path_identifier());
    if pathing_data_bytes == 0 {
        return Err("deserialized probe batch has no baked pathing data".into());
    }

    Ok(RuntimeValidation {
        probe_count,
        reflection_data_bytes,
        pathing_data_bytes,
    })
}

fn reverb_identifier() -> BakedDataIdentifier {
    BakedDataIdentifier::Reflections {
        variation: BakedDataVariation::Reverb,
    }
}

fn path_identifier() -> BakedDataIdentifier {
    BakedDataIdentifier::Pathing {
        variation: BakedDataVariation::Dynamic,
    }
}

fn bake_progress_callback(
    map_name: String,
    stage: &'static str,
    overall_start: f32,
    overall_span: f32,
    overall_progress: Option<SteamAudioBakeProgress>,
) -> ProgressCallback {
    let last_bucket = AtomicU8::new(u8::MAX);
    ProgressCallback::new(move |stage_progress| {
        let stage_progress = stage_progress.clamp(0.0, 1.0);
        if let Some(progress) = &overall_progress {
            progress((overall_start + stage_progress * overall_span).clamp(0.0, 1.0));
        }
        let percent = (stage_progress * 100.0).round() as u8;
        let bucket = (percent / 10).min(10);
        let previous = last_bucket.swap(bucket, Ordering::Relaxed);
        if previous != bucket {
            devprintln!(
                2,
                "{map_name}: Steam Audio {stage} bake {}%",
                u16::from(bucket) * 10
            );
        }
    })
}

/// Builds the runtime Steam Audio scene directly from the already-prepared BSP
/// acoustic mesh. Direct occlusion/transmission can use this immediately; it
/// does not need to wait for the slower reflections/pathing probe bake to finish.
pub fn build_scene_from_acoustic_mesh(
    context: &Context,
    mesh: &AcousticMesh,
) -> Result<Scene<DefaultRayTracer>, String> {
    if mesh.vertices.is_empty() || mesh.triangles.is_empty() {
        return Err("acoustic mesh is empty".into());
    }
    if mesh.materials.len() != mesh.triangles.len() {
        return Err(format!(
            "acoustic mesh material/triangle mismatch: {} materials for {} triangles",
            mesh.materials.len(),
            mesh.triangles.len()
        ));
    }

    let mut scene = Scene::<DefaultRayTracer>::try_new(context)
        .map_err(|error| format!("could not create Steam Audio scene: {error}"))?;
    let vertices = mesh
        .vertices
        .iter()
        .copied()
        .map(jka_to_steam_point)
        .collect::<Vec<_>>();
    // The world alone: brush models are instanced on top (SteamMovers), so
    // they can move, and the path bake never sees them.
    let world = mesh.world_triangles();
    let triangles = mesh
        .triangles[..world]
        .iter()
        .map(|triangle| {
            let a = i32::try_from(triangle[0]).map_err(|_| "acoustic vertex index overflow")?;
            let b = i32::try_from(triangle[1]).map_err(|_| "acoustic vertex index overflow")?;
            let c = i32::try_from(triangle[2]).map_err(|_| "acoustic vertex index overflow")?;
            Ok(Triangle::new(a, b, c))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let materials = steam_material_table();
    let material_indices = mesh
        .materials[..world]
        .iter()
        .enumerate()
        .map(|(index, &material)| {
            let flags = mesh.acoustic_flags.get(index).copied().unwrap_or(0);
            usize::from(steam_material_index(material, flags))
        })
        .collect::<Vec<_>>();
    let static_mesh = StaticMesh::try_new(
        &scene,
        &StaticMeshSettings {
            vertices: &vertices,
            triangles: &triangles,
            material_indices: &material_indices,
            materials: &materials,
        },
    )
    .map_err(|error| format!("could not create Steam Audio static mesh: {error}"))?;
    scene.add_static_mesh(static_mesh);
    scene.commit();
    Ok(scene)
}

/// A brush model's place this frame: its entity's origin and axis (forward,
/// left, up), as CM_TransformedBoxTrace places it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteamMover {
    pub model: u32,
    pub origin: [f32; 3],
    pub axis: [[f32; 3]; 3],
}

/// Below this (units, or the same in axis components) a brush model has not
/// moved and its place in the scene is left alone.
const MOVER_EPSILON: f32 = 0.01;

/// The brush models of a level in a Steam Audio scene: each a scene of its
/// own, instanced into the world's and moved where its entity is. A model the
/// game never placed stays where the map has it, which for a door is shut.
pub struct SteamMovers {
    instances: std::collections::HashMap<u32, MoverInstance>,
}

struct MoverInstance {
    sub_scene: Scene<DefaultRayTracer>,
    /// None while the model is out of the scene (gone from the game).
    handle: Option<audionimbus::InstancedMeshHandle>,
    rows: [f32; 12],
    /// The game has placed it at least once: from then on, a frame without it
    /// means it is gone (broken, switched off) and it leaves the scene.
    placed: bool,
}

fn rows_matrix(rows: &[f32; 12]) -> Matrix4 {
    Matrix4::new([
        [rows[0], rows[1], rows[2], rows[3]],
        [rows[4], rows[5], rows[6], rows[7]],
        [rows[8], rows[9], rows[10], rows[11]],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

impl SteamMovers {
    pub fn build(context: &Context, scene: &mut Scene<DefaultRayTracer>, mesh: &AcousticMesh) -> Result<Self, String> {
        let mut instances = std::collections::HashMap::new();
        let materials = steam_material_table();
        for submodel in &mesh.submodels {
            let (first, count) = (submodel.first as usize, submodel.count as usize);
            let Some(triangles) = mesh.triangles.get(first..first + count) else { continue };
            if triangles.is_empty() { continue; }
            let mut vertices = Vec::with_capacity(count * 3);
            let mut local = Vec::with_capacity(count);
            let mut material_indices = Vec::with_capacity(count);
            for (offset, triangle) in triangles.iter().enumerate() {
                let base = vertices.len() as i32;
                for &index in triangle {
                    let Some(&vertex) = mesh.vertices.get(index as usize) else { continue };
                    vertices.push(jka_to_steam_point(vertex));
                }
                if vertices.len() as i32 != base + 3 { vertices.truncate(base as usize); continue; }
                local.push(Triangle::new(base, base + 1, base + 2));
                let at = first + offset;
                material_indices.push(usize::from(steam_material_index(
                    mesh.materials.get(at).copied().unwrap_or(0),
                    mesh.acoustic_flags.get(at).copied().unwrap_or(0),
                )));
            }
            if local.is_empty() { continue; }
            let mut sub_scene = Scene::<DefaultRayTracer>::try_new(context)
                .map_err(|error| format!("could not create a brush model scene: {error}"))?;
            let static_mesh = StaticMesh::try_new(&sub_scene, &StaticMeshSettings {
                vertices: &vertices,
                triangles: &local,
                material_indices: &material_indices,
                materials: &materials,
            }).map_err(|error| format!("could not create a brush model mesh: {error}"))?;
            sub_scene.add_static_mesh(static_mesh);
            sub_scene.commit();
            let rows = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
            let instance = audionimbus::InstancedMesh::try_new(scene, &audionimbus::InstancedMeshSettings {
                sub_scene: sub_scene.clone(),
                transform: rows_matrix(&rows),
            }).map_err(|error| format!("could not instance a brush model: {error}"))?;
            let handle = scene.add_instanced_mesh(instance);
            instances.insert(submodel.model, MoverInstance { sub_scene, handle: Some(handle), rows, placed: false });
        }
        if !instances.is_empty() { scene.commit(); }
        Ok(Self { instances })
    }

    pub fn len(&self) -> usize { self.instances.len() }
    pub fn is_empty(&self) -> bool { self.instances.is_empty() }

    pub(crate) fn was_placed(&self, model: u32) -> bool {
        self.instances.get(&model).is_some_and(|instance| instance.placed)
    }

    /// Moves the instances to where `movers` say; true when the scene changed
    /// and has to be committed (only while no simulation of it runs).
    pub fn update(&mut self, scene: &mut Scene<DefaultRayTracer>, movers: &[SteamMover]) -> bool {
        let mut changed = false;
        let present: std::collections::HashSet<u32> = movers.iter().map(|mover| mover.model).collect();
        // Gone from the game (broken, switched off): out of the scene.
        for instance in self.instances.iter_mut().filter(|(model, _)| !present.contains(model)).map(|(_, instance)| instance) {
            if instance.placed {
                if let Some(handle) = instance.handle.take() {
                    scene.remove_instanced_mesh(handle);
                    changed = true;
                }
            }
        }
        for mover in movers {
            let Some(instance) = self.instances.get_mut(&mover.model) else { continue };
            instance.placed = true;
            let rows = mover_rows(mover);
            if instance.handle.is_none() {
                // Back in the game: back in the scene, where it is now.
                match audionimbus::InstancedMesh::try_new(scene, &audionimbus::InstancedMeshSettings {
                    sub_scene: instance.sub_scene.clone(),
                    transform: rows_matrix(&rows),
                }) {
                    Ok(mesh) => {
                        instance.handle = Some(scene.add_instanced_mesh(mesh));
                        instance.rows = rows;
                        changed = true;
                    }
                    Err(error) => eprintln!("STEAM AUDIO MOVER WARNING: {error}"),
                }
                continue;
            }
            if rows.iter().zip(instance.rows.iter()).all(|(a, b)| (a - b).abs() <= MOVER_EPSILON) { continue; }
            instance.rows = rows;
            if let Some(handle) = instance.handle {
                scene.update_instanced_mesh_transform(handle, rows_matrix(&rows));
                changed = true;
            }
        }
        changed
    }

    /// Brush models in the scene now.
    pub fn in_scene(&self) -> usize { self.instances.values().filter(|instance| instance.handle.is_some()).count() }
}

/// The three top rows of a brush model's transform in Steam Audio space.
/// In the game a point of the model goes to origin + R p, R's columns its
/// axis; Steam Audio's space is P (game) / units with P = (x, z, -y), so the
/// rotation is P R P^T and the translation the origin in Steam Audio space.
fn mover_rows(mover: &SteamMover) -> [f32; 12] {
    // R[r][c] = axis[c][r]
    let r = |row: usize, column: usize| mover.axis[column][row];
    // P maps game (x, y, z) to (x, z, -y); P^T maps back.
    let p = [[1.0_f32, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
    let mut m = [[0.0_f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0;
            for a in 0..3 {
                for b in 0..3 {
                    sum += p[i][a] * r(a, b) * p[j][b];
                }
            }
            m[i][j] = sum;
        }
    }
    let t = jka_to_steam_point(mover.origin);
    [m[0][0], m[0][1], m[0][2], t.x, m[1][0], m[1][1], m[1][2], t.y, m[2][0], m[2][1], m[2][2], t.z]
}

/// `s_steamAudioSaveScene`: the walls Steam Audio has, the brush models where
/// they are now, as a Wavefront OBJ (Steam Audio's own writer).
pub fn save_scene_obj(mesh: &AcousticMesh, movers: &[SteamMover], path: &Path) -> Result<(), String> {
    let context = Context::default();
    let mut scene = build_scene_from_acoustic_mesh(&context, mesh)?;
    let mut instances = SteamMovers::build(&context, &mut scene, mesh)?;
    instances.update(&mut scene, movers);
    scene.commit();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("could not create {}: {error}", parent.display()))?;
    }
    scene.save_obj(path.to_string_lossy().into_owned());
    if path.is_file() { Ok(()) } else { Err(format!("Steam Audio wrote no {}", path.display())) }
}

/// Inverse of [`jka_to_steam_point`].
pub fn steam_to_jka_point(point: Point) -> [f32; 3] {
    [
        point.x * JKA_UNITS_PER_METER,
        -point.z * JKA_UNITS_PER_METER,
        point.y * JKA_UNITS_PER_METER,
    ]
}

pub fn jka_to_steam_point(position: [f32; 3]) -> Point {
    // Same handedness-preserving basis used by the renderer: JKA +Z becomes
    // Steam Audio +Y, and JKA +Y becomes Steam Audio -Z.
    Point::new(
        position[0] / JKA_UNITS_PER_METER,
        position[2] / JKA_UNITS_PER_METER,
        -position[1] / JKA_UNITS_PER_METER,
    )
}

fn point_bounds(points: &[Point]) -> Result<([f32; 3], [f32; 3]), String> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in points {
        let values = [point.x, point.y, point.z];
        for axis in 0..3 {
            if !values[axis].is_finite() {
                return Err("acoustic scene contains a non-finite vertex".into());
            }
            min[axis] = min[axis].min(values[axis]);
            max[axis] = max[axis].max(values[axis]);
        }
    }
    if min[0] == f32::INFINITY {
        return Err("acoustic scene contains no vertices".into());
    }
    Ok((min, max))
}

/// The probe box is the bounds of the scene's triangles, unpadded: probes go
/// on every floor a downward ray from its top meets.
fn probe_volume_transform(min: [f32; 3], max: [f32; 3]) -> Matrix4 {
    let padded_min = min;
    let mut padded_max = max;
    for axis in 0..3 {
        if padded_max[axis] - padded_min[axis] < 1.0 {
            padded_max[axis] = padded_min[axis] + 1.0;
        }
    }
    // generateUniformFloorProbes spreads probes over the cube -0.5..0.5 as the
    // matrix places it, so the translation is the box center. Translating to
    // the minimum corner covered only the quarter of the floor around it.
    let center = |axis: usize| (padded_min[axis] + padded_max[axis]) * 0.5;
    Matrix4::new([
        [padded_max[0] - padded_min[0], 0.0, 0.0, center(0)],
        [0.0, padded_max[1] - padded_min[1], 0.0, center(1)],
        [0.0, 0.0, padded_max[2] - padded_min[2], center(2)],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// Steam Audio's acoustic materials. Valve's presets (`Material::*`, the
/// table of their Unity plugin) plus a sky that absorbs everything and lets
/// nothing through, so rays leaving the level do not come back.
pub const STEAM_MATERIAL_NAMES: [&str; 12] = [
    "generic", "brick", "concrete", "ceramic", "gravel", "carpet", "glass", "plaster", "wood",
    "metal", "rock", "sky",
];
const STEAM_GENERIC: u8 = 0;
const STEAM_CONCRETE: u8 = 2;
const STEAM_CERAMIC: u8 = 3;
const STEAM_GRAVEL: u8 = 4;
const STEAM_CARPET: u8 = 5;
const STEAM_GLASS: u8 = 6;
const STEAM_PLASTER: u8 = 7;
const STEAM_WOOD: u8 = 8;
const STEAM_METAL: u8 = 9;
const STEAM_ROCK: u8 = 10;
const STEAM_SKY: u8 = 11;

pub(crate) fn steam_material_table() -> [Material; 12] {
    [
        Material::GENERIC,
        Material::BRICK,
        Material::CONCRETE,
        Material::CERAMIC,
        Material::GRAVEL,
        Material::CARPET,
        Material::GLASS,
        Material::PLASTER,
        Material::WOOD,
        Material::METAL,
        Material::ROCK,
        Material { absorption: [1.0; 3], scattering: 0.0, transmission: [0.0; 3] },
    ]
}

/// The game's surface material (surfaceflags.h MATERIAL_*) as a Steam Audio
/// material: the nearest acoustic preset of each.
const STEAM_MATERIAL_OF: [u8; 32] = [
    STEAM_GENERIC,  // none
    STEAM_WOOD,     // solidwood
    STEAM_WOOD,     // hollowwood
    STEAM_METAL,    // solidmetal
    STEAM_METAL,    // hollowmetal
    STEAM_CARPET,   // shortgrass
    STEAM_CARPET,   // longgrass
    STEAM_GENERIC,  // dirt
    STEAM_GRAVEL,   // sand
    STEAM_GRAVEL,   // gravel
    STEAM_GLASS,    // glass
    STEAM_CONCRETE, // concrete
    STEAM_CERAMIC,  // marble
    STEAM_CERAMIC,  // water
    STEAM_CARPET,   // snow
    STEAM_CERAMIC,  // ice
    STEAM_GENERIC,  // flesh
    STEAM_GENERIC,  // mud
    STEAM_GLASS,    // bpglass
    STEAM_CARPET,   // dryleaves
    STEAM_CARPET,   // greenleaves
    STEAM_CARPET,   // fabric
    STEAM_CARPET,   // canvas
    STEAM_ROCK,     // rock
    STEAM_GENERIC,  // rubber
    STEAM_GENERIC,  // plastic
    STEAM_CERAMIC,  // tiles
    STEAM_CARPET,   // carpet
    STEAM_PLASTER,  // plaster
    STEAM_GLASS,    // shatterglass
    STEAM_METAL,    // armor
    STEAM_METAL,    // computer
];

/// `AcousticMesh::acoustic_flags` bit set by the Steam Audio mesh builder when
/// a triangle's material came from `steamaudio/materials.txt`, not the BSP.
pub const ACOUSTIC_MATERIAL_BY_TABLE: u8 = 0x80;

/// Steam Audio material index of one acoustic-mesh triangle: the sky first,
/// then the (already table-resolved) game material.
pub fn steam_material_index(jka_material: u8, acoustic_flags: u8) -> u8 {
    if acoustic_flags & jka_assets::bsp::ACOUSTIC_SKY != 0 {
        STEAM_SKY
    } else {
        STEAM_MATERIAL_OF[usize::from(jka_material.min(31))]
    }
}

/// Fraction of low/mid/high energy a Steam Audio material (by index, as
/// `steam_material_index` gives it) swallows on a bounce. Diagnostics.
pub fn steam_material_absorption(index: u8) -> [f32; 3] {
    steam_material_table()[usize::from(index.min(11))].absorption
}

/// surfaceflags.h MATERIALS, the tokens `steamaudio/materials.txt` uses.
pub const JKA_MATERIAL_TOKENS: [&str; 32] = [
    "none", "solidwood", "hollowwood", "solidmetal", "hollowmetal", "shortgrass", "longgrass",
    "dirt", "sand", "gravel", "glass", "concrete", "marble", "water", "snow", "ice", "flesh",
    "mud", "bpglass", "dryleaves", "greenleaves", "fabric", "canvas", "rock", "rubber",
    "plastic", "tiles", "carpet", "plaster", "shatterglass", "armor", "computer",
];

/// `steamaudio/materials.txt`: a shader name and a game material per line,
/// `//` comments. Shader names are lowercased; `none` and unknown materials
/// are skipped. Returns (table, lines naming no known material).
pub fn parse_material_table(text: &str) -> (std::collections::HashMap<String, u8>, usize) {
    let mut table = std::collections::HashMap::new();
    let mut unknown = 0;
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("");
        let mut words = line.split_whitespace();
        let (Some(shader), Some(material)) = (words.next(), words.next()) else { continue };
        match JKA_MATERIAL_TOKENS.iter().position(|token| token.eq_ignore_ascii_case(material)) {
            Some(index) if index > 0 => { table.insert(shader.to_ascii_lowercase(), index as u8); }
            _ => unknown += 1,
        }
    }
    (table, unknown)
}

/// (game material, Steam Audio material) names of one acoustic-mesh triangle.
pub fn material_debug_names(jka_material: u8, acoustic_flags: u8) -> (&'static str, &'static str) {
    (
        JKA_MATERIAL_TOKENS[usize::from(jka_material.min(31))],
        STEAM_MATERIAL_NAMES[usize::from(steam_material_index(jka_material, acoustic_flags))],
    )
}

/// Brute-force closest hit of a ray against the acoustic mesh, in JKA units:
/// (distance, triangle index). Diagnostics only (`s_steamAudioDebug`, test
/// sound placement): it shows what Steam Audio's scene has, not the BSP's
/// collision model. Linear in the triangle count; callers throttle it.
pub fn raycast_acoustic_mesh(
    mesh: &AcousticMesh,
    origin: [f32; 3],
    direction: [f32; 3],
    max_distance: f32,
) -> Option<(f32, usize)> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut best: Option<(f32, usize)> = None;
    for (index, triangle) in mesh.triangles[..mesh.world_triangles()].iter().enumerate() {
        let Some(&v0) = mesh.vertices.get(triangle[0] as usize) else { continue };
        let Some(&v1) = mesh.vertices.get(triangle[1] as usize) else { continue };
        let Some(&v2) = mesh.vertices.get(triangle[2] as usize) else { continue };
        // Moller-Trumbore, two-sided (brush sides face either way).
        let (e1, e2) = (sub(v1, v0), sub(v2, v0));
        let p = cross(direction, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-8 {
            continue;
        }
        let inv = 1.0 / det;
        let s = sub(origin, v0);
        let u = dot(s, p) * inv;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = cross(s, e1);
        let v = dot(direction, q) * inv;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let t = dot(e2, q) * inv;
        if t > 0.01 && t <= max_distance && best.is_none_or(|(closest, _)| t < closest) {
            best = Some((t, index));
        }
    }
    best
}

fn bake_signature() -> &'static str {
    "inch-cm-sky-probe3.0x1.5-cap4000g1.5-centered-unpadded-path4-r1-v1000-p1000-t0.1"
}

fn load_cache(cache: &SteamAudioBakeCacheInfo) -> Result<Option<SteamAudioBakeData>, String> {
    let manifest_path = cache.directory.join("manifest.json");
    let scene_path = cache.directory.join("scene.bin");
    let probes_path = cache.directory.join("probes.bin");
    let manifest_text = match fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "could not read Steam Audio cache {}: {error}",
                manifest_path.display()
            ));
        }
    };
    let manifest: Value = serde_json::from_str(&manifest_text)
        .map_err(|error| format!("invalid Steam Audio cache manifest: {error}"))?;
    let expected_map_hash = format!("{:016x}", cache.map_hash);
    let valid = manifest.get("schema_version").and_then(Value::as_u64)
        == Some(u64::from(CACHE_SCHEMA_VERSION))
        && manifest.get("bake_profile_version").and_then(Value::as_u64)
            == Some(u64::from(BAKE_PROFILE_VERSION))
        && manifest.get("map_hash").and_then(Value::as_str) == Some(expected_map_hash.as_str())
        && manifest.get("bake_signature").and_then(Value::as_str) == Some(bake_signature());
    if !valid {
        return Ok(None);
    }

    let scene_bytes = match fs::read(&scene_path) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("could not read {}: {error}", scene_path.display())),
    };
    let probe_batch_bytes = match fs::read(&probes_path) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("could not read {}: {error}", probes_path.display())),
    };

    let probe_count = manifest
        .get("probe_count")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(0);
    if probe_count == 0 || probe_count > MAX_PROBES {
        return Ok(None);
    }
    let reflection_data_bytes = manifest
        .get("reflection_data_bytes")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(0);
    let pathing_data_bytes = manifest
        .get("pathing_data_bytes")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(0);

    let probe_spacing_m = manifest
        .get("probe_spacing_m")
        .and_then(Value::as_f64)
        .unwrap_or(f64::from(PROBE_SPACING_M)) as f32;
    // Debug-only sidecar: a missing or short file just shows no probes.
    let probe_points: Arc<[[f32; 3]]> = fs::read(cache.directory.join(PROBE_POINTS_FILE))
        .map(|bytes| {
            bytes
                .chunks_exact(12)
                .map(|chunk| {
                    std::array::from_fn(|axis| {
                        let at = axis * 4;
                        f32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
                    })
                })
                .collect()
        })
        .unwrap_or_else(|_| Arc::from(Vec::new()));

    Ok(Some(SteamAudioBakeData {
        guided_probe_count: manifest.get("guided_probe_count").and_then(Value::as_u64).unwrap_or(0).min(probe_count as u64) as usize,
        scene_bytes: Arc::from(scene_bytes),
        probe_batch_bytes: Arc::from(probe_batch_bytes),
        probe_count,
        probe_spacing_m,
        probe_points,
        cache_dir: cache.directory.clone(),
        reflection_data_bytes,
        pathing_data_bytes,
        cache_hit: true,
        runtime_validated: false,
    }))
}

fn write_cache(cache: &SteamAudioBakeCacheInfo, data: &SteamAudioBakeData) -> Result<(), String> {
    fs::create_dir_all(&cache.directory).map_err(|error| {
        format!(
            "could not create Steam Audio cache {}: {error}",
            cache.directory.display()
        )
    })?;
    atomic_write(&cache.directory.join("scene.bin"), data.scene_bytes.as_ref())?;
    atomic_write(
        &cache.directory.join("probes.bin"),
        data.probe_batch_bytes.as_ref(),
    )?;
    let points: Vec<u8> = data
        .probe_points
        .iter()
        .flat_map(|point| point.iter().flat_map(|value| value.to_le_bytes()))
        .collect();
    atomic_write(&cache.directory.join(PROBE_POINTS_FILE), &points)?;
    let manifest = json!({
        "schema_version": CACHE_SCHEMA_VERSION,
        "bake_profile_version": BAKE_PROFILE_VERSION,
        "steam_audio_version": "4.8.1",
        "audionimbus_version": "0.16.0",
        "map_name": &cache.map_name,
        "map_hash": format!("{:016x}", cache.map_hash),
        "bake_signature": bake_signature(),
        "jka_units_per_meter": JKA_UNITS_PER_METER,
        "probe_spacing_m": data.probe_spacing_m,
        "probe_height_m": PROBE_HEIGHT_M,
        "probe_count": data.probe_count,
        "guided_probe_count": data.guided_probe_count,
        "reflection_data_bytes": data.reflection_data_bytes,
        "pathing_data_bytes": data.pathing_data_bytes,
        "scene_serialized_bytes": data.scene_bytes.len(),
        "probe_batch_serialized_bytes": data.probe_batch_bytes.len(),
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| format!("could not serialize Steam Audio cache manifest: {error}"))?;
    atomic_write(&cache.directory.join("manifest.json"), &manifest_bytes)
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension()
            .and_then(|value| value.to_str())
            .unwrap_or("cache")
    ));
    fs::write(&tmp, bytes).map_err(|error| format!("could not write {}: {error}", tmp.display()))?;
    if path.exists() {
        fs::remove_file(path)
            .map_err(|error| format!("could not replace {}: {error}", path.display()))?;
    }
    fs::rename(&tmp, path)
        .map_err(|error| format!("could not finalize {}: {error}", path.display()))
}

fn sanitize_map_name(name: &str) -> String {
    let mut safe = String::with_capacity(name.len());
    for character in name.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
            safe.push(character);
        } else {
            safe.push('_');
        }
    }
    if safe.is_empty() {
        "map".into()
    } else {
        safe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_name_is_safe_for_cache_directory() {
        assert_eq!(sanitize_map_name("mp/ffa3"), "mp_ffa3");
        assert_eq!(sanitize_map_name("../bad:map"), "___bad_map");
    }

    #[test]
    fn jka_basis_is_meter_scaled_and_y_up() {
        let point = jka_to_steam_point([100.0, 200.0, 300.0]);
        let expected = [2.54, 7.62, -5.08];
        for (got, want) in [point.x, point.y, point.z].into_iter().zip(expected) {
            assert!((got - want).abs() < 1e-4, "{got} vs {want}");
        }
        let back = steam_to_jka_point(point);
        assert!((back[1] - 200.0).abs() < 1e-3);
    }
}
