//! Prepare.
use crate::scene::{
    append_authored_ocean_planes, append_material_batches, append_static_lightstyle_batch,
    static_extra_lightstyle_eligible, assign_planar_reflection_planes,
    assign_reflection_probes, authored_sky_light, authored_sun, bsp_brush_entities, bsp_dynamic_lights, bsp_fx_runners,
    bsp_global_fog_num, bsp_global_fog_params, bsp_physics_collision_mesh,
    bsp_portal_surface_anchors, bsp_sky_portal, bsp_glow_points, bsp_heat_triangles, bsp_surface_lights, bsp_weather_occlusion_source,
    append_world_flare_shadow_sources,
    bsp_world_effect_registrations, bsp_worldspawn_distance_cull, build_prepared_portal_draw_plan,
    cache_reflection_decisions, class_for, collect_grass_emitters,
    collect_surface_sprite_effect_emitters, embedded_deluxe_mapping, embedded_deluxemap_texture,
    embedded_lightmap_texture, external_lightmap_pages, 
    grass_ground_albedo_tint, grass_lightmap_sources,
    grass_local_fog_slots, hdr_lightmap_indexed, load_external_lightmap,
    load_legacy_footprint_marks, load_movement, load_reflection_probes, log_reflection_cache,
    map_asset_name, map_content_hash, material_debug_info, material_has_promotable_environment_stage,
    material_render_is_guaranteed_discarded, recover_impossible_masked_depth_seed,
    materials, neutral_deluxemap, order_pvs_pieces, phase_lap, planar_group_key,
    prepare_static_light_grid, pvs_signature, render_position, resolved_bsp_surface_fog,
    retain_authored_planar_mirrors, static_bsp_ao_cache_info, try_load_external_deluxemap,
    try_load_hdr_lightmap, Arc, AssetSearchPath, Atlas, BTreeMap, BTreeSet, Bsp, BspMapStats,
    DrawClass, Geometry, GpuVertex, GrassInstance, GrassPlanting, GroupKey, InlineModelGeometry,
    WorldFlare,
    Instant, LegacyDlightSurface, MapJobPool, MapLoadTimings, MapPrepareOptions, Path,
    PrepStageKeys, PreparedMap, PreparedPortalDrawPlan, SourceMapLighting, SpawnPoint,
    StageFingerprint, SurfaceKind, SurfaceMaterial, Task, TextureData, Textures, Vec3,
    WorldGeometryChunk, LIGHTMAP_BY_VERTEX, MAX_FILE_BYTES, overbright_rgb, shift_lightmap_rgba,
};

/// Player collision by the engine of the game whose VFS the map came from:
/// jk2mv's clip-map code for JK2, OpenJK's for JKA.
fn map_collision_world(bytes: &[u8], jk2: bool) -> Result<jka_movement::CollisionWorld, String> {
    if jk2 {
        jka_movement::CollisionWorld::from_jk2_bsp(bytes)
    } else {
        jka_movement::CollisionWorld::from_bsp(bytes)
    }
}

const STEAM_AUDIO_MATERIAL_TABLE: &str = "steamaudio/materials.txt";

/// Optional `steamaudio/materials.txt` from the game's VFS (loose or pk3):
/// shader -> game material for shaders whose BSP names none.
fn steam_audio_material_table(assets: &mut AssetSearchPath) -> std::collections::HashMap<String, u8> {
    match assets.read(STEAM_AUDIO_MATERIAL_TABLE, 4 * 1024 * 1024) {
        Ok(Some(asset)) => {
            let (table, unknown) = crate::steam_audio::parse_material_table(&String::from_utf8_lossy(&asset.bytes));
            devprintln!(1, "Steam Audio: {STEAM_AUDIO_MATERIAL_TABLE}: {} shaders{}", table.len(),
                if unknown > 0 { format!(", {unknown} lines name no game material") } else { String::new() });
            table
        }
        _ => std::collections::HashMap::new(),
    }
}

/// Vercidium's closed clip-map brushes and open curve facets, including the
/// model ranges needed to place doors and lifts independently of the world.
pub fn vercidium_solid_mesh(collision: &jka_movement::CollisionWorld) -> Option<Result<jka_assets::bsp::AcousticMesh, String>> {
    const MATERIAL_MASK: i32 = 0x1f;
    const SURF_SKY: i32 = 0x2000;
    let triangles = match collision.export_solid_triangles()? {
        Ok(triangles) => triangles,
        Err(error) => return Some(Err(error)),
    };
    if triangles.is_empty() {
        return Some(Err("clip map exported no solid triangles".into()));
    }
    let mut mesh = jka_assets::bsp::AcousticMesh {
        vertices: Vec::with_capacity(triangles.len() * 3),
        triangles: Vec::with_capacity(triangles.len()),
        materials: Vec::with_capacity(triangles.len()),
        acoustic_flags: Vec::with_capacity(triangles.len()),
        submodels: Vec::new(),
        brushes: Vec::with_capacity(triangles.len()),
    };
    let append = |mesh: &mut jka_assets::bsp::AcousticMesh, triangle: &jka_movement::SolidTriangle| -> Result<(), String> {
        let Ok(base) = u32::try_from(mesh.vertices.len()) else {
            return Err("Vercidium solid mesh vertex index overflow".into());
        };
        mesh.vertices.extend(triangle.points.chunks_exact(3).map(|p| [p[0], p[1], p[2]]));
        mesh.triangles.push([base, base + 1, base + 2]);
        mesh.materials.push((triangle.surface_flags & MATERIAL_MASK) as u8);
        mesh.acoustic_flags.push(if triangle.surface_flags & SURF_SKY != 0 { jka_assets::bsp::ACOUSTIC_SKY } else { 0 });
        mesh.brushes.push(triangle.brush);
        Ok(())
    };
    for triangle in &triangles {
        if let Err(error) = append(&mut mesh, triangle) { return Some(Err(error)); }
    }
    match collision.export_model_triangles() {
        Some(Ok(models)) => for (model, triangles) in models {
            let first = mesh.triangles.len() as u32;
            for triangle in &triangles {
                if let Err(error) = append(&mut mesh, triangle) { return Some(Err(error)); }
            }
            mesh.submodels.push(jka_assets::bsp::AcousticSubmodel {
                model: model as u32, first, count: mesh.triangles.len() as u32 - first,
            });
        },
        Some(Err(error)) => eprintln!("Vercidium: brush models left out of the acoustic scene: {error}"),
        None => {}
    }
    Some(Ok(mesh))
}

/// Steam Audio's clip-map scene with material table overrides, absorbing sky,
/// and separate brush model ranges. Callers use the BSP mesh if export fails.
fn steam_audio_scene_mesh(
    collision: &jka_movement::CollisionWorld,
    bsp: &Bsp,
    table: &std::collections::HashMap<String, u8>,
) -> Option<Result<jka_assets::bsp::AcousticMesh, String>> {
    const MATERIAL_MASK: i32 = 0x1f;
    const SURF_SKY: i32 = 0x2000;
    let triangles = match collision.export_solid_triangles()? {
        Ok(triangles) => triangles,
        Err(error) => return Some(Err(error)),
    };
    if triangles.is_empty() {
        return Some(Err("clip map exported no solid triangles".into()));
    }
    let mut mesh = jka_assets::bsp::AcousticMesh {
        vertices: Vec::with_capacity(triangles.len() * 3),
        triangles: Vec::with_capacity(triangles.len()),
        materials: Vec::with_capacity(triangles.len()),
        acoustic_flags: Vec::with_capacity(triangles.len()),
        submodels: Vec::new(),
        brushes: Vec::new(),
    };
    // The world first, then each brush model (a door, a lift) as a range of
    // its own, where the map has it; Steam Audio moves those as their
    // entities move, and its path bake uses the world alone.
    let models = match collision.export_model_triangles() {
        Some(Ok(models)) => models,
        Some(Err(error)) => {
            eprintln!("Steam Audio: brush models left out of the acoustic scene: {error}");
            Vec::new()
        }
        None => Vec::new(),
    };
    let mut by_table = 0_usize;
    let world_count = triangles.len();
    let mut ranges = Vec::with_capacity(models.len());
    let mut all = triangles;
    for (model, model_triangles) in models {
        ranges.push(jka_assets::bsp::AcousticSubmodel { model: model as u32, first: all.len() as u32, count: model_triangles.len() as u32 });
        all.extend(model_triangles);
    }
    let triangles = all;
    for triangle in &triangles {
        let Ok(base) = u32::try_from(mesh.vertices.len()) else {
            return Some(Err("Steam Audio scene vertex index overflow".into()));
        };
        mesh.vertices.extend(triangle.points.chunks_exact(3).map(|p| [p[0], p[1], p[2]]));
        mesh.triangles.push([base, base + 1, base + 2]);
        let shader = usize::try_from(triangle.shader).ok()
            .or_else(|| usize::try_from(triangle.surface).ok().and_then(|surface| bsp.surfaces.get(surface)).map(|surface| surface.shader))
            .and_then(|shader| bsp.shaders.get(shader));
        let mut flags = if triangle.surface_flags & SURF_SKY != 0 { jka_assets::bsp::ACOUSTIC_SKY } else { 0 };
        let tabled = (flags == 0).then(|| shader)
            .flatten()
            .and_then(|shader| table.get(&String::from_utf8_lossy(&shader.name).to_ascii_lowercase()).copied());
        let material = match tabled {
            Some(material) => {
                flags |= crate::steam_audio::ACOUSTIC_MATERIAL_BY_TABLE;
                by_table += 1;
                material
            }
            None => (triangle.surface_flags & MATERIAL_MASK) as u8,
        };
        mesh.materials.push(material);
        mesh.acoustic_flags.push(flags);
    }
    mesh.submodels = ranges;
    devprintln!(1, "Steam Audio scene from the clip map: {world_count} world triangles, {} brush models with {} more, {by_table} with a material from {STEAM_AUDIO_MATERIAL_TABLE}",
        mesh.submodels.len(), mesh.triangles.len() - world_count);
    Some(Ok(mesh))
}

/// A shading normal is not a geometric face plane: q3map phong terrain can
/// have varying heights even when its RBSP surface kind is Planar. Reject by
/// a plane only when every vertex actually lies on it; otherwise use bounds.
fn legacy_dlight_cull_plane(points: impl Iterator<Item = Vec3> + Clone) -> [f32; 4] {
    let Some(origin) = points.clone().next() else { return [0.0; 4]; };
    let Some(edge) = points.clone().map(|point| point - origin)
        .find(|edge| edge.length_squared() > 1.0e-10)
    else { return [0.0; 4]; };
    let Some(normal) = points.clone().map(|point| edge.cross(point - origin))
        .find(|normal| normal.length_squared() > 1.0e-10)
        .map(Vec3::normalize)
    else { return [0.0; 4]; };
    if points.clone().any(|point| normal.dot(point - origin).abs() > 0.1) {
        return [0.0; 4];
    }
    [normal.x, normal.y, normal.z, normal.dot(origin)]
}

pub fn prepare(root: &Path, game: Option<&Path>, name: &str) -> Result<PreparedMap, String> {
    prepare_internal(root, game, name, None, MapPrepareOptions::default(), None, None)
}

pub fn prepare_with_options(
    root: &Path,
    game: Option<&Path>,
    name: &str,
    options: MapPrepareOptions,
) -> Result<PreparedMap, String> {
    prepare_internal(root, game, name, None, options, None, None)
}

/// `prepare_with_options` that reuses unchanged stages of an earlier preparation.
#[cfg(test)]
pub fn prepare_with_seed(
    root: &Path,
    game: Option<&Path>,
    name: &str,
    options: MapPrepareOptions,
    seed: &Arc<PreparedMap>,
) -> Result<PreparedMap, String> {
    prepare_internal(root, game, name, None, options, Some(seed), None)
}

pub fn prepare_with_jobs_options(
    root: &Path,
    game: Option<&Path>,
    name: &str,
    jobs: &MapJobPool,
    options: MapPrepareOptions,
    seed: Option<&Arc<PreparedMap>>,
) -> Result<PreparedMap, String> {
    prepare_internal(root, game, name, Some(jobs), options, seed, None)
}

fn steam_audio_cache(
    root: &Path,
    game: Option<&Path>,
    name: &str,
    hash: u64,
    assets: &mut AssetSearchPath,
    eal_probes: bool,
) -> crate::steam_audio::SteamAudioBakeCacheInfo {
    let cache = crate::steam_audio::cache_info(root, game, name, hash);
    if !eal_probes { return cache; }
    match jka_audio::audio::read_eal_map(assets, name) {
        Ok(Some((_, map))) => cache.with_eal(map),
        Ok(None) => cache,
        Err(error) => {
            eprintln!("{name}: Steam Audio EAL probe guidance unavailable: {error}");
            cache
        }
    }
}

/// Prepare only the Steam Audio data for an already-running BSP, without
/// rebuilding renderer assets or map collision.
pub fn prepare_steam_audio_scene(
    root: &Path,
    game: Option<&Path>,
    name: &str,
    allow_asset_overrides: bool,
    eal_probes: bool,
) -> Result<crate::scene::PreparedSteamAudioScene, String> {
    let asset_name = map_asset_name(name, "bsp")?;
    let mut assets = AssetSearchPath::open_game(root, game).map_err(|error| error.to_string())?;
    assets.set_allow_asset_overrides(allow_asset_overrides);
    let asset = assets
        .read(&asset_name, MAX_FILE_BYTES)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("Map {asset_name} not found on the game/base asset search path"))?;
    let map_hash = map_content_hash(asset.bytes.as_slice());
    let bsp = Bsp::parse(asset.bytes.as_slice()).map_err(|error| error.to_string())?;
    // As in a full map preparation: the clip map's solid world, else the BSP
    // acoustic mesh (JK2 maps, or an export failure).
    let clip_map = map_collision_world(asset.bytes.as_slice(), assets.jk2_version().is_some())
        .ok()
        .and_then(|collision| {
            let table = steam_audio_material_table(&mut assets);
            steam_audio_scene_mesh(&collision, &bsp, &table)
        });
    let acoustic_mesh = Arc::new(match clip_map {
        Some(Ok(mesh)) => mesh,
        Some(Err(error)) => {
            eprintln!("{name}: Steam Audio clip-map scene unavailable, using the BSP mesh: {error}");
            bsp.world_acoustic_mesh(4).map_err(|error| error.to_string())?
        }
        None => bsp.world_acoustic_mesh(4).map_err(|error| error.to_string())?,
    });
    let cache = steam_audio_cache(root, game, name, map_hash, &mut assets, eal_probes);

    let (bake, bake_request) = match crate::steam_audio::load_cached_bake(&cache) {
        Ok(Some(data)) => (Some(Arc::new(data)), None),
        Ok(None) | Err(_) => {
            let num_threads = std::thread::available_parallelism()
                .map_or(1, |count| count.get().saturating_sub(2).clamp(1, 8));
            (
                None,
                Some(crate::steam_audio::SteamAudioBakeRequest {
                    mesh: Arc::clone(&acoustic_mesh),
                    cache,
                    num_threads,
                }),
            )
        }
    };

    Ok(crate::scene::PreparedSteamAudioScene {
        eal_probes,
        acoustic_mesh,
        bake,
        bake_request,
    })
}

/// Records a stage lent by the seed and shows it as finished on the loading panel.
pub(in crate::scene) fn note_reused_stage(
    jobs: Option<&MapJobPool>,
    reused: &mut Vec<&'static str>,
    label: &'static str,
    task: Task,
) {
    reused.push(label);
    if let Some(jobs) = jobs {
        jobs.mark_reused(task);
    }
}

/// Invoked on the map loader, once the *main* BSP's exact immutable shader
/// table is available, before texture/material/geometry preparation finishes.
pub type ShaderReadyHook<'a> = dyn FnMut(
    &AssetSearchPath, &Arc<BTreeMap<String, jka_assets::shader::Shader>>,
) + 'a;

pub(in crate::scene) fn prepare_internal(
    root: &Path,
    game: Option<&Path>,
    name: &str,
    jobs: Option<&MapJobPool>,
    options: MapPrepareOptions,
    seed: Option<&Arc<PreparedMap>>,
    shader_ready: Option<&mut ShaderReadyHook<'_>>,
) -> Result<PreparedMap, String> {
    let prepare_started = Instant::now();
    let mut load_timings = MapLoadTimings {
        worker_count: jobs.map_or(1, MapJobPool::worker_count),
        ..Default::default()
    };
    let asset_name = map_asset_name(name, "bsp")?;
    if jobs.is_some_and(MapJobPool::is_superseded) {
        return Err("superseded map preparation".into());
    }
    let archive_opens_before = jka_assets::pk3::archive_open_stats();

    let stage = Instant::now();
    let mut assets = AssetSearchPath::open_game(root, game).map_err(|error| error.to_string())?;
    assets.set_allow_asset_overrides(options.allow_asset_overrides);
    assets.set_pbr_asset_overrides(options.asset_overrides_pbr_only && options.pbr_materials);
    load_timings.asset_index_ms = stage.elapsed().as_secs_f64() * 1000.0;
    // EAL with the Steam fallback: a level with its own `.eal` needs no Steam scene.
    let mut options = options;
    if options.steam_audio && options.steam_audio_unless_eal && jka_audio::audio::map_has_eal(&assets, name) {
        options.steam_audio = false;
    }

    let stage = Instant::now();
    let asset = assets
        .read(&asset_name, MAX_FILE_BYTES)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("Map {asset_name} not found on the game/base asset search path"))?;
    load_timings.bsp_read_ms = stage.elapsed().as_secs_f64() * 1000.0;
    let asset_source = asset.source.clone();
    let bytes = Arc::new(asset.bytes);
    // FNV-1a over the whole BSP is a serial byte chain (tens of ms on a big map),
    // and its value names on-disk caches so it cannot change. With a worker pool
    // and no seed to validate, it runs beside the BSP parse on an idle worker and
    // is joined once the parse is done; otherwise it is computed right here.
    let hash_job = match jobs {
        Some(jobs) if seed.is_none() => {
            let hash_bytes = Arc::clone(&bytes);
            Some(jobs.submit(Task::MapPrepare, move || {
                map_content_hash(hash_bytes.as_slice())
            })?)
        }
        _ => None,
    };
    let inline_hash = hash_job
        .is_none()
        .then(|| map_content_hash(bytes.as_slice()));

    let mut warnings = Vec::new();
    // A previous preparation of this same map (the app's restart cache) lends
    // every stage whose inputs are unchanged, so a forced re-prepare does not
    // redo them. Nothing extra is stored: the seed is data the app already holds.
    let seed = seed.filter(|seed| inline_hash == Some(seed.map_hash));
    let mut reused = Vec::<&'static str>::new();
    // Collision and the acoustic mesh read only the BSP bytes.
    let seed_collision = seed
        .filter(|_| !options.visual_only)
        .and_then(|seed| seed.collision.clone());
    // Only EchoField's BSP acoustic mesh is reusable as the base mesh: the
    // Steam Audio mesh is the clip map's solid world, derived again below.
    let seed_acoustic = seed.and_then(|seed| match &seed.echo_geometry { Some(jka_audio::EchoGeometryInput::Prepared(_,mesh,_))=>Some(Arc::clone(mesh)),_=>None });
    if seed_collision.is_some() {
        note_reused_stage(jobs, &mut reused, "collision", Task::MapCollision);
    }

    let mut steam_audio_job = None;
    let mut steam_audio_sync = None;
    // The collision world is not needed until after texture preload has been
    // queued, so with a worker pool it is joined later (see below) instead of
    // stalling the loader right after the BSP parse.
    let mut collision_pending = None;
    let (bsp, (mesh, inline_visual), collision) = if let Some(jobs) = jobs {
        let parse_bytes = Arc::clone(&bytes);
        let parse = jobs.submit(Task::MapBspParse, move || {
            let started = Instant::now();
            let result = Bsp::parse(parse_bytes.as_slice())
                .map_err(|error| error.to_string())
                .and_then(|bsp| {
                    let (mesh, inline) = bsp.visual_meshes(f32::from_bits(options.patch_subdivisions_bits), options.patch_stitching).map_err(|error| error.to_string())?;
                    Ok((Arc::new(bsp), (Arc::new(mesh), inline)))
                });
            (result, started.elapsed().as_secs_f64() * 1000.0)
        })?;

        if !options.visual_only && seed_collision.is_none() {
            let collision_bytes = Arc::clone(&bytes);
            let jk2 = assets.jk2_version().is_some();
            collision_pending = Some(jobs.submit(Task::MapCollision, move || {
                let started = Instant::now();
                let result = map_collision_world(collision_bytes.as_slice(), jk2);
                (result, started.elapsed().as_secs_f64() * 1000.0)
            })?);
        }

        // While BSP/collision CPU work is running, keep the loader thread useful:
        // animation.cfg IO and shader-file reads overlap those worker jobs.
        let movement_stage = Instant::now();
        let movement = (!options.visual_only).then(|| load_movement(&mut assets, &mut warnings)).flatten();
        load_timings.movement_ms = movement_stage.elapsed().as_secs_f64() * 1000.0;
        let (library, library_debug) = materials::shared_shader_library(
            &mut assets,
            &mut warnings,
            Some(jobs),
            options.pbr_materials,
        )?;
        load_timings.shader_read_ms = library_debug.read_ms;
        load_timings.shader_parse_wall_ms = library_debug.parse_wall_ms;
        load_timings.shader_parse_cpu_ms = library_debug.parse_cpu_ms;
        if !jobs.is_superseded() {
            if let Some(ready) = shader_ready { ready(&assets, &library); }
        }

        // Workers idle while the parse finishes. Have a few open the retail
        // archives so the parallel texture reads that follow find ready handles
        // (opening one parses its whole central directory). Queued after the
        // shader library so it cannot delay shader parsing.
        for _ in 0..jobs.worker_count().saturating_sub(3).min(5) {
            let mut warm = assets.fork();
            jobs.submit(Task::MapPrepare, move || warm.warm_stock_archives())?;
        }
        let (parsed, parse_ms) = parse.join()?;
        load_timings.bsp_parse_ms = parse_ms;
        let (bsp, mesh) = parsed?;
        if options.steam_audio || options.echo_acoustics {
            if let Some(hit) = seed_acoustic.clone() {
                note_reused_stage(Some(jobs), &mut reused, "acoustic mesh", Task::MapAcoustics);
                steam_audio_sync = Some((Ok(hit), 0.0));
            } else {
                let acoustic_bsp = Arc::clone(&bsp);
                steam_audio_job = Some(jobs.submit(Task::MapAcoustics, move || {
                    let started = Instant::now();
                    let result = acoustic_bsp
                        .world_acoustic_mesh(4)
                        .map(Arc::new)
                        .map_err(|error| error.to_string());
                    (result, started.elapsed().as_secs_f64() * 1000.0)
                })?);
            }
        }
        (
            bsp,
            mesh,
            (seed_collision, movement, library, library_debug),
        )
    } else {
        let stage = Instant::now();
        let bsp = Arc::new(Bsp::parse(bytes.as_slice()).map_err(|e| e.to_string())?);
        let (mesh, inline) = bsp.visual_meshes(f32::from_bits(options.patch_subdivisions_bits), options.patch_stitching).map_err(|e| e.to_string())?;
        let mesh = (Arc::new(mesh), inline);
        load_timings.bsp_parse_ms = stage.elapsed().as_secs_f64() * 1000.0;

        let stage = Instant::now();
        let collision = if options.visual_only {
            None
        } else if let Some(hit) = seed_collision {
            Some(hit)
        } else {
            match map_collision_world(bytes.as_slice(), assets.jk2_version().is_some()) {
                Ok(world) => Some(world),
                Err(error) => {
                    warnings.push(format!("Player collision unavailable: {error}"));
                    None
                }
            }
        };
        if !options.visual_only {
            load_timings.collision_ms = stage.elapsed().as_secs_f64() * 1000.0;
        }

        if options.steam_audio || options.echo_acoustics {
            if let Some(hit) = seed_acoustic.clone() {
                note_reused_stage(jobs, &mut reused, "acoustic mesh", Task::MapAcoustics);
                steam_audio_sync = Some((Ok(hit), 0.0));
            } else {
                let acoustic_stage = Instant::now();
                let result = bsp
                    .world_acoustic_mesh(4)
                    .map(Arc::new)
                    .map_err(|error| error.to_string());
                steam_audio_sync = Some((result, acoustic_stage.elapsed().as_secs_f64() * 1000.0));
            }
        }

        let stage = Instant::now();
        let movement = (!options.visual_only).then(|| load_movement(&mut assets, &mut warnings)).flatten();
        load_timings.movement_ms = stage.elapsed().as_secs_f64() * 1000.0;
        let (library, library_debug) =
            materials::shared_shader_library(&mut assets, &mut warnings, None, options.pbr_materials)?;
        load_timings.shader_read_ms = library_debug.read_ms;
        load_timings.shader_parse_wall_ms = library_debug.parse_wall_ms;
        load_timings.shader_parse_cpu_ms = library_debug.parse_cpu_ms;
        (bsp, mesh, (collision, movement, library, library_debug))
    };
    let (collision, movement, library, library_debug) = collision;
    let mut mesh = mesh;
    let deep_snow = (options.deep_snow && !options.menu_look)
        .then(|| super::deep_snow::raise(&bsp, Arc::get_mut(&mut mesh)?, &library, f32::from_bits(options.deep_snow_drifts))).flatten().unwrap_or_default();
    if jobs.is_some_and(MapJobPool::is_superseded) {
        return Err("superseded map preparation".into());
    }
    // Rapier/weather keep their original subdivision-4, unstitched geometry.
    // Tessellate it on a worker while the loader queues textures; it is needed
    // whenever collision loads, which is nearly always.
    let stable_mesh_job = match jobs {
        Some(jobs) if options.client_physics || !options.visual_only => {
            let stable_bsp = Arc::clone(&bsp);
            Some(jobs.submit(Task::MapPrepare, move || {
                stable_bsp.world_mesh(4).map_err(|error| error.to_string())
            })?)
        }
        _ => None,
    };
    let map_hash = match hash_job {
        Some(job) => job.join()?,
        None => inline_hash.expect("map hash computed inline without a hash job"),
    };
    let mut static_bsp_ao_cache = Some(static_bsp_ao_cache_info(root, game, name, map_hash));
    let steam_audio_bake_cache = options
        .steam_audio
        .then(|| steam_audio_cache(root, game, name, map_hash, &mut assets, options.steam_audio_eal_probes));
    let mut phase_clock = prepare_started;
    phase_lap(&mut load_timings, 0, &mut phase_clock);
    let (inline_mesh, inline_batch_models) = inline_visual;
    let mut river_plans = Vec::new();
    let mut river_debug = Vec::new();
    if options.river_promotion != 0 && !options.visual_only && !options.menu_look {
        match super::river_promotion::detect(&bsp, &mesh, &inline_mesh, &inline_batch_models, &library, options.river_promotion) {
            Ok(bodies) => {
                super::river_promotion::report(&bsp, &bodies);
                river_debug = bodies.iter()
                    .map(|body| super::river_promotion::debug::BodyDebug::new(&bsp, body)).collect();
                river_plans = if options.river_source {
                    super::river_promotion::flow::build(&bodies, &mut river_debug)
                } else {
                    super::river_promotion::plan::build(&bsp, &bodies, &mut river_debug, options.river_promotion)
                };
            },
            Err(error) => eprintln!("[RIVER PROMOTION] skipped: {error}"),
        }
    }

    // What counts as a river for `water_bodies`, whatever r_rivers and r_riverDetection ask for.
    let river_surfaces = if options.visual_only { Default::default() } else {
        super::river_promotion::surfaces(&bsp, &mesh, &inline_mesh, &inline_batch_models, &library)
    };

    // Which shaders (and so which textures) the map uses needs only the meshes and
    // the shader library. Queue texture reads and decodes on the workers right now
    // so they overlap everything the loader does until `preload_finish`.
    let mut used: BTreeSet<_> = mesh
        .batches
        .iter()
        .chain(&inline_mesh.batches)
        .map(|batch| batch.shader)
        .collect();
    // MST_FLARE has no mesh triangles, but its shader still needs to be
    // decoded/uploaded, including flare-only images and animation stages.
    for surface_id in bsp.models[0].surfaces.clone() {
        let surface = &bsp.surfaces[surface_id];
        if surface.flare.is_some() { used.insert(surface.shader); }
    }
    let used_shader_names: Vec<String> = used
        .iter()
        .filter_map(|&index| bsp.shaders.get(index))
        .map(|shader| String::from_utf8_lossy(&shader.name).to_ascii_lowercase())
        .collect();
    let mut textures = Textures::new();
    textures.set_pbr_companions(options.pbr_materials);
    textures.set_relief_heights(options.relief_heights);
    if let Some(seed) = seed {
        textures.set_seed(materials::TextureSeed::new(seed));
    }
    let texture_preload = if let Some(jobs) = jobs {
        let requests = materials::primary_texture_requests(
            &used_shader_names,
            &library,
            options.omit_environment_stages,
        );
        Some(textures.preload_start(&assets, &requests, jobs)?)
    } else {
        None
    };
    // By now the collision job has had the whole mesh build to finish.
    let collision = if let Some(job) = collision_pending {
        let (collision_result, collision_ms) = job.join()?;
        load_timings.collision_ms = collision_ms;
        match collision_result {
            Ok(world) => Some(world),
            Err(error) => {
                warnings.push(format!("Player collision unavailable: {error}"));
                None
            }
        }
    } else {
        collision
    };

    let stable_mesh = if options.client_physics || collision.is_some() {
        Some(Arc::new(match stable_mesh_job {
            Some(job) => job.join()??,
            None => bsp.world_mesh(4).map_err(|error| error.to_string())?,
        }))
    } else { None };
    // Nothing in preparation reads the physics mesh, so its BVH is built on a
    // worker and joined when the prepared map is put together.
    let mut physics_collision = crate::cgame_shared::PhysicsMapMesh::default();
    let mut physics_job = None;
    if options.client_physics {
        let mesh = stable_mesh.as_ref().expect("physics mesh built");
        if let Some(jobs) = jobs {
            let (bsp, mesh) = (Arc::clone(&bsp), Arc::clone(mesh));
            physics_job = Some(jobs.submit(Task::MapPrepare, move || {
                let started = Instant::now();
                let physics = bsp_physics_collision_mesh(&bsp, &mesh);
                (physics, started.elapsed().as_secs_f64() * 1000.0)
            })?);
        } else {
            physics_collision = bsp_physics_collision_mesh(&bsp, mesh);
        }
    }
    // R_MarkFragments reads the runtime shader's flags, so the scripts win over
    // the flags compiled into the BSP shader lump.
    let mark_shader_flags: Vec<(u32, u32)> = bsp
        .shaders
        .iter()
        .map(|shader| {
            let name = String::from_utf8_lossy(&shader.name).to_ascii_lowercase();
            library
                .get(&name)
                .map_or((shader.surface_flags, shader.contents), |script| {
                    (
                        script.collision_surface_flags_add,
                        script.collision_contents_add,
                    )
                })
        })
        .collect();
    // Geometry/UV index can be prepared before image decode; attach its small
    // material-color thumbnails below when the authored stages are resolved.
    let mut mark_surfaces = (!options.visual_only).then(||
        jka_assets::bsp::MarkSurfaces::from_bsp(&bsp, &mesh, &mark_shader_flags)
    );
    if let Some(marks) = mark_surfaces.as_mut().filter(|_| !deep_snow.ground.is_empty()) {
        marks.split_snow(|shader, p| deep_snow.depths.get(shader).filter(|&&depth| depth > 0.0)
            .and_then(|_| deep_snow.ground.get(&super::render_position(p).map(f32::to_bits))).map(|under| under.0));
    }

    let bsp_stats = BspMapStats {
        inline_model_midpoints: bsp
            .models
            .iter()
            .map(|model| std::array::from_fn(|i| (model.mins[i] + model.maxs[i]) * 0.5))
            .collect(),
        inline_model_bounds: bsp
            .models
            .iter()
            .map(|model| (model.mins, model.maxs))
            .collect(),
        inline_model_glass_faces: bsp
            .models
            .iter()
            .map(|model| {
                // RE_GetBModelVerts reads authored model geometry, not the
                // axial model bounds. Select the main pane face once at load.
                model.surfaces.clone().filter_map(|index| {
                    let surface = bsp.surfaces.get(index)?;
                    if surface.kind != jka_assets::bsp::SurfaceKind::Planar {
                        return None;
                    }
                    let vertices = bsp.vertices.get(surface.vertices.clone())?;
                    if vertices.len() != 4 {
                        return None; // No invented quad for an arbitrary polygon.
                    }
                    let quad: [[f32; 3]; 4] = std::array::from_fn(|i| vertices[i].position);
                    let a = std::array::from_fn::<_, 3, _>(|i| quad[1][i] - quad[0][i]);
                    let b = std::array::from_fn::<_, 3, _>(|i| quad[3][i] - quad[0][i]);
                    let cross: [f32; 3] = [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ];
                    let area_squared = cross.iter().map(|c| c * c).sum::<f32>();
                    (area_squared > 1.0).then_some((area_squared, quad))
                }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, quad)| quad)
            })
            .collect(),
        brushes: bsp.brushes.len(),
        brush_sides: bsp.brush_sides.len(),
        planes: bsp.planes.len(),
        surfaces: bsp.surfaces.len(),
        vertices: bsp.vertices.len(),
        indices: bsp.indices.len(),
        collision_nodes: bsp.collision.as_ref().map_or(0, |tree| tree.nodes.len()),
        collision_leaves: bsp.collision.as_ref().map_or(0, |tree| tree.leaves.len()),
        pvs_clusters: bsp
            .visibility
            .as_ref()
            .map_or(0, |visibility| visibility.clusters),
    };
    let distance_cull = bsp_worldspawn_distance_cull(&bsp, &mut warnings);
    // TaystJK SP_worldspawn: G_SpawnString("music", "", &text) -> CS_MUSIC.
    // Preserve the authored intro/loop pair verbatim; parsing belongs to CGame.
    let worldspawn_music = bsp.entities.iter().find(|entity| {
        entity.properties.iter().rev().any(|(key, value)| {
            key.eq_ignore_ascii_case(b"classname") && value.eq_ignore_ascii_case(b"worldspawn")
        })
    }).and_then(|entity| {
        entity.properties.iter().rev().find(|(key, _)| key.eq_ignore_ascii_case(b"music"))
            .map(|(_, value)| String::from_utf8_lossy(value).into_owned())
    });
    let source_map_lighting = bsp.entities.iter().find(|entity| {
        entity.properties.iter().rev().any(|(key, value)| {
            key.eq_ignore_ascii_case(b"classname") && value.eq_ignore_ascii_case(b"worldspawn")
        })
    }).map_or_else(SourceMapLighting::default, |entity| {
        let mut world = jka_assets::map::MapEntity::default();
        for (key, value) in &entity.properties {
            let key = String::from_utf8_lossy(key).to_ascii_lowercase();
            if matches!(key.as_str(), "ambient" | "_ambient" | "_minlight" | "_color") {
                world.properties.insert(key, String::from_utf8_lossy(value).into_owned());
            }
        }
        crate::scene::lighting::map_world_lighting(&world)
    });
    let sky_portal = bsp_sky_portal(&bsp);
    let global_fog_num = bsp_global_fog_num(&bsp);
    let global_fog = bsp_global_fog_params(&bsp, &library);
    let local_fogs = crate::weather::fog::bsp_local_fog_volumes(&bsp, &library);
    if let Some(fog) = global_fog {
        devprintln!(
            1,
            "{name}: BSP global fog rgb=({:.3}, {:.3}, {:.3}) depth={:.1}",
            fog[0],
            fog[1],
            fog[2],
            fog[3]
        );
    }
    phase_lap(&mut load_timings, 1, &mut phase_clock);
    let lightmap_stage = Instant::now();
    let embedded_lightmap_pages = bsp.lightmaps.len() / (128 * 128 * 3);
    let mut referenced_lightmaps = external_lightmap_pages(&mesh);
    referenced_lightmaps.extend(external_lightmap_pages(&inline_mesh));
    let world_deluxe_mapping = embedded_deluxe_mapping(&mesh, embedded_lightmap_pages);
    let hdr_lightmaps_available = options.float_lightmap && hdr_lightmap_indexed(&assets, name);

    let mesh_uvs_bounded = |mesh: &jka_assets::bsp::Mesh| {
        mesh.batches.iter().all(|batch| {
            let slot = (0..4).find(|&i| batch.lightmaps[i] >= 0 && batch.lightmap_styles[i] < 254);
            slot.is_none_or(|slot| {
                mesh.indices[batch.indices.clone()].iter().all(|&index| {
                    mesh.vertices[index as usize].lightmap_uv[slot]
                        .iter()
                        .all(|v| (0.0..=1.0).contains(v))
                })
            })
        })
    };
    // Inline models share the world's lightmap pages, so they must also fit
    // the atlas before it can replace per-page lightmaps.
    let bounded_uvs = mesh_uvs_bounded(&mesh) && mesh_uvs_bounded(&inline_mesh);
    // An atlas cannot preserve the q3map2 lightmap/deluxemap pairing or FP16
    // companion values without building a second typed atlas. Keep the classic
    // atlas for ordinary 8-bit maps and use per-page textures for richer data.
    let mut atlas = (embedded_lightmap_pages > 0
        && bounded_uvs
        && !world_deluxe_mapping
        && !options.float_lightmap)
        .then(|| Atlas::new(&bsp.lightmaps));
    if let Some(atlas) = atlas.as_mut() {
        let separated = atlas.separate_receivers(&[&mesh, &inline_mesh]);
        if separated > 0 {
            // AO caches final atlas pixels and otherwise keys only on the BSP.
            // Give this receiver layout its own version namespace; an existing
            // cache must not overwrite the copied charts with old atlas pixels.
            if let Some(cache) = static_bsp_ao_cache.as_mut() {
                // Bit 30 distinguishes normal-aware chart separation from the old position-only layout.
                cache.version |= (1 << 31) | (1 << 30);
            }
            println!("[LIGHTMAP ATLAS] separated {separated} aliased receiver charts; {}x{}; authored RGB preserved", atlas.width, atlas.height);
        }
        if options.map_overbright_bits != options.overbright_bits {
            for pixel in atlas.rgba.chunks_exact_mut(4) {
                let rgb = overbright_rgb(
                    [pixel[0], pixel[1], pixel[2]], options.map_overbright_bits, options.overbright_bits,
                );
                pixel[..3].copy_from_slice(&rgb);
            }
        }
    }

    let mut external_lightmaps = Vec::new();
    let mut external_deluxemaps = Vec::new();
    let mut external_lightmap_lookup = BTreeMap::new();
    let mut missing_external_lightmaps = BTreeSet::new();
    if embedded_lightmap_pages == 0 && !referenced_lightmaps.is_empty() {
        let paired_external = referenced_lightmaps.iter().all(|page| page % 2 == 0);
        let mut deluxe_count = 0usize;
        for &page in &referenced_lightmaps {
            // TaystJK skips absent external pages and later substitutes vertex
            // lighting for shaders that reference them. Keep the same behavior
            // instead of failing the entire BSP; real decode errors still fail.
            let Some(image) = load_external_lightmap(
                &mut assets, name, page, options.float_lightmap,
                options.map_overbright_bits, options.overbright_bits,
            )? else {
                missing_external_lightmaps.insert(page);
                continue;
            };
            let gpu_index = external_lightmaps.len();
            let deluxe = try_load_external_deluxemap(&mut assets, name, page, paired_external)?;
            if deluxe.is_some() {
                deluxe_count += 1;
            }
            external_lightmaps.push(image);
            external_deluxemaps.push(
                deluxe
                    .unwrap_or_else(|| neutral_deluxemap(format!("{name} neutral deluxe {page}"))),
            );
            external_lightmap_lookup.insert(page, gpu_index);
        }
        if !external_lightmaps.is_empty() {
            warnings.push(format!(
                "{name}: using {} external lightmap page(s) from maps/{name}/lm_XXXX{}",
                external_lightmaps.len(),
                if deluxe_count != 0 {
                    format!("; {deluxe_count} directional deluxemap companion(s)")
                } else {
                    String::new()
                }
            ));
        }
        if !missing_external_lightmaps.is_empty() {
            let preview = missing_external_lightmaps.iter().take(8)
                .map(|page| format!("{page:04}"))
                .collect::<Vec<_>>().join(", ");
            warnings.push(format!(
                "{name}: {} missing external lightmap page(s) ({preview}{}); using BSP vertex colors for affected surfaces",
                missing_external_lightmaps.len(),
                if missing_external_lightmaps.len() > 8 { ", ..." } else { "" },
            ));
        }
    } else if world_deluxe_mapping {
        warnings.push(format!(
            "{name}: q3map2/Rend2 embedded deluxemaps detected ({} lightmap + direction pairs)",
            embedded_lightmap_pages / 2
        ));
    }
    if options.float_lightmap {
        warnings.push(if hdr_lightmaps_available {
            format!(
                "{name}: r_floatLightmap: HDR lm_XXXX.hdr companions detected; preserving baked lighting in FP16"
            )
        } else {
            format!(
                "{name}: r_floatLightmap: using FP16 lightmap storage (no HDR companion set detected)"
            )
        });
    }
    let lightmap_pages = if embedded_lightmap_pages > 0 {
        if world_deluxe_mapping {
            embedded_lightmap_pages / 2
        } else if atlas.is_some() {
            1
        } else {
            embedded_lightmap_pages
        }
    } else {
        external_lightmaps.len()
    };
    let static_light_grid = prepare_static_light_grid(&bsp, &mut assets, name, &mut warnings,
        options.map_overbright_bits, options.overbright_bits)?;
    load_timings.lightmap_ms = lightmap_stage.elapsed().as_secs_f64() * 1000.0;
    phase_lap(&mut load_timings, 2, &mut phase_clock);

    // Spawns, FX runners, brush entities and the entity graph read only the BSP,
    // so they run here while the workers are still decoding textures.
    // Mutable until the geometry exists: the menu scene stands its props on it.
    let mut static_models = bsp.static_models();
    let mut spawns: Vec<_> = bsp
        .deathmatch_spawns()
        .into_iter()
        .map(|spawn| SpawnPoint {
            position: {
                let mut p = render_position(spawn.origin);
                p[1] += 9.0;
                p
            },
            yaw: spawn.yaw.to_radians(),
            initial: spawn.initial,
            no_humans: spawn.no_humans,
            fallback: false,
        })
        .collect();
    if spawns.is_empty() {
        let model = &bsp.models[0];
        let center = std::array::from_fn(|i| (model.mins[i] + model.maxs[i]) * 0.5);
        let mut position = render_position(center);
        position[1] += 9.0;
        spawns.push(SpawnPoint {
            position,
            yaw: 0.0,
            fallback: true,
            ..SpawnPoint::default()
        });
    }
    let mut fx_runners = bsp_fx_runners(&bsp, &mut warnings);
    let world_effect_registrations = bsp_world_effect_registrations(&bsp);
    let brush_entities = bsp_brush_entities(&bsp);
    let entity_graph = Some(Arc::new(crate::entity_graph::EntityGraph::build(&bsp)));
    phase_lap(&mut load_timings, 3, &mut phase_clock);
    if let Some(preload) = texture_preload {
        // Everything above overlapped the workers; this is only the remainder.
        textures.preload_finish(preload)?;
    }
    // A superseded request (e.g. a getinfo prefetch invalidated by the
    // authoritative referenced-package list) must not hold the single map
    // loader thread through the multi-second material stage below.
    if jobs.is_some_and(MapJobPool::is_superseded) {
        return Err("superseded map preparation".into());
    }
    // Decode the automatic companion images describe will resolve (same
    // suffix precedence) on the worker pool instead of serially inside
    // describe. Applies to every map, not only the menu scene.
    if let Some(jobs) = jobs {
        let materials: Vec<_> = used.iter().filter_map(|&index| {
            let shader = bsp.shaders.get(index)?;
            let shader_name = String::from_utf8_lossy(&shader.name).to_ascii_lowercase();
            let shader_name = if options.menu_look {
                super::menu_look::material_swap(name, &shader_name)
                    .map(str::to_owned).unwrap_or(shader_name)
            } else { shader_name };
            Some((shader_name, shader.surface_flags))
        }).collect();
        textures.preload_material_companions(&assets, &materials, &library,
            &library_debug.origins, options.omit_environment_stages, jobs)?;
    }
    phase_lap(&mut load_timings, 4, &mut phase_clock);
    let material_stage = Instant::now();
    if let Some(jobs) = jobs {
        jobs.mark_started(Task::MapMaterials);
    }
    let sun = authored_sun(
        used_shader_names.iter().map(String::as_str),
        &library,
        &mut warnings,
    );
    let authored_sky_light = authored_sky_light(
        used_shader_names.iter().map(String::as_str),
        &library,
        &mut assets,
        &mut warnings,
    );
    let bsp_shader_names: Vec<String> = bsp.shaders.iter()
        .map(|shader| String::from_utf8_lossy(&shader.name).to_ascii_lowercase())
        .collect();
    // Reads and averages an image per emitter; joined with the warnings below.
    let surface_emission = super::source::SurfaceEmitters::collect(&bsp_shader_names, &library)
        .start(&mut assets, jobs)?;
    let describe_started = Instant::now();
    let stats_before = (
        textures.load_stats.read_ms,
        textures.load_stats.decode_ms,
        textures.load_stats.mip_ms,
        textures.load_stats.decoded_images,
        textures.images.len(),
    );
    textures.defer_shader_lights();
    let mut surface_materials: Vec<_> = bsp
        .shaders
        .iter()
        .enumerate()
        .map(|(index, shader)| {
            if !used.contains(&index) {
                return SurfaceMaterial {
                    hidden: true,
                    ..Default::default()
                };
            }
            let mut shader_name = String::from_utf8_lossy(&shader.name).to_ascii_lowercase();
            if options.menu_look {
                // Swap before describe so the replacement's surfaceSprites and
                // grass stages become this surface's emitters. Surface flags stay
                // the BSP's own (footsteps, puddles, collision are unchanged).
                if let Some(swap) = super::menu_look::material_swap(name, &shader_name) {
                    shader_name = swap.to_owned();
                }
            }
            let mut material = materials::describe(
                &shader_name,
                shader.surface_flags,
                library.get(&shader_name),
                library_debug.origins.get(&shader_name),
                &mut assets,
                &mut textures,
                options.gen_normal_maps,
                options.omit_environment_stages,
            );
            // A compiled BSP may preserve lava contents when the runtime
            // shader was remapped or its script is unavailable.
            material.thermal_lava |= shader.contents & 0x0000_0002 != 0;
            material.acid_slime |= shader.contents & 0x0002_0000 != 0;
            material.resolve_exclusive_liquid();
            material.deep_snow = deep_snow.depths.get(index).is_some_and(|&depth| depth > 0.0);
            if material.deep_snow && !deep_snow.weather[index] {
                material.surface_material = jka_assets::bsp::MATERIAL_SNOW as u8;
                // Ground that is snow only while it snows keeps its parallax for clear weather.
                material.drop_parallax();
            }
            material
        })
        .collect();
    materials::resolve_shader_lights(&mut surface_materials, &mut textures);
    let mut weather_occlusion = collision.as_ref().and_then(|_| {
        bsp_weather_occlusion_source(&bsp, stable_mesh.as_ref().expect("weather mesh built"), &surface_materials)
    });
    if let (Some(source), Some(mesh)) = (weather_occlusion.as_mut(), stable_mesh.as_ref()) {
        source.heat = bsp_heat_triangles(&bsp, mesh, &surface_materials);
        source.glow = bsp_glow_points(&bsp, mesh, &surface_materials, &textures.images);
    }
    // The first frame waits for this solve; the rest of the load overlaps it.
    let weather_occlusion = weather_occlusion.map(crate::weather::WeatherOcclusionJob::start);
    if let Some(marks) = mark_surfaces.as_mut() {
        marks.set_color_textures(
            surface_materials.iter().map(|material| {
                // Only genuinely static base-UV diffuse stages: never sample
                // scrolling/video/lightmap/additive/sky/environment maps as if
                // they were a painted wall color.
                let stage = material.stages.iter().find(|stage| {
                    stage.blend.is_none()
                        && stage.tc_mods.is_empty()
                        && matches!(stage.tc_gen, jka_assets::shader::TcGen::Base)
                        && stage.animation.is_none()
                        && matches!(stage.texture, materials::StageTexture::Image(_))
                })?;
                let materials::StageTexture::Image(index) = stage.texture else { return None; };
                let image = textures.images.get(index)?;
                super::saber_color::mark_color_thumbnail(image, stage.color)
            }).collect(),
        );
    }
    let mark_surfaces = mark_surfaces.map(Arc::new);
    // Menu scene only: a stock water material for the synthesized water face,
    // described here so its textures join the map's texture set.
    let menu_scenery = (options.menu_look && super::menu_look::is_menu_map(name))
        .then(|| {
            let mut describe = |shader: &str| {
                library.get(shader).is_some().then(|| {
                    materials::describe(
                        shader,
                        0,
                        library.get(shader),
                        library_debug.origins.get(shader),
                        &mut assets,
                        &mut textures,
                        options.gen_normal_maps,
                        options.omit_environment_stages,
                    )
                })
            };
            Some(super::menu_look::MenuScenery {
                water: describe(super::menu_look::WATER_SHADER)?,
            })
        })
        .flatten();
    let describe_ms = describe_started.elapsed().as_secs_f64() * 1000.0;
    let tints_started = Instant::now();

    let grass_ground_tints: Vec<[u8; 4]> = surface_materials
        .iter()
        .map(|material| {
            material
                .grass
                .map(|_| grass_ground_albedo_tint(material, &textures))
                .unwrap_or([0, 0, 0, 0])
        })
        .collect();
    let tints_ms = tints_started.elapsed().as_secs_f64() * 1000.0;

    // First read after the geometry stage, which it overlaps on a worker.
    let surface_emitters: Vec<_> =
        surface_materials.iter().map(crate::scene::lighting::SurfaceEmission::from).collect();
    let build_surface_lights = {
        let mesh = Arc::clone(&mesh);
        move || {
            let started = Instant::now();
            let lights = bsp_surface_lights(&mesh, &surface_emitters);
            (lights, started.elapsed().as_secs_f64() * 1000.0)
        }
    };
    let (surface_lights_job, surface_lights_now) = match jobs {
        Some(jobs) => (Some(jobs.submit(Task::MapPrepare, build_surface_lights)?), None),
        None => (None, Some(build_surface_lights())),
    };

    let debug_started = Instant::now();
    let material_debug = material_debug_info(
        &library_debug,
        used.iter().filter_map(|&index| {
            let shader = bsp.shaders.get(index)?;
            let name = String::from_utf8_lossy(&shader.name).to_ascii_lowercase();
            Some((name, surface_materials.get(index)?.clone()))
        }),
        &library,
        &textures,
        &assets,
    );
    load_timings.material_ms = material_stage.elapsed().as_secs_f64() * 1000.0;
    rverbose!(
        2,
        "[MAP MATERIALS] total {:.1} ms | describe {:.1} (of which texture read/probe {:.1}, decode {:.1}, mip {:.1}; {} decoded, {} new image slot(s); light-image averaging {:.1}) | grass tints {:.1} | material debug {:.1}",
        load_timings.material_ms,
        describe_ms,
        textures.load_stats.read_ms - stats_before.0,
        textures.load_stats.decode_ms - stats_before.1,
        textures.load_stats.mip_ms - stats_before.2,
        textures.load_stats.decoded_images - stats_before.3,
        textures.images.len() - stats_before.4,
        materials::LIGHT_IMAGE_AVERAGE_NS.swap(0, std::sync::atomic::Ordering::Relaxed) as f64 / 1.0e6,
        tints_ms,
        debug_started.elapsed().as_secs_f64() * 1000.0,
    );
    if let Some(jobs) = jobs {
        jobs.mark_done(Task::MapMaterials);
    }
    phase_lap(&mut load_timings, 5, &mut phase_clock);
    if jobs.is_some_and(MapJobPool::is_superseded) {
        return Err("superseded map preparation".into());
    }

    // Nothing grows below the synthesized menu water. Render-space height and
    // JKA z are the same number, so one floor serves both bakers.
    let plant_floor = if options.menu_look {
        super::menu_look::planting_floor(name).unwrap_or(f32::NEG_INFINITY)
    } else {
        f32::NEG_INFINITY
    };
    let surface_sprite_effects =
        collect_surface_sprite_effect_emitters(&bsp, &mesh, &surface_materials);
    if !surface_sprite_effects.is_empty() {
        let triangle_count: usize = surface_sprite_effects
            .iter()
            .map(|emitter| emitter.triangles.len())
            .sum();
        devprintln!(
            1,
            "{name}: surfaceSprites effect: {} emitter stage(s), {triangle_count} source triangle(s)",
            surface_sprite_effects.len()
        );
    }
    let surface_sprite_stage = Instant::now();
    let (surface_sprite_bake, surface_sprite_cpu_ms) =
        super::surface_sprite_bake::bake_surface_sprites(&surface_sprite_effects, jobs, plant_floor)?;
    load_timings.surface_sprites_ms = surface_sprite_stage.elapsed().as_secs_f64() * 1000.0;
    load_timings.surface_sprites_cpu_ms = surface_sprite_cpu_ms;
    if !surface_sprite_bake.instances.is_empty() {
        devprintln!(
            1,
            "{name}: surfaceSprites bake: {} instance(s) in {} chunk(s), {:.1} MiB; wall {:.2} ms, worker CPU {:.2} ms",
            surface_sprite_bake.instances.len(),
            surface_sprite_bake.chunks.len(),
            std::mem::size_of_val(surface_sprite_bake.instances.as_slice()) as f64 / (1024.0 * 1024.0),
            load_timings.surface_sprites_ms,
            surface_sprite_cpu_ms,
        );
    }

    // Cold-path diagnostics only. Aggregate by image so a terrain split into
    // hundreds of BSP surfaces still produces one concise line per sprite image.
    if crate::logging::developer_enabled(1) {
        use jka_assets::shader::{SurfaceSpriteFacing, SurfaceSpriteType};
        // emitter stages, triangles, slope-eligible, area-eligible, resident instances
        let mut counts = BTreeMap::<usize, [usize; 5]>::new();
        for (index, emitter) in surface_sprite_effects.iter().enumerate() {
            let row = counts.entry(emitter.texture).or_default();
            row[0] += 1;
            row[1] += emitter.triangles.len();
            if emitter.sprite.kind != SurfaceSpriteType::Effect {
                for tri in &emitter.triangles {
                    let eligible = tri.normal_z.iter().all(|&z| match emitter.sprite.facing {
                        SurfaceSpriteFacing::AnyAngle => true,
                        SurfaceSpriteFacing::HangDown => z <= -0.5,
                        _ => z >= 0.5,
                    });
                    if eligible {
                        row[2] += 1;
                        if super::surface_sprite_bake::vegetation_triangle_seed(
                            tri.positions_jka.map(Vec3::from_array), emitter.sprite.density,
                        ).is_some() {
                            row[3] += 1;
                        }
                    }
                }
            }
            if let Some(range) = surface_sprite_bake.emitter_chunks.get(index) {
                row[4] += surface_sprite_bake.chunks[range.start as usize..range.end as usize]
                    .iter().map(|chunk| chunk.instances.len()).sum::<usize>();
            }
        }
        println!("[JKA SPRITE BAKE] map={name} emitters={} instances={}",
            surface_sprite_effects.len(), surface_sprite_bake.instances.len());
        for (texture, [emitters, tris, slope, area, instances]) in counts {
            let (label, max_alpha) = textures.images.get(texture).map_or(("<missing>", 0), |image| {
                let max_alpha = image.rgba.iter().take(image.width as usize * image.height as usize * 4)
                    .skip(3).step_by(4).copied().max().unwrap_or(0);
                (image.label.as_str(), max_alpha)
            });
            println!("[JKA SPRITE BAKE] texture={label} emitters={emitters} tris={tris} slope_ok={slope} area_ok={area} instances={instances} max_alpha={max_alpha}");
        }
    }

    // Grass blade generation is independent of ordinary BSP vertex packing once
    // emitter triangles/material metadata have been captured. Start it on the map
    // worker pool before entering the main geometry walk so both jobs overlap.
    let grass_stage = Instant::now();
    let (grass_fog_slots, grass_local_fogs) = if options.grass {
        grass_local_fog_slots(&bsp, &library, global_fog_num)
    } else {
        (BTreeMap::new(), vec![[0.0; 4]])
    };
    let (grass_emitters, grass_signatures) = if options.grass {
        collect_grass_emitters(
            &bsp,
            &mesh,
            &surface_materials,
            &grass_ground_tints,
            &grass_fog_slots,
            |page, surface, slot, uv| {
                if embedded_lightmap_pages == 0 {
                    return external_lightmap_lookup.get(&page).map(|&index| (index as u32, uv));
                }
                if page >= embedded_lightmap_pages {
                    return None;
                }
                if let Some(atlas) = &atlas {
                    return Some((0, uv.map(|uv| atlas.receiver_uv(page, uv, surface, slot))));
                }
                let index = if world_deluxe_mapping { page >> 1 } else { page };
                Some((index as u32, uv))
            },
        )
    } else {
        (Vec::new(), Vec::new())
    };
    // Only the selected type is planted; the renderer plants another from the same
    // inputs when the style changes. Planting is a pure function of them, so an
    // unchanged fingerprint reuses the patches.
    let grass_planting = GrassPlanting::new(grass_emitters, grass_signatures, plant_floor, |pages| {
        grass_lightmap_sources(&bsp, &external_lightmaps, &external_lightmap_lookup, pages)
    });
    let mut grass_key = None;
    let mut grass_memo_hit = None;
    let mut grass_jobs = None;
    if let Some(planting) = &grass_planting {
        let population = planting.plantable(options.grass_population);
        let key = planting.fingerprint(population);
        grass_key = Some(key);
        grass_memo_hit = seed
            .filter(|seed| seed.stage_keys.grass == Some(key))
            .map(|seed| Arc::clone(&seed.grass_patches));
        if grass_memo_hit.is_some() {
            note_reused_stage(jobs, &mut reused, "grass", Task::MapGrass);
        } else {
            grass_jobs = Some((planting, population, planting.start(population, jobs)?));
        }
    }

    // Shitter world: two stand-in materials appended after the BSP shader
    // table. Every ordinary face is grouped under one of them below, exactly as
    // if the map had been authored with only these two shaders.
    let shitter_materials = options.shitter_world.then(|| {
        let base = surface_materials.len();
        for name in SHITTER_STAND_IN_SHADERS {
            surface_materials.push(materials::describe(
                name,
                0,
                library.get(name),
                library_debug.origins.get(name),
                &mut assets,
                &mut textures,
                options.gen_normal_maps,
                options.omit_environment_stages,
            ));
        }
        [base, base + 1]
    });
    // DrawBatch::shitter_grid for a group's shader: 1 orange, 2 gray.
    let shitter_grid_of = |shader: usize| -> u8 {
        match shitter_materials {
            Some([orange, _]) if shader == orange => 1,
            Some([_, gray]) if shader == gray => 2,
            _ => 0,
        }
    };
    phase_lap(&mut load_timings, 6, &mut phase_clock);
    let geometry_stage = Instant::now();
    if let Some(jobs) = jobs {
        jobs.mark_started(Task::MapGeometry);
    }
    // Tesseract HMM: classify the streamable surfaces before the geometry
    // walk; the renderer projects them on demand near the camera. Without mesh relief it does
    // no HMM work at all. Inline models (movers) never use it.
    let hmm_prepared = if options.hmm.mode != 0 && !options.shitter_world && !options.menu_look {
        let settings = options.hmm;
        println!(
            "[HMM] prepare {name}: source {} algorithm {:?} quality {} maxtris {} maxtexsize {} threshold {} seamfade {}",
            settings.mode, settings.algorithm, settings.quality, settings.max_tris, settings.max_tex_size,
            settings.threshold(), settings.seam_fade(),
        );
        let sources = super::hmm::material_sources(root, &surface_materials, &textures, &mut assets, settings);
        let mut candidates = Vec::new();
        let mut others = Vec::new();
        let mut skipped = BTreeMap::<&'static str, usize>::new();
        for (index, batch) in mesh.batches.iter().enumerate() {
            let material = &surface_materials[batch.shader];
            if material.hidden {
                continue;
            }
            let source = sources.get(batch.shader).cloned().flatten();
            let surface = &bsp.surfaces[batch.surface];
            let reason = if source.is_none() {
                None
            } else if surface.kind == SurfaceKind::Patch {
                // Patch LOD rewrites the patch index ranges at runtime.
                Some("patch")
            } else if surface.kind == SurfaceKind::Flare {
                Some("flare")
            } else if surface.kind == SurfaceKind::Triangles
                && bsp.shaders.get(surface.shader).is_some_and(|shader| {
                    String::from_utf8_lossy(&shader.name).to_ascii_lowercase().starts_with("models/")
                })
            {
                // A compiled misc_model: upstream meshes world geometry, not
                // map models, and BSP model LOD owns these index ranges.
                Some("map model")
            } else if class_for(material) != DrawClass::Opaque {
                Some("not opaque")
            } else {
                None
            };
            match (source, reason) {
                (Some(source), None) => candidates.push(super::hmm::Candidate {
                    batch: index,
                    surface: batch.surface,
                    source,
                    relief: super::hmm::relief_weight(material.surface_material, settings.material_scale()),
                }),
                (_, reason) => {
                    if let Some(reason) = reason {
                        *skipped.entry(reason).or_default() += 1;
                    }
                    others.push(index);
                }
            }
        }
        let prepared = if candidates.is_empty() {
            println!("[HMM] no BSP batch uses a material with a height source");
            None
        } else {
            super::hmm::prepare(&mesh, candidates, &others, settings, &skipped, bsp.surfaces.len())
        };
        super::hmm::prune_cache();
        prepared.map(Arc::new)
    } else {
        None
    };
    // Atomic so `batch_geometry` is `Fn` and the world walk can run it on rayon.
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
    let invisible_render_culled_batches = AtomicUsize::new(0);
    let invisible_render_culled_triangles = AtomicUsize::new(0);
    let invisible_render_culled_vertices = AtomicUsize::new(0);
    // One BSP mesh batch -> its material/lightmap group and render vertices.
    // Shared by the world and inline models so a mover's surfaces resolve
    // lightmaps, vertex lighting and fog exactly like the world's.
    let batch_geometry = |mesh: &jka_assets::bsp::Mesh,
                          batch_index: usize,
                          batch: &jka_assets::bsp::DrawBatch,
                          style_slot: usize,
                          allow_hmm: bool|
     -> Option<(GroupKey, WorldGeometryChunk)> {
        let material = &surface_materials[batch.shader];
        if material.hidden {
            return None;
        }
        // Stand-in materials carry no light styles; the extra style geometry
        // would only duplicate the primary triangles.
        if shitter_materials.is_some() && style_slot != 0 {
            return None;
        }
        let surface = &bsp.surfaces[batch.surface];
        if material.fog_volume && material.stages.is_empty()
            && (style_slot != 0 || material.no_fog || surface.fog_num < 0)
        {
            return None;
        }
        let lightmap_slot = if style_slot == 0 {
            (0..4).find(|&i| batch.lightmaps[i] >= 0 && batch.lightmap_styles[i] < 254)
        } else {
            // Extra normal styles must use *their own* q3map2 UV channel and
            // lightmap page. Never accidentally sample the first style's UVs.
            static_extra_lightstyle_eligible(material, batch, style_slot, false)
                .then_some(style_slot)
        };
        let vertex_lit_slot = (0..4)
            .find(|&i| batch.lightmaps[i] == LIGHTMAP_BY_VERTEX && surface.vertex_styles[i] < 254);
        // TaystJK's R_FindLightmaps falls back for the entire shader if ANY
        // referenced lightmap style is missing (not just the first style).
        // Applied to world and inline-model geometry at map-prepare time.
        let missing_lightmap = (0..4).any(|i| {
            batch.lightmaps[i] >= 0
                && batch.lightmap_styles[i] < 254
                && missing_external_lightmaps.contains(&(batch.lightmaps[i] as usize))
        });
        let vertex_lit = vertex_lit_slot.is_some() || missing_lightmap;
        if style_slot != 0 && (vertex_lit || lightmap_slot.is_none()) {
            return None;
        }
        if material_render_is_guaranteed_discarded(material, vertex_lit) {
            invisible_render_culled_batches.fetch_add(1, AtomicOrdering::Relaxed);
            invisible_render_culled_triangles
                .fetch_add(batch.indices.len() / 3, AtomicOrdering::Relaxed);
            // World geometry is expanded to one GPU vertex per source index,
            // so this is the exact number of render vertices we avoid packing.
            invisible_render_culled_vertices
                .fetch_add(batch.indices.len(), AtomicOrdering::Relaxed);
            return None;
        }
        let class = class_for(material);
        let source_lightmap = lightmap_slot
            .filter(|_| !material.sky && !missing_lightmap)
            .map(|i| batch.lightmaps[i] as usize);
        let lightmap = source_lightmap.and_then(|page| {
            if atlas.is_some() {
                Some(0)
            } else if embedded_lightmap_pages == 0 {
                external_lightmap_lookup.get(&page).copied()
            } else if world_deluxe_mapping {
                Some(page >> 1)
            } else {
                Some(page)
            }
        });
        let color_slot = vertex_lit_slot
            .or(lightmap_slot)
            .or_else(|| (0..4).find(|&i| surface.vertex_styles[i] < 254))
            .unwrap_or(0) as u8;
        let mut geometry = Vec::with_capacity(batch.indices.len());
        for triangle in mesh.indices[batch.indices.clone()]
            .as_chunks::<3>()
            .0
            .iter()
        {
            let source_indices = [
                triangle[0] as usize,
                triangle[2] as usize,
                triangle[1] as usize,
            ];

            for vertex_index in source_indices {
                let vertex = mesh.vertices[vertex_index];
                let raw_lightmap_uv = lightmap_slot
                    .map(|i| vertex.lightmap_uv[i])
                    .unwrap_or([-1.0, -1.0]);
                let lightmap_uv = match (&atlas, source_lightmap) {
                    (Some(atlas), Some(page)) => atlas.receiver_uv(
                        page, raw_lightmap_uv, batch.surface, lightmap_slot.unwrap(),
                    ),
                    (None, Some(_)) => raw_lightmap_uv,
                    _ => [-1.0, -1.0],
                };
                let raw = vertex.color[color_slot as usize];
                let shifted = overbright_rgb([raw[0], raw[1], raw[2]], options.map_overbright_bits, options.overbright_bits);
                // Authored bytes, as TaystJK/JK2MV ComputeColors (CGEN_VERTEX)
                // passes them to GL_MODULATE. Legacy stages multiply them with
                // the encoded texel (MATERIAL_FLAG_ENCODED_MODULATION); decoding
                // here instead would diverge toward black on dark products.
                let color = [shifted[0], shifted[1], shifted[2], raw[3]]
                    .map(|v| f32::from(v) / 255.0);
                geometry.push(GpuVertex {
                    position: render_position(vertex.position),
                    uv: vertex.texcoord,
                    lightmap_uv,
                    normal: render_position(vertex.normal),
                    color,
                    alpha_cutoff: 1.0,
                });
            }
        }

        // A streamed HMM surface keeps its authored geometry here; the flag
        // only gives it draws of its own (see GroupKey::hmm).
        let hmm_unit = allow_hmm
            && hmm_prepared.as_ref().is_some_and(|hmm| {
                hmm.surface_units.get(batch.surface).is_some_and(|&unit| unit != u32::MAX)
            });
        // Shitter world: the whole face is gray when any of its triangles is
        // walkable (OpenJK MIN_WALK_NORMAL 0.7, renderer Y-up), else orange.
        // Sky and Force Sight-only faces keep their authored material.
        let shitter_stand_in = shitter_materials
            .filter(|_| !material.sky && !material.force_sight_only)
            .map(|[orange, gray]| {
                let walkable = geometry.as_chunks::<3>().0.iter().any(|[a, b, c]| {
                    let (a, b, c) = (a.position, b.position, c.position);
                    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                    let cross = [
                        ab[1] * ac[2] - ab[2] * ac[1],
                        ab[2] * ac[0] - ab[0] * ac[2],
                        ab[0] * ac[1] - ab[1] * ac[0],
                    ];
                    let area2 = cross[0].hypot(cross[1]).hypot(cross[2]);
                    area2 > 1.0e-7 && cross[1] / area2 >= 0.7
                });
                if walkable { gray } else { orange }
            });

        // TaystJK treats each quad independently, not each shader batch.
        // Pair triangles by their actual shared BSP edge; a compiler may
        // interleave the triangles of several quads. Packed billboard data
        // costs no extra GPU vertex bytes and is ignored by normal PSOs.
        // A different encoding preserves true UVs on lightmapped quads.
        if material.auto_sprite || material.auto_sprite2 {
            super::geometry::prepare_billboard_quads(
                &mut geometry, material.auto_sprite, lightmap_slot.is_some(),
            );
        }

        let patch = mesh.patches.iter().find(|p| p.surface == batch.surface
            && p.vertices.contains(&(mesh.indices[batch.indices.start] as usize)));
        // Every face but the sky: the grid pipelines also draw Force Sight-only faces.
        if shitter_materials.is_some() && !material.sky {
            super::geometry::bake_grid_uvs(&mut geometry, patch.map(|p| (p.lod.width, p.lod.height)));
        }

        let has_environment_stage = material_has_promotable_environment_stage(material);
        let planar_group = if options.planar_environment
            && has_environment_stage
            && class != DrawClass::Transparent
            && !material.planar_reflection
        {
            planar_group_key(&geometry)
        } else {
            None
        };
        let preserve_unique_plane = options.planar_reflections
            && (material.planar_reflection
                || (options.planar_environment && has_environment_stage && planar_group.is_none()));
        let mut key = GroupKey {
            class,
            // TaystJK sorts complete authored shader chains first. Class is
            // the next tie-breaker; stages are still emitted in authored order.
            // Fixed-point keeps GroupKey totally ordered without f32 NaNs.
            sort_priority: super::material_batches::effective_material_sort(material),
            shader: batch.shader,
            lightstyle_slot: style_slot as u8,
            lightmap,
            vertex_lit,
            color_slot,
            fog_num: surface.fog_num,
            // Surfaces of one shader/lightmap/fog state share a group, like
            // OpenJK's per-shader batches, so transparent surfaces collapse into
            // one draw per stage instead of one per BSP surface (groups are
            // still ordered by shader). Planar reflection surfaces only need
            // isolation while the reflection topology is enabled; tcGen
            // environment geometry that is itself planar is grouped by plane
            // instead of by individual BSP surface.
            // Keep water brush faces separate: tops at different heights and
            // undersides must not fail promotion as one combined batch.
            transparent_order: if preserve_unique_plane || material.water {
                batch_index + 1
            } else {
                0
            },
            planar_group,
            hmm: hmm_unit,
        };
        if let Some(stand_in) = shitter_stand_in {
            // One group per stand-in: no lightmap, fog, light style, plane or
            // per-surface isolation splits.
            let stand_in_material = &surface_materials[stand_in];
            key = GroupKey {
                class: class_for(stand_in_material),
                sort_priority: super::material_batches::effective_material_sort(stand_in_material),
                shader: stand_in,
                lightstyle_slot: 0,
                lightmap: None,
                vertex_lit: true,
                color_slot: 0,
                fog_num: -1,
                transparent_order: 0,
                planar_group: None,
                hmm: false,
            };
        }
        let surface_ids =
            vec![u32::try_from(batch.surface).unwrap_or(u32::MAX); geometry.len() / 3];
        Some((
            key,
            WorldGeometryChunk {
                vertices: geometry,
                surface_ids,
                patches: patch.into_iter().map(|p| super::PreparedPatchDraw {
                    surface: p.surface, vertices: 0..batch.indices.len() as u32, lod: Arc::new(p.lod.clone()),
                }).collect(),
            },
        ))
    };

    // OpenJK performs coarse dlight rejection on BSP surfaces before projected
    // lighting. Retain equivalent immutable surface data so the WGPU path can
    // build a small per-surface bitmask each frame instead of testing every
    // runtime light in every fragment.
    let dlight_stage = Instant::now();
    let mut legacy_dlight_surfaces = bsp
        .surfaces
        .iter()
        .map(|surface| {
            let material = &surface_materials[surface.shader];
            let shader_flags = bsp
                .shaders
                .get(surface.shader)
                .map_or(0, |shader| shader.surface_flags);
            let eligible = !material.hidden
                && !material.sky
                && !matches!(surface.kind, SurfaceKind::Flare);
            if !eligible {
                return LegacyDlightSurface::default();
            }

            let mut bounds_min = [f32::INFINITY; 3];
            let mut bounds_max = [f32::NEG_INFINITY; 3];
            for vertex in &bsp.vertices[surface.vertices.clone()] {
                let p = render_position(vertex.position);
                for axis in 0..3 {
                    bounds_min[axis] = bounds_min[axis].min(p[axis]);
                    bounds_max[axis] = bounds_max[axis].max(p[axis]);
                }
            }
            if !bounds_min[0].is_finite() {
                bounds_min = [0.0; 3];
                bounds_max = [0.0; 3];
            }

            let plane = if matches!(surface.kind, SurfaceKind::Planar) {
                legacy_dlight_cull_plane(surface.vertices.clone().map(|index| {
                    Vec3::from_array(render_position(bsp.vertices[index].position))
                }))
            } else {
                [0.0; 4]
            };

            LegacyDlightSurface {
                cull_kind: if shader_flags & jka_assets::bsp::SURF_NODLIGHT != 0 {
                    0
                } else { match surface.kind {
                    SurfaceKind::Planar
                        if plane[0] != 0.0 || plane[1] != 0.0 || plane[2] != 0.0 =>
                    {
                        1
                    }
                    SurfaceKind::Patch | SurfaceKind::Triangles | SurfaceKind::Planar => 2,
                    SurfaceKind::Flare => 0,
                } },
                plane,
                bounds_min,
                bounds_max,
            }
        })
        .collect::<Vec<_>>();
    let dlight_surfaces_ms = dlight_stage.elapsed().as_secs_f64() * 1000.0;

    let mut groups: BTreeMap<GroupKey, Geometry> = BTreeMap::new();
    let mut triangles = 0usize;
    let walk_stage = Instant::now();
    let mut signature_time = std::time::Duration::ZERO;
    // Each BSP batch expands to its render vertices and PVS signature
    // independently, so that runs on rayon; the results come back in batch order
    // and are merged sequentially, which keeps every group's contents identical.
    let walked = {
        use rayon::prelude::*;
        let walk = |(batch_index, batch): (usize, &jka_assets::bsp::DrawBatch)| {
            let primary = batch_geometry(&mesh, batch_index, batch, 0, true)?;
            // Extra geometry only for static LS_NORMAL styles. Dynamic
            // styles require server-driven style color, handled separately.
            let material = &surface_materials[batch.shader];
            // Nearly all BSPs use a single lightmap. Gate expensive quad
            // expansion before entering batch_geometry for extra slots.
            let additional = (1..4)
                .filter(|&slot| static_extra_lightstyle_eligible(material, batch, slot, false))
                .filter_map(|style| batch_geometry(&mesh, batch_index, batch, style, true))
                .collect::<Vec<_>>();
            let signature_started = Instant::now();
            let signature = bsp
                .visibility
                .as_ref()
                .map(|vis| pvs_signature(vis, &vis.surface_clusters[batch.surface]))
                .unwrap_or_default();
            let signature_elapsed = signature_started.elapsed();
            let area_signature = bsp
                .visibility
                .as_ref()
                .and_then(|vis| vis.surface_area_masks.get(batch.surface).copied())
                .unwrap_or([0_u64; 4]);
            Some((primary, additional, signature, area_signature, signature_elapsed))
        };
        mesh.batches.par_iter().enumerate().map(|item| {
            crate::thread_activity::label_rayon_worker();
            walk(item)
        }).collect::<Vec<_>>()
    };
    for (&surface, &depth) in &deep_snow.raised {
        if let Some(surface) = legacy_dlight_surfaces.get_mut(surface) {
            if surface.cull_kind != 0 { surface.cull_kind = 2; }
            surface.plane = [0.0; 4];
            surface.bounds_max[1] += depth;
        }
    }
    if let Some(hmm) = hmm_prepared.as_ref() {
        // Any unit can become displaced while streaming. Relief invalidates the
        // flat plane rejection: preserve NODLIGHT (0), otherwise widen the
        // authored bounds by the displacement margin.
        for unit in &hmm.units {
            let Some(surface) = legacy_dlight_surfaces.get_mut(unit.surface as usize) else {
                continue;
            };
            if surface.cull_kind != 0 {
                surface.cull_kind = 2;
            }
            // Relief rises above the authored plane, so its steep sides stay
            // visible from slightly behind it: no face-plane culling here.
            surface.plane = [0.0; 4];
            for axis in 0..3 {
                surface.bounds_min[axis] -= hmm.margin;
                surface.bounds_max[axis] += hmm.margin;
            }
        }
    }
    for (primary, additional, signature, area_signature, signature_elapsed) in
        walked.into_iter().flatten()
    {
        signature_time += signature_elapsed;
        for (key, batch_geometry) in std::iter::once(primary).chain(additional) {
            triangles += batch_geometry.vertices.len() / 3;
            let chunk = groups
                .entry(key)
                .or_default()
                .by_pvs_signature
                .entry((signature.clone(), area_signature))
                .or_default();
            let offset = chunk.vertices.len() as u32;
            chunk.patches.extend(batch_geometry.patches.into_iter().map(|mut patch| {
                patch.vertices.start += offset; patch.vertices.end += offset; patch
            }));
            chunk.vertices.extend_from_slice(&batch_geometry.vertices);
            chunk.surface_ids.extend_from_slice(&batch_geometry.surface_ids);
        }
    }
    let walk_ms = walk_stage.elapsed().as_secs_f64() * 1000.0;

    let water_brush_bounds = crate::ocean::volume::from_bsp(&bsp);
    let ground_debris = super::ground_debris::GroundDebris::collect(&mesh, &surface_materials, &textures, &water_brush_bounds);
    let seabed = super::seabed::bed_shaders(&surface_materials, &groups, &water_brush_bounds);
    let ground_layers = super::ground_layers::ground_layers(&surface_materials, &groups);
    let pack_stage = Instant::now();
    // Ordering is a pure function of one group's pieces, so every group is
    // ordered at once; the groups stay in key order for the sequential pack below.
    let order_started = Instant::now();
    let ordered_groups = {
        use rayon::prelude::*;
        groups
            .into_iter()
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|(key, geometry)| { crate::thread_activity::label_rayon_worker(); (key, order_pvs_pieces(geometry.by_pvs_signature)) })
            .collect::<Vec<_>>()
    };
    let order_time = order_started.elapsed();
    let mut vertices = Vec::new();
    let mut patch_draws = Vec::new();
    let mut legacy_dlight_triangle_surfaces = Vec::new();
    let mut batches = Vec::new();
    let mut pvs_batches = Vec::new();
    // Only a shader applied to a CONTENTS_WATER brush is a body of water that
    // may become the FFT ocean. `surfaceparm water` alone is not enough: the
    // shore-surf patches (costadelsol `seph_surf`) carry water contents but no
    // brush uses them, so they keep their authored draw.
    let water_volumes = jka_assets::bsp::bathymetry::water_volume_shaders(&bsp);
    for (key, ordered_pieces) in ordered_groups {
        // Flagged before the stages are laid out: which of them fold together depends on it.
        let ground_layer = ground_layers[key.shader];
        let flagged = (seabed[key.shader] || ground_layer != Default::default()).then(|| crate::materials::SurfaceMaterial {
            seabed: seabed[key.shader], ground_layer, ..surface_materials[key.shader].clone()
        });
        let material = flagged.as_ref().unwrap_or(&surface_materials[key.shader]);
        let fog_plane = crate::weather::fog::bsp_fog_plane(&bsp, key.fog_num);
        let not_a_water_volume = material.water && !water_volumes.contains(&key.shader);
        let material_debug_index = bsp.shaders.get(key.shader).and_then(|shader| {
            let shader_name = String::from_utf8_lossy(&shader.name);
            material_debug
                .entries
                .iter()
                .position(|entry| entry.name.eq_ignore_ascii_case(shader_name.as_ref()))
        });
        let coarse_start =
            u32::try_from(vertices.len()).map_err(|_| "world vertex count exceeds u32")?;
        let mut coarse_signature = Vec::<u64>::new();
        let mut coarse_area_signature = [0_u64; 4];

        for ((signature, area_signature), piece) in ordered_pieces {
            let piece_start =
                u32::try_from(vertices.len()).map_err(|_| "world vertex count exceeds u32")?;

            let (fog, fog_is_global) = resolved_bsp_surface_fog(
                &bsp,
                &library,
                material,
                key.fog_num,
                global_fog_num,
                global_fog,
            );
            patch_draws.extend(piece.patches.iter().cloned().map(|mut patch| {
                patch.vertices.start += piece_start; patch.vertices.end += piece_start; patch
            }));
            vertices.extend_from_slice(&piece.vertices);
            legacy_dlight_triangle_surfaces.extend_from_slice(&piece.surface_ids);
            let piece_end =
                u32::try_from(vertices.len()).map_err(|_| "world vertex count exceeds u32")?;

            if coarse_signature.len() < signature.len() {
                coarse_signature.resize(signature.len(), 0);
            }
            for (word, value) in signature.iter().enumerate() {
                coarse_signature[word] |= value;
            }
            for word in 0..coarse_area_signature.len() {
                coarse_area_signature[word] |= area_signature[word];
            }

            // FULL/AUTO must preserve the *exact* BSP PVS membership of sky
            // polygons too. A merged sky batch is only conservatively visible:
            // one nearby sky polygon would otherwise admit all polygons using
            // the same shader, including other disconnected parts of the map.
            // This is especially wrong in misc_skyportal's second camera view.
            // OpenJK clips the sky from visible BSP surfaces, not the union of
            // every surface that happens to share a material.
            let stage_start = pvs_batches.len();
            if key.lightstyle_slot == 0 {
                append_material_batches(
                    &mut pvs_batches, material, key.shader, material_debug_index,
                    key.vertex_lit, piece_start..piece_end, key.lightmap,
                    &signature, area_signature, fog, fog_is_global,
                );
            } else {
                append_static_lightstyle_batch(
                    &mut pvs_batches, material, key.shader, material_debug_index,
                    key.lightstyle_slot, piece_start..piece_end, key.lightmap,
                    &signature, area_signature, fog, fog_is_global,
                );
            }
            recover_impossible_masked_depth_seed(
                &mut pvs_batches[stage_start..], &piece.vertices,
            );
            for batch in &mut pvs_batches[stage_start..] {
                batch.fog_plane = fog_plane;
                batch.shitter_grid = shitter_grid_of(key.shader);
            }
            if not_a_water_volume {
                for batch in &mut pvs_batches[stage_start..] {
                    batch.water_primary = false;
                    batch.water_overlay = true;
                }
            }
        }

        let coarse_end =
            u32::try_from(vertices.len()).map_err(|_| "world vertex count exceeds u32")?;
        let (fog, fog_is_global) = resolved_bsp_surface_fog(
            &bsp,
            &library,
            material,
            key.fog_num,
            global_fog_num,
            global_fog,
        );
        let stage_start = batches.len();
        if key.lightstyle_slot == 0 {
            append_material_batches(
                &mut batches, material, key.shader, material_debug_index,
                key.vertex_lit, coarse_start..coarse_end, key.lightmap,
                &coarse_signature, coarse_area_signature, fog, fog_is_global,
            );
        } else {
            append_static_lightstyle_batch(
                &mut batches, material, key.shader, material_debug_index,
                key.lightstyle_slot, coarse_start..coarse_end, key.lightmap,
                &coarse_signature, coarse_area_signature, fog, fog_is_global,
            );
        }
        recover_impossible_masked_depth_seed(
            &mut batches[stage_start..],
            &vertices[coarse_start as usize..coarse_end as usize],
        );
        for batch in &mut batches[stage_start..] {
            batch.fog_plane = fog_plane;
            batch.shitter_grid = shitter_grid_of(key.shader);
        }
        if not_a_water_volume {
            for batch in &mut batches[stage_start..] {
                batch.water_primary = false;
                batch.water_overlay = true;
            }
        }
    }
    load_timings.geometry_detail_ms = [
        dlight_surfaces_ms,
        walk_ms,
        signature_time.as_secs_f64() * 1000.0,
        pack_stage.elapsed().as_secs_f64() * 1000.0,
        order_time.as_secs_f64() * 1000.0,
    ];

    let mut inline_patch_draws = Vec::new();
    let mut inline_vertices = Vec::new();
    let mut inline_batches = Vec::new();
    let mut inline_models = Vec::new();
    {
        let mut start = 0usize;
        while start < inline_mesh.batches.len() {
            let model = inline_batch_models[start];
            let end = inline_batch_models[start..]
                .iter()
                .position(|&other| other != model)
                .map_or(inline_mesh.batches.len(), |offset| start + offset);
            let mut model_groups: BTreeMap<GroupKey, WorldGeometryChunk> = BTreeMap::new();
            for batch_index in start..end {
                let batch = &inline_mesh.batches[batch_index];
                for slot in 0..4 {
                    if slot != 0 && !static_extra_lightstyle_eligible(
                        &surface_materials[batch.shader], batch, slot, false,
                    ) {
                        continue;
                    }
                    if let Some((key, batch_geometry)) =
                        batch_geometry(&inline_mesh, batch_index, batch, slot, false)
                    {
                        let group = model_groups.entry(key).or_default();
                        let offset = group.vertices.len() as u32;
                        group.patches.extend(batch_geometry.patches.into_iter().map(|mut patch| {
                            patch.vertices.start += offset; patch.vertices.end += offset; patch
                        }));
                        group.vertices.extend_from_slice(&batch_geometry.vertices);
                    }
                }
            }
            let vertex_start = u32::try_from(inline_vertices.len())
                .map_err(|_| "inline vertex count exceeds u32")?;
            let batch_start = inline_batches.len();
            for (key, group) in model_groups {
                let fog_plane = crate::weather::fog::bsp_fog_plane(&bsp, key.fog_num);
                let offset = inline_vertices.len() as u32;
                inline_patch_draws.extend(group.patches.into_iter().map(|mut patch| {
                    patch.vertices.start += offset; patch.vertices.end += offset; patch
                }));
                let group_vertices = group.vertices;
                let material = &surface_materials[key.shader];
                let material_debug_index = bsp.shaders.get(key.shader).and_then(|shader| {
                    let shader_name = String::from_utf8_lossy(&shader.name);
                    material_debug
                        .entries
                        .iter()
                        .position(|entry| entry.name.eq_ignore_ascii_case(shader_name.as_ref()))
                });
                let range_start = u32::try_from(inline_vertices.len())
                    .map_err(|_| "inline vertex count exceeds u32")?;
                inline_vertices.extend_from_slice(&group_vertices);
                let range_end = u32::try_from(inline_vertices.len())
                    .map_err(|_| "inline vertex count exceeds u32")?;
                let (fog, fog_is_global) = resolved_bsp_surface_fog(
                    &bsp,
                    &library,
                    material,
                    key.fog_num,
                    global_fog_num,
                    global_fog,
                );
                let stage_start = inline_batches.len();
                if key.lightstyle_slot == 0 {
                    append_material_batches(
                        &mut inline_batches, material, key.shader, material_debug_index,
                        key.vertex_lit, range_start..range_end, key.lightmap,
                        &[], [0_u64; 4], fog, fog_is_global,
                    );
                } else {
                    append_static_lightstyle_batch(
                        &mut inline_batches, material, key.shader, material_debug_index,
                        key.lightstyle_slot, range_start..range_end, key.lightmap,
                        &[], [0_u64; 4], fog, fog_is_global,
                    );
                }
                recover_impossible_masked_depth_seed(
                    &mut inline_batches[stage_start..], &group_vertices,
                );
                for batch in &mut inline_batches[stage_start..] {
                    batch.fog_plane = fog_plane;
                    batch.shitter_grid = shitter_grid_of(key.shader);
                }
            }
            // A moving brush cannot be promoted to the ocean clipmap, and
            // mirrors are bound to static authored planes.
            for batch in &mut inline_batches[batch_start..] {
                batch.water_primary = false;
                batch.planar_reflection = false;
                batch.planar_environment_candidate = false;
            }
            let vertex_end = u32::try_from(inline_vertices.len())
                .map_err(|_| "inline vertex count exceeds u32")?;
            if batch_start != inline_batches.len() {
                inline_models.push(InlineModelGeometry {
                    model,
                    vertices: vertex_start..vertex_end,
                    batches: batch_start..inline_batches.len(),
                });
            }
            start = end;
        }
    }
    if !inline_models.is_empty() {
        devprintln!(
            1,
            "{name}: {} drawable inline BSP model(s), {} vertices, {} material batch(es)",
            inline_models.len(),
            inline_vertices.len(),
            inline_batches.len()
        );
    }
    let invisible_render_culled_batches = invisible_render_culled_batches.into_inner();
    if invisible_render_culled_batches > 0 {
        devprintln!(
            2,
            "{name}: guaranteed invisible/no-op render cull: {invisible_render_culled_batches} BSP batch(es), {} triangle(s), {} GPU render vertices omitted; source BSP geometry retained for semantic extraction",
            invisible_render_culled_triangles.into_inner(),
            invisible_render_culled_vertices.into_inner(),
        );
    }

    if options.overbright_bits != 0 {
        // OpenJK identityLight = 1 / (1 << overbrightBits). Scale only
        // rgbGen identityLighting, not rgbGen identity or authored vertex alpha.
        fn identity_scale(batch: &mut crate::scene::DrawBatch, scale: f32) {
            // jk2mv/OpenJK tr_shade CGEN_VERTEX and CGEN_ONE_MINUS_VERTEX also
            // multiply by identityLight (CGEN_EXACT_VERTEX does not).
            if matches!(batch.rgb_gen, jka_assets::shader::RgbGen::IdentityLighting
                | jka_assets::shader::RgbGen::Vertex | jka_assets::shader::RgbGen::OneMinusVertex) {
                for channel in &mut batch.color[..3] { *channel *= scale; }
            }
            for companion in &mut batch.additive_companions { identity_scale(companion, scale); }
        }
        let mut scale = 1.0 / f32::from(1u8 << options.overbright_bits.min(1));
        if assets.jk2_version().is_some() {
            // JK2MV multiplies identityLight into the encoded framebuffer color and
            // doubles it in encoded space at output; the scene here is linear, so
            // 0.5 encoded = sRGB-decode(0.5) linear (a linear 0.5 would end at ~1.46x).
            scale = if scale < 1.0 { 0.214_041_14 } else { scale };
        }
        for batch in batches.iter_mut().chain(pvs_batches.iter_mut()).chain(inline_batches.iter_mut()) {
            identity_scale(batch, scale);
        }
    }

    phase_lap(&mut load_timings, 7, &mut phase_clock);
    let mut lights = bsp_dynamic_lights(&bsp);
    let entity_light_count = lights.len();
    let lights_wait_started = Instant::now();
    let (built_lights, surface_lights_ms) = match surface_lights_job {
        Some(job) => job.join()?,
        None => surface_lights_now.expect("surface lights built without a worker pool"),
    };
    let surface_lights_wait_ms = lights_wait_started.elapsed().as_secs_f64() * 1000.0;
    let (surface_lights, surface_light_stats, mut static_bake_lights, static_lamp_pieces) = built_lights;
    let surface_light_count = surface_lights.len();
    lights.extend(surface_lights);
    if surface_light_stats.authored_candidates > 0 || surface_light_stats.promoted_candidates > 0 {
        devprintln!(
            1,
            "{name}: surface emitters: authored {}/{} real-time, shader-promoted {}/{} real-time; {} total real-time sample(s); {entity_light_count} entity light(s) retained first",
            surface_light_stats.authored_selected,
            surface_light_stats.authored_candidates,
            surface_light_stats.promoted_selected,
            surface_light_stats.promoted_candidates,
            surface_light_count,
        );
    }
    let reflection_probes = if options.pbr_materials {
        load_reflection_probes(&bsp, &mut assets, name, &mut warnings)?
    } else { Vec::new() };
    assign_reflection_probes(&mut batches, &vertices, &reflection_probes);
    assign_reflection_probes(&mut pvs_batches, &vertices, &reflection_probes);
    assign_reflection_probes(&mut inline_batches, &inline_vertices, &reflection_probes);
    let (portal_anchors, camera_portal_count) = bsp_portal_surface_anchors(&bsp);
    let authored_portal_batch_count;
    if options.planar_reflections {
        assign_planar_reflection_planes(&mut batches, &vertices, options.planar_environment);
        assign_planar_reflection_planes(&mut pvs_batches, &vertices, options.planar_environment);
        authored_portal_batch_count = batches
            .iter()
            .filter(|batch| batch.planar_reflection)
            .count();
        retain_authored_planar_mirrors(&mut batches, &portal_anchors);
        retain_authored_planar_mirrors(&mut pvs_batches, &portal_anchors);
    } else {
        authored_portal_batch_count = 0;
        // Reflection quality is restart-latched specifically so the map can be
        // prepared without per-plane metadata when planar reflections are off.
        // Clear the material-authored eligibility bits as well; otherwise later
        // draw-compaction sees them and still refuses to merge compatible draws.
        for batch in batches.iter_mut().chain(pvs_batches.iter_mut()) {
            batch.planar_reflection = false;
            batch.planar_environment_candidate = false;
            batch.planar_plane = [0.0; 4];
        }
    }
    cache_reflection_decisions(&mut batches);
    cache_reflection_decisions(&mut pvs_batches);
    log_reflection_cache(name, &batches);
    crate::scene::reflections::append_portal_warnings(
        &batches, authored_portal_batch_count, options.planar_reflections,
        camera_portal_count, &mut warnings,
    );
    load_timings.geometry_ms = geometry_stage.elapsed().as_secs_f64() * 1000.0;
    if let Some(jobs) = jobs {
        jobs.mark_done(Task::MapGeometry);
    }
    phase_lap(&mut load_timings, 8, &mut phase_clock);

    // The authored ocean planes were the last thing that edited the batch lists
    // before the plan, and they read only the BSP, so they run here and the plan
    // can start now instead of after lightmaps, grass, GI and audio.
    let authored_oceans = crate::ocean::authoring::AuthoredOcean::from_bsp(&bsp);
    append_authored_ocean_planes(
        &authored_oceans,
        &mut vertices,
        &mut batches,
        &mut pvs_batches,
    );
    if options.menu_look {
        // Props and fx are stood on the terrain, so they read the batches before
        // the synthesized water joins them.
        super::menu_look::apply_scene(
            root, game, name, options.menu_props, &bsp, &mut static_models, &mut fx_runners,
        );
        if static_models.visibility.is_none() && !static_models.placements.is_empty() {
            static_models.visibility = bsp.visibility.clone();
        }
    }
    if let Some(scenery) = menu_scenery.as_ref() {
        super::menu_look::append_scenery(scenery, &mut vertices, &mut batches, &mut pvs_batches);
    }

    // AUTO 4 is pure CPU map preprocessing. Keep its potentially expensive
    // per-cluster PVS/group search off the renderer thread and expose it as its
    // own loading-screen stage. The plan reads only batch draw state, PVS/area
    // signatures and vertex positions (never decoded textures, GI, grass or
    // lightmap pixels), so the worker is started as soon as those are final and
    // joined after the unrelated stages below. It owns the vectors in the
    // meantime and returns them unchanged alongside the immutable draw plan.
    let visibility = bsp.visibility.clone();
    if hmm_prepared.is_some() {
        // HMM surfaces draw in groups of their own, which reorders the prepared
        // vertices; keep baked AO apart, keyed by that exact layout.
        if let Some(cache) = static_bsp_ao_cache.as_mut() {
            cache.directory = cache.directory.join("hmm");
            // Keep HMM relighting variants separate without deriving paths from AO.
            cache.relighting_directory = cache.relighting_directory.join("hmm");
            cache.map_hash ^= super::cache::map_content_hash(bytemuck::cast_slice(&vertices));
        }
    }
    let plan_wanted = visibility.is_some() && !pvs_batches.is_empty();
    // The plan reads the draw-state of both batch lists and the vertex positions
    // (for bounds); visibility is fixed by the BSP bytes the memo is keyed on.
    let portal_key = plan_wanted.then(|| {
        let mut fingerprint = StageFingerprint::new("auto4-portal-plan");
        fingerprint
            .draw_batches(&mut batches)
            .draw_batches(&mut pvs_batches)
            .positions(&vertices);
        fingerprint.finish()
    });
    let portal_memo_hit = portal_key.and_then(|key| {
        seed.filter(|seed| seed.stage_keys.portal == Some(key))
            .map(|seed| seed.portal_draw_plan.clone())
    });
    if portal_memo_hit.is_some() {
        note_reused_stage(jobs, &mut reused, "PVS plans", Task::MapPortalPlans);
    }
    let mut portal_inputs = Some((vertices, batches, pvs_batches, visibility));
    let mut portal_job = None;
    if portal_memo_hit.is_none() && plan_wanted {
        if let Some(jobs) = jobs {
            let (vertices, batches, pvs_batches, visibility) =
                portal_inputs.take().expect("plan inputs are taken once");
            let total = u32::try_from(visibility.as_ref().map_or(0, |vis| vis.clusters))
                .unwrap_or(u32::MAX)
                .max(1);
            portal_job =
                Some(
                    jobs.submit_progress(Task::MapPortalPlans, total, move |progress| {
                        let started = Instant::now();
                        let plan = build_prepared_portal_draw_plan(
                            &batches,
                            &pvs_batches,
                            visibility
                                .as_ref()
                                .expect("visibility checked before AUTO 4 job"),
                            &vertices,
                            |completed| progress.set_completed(completed),
                        );
                        let plan_ms = started.elapsed().as_secs_f64() * 1000.0;
                        (vertices, batches, pvs_batches, visibility, plan, plan_ms)
                    })?,
                );
        }
    }
    phase_lap(&mut load_timings, 9, &mut phase_clock);

    let (lightmaps, deluxemaps) = if !external_lightmaps.is_empty() {
        (external_lightmaps, external_deluxemaps)
    } else if let Some(atlas) = atlas {
        (
            vec![TextureData {
                label: "JKA lightmap atlas".into(),
                source: None,
                width: atlas.width,
                height: atlas.height,
                rgba: (atlas.rgba).into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                srgb: true,
            }],
            vec![neutral_deluxemap("JKA atlas neutral deluxe")],
        )
    } else {
        let pages = bsp.lightmaps.as_chunks::<{ 128 * 128 * 3 }>().0;
        let mut lightmaps = Vec::with_capacity(lightmap_pages);
        let mut deluxemaps = Vec::with_capacity(lightmap_pages);
        if world_deluxe_mapping {
            for effective in 0..lightmap_pages {
                let source_page = effective * 2;
                let mut lightmap = if hdr_lightmaps_available {
                    try_load_hdr_lightmap(&mut assets, name, source_page)?.unwrap_or_else(|| {
                        embedded_lightmap_texture(source_page, &pages[source_page])
                    })
                } else {
                    embedded_lightmap_texture(source_page, &pages[source_page])
                };
                shift_lightmap_rgba(&mut lightmap, options.map_overbright_bits, options.overbright_bits);
                if options.float_lightmap {
                    materials::promote_lightmap_to_float(&mut lightmap);
                }
                lightmaps.push(lightmap);
                deluxemaps.push(embedded_deluxemap_texture(
                    source_page + 1,
                    &pages[source_page + 1],
                ));
            }
        } else {
            for (source_page, page) in pages.iter().enumerate() {
                let mut lightmap = if hdr_lightmaps_available {
                    try_load_hdr_lightmap(&mut assets, name, source_page)?
                        .unwrap_or_else(|| embedded_lightmap_texture(source_page, page))
                } else {
                    embedded_lightmap_texture(source_page, page)
                };
                shift_lightmap_rgba(&mut lightmap, options.map_overbright_bits, options.overbright_bits);
                if options.float_lightmap {
                    materials::promote_lightmap_to_float(&mut lightmap);
                }
                lightmaps.push(lightmap);
                deluxemaps.push(neutral_deluxemap(format!(
                    "JKA neutral deluxe {source_page}"
                )));
            }
        }
        (lightmaps, deluxemaps)
    };

    phase_lap(&mut load_timings, 10, &mut phase_clock);
    // Grass generation jobs were launched before the main geometry walk. Resolve and
    // merge them before joining GI so patch-finalization jobs can use the remaining
    // map workers while the queued/running GI job occupies at most one worker.
    let grass_patches = match (grass_memo_hit, grass_jobs) {
        (Some(patches), _) => patches,
        (None, Some((planting, population, planted))) => {
            let (mut patches, mut cpu_ms) = planted.finish(jobs)?;
            if patches.is_empty() && population != Default::default() {
                // Every surface was too small or steep for this type.
                let (blades, blades_ms) = planting.start(Default::default(), jobs)?.finish(jobs)?;
                patches = blades;
                cpu_ms += blades_ms;
            }
            load_timings.grass_cpu_ms = cpu_ms;
            Arc::new(patches)
        }
        (None, None) => Default::default(),
    };
    let grass_blades: usize = grass_patches.iter().map(|patch| patch.instances.len()).sum();
    load_timings.grass_ms = grass_stage.elapsed().as_secs_f64() * 1000.0;
    if grass_blades != 0 {
        let grass_cpu_bytes = grass_blades * std::mem::size_of::<GrassInstance>();
        devprintln!(
            1,
            "{name}: procedural grass ({:?}): {grass_blades} root(s) in {} spatial/PVS patch(es), {:.1} MiB compact CPU instances ({} bytes/blade); worker CPU {:.1} ms, wall-to-ready {:.1} ms",
            grass_patches.first().map(|patch| crate::grass::GrassPopulation::of(patch.tuft)).unwrap_or_default(),
            grass_patches.len(),
            grass_cpu_bytes as f64 / (1024.0 * 1024.0),
            std::mem::size_of::<GrassInstance>(),
            load_timings.grass_cpu_ms,
            load_timings.grass_ms,
        );
    }

    phase_lap(&mut load_timings, 11, &mut phase_clock);
    let steam_audio_result = if let Some(handle) = steam_audio_job {
        Some(handle.join()?)
    } else {
        steam_audio_sync
    };
    let steam_audio_acoustic_mesh = match steam_audio_result {
        Some((Ok(mesh), cpu_ms)) => {
            load_timings.steam_audio_ms = cpu_ms;
            devprintln!(
                1,
                "{name}: Steam Audio acoustic scene: {} vertices, {} triangles, {:.1} ms CPU",
                mesh.vertices.len(),
                mesh.triangles.len(),
                cpu_ms,
            );
            Some(mesh)
        }
        Some((Err(error), cpu_ms)) => {
            load_timings.steam_audio_ms = cpu_ms;
            warnings.push(format!(
                "{name}: Steam Audio acoustic scene unavailable: {error}"
            ));
            None
        }
        None => None,
    };

    let vercidium_solids = if options.echo_acoustics && options.vercidium_solids {
        match collision.as_ref().and_then(|collision| vercidium_solid_mesh(collision)) {
            Some(Ok(mesh)) => {
                eprintln!("{name}: Vercidium solids: {} clip-map triangles", mesh.triangles.len());
                Some(jka_audio::VercidiumSolids::Prepared(Arc::new(mesh)))
            }
            Some(Err(error)) => {
                warnings.push(format!("{name}: Vercidium solid brushes unavailable, walls use flat transmission: {error}"));
                None
            }
            None => {
                warnings.push(format!("{name}: Vercidium solid brushes unavailable (no native clip map), walls use flat transmission"));
                None
            }
        }
    } else {
        None
    };
    let echo_geometry = if options.echo_acoustics {
        steam_audio_acoustic_mesh.as_ref().and_then(|mesh| match bsp.acoustic_collision() {
            Ok(collision) => Some(jka_audio::EchoGeometryInput::Prepared(Arc::new(collision),Arc::clone(mesh),vercidium_solids.clone())),
            Err(error) => {warnings.push(format!("EchoField collision unavailable: {error}")); None}
        })
    } else {None};
    let steam_audio_acoustic_mesh = if options.steam_audio {
        // EchoField keeps the BSP acoustic mesh above; Steam Audio traces the
        // clip map's solid world. Fall back to the BSP mesh where it cannot.
        let clip_map = collision.as_ref().and_then(|collision| {
            let table = steam_audio_material_table(&mut assets);
            steam_audio_scene_mesh(collision, &bsp, &table)
        });
        match clip_map {
            Some(Ok(mesh)) => Some(Arc::new(mesh)),
            Some(Err(error)) => {
                warnings.push(format!("{name}: Steam Audio clip-map scene unavailable, using the BSP mesh: {error}"));
                steam_audio_acoustic_mesh
            }
            None => steam_audio_acoustic_mesh,
        }
    } else {None};
    let mut steam_audio_bake = None;
    let mut steam_audio_bake_request = None;
    if let (Some(acoustic_mesh), Some(cache)) = (&steam_audio_acoustic_mesh, steam_audio_bake_cache)
    {
        match crate::steam_audio::load_cached_bake(&cache) {
            Ok(Some(data)) => {
                steam_audio_bake = Some(Arc::new(data));
            }
            Ok(None) => {
                let num_threads = jobs
                    .map(|jobs| jobs.worker_count().saturating_sub(1).max(1))
                    .unwrap_or_else(|| {
                        std::thread::available_parallelism()
                            .map_or(1, |count| count.get().saturating_sub(2).clamp(1, 8))
                    });
                devprintln!(
                    1,
                    "{name}: Steam Audio bake cache MISS; background bake queued after map preparation ({num_threads} Steam Audio thread(s))"
                );
                steam_audio_bake_request = Some(crate::steam_audio::SteamAudioBakeRequest {
                    mesh: Arc::clone(acoustic_mesh),
                    cache,
                    num_threads,
                });
            }
            Err(error) => {
                // A corrupt/stale cache is rebuildable and must not block the map.
                let num_threads = jobs
                    .map(|jobs| jobs.worker_count().saturating_sub(1).max(1))
                    .unwrap_or(1);
                warnings.push(format!(
                    "{name}: Steam Audio cache invalid; rebuilding in background: {error}"
                ));
                steam_audio_bake_request = Some(crate::steam_audio::SteamAudioBakeRequest {
                    mesh: Arc::clone(acoustic_mesh),
                    cache,
                    num_threads,
                });
            }
        }
    }

    phase_lap(&mut load_timings, 12, &mut phase_clock);
    if jobs.is_some_and(MapJobPool::is_superseded) {
        return Err("superseded map preparation".into());
    }
    let (footprint_mark_textures, footprint_mark_blend_modes) =
        load_legacy_footprint_marks(&library, &mut assets, &mut textures);

    let texture_stats = textures.load_stats;
    let texture_hashes = textures.content_hashes();
    load_timings.texture_format_images = texture_stats.format_images;
    load_timings.texture_format_decode_ms = texture_stats.format_decode_ms;
    load_timings.texture_preload_wall_ms = texture_stats.preload_wall_ms;
    load_timings.texture_read_ms = texture_stats.read_ms;
    load_timings.texture_decode_ms = texture_stats.decode_ms;
    load_timings.texture_mip_ms = texture_stats.mip_ms;
    load_timings.texture_images = texture_stats.decoded_images;
    load_timings.generated_normal_ms = texture_stats.generated_normal_ms;
    load_timings.generated_normals = texture_stats.generated_normals;
    let (authored_surface_emission, emission_warnings) = surface_emission.finish()?;
    warnings.extend(emission_warnings);
    warnings.extend(textures.warnings);
    warnings.sort();
    warnings.dedup();

    phase_lap(&mut load_timings, 13, &mut phase_clock);
    // Join the plan started after the geometry stage. `portal_plans_ms` is the
    // plan's own compute time; `portal_wait_ms` is how long the loader stalled.
    let portal_wait_started = Instant::now();
    let (vertices, mut batches, mut pvs_batches, visibility, portal_draw_plan) =
        if let Some(plan) = portal_memo_hit {
            let (vertices, batches, pvs_batches, visibility) = portal_inputs
                .take()
                .expect("plan inputs kept on a memo hit");
            (vertices, batches, pvs_batches, visibility, plan)
        } else if let Some(handle) = portal_job {
            let (vertices, batches, pvs_batches, visibility, plan, plan_ms) = handle.join()?;
            load_timings.portal_plans_ms = plan_ms;
            (vertices, batches, pvs_batches, visibility, plan)
        } else if plan_wanted {
            let (vertices, batches, pvs_batches, visibility) = portal_inputs
                .take()
                .expect("plan inputs kept without a worker pool");
            let plan_stage = Instant::now();
            let plan = build_prepared_portal_draw_plan(
                &batches,
                &pvs_batches,
                visibility
                    .as_ref()
                    .expect("visibility checked before AUTO 4 build"),
                &vertices,
                |_| {},
            );
            load_timings.portal_plans_ms = plan_stage.elapsed().as_secs_f64() * 1000.0;
            (vertices, batches, pvs_batches, visibility, plan)
        } else {
            let (vertices, batches, pvs_batches, visibility) = portal_inputs
                .take()
                .expect("plan inputs kept when no plan is wanted");
            (
                vertices,
                batches,
                pvs_batches,
                visibility,
                PreparedPortalDrawPlan::default(),
            )
        };
    let portal_wait_ms = portal_wait_started.elapsed().as_secs_f64() * 1000.0;
    let physics_wait_started = Instant::now();
    let mut physics_ms = 0.0;
    if let Some(job) = physics_job {
        (physics_collision, physics_ms) = job.join()?;
    }
    rverbose!(
        2,
        "[MAP OVERLAP] worker time / loader wait: surface lights {surface_lights_ms:.1} / {surface_lights_wait_ms:.1} ms | draw plan {:.1} / {portal_wait_ms:.1} ms | physics mesh {physics_ms:.1} / {:.1} ms",
        load_timings.portal_plans_ms,
        physics_wait_started.elapsed().as_secs_f64() * 1000.0,
    );
    phase_lap(&mut load_timings, 14, &mut phase_clock);
    if !reused.is_empty() {
        devprintln!(
            2,
            "{name}: re-prepare reused unchanged stage(s): {}",
            reused.join(", ")
        );
    }
    if !portal_draw_plan.plan_by_cluster.is_empty() {
        devprintln!(
            2,
            "{name}: AUTO 4 map-worker plans: {} FULL piece(s), {} collapsed recipe(s) over {} physical geometr(ies) ({} already contiguous, {:.2} MiB to build lazily), {} unique plan(s) for {} cluster(s); {} recipe reuse hit(s), {} whole-plan reuse hit(s), {:.1} ms (loader waited {:.1} ms)",
            pvs_batches.len(),
            portal_draw_plan.variants.len(),
            portal_draw_plan.geometries.len(),
            portal_draw_plan.geometries.iter().filter(|geometry| geometry.contiguous).count(),
            portal_draw_plan.packed_index_count as f64 * 4.0 / (1024.0 * 1024.0),
            portal_draw_plan.plans.len(),
            portal_draw_plan.plan_by_cluster.len(),
            portal_draw_plan.reused_variant_hits,
            portal_draw_plan.reused_plan_hits,
            load_timings.portal_plans_ms,
            portal_wait_ms,
        );
    }
    let debug_volumes = match bsp.debug_volumes() {
        Ok(volumes) => Arc::new(volumes),
        Err(error) => {
            warnings.push(format!(
                "{name}: trigger/clip/slick debug volumes unavailable: {error}"
            ));
            Arc::new(jka_assets::bsp::DebugVolumes::default())
        }
    };
    phase_lap(&mut load_timings, 15, &mut phase_clock);
    let archive_opens_after = jka_assets::pk3::archive_open_stats();
    load_timings.archive_opens = (archive_opens_after.0 - archive_opens_before.0) as u32;
    load_timings.archive_open_ms = archive_opens_after.1 - archive_opens_before.1;
    load_timings.prepare_wall_ms = prepare_started.elapsed().as_secs_f64() * 1000.0;

    // TaystJK ParseFlare: these entries have no triangles. Build a separate
    // stable-ID list from the RBSP surface table, including PVS associations.
    let world_flares = bsp.models[0].surfaces.clone().filter_map(|surface_id| {
        let surface = &bsp.surfaces[surface_id];
        let flare = surface.flare?;
        Some(WorldFlare {
            shader_clamp_time: surface_materials[surface.shader].clamp_time,
            origin: flare.origin,
            normal: flare.normal,
            color: flare.color,
            shader_index: surface.shader,
            fog: resolved_bsp_surface_fog(
                &bsp, &library, &surface_materials[surface.shader],
                surface.fog_num, global_fog_num, global_fog,
            ).0,
            fog_is_global: resolved_bsp_surface_fog(
                &bsp, &library, &surface_materials[surface.shader],
                surface.fog_num, global_fog_num, global_fog,
            ).1,
            radius: library.get(&String::from_utf8_lossy(&bsp.shaders[surface.shader].name).to_ascii_lowercase())
                .and_then(|shader| shader.portal_range).unwrap_or(30.0),
            alpha_portal_stages: library.get(&String::from_utf8_lossy(&bsp.shaders[surface.shader].name).to_ascii_lowercase())
                .map(|shader| shader.stages.iter().map(|stage| stage.alpha_portal).collect())
                .unwrap_or_default(),
            stages: surface_materials[surface.shader].stages.clone(),
            clusters: bsp.visibility.as_ref().and_then(|v| v.surface_clusters.get(surface_id))
                .cloned().unwrap_or_default(),
        })
    }).collect::<Vec<_>>();
    devprintln!(1, "{name}: RBSP world flares: {} authored candidate(s)", world_flares.len());
    // Keep flare shadow candidates separate from lightmap/GI illumination.
    // Final fixture combining runs at world upload, after fixed EFX promotion.
    let lamp_origins = crate::scene::lighting::flare_lamp_origins(&bsp, &world_flares);
    let (inferred, relocated) = append_world_flare_shadow_sources(
        &mut static_bake_lights, &world_flares,
        |origin| lamp_origins.get(&origin.map(f32::to_bits)).copied().unwrap_or(origin));
    devprintln!(1, "{name}: flare shadow candidates: {inferred} ({relocated} moved out of solid geometry)");
    if relocated != 0 {
        println!("{name}: {relocated} of {inferred} flare shadow lamp(s) were inside solid brushes and moved to open space");
    }

    // Before promotion takes the rivers' faces out of the map's water.
    let water_bodies = Arc::new(crate::ocean::water_kind::WaterBodies::classify(
        &vertices, &batches, &pvs_batches, &authored_oceans,
        |source| legacy_dlight_triangle_surfaces.get(source.vertices.start as usize / 3)
            .is_some_and(|&surface| river_surfaces.contains(&(surface as usize))),
        |shader| bsp.shaders.get(shader as usize)
            .and_then(|shader| jka_assets::shader::find_shader(&library, &String::from_utf8_lossy(&shader.name).to_ascii_lowercase()))
            .and_then(|shader| shader.water_kind),
    ));
    if super::river_promotion::replaces(options.river_promotion) {
        super::river_promotion::ownership::admit(
            &mut river_plans, &mut river_debug, &mut batches, &mut pvs_batches, &legacy_dlight_triangle_surfaces,
            &bsp, &inline_models, &inline_batches,
        );
        super::river_promotion::ownership::color(
            &mut river_plans, [&batches, &pvs_batches], &vertices, &inline_batches, &inline_vertices, &textures.images,
        );
    }
    let fish_water = crate::ocean::bathymetry::FishWater::new(&bsp, &water_bodies);
    let coastal_bathymetry = options.ocean.then(|| crate::ocean::bathymetry::start(Arc::clone(&bsp), &vertices, &batches,
        &pvs_batches, map_hash, root, fish_water.as_deref())).flatten();

    let baked_sun_encoding = crate::scene::source::baked_sun_encoding(&bsp, &used_shader_names, &library);
    let static_glow_grid_gains = crate::scene::glow_estimate::lightgrid_gains(bsp.light_grid.as_ref(),
        &static_bake_lights, baked_sun_encoding, options.map_overbright_bits, options.overbright_bits);
    Ok(PreparedMap {
        deep_snow: Arc::new(deep_snow),
        river_plans: Arc::new(river_plans),
        water_bodies,
        river_promotion_mode: options.river_promotion,
        river_debug: Arc::new(river_debug),
        patch_draws,
        inline_patch_draws,
        coastal_bathymetry,
        fish_water,
        world_flares,
        shader_library: library,
        shader_vfs: Some((assets.index_token(), assets.jk2_version())),
        shader_origins: Arc::new(library_debug.origins.clone()),
        sub_bsp_names: Vec::new(),
        sub_bsp_boundary: None,
        debug_volumes,
        authored_oceans,
        sailing_spawns: crate::ocean::authoring::sailing_spawns(&bsp),
        water_brush_bounds,
        thermal_liquids: bsp.models.first().map_or_else(Vec::new, |world| {
            world.brushes.clone().filter_map(|id| {
                let brush = bsp.brushes.get(id)?;
                let contents = bsp.shaders.get(brush.shader)?.contents;
                let kind = if contents & 0x0000_0002 != 0 { 2 }
                    else if contents & 0x0000_0004 != 0 { 1 } else { return None };
                let planes = bsp.brush_sides[brush.sides.clone()].iter()
                    .filter_map(|side| bsp.planes.get(side.plane))
                    .map(|plane| (plane.normal, plane.distance))
                    .collect::<Vec<_>>();
                (planes.len() >= 4).then_some(crate::scene::ThermalLiquidVolume { kind, planes })
            }).collect()
        }),
        movement,
        collision,
        mark_surfaces,
        static_models: Arc::new(static_models),
        physics_collision,
        weather_occlusion,
        vertices,
        legacy_dlight_triangle_surfaces,
        bsp_compiled_model_surfaces: bsp.surfaces.iter().map(|surface| {
            surface.kind == SurfaceKind::Triangles
                && bsp.shaders.get(surface.shader).is_some_and(|shader| {
                    String::from_utf8_lossy(&shader.name)
                        .to_ascii_lowercase().starts_with("models/")
                })
        }).collect(),
        legacy_dlight_surfaces,
        hmm: hmm_prepared,
        batches,
        pvs_batches,
        portal_draw_plan,
        inline_vertices,
        inline_batches,
        inline_models,
        videos: textures.videos,
        textures: Arc::new(textures.images),
        footprint_mark_textures,
        footprint_mark_blend_modes,
        lightmaps: Arc::new(lightmaps),
        deluxemaps: Arc::new(deluxemaps),
        static_bsp_ao_cache,
        steam_audio_acoustic_mesh,
        echo_geometry,
        steam_audio_bake,
        steam_audio_bake_request,
        visibility,
        lights,
        static_bake_lights,
        static_lamp_pieces,
        static_glow_grid_gains,
        source_map_lighting,
        baked_sun_encoding,
        sun,
        authored_sky_light,
        authored_surface_emission,
        static_light_grid,
        reflection_probes,
        grass_patches,
        grass_planting,
        ground_debris,
        grass_local_fogs,
        surface_sprite_effects,
        surface_sprite_bake,
        global_fog,
        local_fogs,
        warnings,
        spawns,
        fx_runners,
        world_effect_registrations,
        brush_entities,
        entity_graph,
        worldspawn_music,
        distance_cull,
        sky_portal,
        triangles,
        lightmap_pages,
        source: asset_source,
        map_file_stats: None,
        bsp_stats: Some(bsp_stats),
        load_timings,
        material_debug,
        map_hash,
        vote_prepared_vfs: None,
        stage_keys: PrepStageKeys {
            grass: grass_key,
            portal: portal_key,
        },
        texture_hashes,
    })
}

#[cfg(test)]
mod legacy_dlight_cull_plane_tests {
    use super::*;

    #[test]
    fn nonplanar_terrain_keeps_bounds_culling() {
        // A q3map terrain face can include the high rim and the flat ground
        // beneath a fire. A plane through the rim incorrectly rejects it.
        let points = [
            Vec3::new(736.0, -384.0, 320.0),
            Vec3::new(-256.0, -384.0, 192.0),
            Vec3::new(-256.0, -128.0, 192.0),
            Vec3::new(0.0, -128.0, 192.0),
        ];
        assert_eq!(legacy_dlight_cull_plane(points.into_iter()), [0.0; 4]);
    }

    #[test]
    fn coplanar_face_uses_geometry_and_tolerates_duplicate_vertices() {
        let points = [Vec3::new(0.0, 0.0, 192.0), Vec3::new(0.0, 0.0, 192.0),
            Vec3::new(1.0, 0.0, 192.0), Vec3::new(2.0, 0.0, 192.0),
            Vec3::new(0.0, 1.0, 192.0)];
        let plane = legacy_dlight_cull_plane(points.into_iter());
        assert_eq!(plane, [0.0, 0.0, 1.0, 192.0]);
    }

    #[test]
    fn degenerate_face_keeps_bounds_culling() {
        assert_eq!(legacy_dlight_cull_plane([Vec3::ZERO; 3].into_iter()), [0.0; 4]);
    }
}

/// Shitter world stand-ins, in `DrawBatch::shitter_grid` order (orange, gray).
/// The same jaPRO grid images the Shitter renderer samples.
const SHITTER_STAND_IN_SHADERS: [&str; 2] = ["textures/japro/orange_grid", "textures/japro/gray_grid"];
