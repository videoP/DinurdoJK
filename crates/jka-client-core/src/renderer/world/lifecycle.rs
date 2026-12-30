//! World lifecycle.
use crate::{materials::VideoSourceData, renderer::{
    build_auto_detail_by_base_texture, build_world,
    Arc, DrawClass, EntityLegacyFog, GrassMapGpu, Instant,
    Mat4, PreparedMap, MATERIAL_SNOW, Renderer, WorldUploadTimings, WorldVideoPlayer,
    VideoDecoder, Mp4Video, RoqWorker,
}};

pub(in crate::renderer) struct StudioCachedWorld {
    key: (u64, crate::scene::ShaderRemapState),
    world: crate::renderer::WorldGpu,
    videos: Vec<WorldVideoPlayer>,
}

impl Renderer {
    /// Map identity and surface recreation invalidate these temporal histories.
    pub(in crate::renderer) fn reset_temporal_history(&mut self) {
        self.history_valid = false;
        self.camera_history_valid = false;
        self.dof_focus_valid = false;
        self.previous_frame_time = 0.0;
        self.previous_unjittered_view_proj = Mat4::IDENTITY;
        self.previous_cloud_view_proj = Mat4::IDENTITY;
        self.cloud_history_valid = false;
        self.cloud_history_read_index = 0;
        self.cloud_temporal_frame_index = 0;
        self.taa_frame_index = 0;
        self.history_read_index = 0;
        self.ssao_history_valid = false;
        self.ssao_history_read_index = 0;
        self.ssao_frame_index = 0;
        self.ssr_history_valid = false;
        self.ssr_history_read_index = 0;
        self.ssr_frame_index = 0;
    }

    /// Re-upload the resident map with room for more inline-model instances.
    /// This is not a map load: content the world was built with stays, even
    /// when its setting is off at the moment, so it can still be enabled live.
    pub(in crate::renderer) fn regrow_map(&mut self, map: PreparedMap) -> WorldUploadTimings {
        self.clear_promoted_rivers();
        self.studio_cached_worlds.clear();
        self.studio_active_world = None;
        let keep = self.world.as_ref().map(|world| world.built).unwrap_or_default();
        // The app still waits for a live water build; only its shore job may be left to do.
        let ocean_live = self.world.as_mut().and_then(|world| world.ocean_live.take());
        let timings = self.load_map_internal(map, None, None, None, keep);
        if let Some(world) = self.world.as_mut() { world.ocean_live = ocean_live.map(|live| live.restarted()); }
        timings
    }

    /// Studio views share immutable uploads on the same device. Mutable world
    /// buffers, deformation, video decoders and temporal targets remain local.
    pub(in crate::renderer) fn load_shared_studio_map(
        &mut self, map: PreparedMap, shared: Option<&crate::renderer::WorldGpu>,
    ) -> WorldUploadTimings {
        // Individual immutable uploads now use the device's asset pool. Never
        // borrow a renderer's mutable/baked texture just because its map matches.
        let _ = shared;
        self.clear_promoted_rivers();
        self.load_map_internal(map, None, None, None, Default::default())
    }

    pub(in crate::renderer) fn load_studio_map(
        &mut self, map: PreparedMap,
        key: Option<(u64, crate::scene::ShaderRemapState)>,
    ) -> WorldUploadTimings {
        self.clear_promoted_rivers();
        // Remove the incoming entry before enforcing the bound on the outgoing
        // one. Both CPU/session and GPU caches use three inactive entries.
        let resident = key.as_ref().and_then(|key| {
            self.studio_cached_worlds.iter().position(|entry| &entry.key == key)
                .map(|index| self.studio_cached_worlds.remove(index))
        });
        if key.is_some() {
            if let (Some(old_key), Some(world)) =
                (self.studio_active_world.take(), self.world.take()) {
                self.studio_cached_worlds.retain(|entry| entry.key.0 != old_key.0);
                self.studio_cached_worlds.push(StudioCachedWorld {
                    key: old_key, world, videos: std::mem::take(&mut self.world_videos),
                });
                if self.studio_cached_worlds.len() > 3 {
                    self.studio_cached_worlds.remove(0);
                }
            }
        } else {
            self.studio_cached_worlds.clear();
        }
        self.studio_active_world = key;
        self.load_map_internal(map, None, resident, None, Default::default())
    }

    /// Material-only plan: no clone of the PreparedMap or deferred destruction
    /// on the render thread. The Arc pristine map is held solely for the rare
    /// explicit geometry-changing fallback.
    pub(in crate::renderer) fn load_remapped_map(
        &mut self,
        plan: crate::scene::PreparedRemapPlan,
        base_texture_count: usize,
        studio_world: Option<(u64, crate::scene::ShaderRemapState)>,
    ) -> WorldUploadTimings {
        // Park this world under its new material state, never its old key.
        self.studio_active_world = studio_world;
        // Remaps can change stage eligibility and ownership. Restore authored
        // water instead of carrying a stale hydraulic claim across the remap.
        self.clear_promoted_rivers();
        match self.remap_resident_world(&plan, base_texture_count) {
            Ok(timings) => {
                // Pools being built describe the batches that were just replaced.
                if let Some(world) = self.world.as_mut() {
                    world.ocean_live = world.ocean_live.take().map(|live| live.restarted());
                }
                timings
            }
            Err(reason) => {
                rverbose!(1, "[SHADER REMAP] resident update unavailable ({reason}); using full compatibility reconstruction");
                let keep = self.world.as_ref().map(|world| world.built).unwrap_or_default();
                let mut timings = self.load_map_internal(plan.into_full_map(), Some(base_texture_count), None, None, keep);
                timings.remap_full_fallback = true;
                timings
            }
        }
    }

    /// rend2 compresses normal/specular companions only with
    /// r_ext_compress_textures >= 1 (tr_extensions.cpp TCR_LATC, TC_S3TC).
    fn compress_pbr_companions(&self) -> bool {
        self.pbr_enabled && self.bc_compression_supported && self.texture_compression >= 1
    }

    // These bindings and transfer targets can outlive WorldGpu. Release them
    // before a replacement upload, including when returning to the menus.
    fn release_world_bindings(&mut self) {
        self.dynamic_model_renderer.install_irradiance_volume(&self.device, None);
        self.dynamic_model_renderer.legacy_blend = None;
        self.world_encoded_blend = None;
        self.rc_cached_preview = None;
        self.world_gi_status = None;
        self.world_videos.clear();
    }

    fn release_replaced_world(&mut self, map: &PreparedMap) -> Vec<crate::renderer::GpuImage> {
        let Some(mut old) = self.world.take() else { return Vec::new() };
        let same_upload_policy = old.remap_picmip == self.picmip
            && old.remap_compression == if self.bc_compression_supported { self.texture_compression } else { 0 }
            && old.remap_pbr_compression == self.compress_pbr_companions();
        // Only bridge the weak cache for immutable images that may recur.
        // Source hashes are a retention hint. DeviceImages still checks the
        // actual pixels and full upload spec before returning a cached image.
        let kept = if same_upload_policy {
            let incoming: std::collections::HashSet<_> = map.texture_hashes.iter().copied()
                .filter(|&hash| hash != 0).collect();
            std::mem::take(&mut old.textures).into_iter().zip(&old.remap_texture_hashes)
                .filter_map(|(image, hash)| (image.is_shared() && incoming.contains(hash)).then_some(image))
                .collect()
        } else { Vec::new() };
        self.release_world_bindings();
        drop(old);
        // Polling alone cannot retire unsubmitted queue writes.
        let submission = self.queue.submit([]);
        if let Err(error) = self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission), timeout: None,
        }) {
            log::warn!("Could not retire previous world uploads: {error:?}");
        }
        kept
    }

    /// `keep`: optional content to build even while its setting is off, because
    /// this upload replaces a world of the same map that already had it.
    fn load_map_internal(&mut self, mut map: PreparedMap, reuse: Option<usize>, resident: Option<StudioCachedWorld>, shared: Option<&crate::renderer::WorldGpu>, keep: crate::runtime::WorldBuiltFeatures) -> WorldUploadTimings {
        let build = crate::runtime::WorldBuiltFeatures {
            ocean: self.ocean_enabled || keep.ocean,
            reef: self.ocean_settings.reef.enabled() || keep.reef,
            bsp_model_lod: self.bsp_model_lod_enabled || keep.bsp_model_lod,
        };
        self.reset_ponlai_cached_world();
        self.capsule_shadows.reset_world();
        self.grass_renderer.clear_interactions();
        let load_map_started = Instant::now();
        // Every upload path funnels here. The app restores released restart-
        // cache pixels with its exact VFS first; this covers the rest (remap
        // full fallback, photo capture, inline-instance growth).
        if map.has_released_pixels() {
            let started = Instant::now();
            match map.restore_released_pixels(&self.base, self.detail_texture_game.as_deref()) {
                Ok(count) => rverbose!(1, "[RESTART CACHE] reloaded {count} released image(s) in {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0),
                Err(error) => {
                    log::warn!("[RESTART CACHE] could not reload released images ({error}); using placeholders");
                    map.placeholder_released_pixels();
                }
            }
        }
        let river_plans = std::sync::Arc::clone(&map.river_plans);
        let river_mode = if map.sub_bsp_boundary.is_some() { 0 } else { map.river_promotion_mode };
        // A setting change can enqueue a costly PBR variant immediately before
        // the application requests a map rebuild. Cancel the obsolete variant
        // BEFORE beginning the new world's synchronous upload. Native driver
        // calls cannot be interrupted, but the worker stops between PSOs.
        self.pipeline_jobs.cancel_slot("world-variant", 0);
        self.world_variant_pending = None;
        if let Some(old) = &self.world {
            self.world_pipeline_catalog.extend_from_variants(
                &old.pipeline_variants, old.remap_scene_format, old.remap_msaa_samples,
            );
        }
        // Invalidate any on-demand collision render build for the previous BSP.
        // Never queue or construct a collision render mesh during map load.
        self.collision_world_job = None;
        self.dynamic_model_renderer.lightning_gpu = None;
        self.dynamic_model_renderer.lightning_gpu_attempted = false;
        self.ocean_interaction.clear(&self.queue);
        let blue_water = self.start_blue_water_for(&map);
        // A new world must not inherit transient RE_AddLightToScene submissions
        // from the previous map. The next CGame snapshot will repopulate them.
        self.transient_lights.clear();
        self.world_flares.load(&map.world_flares);
        self.world_flares_sky.load(&map.world_flares);
        for flare_view in &mut self.world_flares_planar {
            flare_view.load(&map.world_flares);
        }
        self.debug_volumes.set_map(Arc::clone(&map.debug_volumes));
        // Start the pure-CPU weather heightfield solve immediately so it overlaps
        // GPU/world upload. First rain enable should normally only upload the
        // already-computed field instead of stalling the render thread.
        // Reflected water light reads the water brushes and the same blockers
        // (for open sky over the water) before rain takes them, and the lightgrid
        // for the water no sun reaches.
        let floor = std::array::from_fn(|c| map.source_map_lighting.minlight[c].max(map.source_map_lighting.ambient[c]).max(0.0));
        let water_field = crate::renderer::lighting::water_caustics::build_field(
            &map.water_brush_bounds, map.weather_occlusion.as_ref().map(|job| job.source()),
            map.static_light_grid.as_ref(), floor, map.sun.is_none());
        if self.shadow_resources.water_caustics.install(&self.device, &self.queue, water_field) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
        self.map_water.clone_from(&map.water_brush_bounds);
        self.clear_seabed();
        self.sync_seabed();
        let weather_occlusion = map.weather_occlusion.take();
        self.weather.rain.start_map_occlusion(weather_occlusion);
        self.weather.ground_debris.install(map.ground_debris.clone());
        self.shadow_resources.rain_surface = self.shadow_resources.snow_melt_fallback.clone();
        self.inspector_vertex_range = None;
        self.inspector_entity_num = None;
        // Acceleration structures point at the previous world's buffers. Drop
        // them before replacing the world; they are rebuilt lazily below only
        // when RT Shadows is actually selected.
        self.ray_traced_shadows = None;
        self.surface_deformation.clear(&self.queue);
        let footprint_mask = map
            .footprint_mark_textures
            .iter()
            .enumerate()
            .fold(0u32, |mask, (index, texture)| {
                mask | if texture.is_some() { 1u32 << index } else { 0 }
            });
        self.surface_deformation.set_legacy_mark_info(
            &self.queue,
            footprint_mask,
            map.footprint_mark_blend_modes,
        );
        self.reset_temporal_history();
        self.weather.fog.install_map(
            map.global_fog,
            &map.local_fogs,
            map.batches.iter().map(|batch| {
                (
                    batch.fog,
                    u64::from(batch.vertices.end.saturating_sub(batch.vertices.start)),
                )
            }),
        );
        // Legacy 2's float scene target follows whether this map has fog. The old
        // world is about to go, so the new one is uploaded for the final target.
        self.adopt_scene_target();
        let source_map = map.map_file_stats.is_some();
        // Same selection as create_snow_shell_gpu's source scan plus non-up-facing
        // snow, which the 2D footprint stamps can still shade.
        self.map_has_snow_surfaces = map
            .batches
            .iter()
            .chain(map.pvs_batches.iter())
            .chain(map.inline_batches.iter())
            .any(|batch| {
                u32::from(batch.surface_material) == MATERIAL_SNOW
                    && batch.pipeline.class != DrawClass::Sky
            });
        // Decided per frame otherwise, which compiled the first world of a
        // snowing map without the snow ground and then all of it again.
        let snow_ground = self.weather_snow_ground_wanted();
        self.surface_deformation.set_weather_level(&self.queue, self.ninja_snow_volume.level);
        self.surface_deformation.set_weather_ground(&self.queue, snow_ground);
        // Before the world bind groups are built, so build_world binds the
        // current field views; a restored world is rebound right after build.
        // Only a map with snow AND r_footprints on samples the 2048^2 field.
        self.sync_surface_deformation_resources();
        self.map_has_water = map
            .batches
            .iter()
            .chain(map.pvs_batches.iter())
            .chain(map.inline_batches.iter())
            .any(|batch| batch.water);
        self.model_wet_latched = false;
        let videos = std::mem::take(&mut map.videos);
        let mutable_images: Vec<_> = videos.iter().map(|v| v.texture).collect();
        // Target format/MSAA and upload policy may change while a world is
        // parked. Such entries are rebuilt from the retained prepared source.
        let resident = resident.filter(|entry| {
            let world = &entry.world;
            (!crate::renderer::rc_material_capture_requested(self.relighting_mode) || world.rc_static_scene.is_some() || !self.ray_tracing_supported)
                && world.remap_scene_format == self.scene_format()
                && world.remap_msaa_samples == self.msaa_samples
                && world.remap_picmip == self.picmip
                && world.remap_compression == if self.bc_compression_supported { self.texture_compression } else { 0 }
                && world.remap_pbr_compression == self.compress_pbr_companions()
        });
        let restored = resident.is_some();
        let mut retained_videos = None;
        // The BLAS needs the uploaded world buffers, so map upload always creates
        // a normal raster variant first.  If RT Shadows is selected we build the
        // acceleration structures immediately after WorldGpu is installed, then
        // lazily compile/switch to the dedicated RT pipeline variant.
        let map_sky = map.batches.iter().chain(map.inline_batches.iter())
            .any(|batch| batch.pipeline.class == crate::renderer::DrawClass::Sky);
        let sun_shadows = self.cascaded_shadow_mode == crate::renderer::DynamicShadowsMode::EntityMap
            || (self.cascaded_shadow_mode.is_csm() && self.sun_shadows_possible(map.sun.is_some(), map_sky));
        let has_lamps = !map.lights.is_empty() || !map.static_bake_lights.is_empty();
        let mut initial_shader_variant = self.world_shader_variant_key_for_map(source_map, sun_shadows, has_lamps);
        // The incoming BSP's sun is not installed in self.world yet.
        initial_shader_variant.baked_sun_relight |= self.baked_sun_removal > 0.0 || self.baked_sun_removal_auto || self.baked_sun_removal_contour
            && !source_map && map.sun.is_some();
        initial_shader_variant.ray_traced_shadows = false;
        initial_shader_variant.rt_receiver_glass = false;
        let ubershader_fallback = initial_shader_variant.material_specialization
            && self.fragment_shader_mode == super::programs::MODE_SPECIALIZED_FALLBACK;

        let detail_texture_by_base = build_auto_detail_by_base_texture(
            map.textures.len(),
            map.batches
                .iter()
                .chain(map.pvs_batches.iter())
                .chain(map.inline_batches.iter()),
        );
        if self.detail_textures_enabled {
            self.ensure_auto_detail_textures_for_plan(&detail_texture_by_base);
        }
        // Same conditions draw.rs uses for the box sky (minus per-frame debug
        // toggles); a mismatch only wastes the background build.
        if self.sky_backend == 0 && !self.clouds_enabled && self.fast_sky == 0 {
            self.prewarm_sky_box_pipelines();
        }
        // Not reusing the outgoing world: free it before uploading so peak
        // VRAM is one world, not two (large-map loads OOMed with both resident).
        let kept_images = if resident.is_none() && reuse.is_none() && shared.is_none() {
            self.release_replaced_world(&map)
        } else { Vec::new() };
        let world_pipeline_layout = &self.world_pipeline_layout_lean;
        // Lightmap chart ids are only read when the baked-lightmap cache will
        // be built (smoothing/signal, relighting, added lamps, or sun removal
        // on a map with a baked-sun encoding). Otherwise the ~0.6 s background
        // job is skipped; a later need still computes them inline.
        let prefetch_lightmap_charts = self.lightmap_signal != 0
            || self.sun_override
            || self.added_map_light_sources() != 0
            || (self.baked_sun_cache && map.baked_sun_encoding.is_some()
                && (self.baked_sun_removal > 0.0 || self.baked_sun_removal_auto
                    || self.baked_sun_removal_contour));
        let pre_build_ms = load_map_started.elapsed().as_secs_f64() * 1000.0;
        let shared_texture_count = map.textures.len();
        // Read the coral files beside the upload; joined where the reef takes them.
        // Same conditions as the reef's own build, minus what only its scan can tell.
        let mut reef_assets = (resident.is_none() && build.reef && !source_map
            && map.collision.is_some() && !map.water_brush_bounds.is_empty())
            .then(|| {
                let (base, game) = (self.base.clone(), self.detail_texture_game.clone());
                std::thread::Builder::new().name("reef-assets".into())
                    .spawn(move || super::reef::ReefMap::read_assets(&base, game.as_deref())).ok()
            })
            .flatten();
        let (mut world, mut upload_timings) = if let Some(entry) = resident {
            retained_videos = Some(entry.videos);
            let timings = WorldUploadTimings {
                studio_world_reused: true,
                promoted_oceans: entry.world.promoted_oceans.clone(),
                ..Default::default()
            };
            (entry.world, timings)
        } else {
            build_world(
            &self.image_cache,
            &self.surface_layout,
            &self.fast_surface_layout,
            world_pipeline_layout,
            initial_shader_variant,
            self.scene_format(),
            self.msaa_samples,
            self.ray_tracing_supported,
            crate::renderer::rc_material_capture_requested(self.relighting_mode),
            initial_shader_variant.legacy_fog,
            &self.white,
            &self.missing,
            &self.flat_normal,
            &self.repeat_sampler,
            &self.clamp_sampler,
            &self.pbr_repeat_sampler,
            &self.pbr_clamp_sampler,
            &self.lightmap_sampler,
            &self.sky_sampler,
            &self.detail_texture,
            self.detail_texture_auto,
            &self.detail_auto_textures,
            detail_texture_by_base,
            &self.cluster_compute_layout,
            &self.lighting_layout,
            &self.shadow_caster_layout,
            &self.cull_debug_layout,
            &self.lighting_settings_buffer,
            &self.pbr_settings_buffer,
            &self.surface_deformation,
            &self.grass_renderer,
            &self.surface_sprite_effect_renderer,
            build,
            self.compress_pbr_companions(),
            self.picmip,
            if self.bc_compression_supported { self.texture_compression } else { 0 },
            &mutable_images,
            &self.world_pipeline_catalog,
            map,
            if reuse.is_some() { self.world.as_ref() } else { shared },
            reuse.unwrap_or(if shared.is_some() { shared_texture_count } else { 0 }),
            prefetch_lightmap_charts,
            self.planar_policy(),
            ubershader_fallback,
        ) };
        drop(kept_images);
        if restored {
            self.rebuild_world_surface_bind_groups(&mut world);
        }
        // A restored Studio world reports what it holds, not what was requested.
        upload_timings.built = Some(world.built);
        world.refresh_pso_slots();
        let active = world.active_pipeline_variant;
        let (slang, naga) = super::shader_input::compiler_counts();
        eprintln!("[SHADER INPUT MAP] backend={:?} specialized={} successful Slang-source requests={} non-Slang-source requests={} [session totals; DX12 bridge uses Naga lowering]",
            self.device.adapter_info().backend,
            active.material_specialization, slang, naga);
        self.world_pipeline_catalog.extend_from_variants(
            &world.pipeline_variants, world.remap_scene_format, world.remap_msaa_samples,
        );
        upload_timings.pre_build_ms = pre_build_ms;
        upload_timings.segments.laps.insert(0, ("load_map pre-build", pre_build_ms));
        upload_timings.segments.lap("bind-group rebuild + PSO slots/catalog");
        let post_bind_started = Instant::now();
        world.cull_bind_group = Some(self.world_cull_bind_group_for(&world));
        world.froxel_bind_group = Some(self.world_froxel_bind_group_for(&world));
        upload_timings.post_bind_groups_ms = post_bind_started.elapsed().as_secs_f64() * 1000.0;
        upload_timings.segments.lap("cull+froxel bind groups");
        let post_misc_started = Instant::now();
        // A map reload can reuse the same content hash but replace the GPU
        // geometry/material bindings. Never sample a prior map's static depth.
        self.shadow_resources.static_cascades = [None; crate::renderer::SHADOW_CASCADES];
        self.shadow_resources.rendered_generations = [0; crate::renderer::SHADOW_CASCADES];
        self.shadow_resources.last_csm_mode = None;
        self.shadow_resources.forget_live_layers();
        self.rc_cached_preview = None;
        self.world_gi_status = None;
        if let Some(reef) = world.reef.as_mut() {
            reef.load_assets(|| match reef_assets.take() {
                Some(reader) => reader.join().unwrap_or_else(|_| Err("asset reader panicked".to_owned())),
                None => super::reef::ReefMap::read_assets(&self.base, self.detail_texture_game.as_deref()),
            });
        }
        self.world = Some(world);
        // Whether this map has a sun decides if the sun shadow maps run.
        self.sync_cached_sun_preview_shadows();
        self.marine_fish.reseed();
        self.ensure_ocean(blue_water);
        // Start the promoted water's pipelines now, so the map does not open on its authored water.
        self.request_ocean_pipelines();
        self.install_promoted_rivers(&river_plans, river_mode);
        self.write_material_enhancement_settings();
        // Both BSP and model shaders sample the same immutable map irradiance
        // volume. Rebind model materials only at map install (not each frame).
        self.dynamic_model_renderer.install_irradiance_volume(
            &self.device, self.world.as_ref().map(|world| &world._static_light_grid));
        let grid = self.world.as_ref().map(|world| &world._static_light_grid).filter(|grid| grid.enabled);
        let grid = grid.map(|grid| (&grid.irradiance_volume_view,
            &grid.lighting_view, &grid.sampler, &grid.irradiance_volume_uniform_buffer));
        self.weather.rain.install_light_grid(&self.device, grid);
        self.weather.ground_debris.install_light_grid(&self.device, grid);
        if let Some(picmip) = self.world.as_ref().map(|world| world.remap_picmip) {
            self.dynamic_model_renderer.set_fish_picmip(picmip);
        }
        upload_timings.segments.lap("install world + irradiance volume");
        // A map replaced while the A/B diagnostic was enabled must receive
        // the same forced-alpha upload as a live toggle.
        if self.debug_world_vertex_alpha_one {
            self.upload_debug_world_vertex_alpha();
        }
        if let Some(ref world) = self.world {
            self.world_flares.install_textures(
                &self.device, &world.textures, &self.white,
                &self.repeat_sampler, &self.clamp_sampler, &world.texture_clamp,
            );
            self.world_flares_sky.install_textures(
                &self.device, &world.textures, &self.white,
                &self.repeat_sampler, &self.clamp_sampler, &world.texture_clamp,
            );
            for flare_view in &mut self.world_flares_planar {
                flare_view.install_textures(
                    &self.device, &world.textures, &self.white,
                    &self.repeat_sampler, &self.clamp_sampler, &world.texture_clamp,
                );
            }
        }
        upload_timings.segments.lap("flare textures");
        self.world_videos = retained_videos.unwrap_or_else(|| videos.into_iter().filter_map(|source| {
            let decoder = match source.data {
                VideoSourceData::Roq(bytes) => {
                    RoqWorker::open(bytes).map(VideoDecoder::Roq)
                }
                VideoSourceData::Mp4 { bytes, info, fallback_roq } => {
                    match Mp4Video::open(bytes, info) {
                        Ok(video) => Ok(VideoDecoder::Mp4 { video, fallback_roq }),
                        Err(error) => {
                            eprintln!("[JKA] video {}: MP4 failed ({error}); trying RoQ", source.name);
                            fallback_roq
                                .ok_or_else(|| "no RoQ fallback".to_string())
                                .and_then(RoqWorker::open)
                                .map(VideoDecoder::Roq)
                        }
                    }
                }
            };
            match decoder {
                Ok(decoder) => Some(WorldVideoPlayer {
                    texture: source.texture, decoder,
                }),
                Err(error) => {
                    eprintln!("[JKA] video {}: {error}", source.name);
                    None
                }
            }
        }).collect());
        upload_timings.segments.lap("video decoders");
        self.sync_baked_brightness_assets();
        upload_timings.segments.lap("baked brightness assets");
        if self.hardware_rt_requested() {
            self.ensure_ray_traced_shadow_resources();
        }
        upload_timings.segments.lap("RT shadow resources");
        // build_world allocates the fixed-capacity storage with every authored
        // light so the buffer exists before Renderer owns the WorldGpu. Rewrite
        // it immediately through the active source-class filter: source .map
        // simulation excludes lightJunior from direct surface lighting and the
        // normal Forward+/area toggles must also be correct on the first frame.
        self.upload_light_buffer();
        self.request_static_ao(false);
        upload_timings.segments.lap("light buffer + static AO request");
        self.update_grass_environment();
        upload_timings.segments.lap("grass environment");
        // The CPU solve is already running on the weather worker. Rain, snow and
        // cloud terrain interaction share this same heightfield, so any of them
        // may request the GPU upload during the map switch.
        if self.weather.rain.enabled
            || self.weather.snow.enabled
            || self.cloud_terrain_interaction
        {
            self.ensure_weather_occlusion();
        }
        upload_timings.segments.lap("weather occlusion");
        self.rebuild_weather_surface_receiver_bind_group();
        self.update_weather_surface_uniform();
        self.weather.fog.write_legacy_control(&self.queue);
        self.sync_surface_fog_color();
        self.sync_self_legacy_fog();
        upload_timings.post_misc_ms = post_misc_started.elapsed().as_secs_f64() * 1000.0;
        upload_timings.segments.lap("weather receivers + fog sync");
        let frame_plan_started = Instant::now();
        self.rebuild_planar_reflection_resources();
        self.rebuild_frame_plan();
        upload_timings.frame_plan_ms = frame_plan_started.elapsed().as_secs_f64() * 1000.0;
        upload_timings.segments.lap("planar reflections + frame plan");
        // The final key can differ from the one build_world compiled (RT starts
        // from the raster programs), and a map with mirrors still lacks its
        // reflected-view passes. Activate or start building what is missing.
        let variant_started = Instant::now();
        self.activate_world_pipeline_variant();
        upload_timings.variant_ms = variant_started.elapsed().as_secs_f64() * 1000.0;
        upload_timings.segments.lap("pipeline variant");
        let finalize_started = Instant::now();
        self.update_lighting_settings();
        if restored {
            println!("[STUDIO CACHE] GPU world restored; skipped geometry/texture upload");
        }
        upload_timings.finalize_ms = finalize_started.elapsed().as_secs_f64() * 1000.0;
        upload_timings.segments.lap("finalize");
        self.startup_staging = None;
        upload_timings
    }

    /// Rewrites the resident surfaces' and grass's fog colours when
    /// `FogSystem::custom_color` changed. Called with the legacy fog control upload.
    pub(in crate::renderer) fn sync_surface_fog_color(&mut self) {
        let fog = &self.weather.fog;
        if fog.surface_custom_color == fog.custom_color { return; }
        let Some(world) = self.world.as_ref() else { return };
        // Batches of one material and fog share a slot.
        let mut written = std::collections::HashSet::new();
        for batch in world.coarse_batches.iter().chain(&world.full_batches).chain(&world.auto4_batches) {
            if batch.source.fog[3] <= 0.0 { continue; }
            let color = fog.surface_color(batch.source.fog);
            for slot in std::iter::once(&batch._fog_buffer).chain(&batch._authored_glow_fog_buffer) {
                if written.insert((&slot.buffer, slot.offset)) {
                    // `SurfaceFogUniform` starts with `color_depth`.
                    self.queue.write_buffer(&slot.buffer, slot.offset, bytemuck::bytes_of(&color));
                }
            }
        }
        if let Some(grass) = &world.grass {
            self.grass_renderer.recolor_local_fogs(&self.queue, grass, |color| fog.surface_color(color));
        }
        self.weather.fog.surface_custom_color = self.weather.fog.custom_color;
    }

    /// Entities and procedural grass are not BSP material stages, so they apply
    /// Legacy fog in their own shaders. Runs whenever fog settings or map fog change,
    /// alongside the legacy fog control upload; nothing is checked per frame.
    pub(in crate::renderer) fn sync_self_legacy_fog(&mut self) {
        let fog = self.weather.fog.legacy_self_fog().map_or_else(
            EntityLegacyFog::default,
            |(color_depth, params)| EntityLegacyFog {
                color_depth,
                params,
            },
        );
        // Entities inside a local brush fog (TaystJK R_ComputeFogNum): flagged by
        // params.w, never by params.x, because FX/glass shaders share this
        // uniform and read x as the global self-fog mode (a mode-3 value fogged
        // saber blades and sprites to black).
        // Grass keeps the unchanged `fog` above; it fogs from its own slots.
        let (entity_fog, entity_local_fogs) = match (fog.params[0] > 0.5, self.weather.fog.legacy_entity_local_fog()) {
            (false, Some((scale, count, volumes))) => (
                EntityLegacyFog { color_depth: [0.0, 0.0, 0.0, 1.0], params: [0.0, scale, count as f32, 1.0] },
                volumes,
            ),
            _ => (fog, [[0.0; 4]; 48]),
        };
        let scene_format = self.scene_format();
        let samples = self.msaa_samples;
        self.dynamic_model_renderer.set_legacy_fog(
            &mut self.pipeline_jobs,
            &self.device,
            &self.queue,
            scene_format,
            samples,
            entity_fog,
            entity_local_fogs,
        );
        let grass_local_fog_enabled = self.weather.fog.legacy_effective()
            && self
                .world
                .as_ref()
                .and_then(|world| world.grass.as_ref())
                .is_some_and(GrassMapGpu::has_local_fog);
        let mut grass_fog_params = fog.params;
        grass_fog_params[2] = self.weather.fog.legacy_local_fog_scale();
        self.grass_renderer.set_legacy_fog(
            &self.device,
            &self.queue,
            scene_format,
            samples,
            fog.color_depth,
            grass_fog_params,
            grass_local_fog_enabled,
        );
    }

    /// Poll video worker mailboxes without performing any video decoding in
    /// the renderer. Both RoQ and H.264 are advanced off the render thread.
    pub(in crate::renderer) fn update_world_videos(&mut self) {
        let Some(world) = self.world.as_ref() else { return };
        for player in &mut self.world_videos {
            let mut promote_failed = None;
            let frame = match &mut player.decoder {
                VideoDecoder::Failed => continue,
                VideoDecoder::Roq(worker) => worker.poll(),
                VideoDecoder::Mp4 { video, .. } => match video.poll() {
                    Ok(frame) => frame,
                    Err(error) => { promote_failed = Some(error); None },
                },
            };
            if let Some(error) = promote_failed {
                eprintln!("[JKA] MP4 video failed ({error}); restoring RoQ fallback");
                let fallback = match &mut player.decoder {
                    VideoDecoder::Mp4 { fallback_roq, .. } => fallback_roq.take(),
                    _ => None,
                };
                let restored = fallback.and_then(|bytes| RoqWorker::open(bytes).ok());
                player.decoder = match restored {
                    Some(worker) => VideoDecoder::Roq(worker),
                    None => VideoDecoder::Failed,
                };
                continue;
            }
            let (Some(image), Some(frame)) = (world.textures.get(player.texture), frame) else {
                continue;
            };
            let size = image._texture.size();
            let (source_width, source_height) = match &player.decoder {
                VideoDecoder::Failed => continue,
                VideoDecoder::Roq(worker) => worker.size(),
                VideoDecoder::Mp4 { .. } => (size.width, size.height),
            };
            // The MP4 may be HD while the retained RoQ is SD. The texture
            // dimensions are fixed at map upload; adapt only during fallback.
            let frame = if source_width != size.width || source_height != size.height {
                crate::media_mp4::resize_rgba_nearest(
                    &frame, source_width, source_height, size.width, size.height,
                )
            } else { frame };
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &image._texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &frame,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.width * 4),
                    rows_per_image: Some(size.height),
                },
                wgpu::Extent3d {
                    width: size.width,
                    height: size.height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// The asset game (JK2/JKA or fs_game) changed. Ghoul2 GPU meshes and the
    /// RT skinned caches are keyed by model qpath alone, and the same qpath
    /// (models/players/kyle/model.glm) names different GLMs and skeletons in
    /// another game. Drop them so the new game's models upload their own.
    pub(in crate::renderer) fn forget_model_assets(&mut self) {
        let models = &mut self.dynamic_model_renderer;
        models.ghoul2_meshes.clear();
        if let Some(rt) = models.rt_skinning.as_mut() {
            rt.meshes.clear();
        }
        models.model_bundles.clear();
        if let Some(rt) = self.ray_traced_shadows.as_mut() {
            rt.skinned_blas_cache.clear();
            rt.skinned_alpha_attributes.clear();
        }
    }

    pub(in crate::renderer) fn unload_map(&mut self) {
        self.reset_ponlai_cached_world();
        self.reset_ninja_blood_media();
        self.grass_renderer.clear_interactions();
        self.collision_world_job = None;
        self.clear_live_rivers();
        self.studio_active_world = None;
        self.studio_cached_worlds.clear();
        // BLAS/TLAS resources refer to the current world's static geometry.
        self.ray_traced_shadows = None;
        // Returning to the front end is a real world teardown, not just another
        // overlay over the last gameplay frame. Drop all map-owned GPU state so
        // the renderer returns to the same world-less state used at startup.
        self.shadow_resources.static_cascades = [None; crate::renderer::SHADOW_CASCADES];
        self.shadow_resources.rendered_generations = [0; crate::renderer::SHADOW_CASCADES];
        self.shadow_resources.last_csm_mode = None;
        self.shadow_resources.forget_live_layers();
        self.shadow_resources.sky_snapshot = None;
        self.world = None;
        self.marine_fish.clear();
        self.release_world_bindings();
        self.capsule_shadows.unload();
        self.dynamic_model_renderer.lightning_gpu = None;
        self.dynamic_model_renderer.lightning_gpu_attempted = false;
        self.world_flares.load(&[]);
        self.world_flares_sky.load(&[]);
        for flare_view in &mut self.world_flares_planar { flare_view.load(&[]); }
        self.sync_baked_brightness_assets();
        self.inspector_vertex_range = None;
        self.inspector_entity_num = None;
        self.surface_deformation.clear(&self.queue);
        self.weather.rain.start_map_occlusion(None);
        self.weather.ground_debris.install(None);
        self.shadow_resources.rain_surface = self.shadow_resources.snow_melt_fallback.clone();
        if self.shadow_resources.water_caustics.install(&self.device, &self.queue, None) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
        self.clear_seabed();
        self.weather
            .fog
            .install_map(None, &[], std::iter::empty::<([f32; 4], u64)>());
        self.adopt_scene_target();
        self.weather.fog.write_legacy_control(&self.queue);
        self.sync_surface_fog_color();
        self.sync_self_legacy_fog();

        self.reset_temporal_history();

        self.rebuild_planar_reflection_resources();
        self.rebuild_weather_surface_receiver_bind_group();
        self.update_weather_surface_uniform();
        self.rebuild_frame_plan();
    }
}
