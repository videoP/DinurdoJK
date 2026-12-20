//! Frame draw.
use crate::renderer::diagnostics::tile_cost;
use crate::renderer::{competitive_probe as probe, competitive_probe_mask};
use crate::renderer::{
    wireframe_cull_slot,
    world_stage_probe_excludes, aabb_behind_plane, aabb_intersects_clip_frustum, aabb_intersects_shadow_frustum,
    advance_world_animations,
    aabb_screen_rect,
    active_batch_selection, ActiveBatchSelection, batch_area_visible, batch_face_plane_rejected, face_plane_selection, selection_stats, draw_partial_face_batch, FacePlaneSelection, RunCull, bevy_cascade_shadow_matrices, block_on,
    camera_depth_clear, claim_ocean_clipmap, draw_snow_shell, draw_world_batch, draw_world_batch_secondary, secondary_batch_range,
    effective_area_mask, hidden_bsp_model_surface, hidden_inline_batch, inline_run_fog_depth, inline_stage_info, inspector_index_range,
    ocean_suppresses_batch, pack_inline_draws, refresh_auto4_lazy_collapse, same_world_surface,
    sample_view_rotation, scene, select_planar_reflection_views, snow_shell_draw_near_center,
    dlss_jitter, temporal_jitter, ui, update_active_cull_indices, update_visibility, weather,
    AutoExposureUniform, BlendMode, Camera, CameraUniform, CompanionSceneView, CullDebugMode,
    DeferredCommand, DeferredResources, DofMode, DofUniform, DrawClass, DrawIndexedIndirectArgs, DynamicLightsMode, DynamicModelSurface,
    DynamicShadowsMode, FrameInfo, GpuPass, Instant, LatestViewState, Mat4,
    WorldPipelineBinding, is_sky_cloud_stage,
    PlanarReflectionDebugMode, PlanarReflectionMode, PlanarReflectionUniform, PlanarReflectorKind, PvsMode, RenderError,
    Renderer, SpectatorHighlight, SunVisibilityMode, TcGen, TransientLight, Vec3, ViewLatchMode, WorldBatch,
    WorldBatchSet, WorldShaderFamily, CLOUD_INTERLEAVE_GRID, CLUSTER_COUNT,
    ENTITY_SHADOW_CAMERAS, PLANAR_REFLECTION_SLOTS, SHADOW_CASCADES,
};
use bytemuck::Zeroable;
use crate::renderer::ninja_snow_berm::draw_ninja_snow_berms;
use crate::renderer::ninja_lava::{draw_fluid_patches, draw_ninja_lava, fluid_drawn_as_water};
use crate::renderer::world::inline_models::sky_portal_inline_eligible;
use crate::renderer::lighting::local_shadows::ClipFrustum;
use crate::renderer::reflections::planar::{append_planar_mask_triangles, planar_mask_scissor};
use crate::renderer::lighting::shadow_resources::{CachedStaticCascade, padded_static_shadow_matrix, static_shadow_covers_camera};

/// Return whether the main world color attachment must be loaded instead of
/// cleared. Mode 2 intentionally permits undefined/HOM-like pixels in void
/// regions (WGPU swapchain contents are not guaranteed to survive presentation).
fn skip_world_color_clear(
    mode: u8,
    fast_sky: u8,
    sky_portal_drawn: bool,
    sky_covers_background: bool,
) -> bool {
    mode == 2 || sky_portal_drawn || (mode == 1 && fast_sky == 0 && sky_covers_background)
}

#[cfg(test)]
mod world_color_clear_tests {
    use super::skip_world_color_clear;

    #[test]
    fn forced_no_clear_is_independent_of_fast_sky_and_sky_coverage() {
        for fast_sky in [0, 1, 7] {
            for portal in [false, true] {
                for coverage in [false, true] {
                    assert!(skip_world_color_clear(2, fast_sky, portal, coverage));
                }
            }
        }
    }

    #[test]
    fn old_modes_remain_unchanged() {
        assert!(!skip_world_color_clear(0, 0, false, true));
        assert!(!skip_world_color_clear(0, 1, false, false));
        assert!(skip_world_color_clear(0, 1, true, false));
        assert!(skip_world_color_clear(1, 0, false, true));
        assert!(!skip_world_color_clear(1, 1, false, true));
        assert!(!skip_world_color_clear(1, 0, false, false));
    }
}

/// Screen bounds shared by all encoded BSP runs in one selected draw queue.
/// A conservative union keeps the encode/decode rectangle identical across
/// transitions and does not change draw order or blend equations. Unknown or
/// deformed geometry, near-plane crossings and large unions use the reference
/// full-frame transfers. Do not add a per-vertex scan to the frame hot path.
fn bounded_world_transfer_rect<'a>(
    batches: impl Iterator<Item = &'a WorldBatch>,
    pipelines: &crate::renderer::world::types::WorldPipelineVariant,
    view_proj: Mat4,
    width: u32,
    height: u32,
) -> Option<crate::renderer::models::legacy_blend::LegacyTransferRect> {
    let mut rect = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut count = 0;
    for batch in batches {
        let source = &batch.source;
        let key = source.pipeline;
        if source.glass_primary || !pipelines.encoded_world_pipelines.contains_key(&key) { continue; }
        count += 1;
        // Bound only ordinary, nonmoving geometry. Unknown cases fail open.
        if count > 256 || batch.is_inline_entity || batch.hmm_redirected
            || batch.ocean_clipmap.is_some() || source.water || source.water_deformed
            || source.foliage_wind || source.move_deform.is_some() || key.deform_move
            || key.auto_sprite || key.auto_sprite2 || key.class == DrawClass::Sky
            || batch.bounds_min.iter().chain(batch.bounds_max.iter()).any(|v| !v.is_finite())
        { return None; }
        let (x0, y0, x1, y1) = aabb_screen_rect(
            batch.bounds_min, batch.bounds_max, view_proj, width, height)?;
        rect = (rect.0.min(x0), rect.1.min(y0), rect.2.max(x1), rect.3.max(y1));
    }
    crate::renderer::models::legacy_blend::padded_transfer_rect(rect, width, height)
}


/// `JKA_FIXED_SHADER_TIME=<seconds>` freezes the renderer clock so captures from
/// different shader modes or builds compare without animation (benchmarks only).
fn fixed_shader_time() -> Option<f32> {
    static FIXED: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *FIXED.get_or_init(|| std::env::var("JKA_FIXED_SHADER_TIME").ok()?.parse().ok())
}

/// A map-wide `has_glass_primary` is not sufficient to require a scene
/// texture this frame. It includes glass in sealed-off BSP clusters, even
/// though none of those materials can be drawn from this camera.
///
/// Be conservative: if there is no trustworthy PVS, or an inline mover
/// contains glass (movable geometry has separate visibility rules), retain
/// the sampleable scene. On the normal CPU-culling path we additionally use
/// the same world-bounds frustum test as the actual world draw. GPU-driven
/// visibility keeps the broader PVS result to avoid mismatched culled sets.
fn world_glass_may_be_visible(
    world: &crate::renderer::WorldGpu,
    mode: PvsMode,
    camera: &Camera,
    view_proj: Mat4,
    gpu_driven: bool,
    cached_frustum: Option<&ClipFrustum>,
) -> bool {
    if !world.has_glass_primary { return false; }
    if mode == PvsMode::Off { return true; }
    let Some(visibility) = world.visibility.as_ref() else { return true; };
    let Some(cluster) = visibility.cluster_at(scene::jka_position(camera.position.to_array())) else {
        return true;
    };
    let Some(indices) = world.coarse_visible_batches_by_cluster.get(cluster) else { return true; };
    if indices.iter().any(|&index| world.coarse_batches.get(index)
        .is_some_and(|batch| batch.source.glass_primary && (gpu_driven
            || cached_frustum.map_or_else(
                || aabb_intersects_clip_frustum(batch.bounds_min, batch.bounds_max, view_proj),
                |planes| planes.intersects_aabb(batch.bounds_min, batch.bounds_max),
            )))) {
        return true;
    }
    // Inline bmodels can move across PVS boundaries, and their visibility
    // selection is refreshed later in the frame. Never suppress their copy.
    world.coarse_batches.iter().any(|batch| batch.is_inline_entity && batch.source.glass_primary)
        // Safety fallback if a special full-resolution batch has no coarse alias.
        || (world.full_batches.iter().any(|batch| batch.source.glass_primary)
            && !world.coarse_batches.iter().any(|batch| batch.source.glass_primary))
}

/// r_fragmentShaderMode diagnostics: which kind of world program a bind selected.
fn count_world_program_bind(info: &mut FrameInfo, binding: WorldPipelineBinding) {
    if binding.1.is_some() {
        info.world_specialized_binds = info.world_specialized_binds.saturating_add(1);
    } else {
        info.world_general_binds = info.world_general_binds.saturating_add(1);
    }
    use crate::renderer::world::programs::StageProgram;
    let kind = match binding.1.map(|key| key.program) {
        None => 0,
        Some(StageProgram::Specialized | StageProgram::SpecializedLean) => 1,
        Some(StageProgram::Minimal) => 2,
        Some(StageProgram::SharedBasic | StageProgram::SharedEnhanced) => 3,
        Some(StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced) => 4,
    };
    info.world_shader_programs.binds[kind] = info.world_shader_programs.binds[kind].saturating_add(1);
}

/// Resolve legacy competitive modes and overlapping bit probes once per frame.
/// The independent bit mask remains available for subsystem-specific checks.
struct FrameProbePolicy {
    mask: u32,
    skip_world_draw: bool,
    skip_world_prepare: bool,
    skip_dynamic_models: bool,
    acquire_only: bool,
    skip_legacy_world_effects: bool,
    skip_primary_bsp: bool,
    primary_stage_only: bool,
    hide_bsp_props: bool,
    hide_transparent: bool,
    hide_hud: bool,
    bsp_shader_flags: u32,
}

impl FrameProbePolicy {
    fn new(mode: u32) -> Self {
        let mask = competitive_probe_mask(mode);
        let skip_world_prepare = mode == 10 || mask & probe::WORLD_PREP_AND_DRAW != 0;
        let skip_world_draw = skip_world_prepare || mask & probe::WORLD_DRAW != 0;
        Self {
            mask,
            skip_world_draw,
            skip_world_prepare,
            skip_dynamic_models: matches!(mode, 2 | 14) || mask & probe::DYNAMIC_MODELS != 0,
            acquire_only: mode == 15 || mask & probe::ACQUIRE_ONLY != 0,
            skip_legacy_world_effects: matches!(mode, 7..=9 | 14),
            // Mode 1 suppresses primary BSP draws/replacements, not every world pass.
            skip_primary_bsp: mode == 1 || skip_world_draw,
            primary_stage_only: matches!(mode, 5..=9 | 11..=14) || mask & probe::BSP_ONE_STAGE != 0,
            hide_bsp_props: matches!(mode, 6..=9 | 13..=14) || mask & probe::HIDE_BSP_PROPS != 0,
            hide_transparent: matches!(mode, 8..=9 | 13..=14) || mask & probe::HIDE_TRANSPARENT != 0,
            hide_hud: matches!(mode, 4 | 9 | 14) || mask & probe::HUD != 0,
            bsp_shader_flags: if matches!(mode, 12..=14) || mask & probe::BSP_FLAT != 0 {
                1 << 25
            } else if mode == 11 || mask & probe::BSP_ONE_TEXTURE != 0 {
                1 << 24
            // Mode 5 keeps a cheap baked lightmap multiplier, unlike mode 11.
            } else if mode == 5 {
                1 << 23
            } else {
                0
            },
        }
    }
}

impl Renderer {
    /// Legacy identityLight/color-space bits in camera render_flags.y.
    /// Bit 17: overbright on, JK2 SDR (skybox halved in encoded space);
    /// bit 18: overbright on, linear (skybox halved linearly). Either bit also
    /// scales rgbGen wave by identityLight. Bit 19: JK2 encoded color
    /// (rgbGen wave glow multiplies the encoded texel).
    pub(in crate::renderer) fn overbright_sky_flag(&self) -> u32 {
        let jk2_encoded = self.jk2_sdr_color();
        let overbright = if self.overbright_bits == 0 { 0 }
            else if jk2_encoded { 1 << 17 }
            else { 1 << 18 };
        overbright | (u32::from(jk2_encoded) << 19)
    }

    // Unified's planar far-water tail uses a black lower sky hemisphere. The
    // original curved Blue Water horizon needs the authored sky behind its
    // lower limb; suppressing that sky opens a black band above the water.
    pub(in crate::renderer) fn ocean_sky_horizon_flag(&self) -> u32 {
        u32::from(self.ocean_settings.backend == 0
            && self.ocean_sky_extend && self.ocean_extension_mask != 0) << 16
    }

    /// Install completed bake work before the preview/scene paths diverge.
    /// The brightness tick is independent of the sun-sync diagnostic probe.
    fn sync_frame_baked_lighting(&mut self, sync_sun_bake: bool, prepare_laps: &mut crate::runtime::LapRecorder) {
        if sync_sun_bake {
            self.sync_sun_bake();
            prepare_laps.lap("sun bake sync");
            self.sync_static_sun_lightmaps();
            prepare_laps.lap("static sun lightmaps sync");
            self.sync_cached_sun_preview_shadows();
            self.sync_baked_sun_lightmap_cache();
            prepare_laps.lap("baked-sun lightmap cache sync");
            if self.grass_enabled {
                let use_composed = self.sun_override && !self.fully_realtime_world();
                if let Some(world) = &mut self.world {
                    let revision = if use_composed {
                        world.baked_sun_cache.as_ref().and_then(|cache| cache.grass_revision())
                    } else {
                        None
                    };
                    if let Some(grass) = &mut world.grass {
                        let lightmaps = &world.lightmaps[..world.baked_sun_lightmap_count];
                        grass.sync_relight(&self.device, &self.queue, revision, |page| {
                            lightmaps.get(page as usize).map(|image| &image.view)
                        });
                    }
                }
            }
        }

        if self.baked_brightness.busy {
            self.tick_baked_brightness();
        }

        prepare_laps.lap("baked brightness tick");
    }

    /// Cached GI is static-scene compute, not a camera/swapchain pass. Keep
    /// one encoder implementation for visible and background baking, including
    /// cache key changes, readback, saving and sparse uploads.
    fn record_cached_world_gi(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !crate::renderer::cached_world_gi_requested(self.sun_override, self.relighting_mode) { return; }
        // Keep the resident indirect preview while a time-of-day slider is
        // held. Do not restart the static GI solve for every intermediate sun.
        if self.sun_bake_deferred { return; }
        let environment_key = self.cached_relight_environment_key();
        let environment = match environment_key {
            Some(key) => {
                if !self.relight_environment_current(key) { return; }
                // Field borrows only: the preview below is borrowed mutably.
                let map = if self.uses_resolved_sky_slot() { self.relight_sky.environment() }
                    else if self.sky_backend == 2 { self.ponlai_relight.environment() }
                    else { self.blue_water_sky.as_ref().map(|a| a.sky.environment()) };
                let Some(map) = map else { return; };
                Some((key, map))
            }
            None => None,
        };
        let lamps = self.rc_lamps(None);
        let night = self.sun_override && self.blue_water_night();
        let celestial = (self.sun_lighting || night).then(|| self.relit_celestial());
        if let (Some(preview), Some(world), Some(rt)) = (
            self.rc_cached_preview.as_mut().and_then(|c| c.preview.as_mut()),
            self.world.as_ref(), self.ray_traced_shadows.as_ref(),
        ) {
            if let Some(scene) = world.rc_static_scene.as_ref() {
                use crate::renderer::lighting::radiance_cascades::sky_bake::SkySource;
                let authored = world.authored_sky_light
                    .map(|rgb| SkySource::Uniform(world.remap_asset_hash, rgb));
                let sky = if let Some((key, atmosphere)) = environment {
                    Some(SkySource::Atmosphere(key, atmosphere))
                } else if self.sun_override { None } else { authored.or_else(|| world.primary_skybox.and_then(|indices| {
                    let [Some(rt), Some(bk), Some(lf), Some(ft), Some(up), Some(dn)] =
                        indices.map(|i| world.textures.get(i).map(|im| &im.view)) else { return None };
                    let id = indices.iter().fold(world.remap_asset_hash, |h, &i| h.rotate_left(7) ^ i as u64);
                    Some(SkySource::Faces(id, [rt, bk, lf, ft, up, dn]))
                })) };
                let mut no_timer = |_: &mut wgpu::CommandEncoder, _: u8, _: bool| {};
                // The bake uses world-space receivers and a static-only ray mask;
                // neither a screen attachment nor a camera matrix is needed.
                let _ = preview.record(&self.device, &self.queue, encoder, None,
                    Mat4::IDENTITY.to_cols_array_2d(), scene, rt, None, 32 | 4 | 16,
                    [0.0; 4], celestial, night, &[], &lamps, self.dynamic_light_brightness,
                    sky.filter(|_| self.sky_world_lighting_strength > 0.0),
                    // Match the existing native sky ambient conversion used in the direct compositor.
                    self.sky_world_lighting_strength * if environment.is_some() { 0.5 } else { 1.0 },
                    false, Some(self.world_gi_bake_budget), Some(&world.static_sun), &mut no_timer);
            }
        }
    }

    /// Keep background submissions bounded without waiting for the GPU on the
    /// render thread. The hidden loop polls the device before calling render().
    /// Queue order also makes a subsequent visible frame safe after Alt+Tab.
    fn tick_background_cached_world_gi(&mut self) {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        self.world_gi_background_in_flight.retain(|done| !done.load(Ordering::Acquire));
        if !self.world_gi_background_in_flight.is_empty() { return; }
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("World GI background bake"),
        });
        self.flush_staged_queue_writes();
        self.record_cached_world_gi(&mut encoder);
        self.queue.submit(std::iter::once(encoder.finish()));
        let done = Arc::new(AtomicBool::new(false));
        self.world_gi_background_in_flight.push_back(done.clone());
        self.queue.on_submitted_work_done(move || done.store(true, Ordering::Release));
    }

    pub(in crate::renderer) fn world_gi_compute_stage(&self) -> Option<&'static str> {
        if self.sun_bake_deferred || !self.background_world_gi_pending() { return None; }
        self.rc_cached_preview.as_ref().and_then(|c| c.preview.as_ref())
            .and_then(|p| p.cached_progress())
            .and_then(|(_, stage)| super::world_gi_timing::compute_stage(stage))
    }

    /// Only raise the hidden-loop cadence while there is a real bake/cache job.
    pub(in crate::renderer) fn background_world_gi_pending(&self) -> bool {
        crate::renderer::cached_world_gi_requested(self.sun_override, self.relighting_mode)
            && !self.world_gi_status.is_some_and(|s| s.starts_with("WORLD GI: PAUSED") || s.contains("UNAVAILABLE") || s.contains("FAILED"))
            && self.rc_cached_preview.as_ref().and_then(|c| c.preview.as_ref())
                .and_then(|p| p.cached_progress()).is_some()
    }

    pub(in crate::renderer) fn render(
        &mut self,
        camera: &Camera,
        player_position: Option<Vec3>,
        area_mask: Option<&[u8; 32]>,
        dynamic_models: &[DynamicModelSurface],
        spectator_highlights: &[SpectatorHighlight],
        transient_lights: &[TransientLight],
        studio_environment:Option<crate::renderer::StudioSceneLighting>,
        companion_scene: Option<&CompanionSceneView>,
        dof_focus_target: f32,
        dynamic_crosshair_world: Option<[f32; 3]>,
        motion_reference_camera: &Camera,
        motion_camera_sample_dt: f32,
        motion_camera_sample_age: f32,
        view_latch: ViewLatchMode,
        latest_view: Option<&LatestViewState>,
        preparation_only: bool,
    ) -> Result<FrameInfo, RenderError> {
        let frame_started = Instant::now();
        // Gap-free laps for the first frame of a new map only (see render_thread).
        let mut prepare_laps = crate::runtime::LapRecorder::started_if(
            crate::renderer::diagnostics::perf_capture::first_world_frame_trace());
        let perf_early_checks_started = crate::renderer::diagnostics::perf_capture::enabled()
            .then(Instant::now);
        // World and screen-space targets use this size; post, HUD and
        // presentation stay at the window size. They differ only while DLSS
        // upscales from a lower internal resolution.
        let (render_width, render_height) = self.targets.render_size;
        // Modes 0..15 retain their existing meanings. Modes 16+ use
        // independent system-skip bits for diagnosis.
        let frame_probe = FrameProbePolicy::new(self.competitive_ab);
        let competitive_mask = frame_probe.mask;
        // Legacy console name retained for A/B configs; the path now draws
        // the original BSP world mesh, never the collision/acoustic mesh.
        let collision_world_only = crate::renderer::collision_world_only() && self.world.is_some();
        let competitive_no_world = frame_probe.skip_world_draw;
        // A/B bit 0 disables optional split encoder finishing while preserving
        // the configured r_encoderFinishThreads mode when the bit is clear.
        let effective_finish_mode = if self.igpu_ab_mode & 1 != 0 {
            0
        } else {
            self.encoder_finish_threads
        };
        // Legacy model effects always request the display-space path (mode 4);
        // the per-frame gate below picks swapchain alias, scene alias, or the
        // bounded FP16 transfer (mode 0) for targets neither alias can serve.
        self.dynamic_model_renderer.legacy_blend_mode = 4;
        // Every frame path (asset preview, unified) is entered from
        // here, so one check covers them all. On a dead device the first queue
        // write of the frame fails silently and the panic surfaces wherever that
        // happens to be - historically inside egui's buffer upload, with a
        // message about buffer sizes that were never the problem.
        if crate::renderer::device_lost() {
            return Err(RenderError::DeviceLost);
        }
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(FrameInfo::default());
        }

        // Rendering-only model kill switch. Simulation and network state live
        // upstream and are unaffected by this visual diagnostic.
        let dynamic_models = if frame_probe.skip_dynamic_models {
            &[][..]
        } else {
            dynamic_models
        };
        // Real no-render ceiling: bypass all world/model/UI preparation and
        // composition, but return through normal swapchain acquire/submit/present.
        // The calling game thread still performs its regular network/input work.
        if !preparation_only && frame_probe.acquire_only
            && !self.egui_active && !self.asset_preview_mode {
            return self.render_acquire_probe(frame_started);
        }
        if let Some(started) = self.acquire_probe_started.filter(|_| !preparation_only) {
            let elapsed = started.elapsed();
            if elapsed.as_secs_f64() < f64::from(self.acquire_probe_seconds) {
                return self.render_acquire_probe(frame_started);
            }
            let frames = self.acquire_probe_frames.max(1) as f64;
            println!(
                "[JKA ACQUIRE PROBE] done backend={:?} fps={:.1} acquire={:.3}ms/frame submit={:.3}ms/frame frames={} vsync={:?} mode={:?} latency={}",
                self.adapter.get_info().backend,
                frames / elapsed.as_secs_f64().max(0.001),
                self.acquire_probe_acquire_ms / frames,
                self.acquire_probe_submit_ms / frames,
                self.acquire_probe_frames,
                self.vsync,
                self.config.present_mode,
                self.config.desired_maximum_frame_latency,
            );
            self.acquire_probe_started = None;
        }

        // Renderer equivalent of TaystJK's RDF_ForceSightOn. This is a scene
        // visibility switch, never a fullscreen effect or shader variant.
        let force_sight_on = self.ui_state.hud.as_ref().is_some_and(|hud|
            hud.force_powers_active & (1 << 14) != 0);

        // Authored HUD stages are evaluated together after late-latching the
        // transient vertex stream in rebuild_player_name_tail.
        prepare_laps.lap("frame entry + early state");
        self.tick_relight_sky();
        self.sync_frame_baked_lighting(competitive_mask & probe::SUN_BAKE_SYNC == 0, &mut prepare_laps);
        if self.asset_preview_mode {
            if preparation_only {
                self.sync_runtime_variant_flags();
                self.ensure_lazy_scene_pipelines();
                self.flush_staged_queue_writes();
                return Err(RenderError::Timeout);
            }
            self.dynamic_model_renderer.set_studio_environment(studio_environment,&self.queue);
            self.dynamic_model_renderer.set_studio_lights(transient_lights,&self.queue);
            return self.render_asset_preview(camera, dynamic_models);
        }
        self.dynamic_model_renderer.set_studio_environment(None,&self.queue);
        // The models' studio light slots carry the Forward+ runtime lights (set below).
        self.dynamic_model_renderer
            .set_companion_excluded_entity(companion_scene.map(|view| view.target_entity));
        if companion_scene.is_some() && self.world.is_some() {
            // Secondary companion camera uses its own low-cost pipelines.
            let _ = self.ensure_fast_world_pipelines();
        }
        self.ensure_native_atmosphere(camera);
        // The worker may install or retire an atmosphere above. Decide sky
        // ownership only AFTER that transition, consistently for this frame.
        let native_sky_visible = self.native_sky_surface_visible()
            && self.blue_water_sky.as_ref().is_some_and(|sky| sky.can_display_sky());
        self.ensure_legacy_global_fog_pipeline();

        // Resolved before any pass borrows the renderer mutably.
        let update_weather_surface = self.weather.rain.enabled
            || self.weather.rain.surface_wetness > weather::RAIN_WETNESS_EPSILON
            || self.weather.rain.puddle_amount > weather::RAIN_PUDDLE_EPSILON;
        if update_weather_surface {
            let wetness_time = self.scene_time.unwrap_or_else(||self.started.elapsed().as_secs_f32());
            if self.advance_surface_wetness(wetness_time, camera.position) {
                self.update_weather_surface_uniform();
                self.rebuild_frame_plan();
            }
            self.update_wake(camera, player_position, dynamic_models);
        }
        self.update_entity_weather();

        self.sync_runtime_variant_flags();

        // Pipeline variants compile asynchronously. While a requested setting is
        // waiting on its new PSO, the previous fully valid variant remains active.
        // Structural render decisions must therefore follow the active variant,
        // not the desired settings. Mixing an Enhanced bind group with an active
        // Lean pipeline is a wgpu validation error because bindings 10..14 differ.
        prepare_laps.lap("model env + early checks");
        let perf_early_checks_ms = perf_early_checks_started
            .map_or(0.0, |started| started.elapsed().as_secs_f64() * 1000.0);
        let active_world_variant = self
            .world
            .as_ref()
            .map(|world| world.active_pipeline_variant);
        let enhanced_world_shader =
            active_world_variant.is_some_and(|key| key.family() == WorldShaderFamily::Enhanced);
        // The RT variant binds different group 2/3 layouts; it keeps the
        // per-pixel BSP sky.
        // JKA_SKY_BOX=0 forces the per-pixel BSP sky (A/B diagnostics only).
        static SKY_BOX_ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let sky_box_env = *SKY_BOX_ENV
            .get_or_init(|| std::env::var_os("JKA_SKY_BOX").is_none_or(|value| value != "0"));
        let sky_box_allowed = sky_box_env
            && self.sky_backend == 0 && !self.clouds_enabled
            && active_world_variant.is_some_and(|key| !key.ray_traced_shadows)
            && self.fast_sky == 0
            && !self.sky_debug_shader_needed()
            && !self.dynamic_light_debug
            && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off;
        if sky_box_allowed {
            self.ensure_sky_box_pipelines(enhanced_world_shader);
            if self.planar_reflection.active && self.ocean_enabled && self.ocean_settings.backend == 3 {
                self.ensure_planar_sky_box_pipelines(enhanced_world_shader);
            }
        }
        let ocean_target = (render_width, render_height, self.msaa_samples, self.scene_format());
        let ocean_sky_faces = self.world.as_ref().and_then(|world| world.primary_skybox.and_then(|indices| {
            let [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] =
                indices.map(|index| world.textures.get(index).map(|image| &image.view)) else { return None; };
            Some([a, b, c, d, e, f])
        }));
        let native_ocean_ready = if !frame_probe.skip_legacy_world_effects
            && competitive_mask & probe::NATIVE_OCEAN == 0 && self.ocean_enabled && self.world.as_ref().is_some_and(|world| !world.ocean_surfaces.is_empty()) {
            if let Some(ocean) = &mut self.ocean {
                let was_ready = ocean.original_surface_ready(ocean_target);
                let ready = ocean.ensure_original_surface(&mut self.pipeline_jobs, &self.device, &self.queue, ocean_target, ocean_sky_faces);
                if ready && !was_ready {
                    self.history_valid = false;
                    self.ssr_history_valid = false;
                    self.ocean_visibility.primed = false;
                }
                ready
            } else { false }
        } else {
            self.pipeline_jobs.cancel_slot("native-ocean-surface", 0);
            self.pipeline_jobs.cancel_slot("native-ocean-clipmap", 0);
            self.pipeline_jobs.cancel_slot("native-ocean-ssr", 0);
            self.pipeline_jobs.cancel_slot("coast-wave-clipmap", 0);
            self.pipeline_jobs.cancel_slot("coast-adaptive", 0);
            self.pipeline_jobs.cancel_slot("coast-late-fft", 0);
            self.ocean.as_ref().is_some_and(|ocean| ocean.backend() != 2)
        };
        // Promote authored water only once both the setting and active compiled
        // PSO and native surface agree that ocean support is live; until then
        // authored water remains, including its normal geometry and optics.
        // The OceanSurface PSO has its own Enhanced layout (whatever the world
        // family) and compiles on first use; authored water draws until then.
        self.ensure_ocean_surface_pipeline();
        let ocean_surface_ready = self.world.as_ref().is_some_and(|world| world.pipeline_variants
            .get(&world.active_pipeline_variant).is_some_and(|p| p.ocean_surface_pipeline.is_some()));
        let render_ocean = self.ocean_enabled && native_ocean_ready && ocean_surface_ready
            && active_world_variant.is_some_and(|key| key.ocean);
        let ninja_ocean = render_ocean && self.ocean_settings.ninja_requested();
        let legacy_ocean = render_ocean && !ninja_ocean;
        // Auxiliary passes encoded before native preparation use the most
        // recent readiness. The main world passes use this frame's result.
        let mut ocean_owners = if ninja_ocean {
            self.ocean.as_ref().map_or(0, crate::ocean::OceanGpu::ninja_surface_owners)
        } else if legacy_ocean {
            u8::MAX
        } else {
            0
        };
        if legacy_ocean && self.ocean_sky_infinite && !matches!(self.ocean_settings.backend, 3 | 4) {
            self.ensure_ocean_far_pipeline();
        }
        if render_ocean && self.ocean_settings.uses_godot_submerged_mesh() {
            self.ensure_ocean_native_mesh_pipelines(self.wireframe_mask & ui::wireframe::OCEAN != 0);
        }
        let native_submerged_mesh_ready = self.ocean_settings.backend == 2 && self.native_submerged_mesh_ready();
        let ocean_clipmap =
            legacy_ocean.then(|| usize::from(self.ocean_settings.mesh_quality.min(1)));
        self.refresh_ocean_extension_gate(camera.position.to_array(), render_ocean);
        let topology_started=render_ocean.then(Instant::now);
        self.refresh_eye_wave_offset(camera.position);
        if crate::ocean::authoring::SAILING_DEBUG.load(std::sync::atomic::Ordering::Relaxed) {
            // `sailingdebug`: the rendered surface height at the camera XY
            // (probe, a few frames old) for the app's console readout.
            let drawn = self.eye_wave_slot
                .filter(|_| self.camera_water_surface > crate::renderer::NO_WATER_SURFACE * 0.5)
                .map(|_| self.camera_water_surface + self.eye_wave_offset);
            let jka = crate::scene::jka_position(camera.position.to_array());
            if let Ok(mut slot) = crate::ocean::authoring::SAILING_DEBUG_DRAWN.lock() {
                *slot = Some((jka, drawn));
            }
            let tiles = self.ocean.as_ref().and_then(|ocean| ocean.blue_tile_heights());
            if let Ok(mut slot) = crate::ocean::authoring::SAILING_DEBUG_TILES.lock() {
                *slot = tiles.map(|heights| (heights, self.ocean_settings.hybrid_fft_blend));
            }
        }
        // BSP water volumes are valid even with the promoted ocean renderer
        // disabled. DOF underwater-only still needs to recognize stock water.
        let depth_hud = self.ui_state.hud_layout.depth_meter_enabled
            && self.ui_state.video.draw_hud
            && ui::gameplay_hud_visible(&self.ui_state, self.config.width, self.config.height);
        if render_ocean || depth_hud || (self.dof_mode == DofMode::UnderwaterOnly
            && self.depth_of_field_strength > 0.001)
        {
            self.refresh_water_boxes(camera.position);
        }
        // Live water rivers need a copyable scene (compact post path); switch the
        // plan when water is present or a thick fluid may contain the eye.
        // Opaque lava/slime otherwise draw directly without a scene copy.
        let thick_medium_candidate = self.live_rivers.iter().any(|river|
            !river.is_water() && river.draw_enabled() && river.contains_eye_xy(camera));
        let water_rivers = thick_medium_candidate || self.live_rivers.iter().any(|river| self.fluid_drawn_as_water(river.kind()));
        if water_rivers != self.plan_has_rivers {
            self.plan_has_rivers = water_rivers;
            self.rebuild_frame_plan();
        }
        // The live river surface is classified on the GPU later in this frame.
        // Prepare DOF near a candidate river, then let its classifier gate the draw.
        let river_dof_only = self.dof_mode == DofMode::UnderwaterOnly
            && self.camera_water_surface <= crate::renderer::NO_WATER_SURFACE;
        if self.dof_mode == DofMode::UnderwaterOnly && self.depth_of_field_strength > 0.001 {
            let underwater = !river_dof_only || self.live_rivers.iter().any(|river| {
                river.draw_enabled() && river.contains_eye_xy(camera)
            });
            if underwater != self.dof_plan_underwater {
                self.dof_plan_underwater = underwater;
                self.rebuild_frame_plan();
            }
        }
        if render_ocean {
            let prepare_godot_geometry = self.ocean_settings.backend == 0
                || (self.ocean_settings.uses_godot_submerged_mesh()
                    && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE
                    && !native_submerged_mesh_ready);
            // Native Bluewater still needs camera-snapped centres, extension
            // radii, and current PVS admission. Skip only Godot index work.
            self.update_promoted_ocean_clipmap_lod(
                camera.position.to_array(), prepare_godot_geometry,
            );
        }
        prepare_laps.lap("world variant + ocean topology");
        let ocean_topology_ms=topology_started.map_or(0.0,|s|s.elapsed().as_secs_f64()*1000.0);

        let menu_backdrop_requested = self.menu_backdrop_requested();
        if menu_backdrop_requested {
            self.ensure_menu_backdrop_resources();
            if self.neon_menu_wanted() {
                self.prepare_neon_menu();
            }
        }
        // The first menu frame is allowed to render directly while the backdrop
        // PSO/resources compile in the background; never block gameplay/UI.
        let menu_backdrop_active = menu_backdrop_requested && self.menu_backdrop_ready();

        let crt_active = self.crt_scope != ui::CrtScope::Off;
        if crt_active {
            self.ensure_crt_resources();
        }
        // Clone the lightweight WGPU view handle so the rest of the frame can
        // mutably borrow Renderer without holding a borrow into crt_resources.
        let crt_view = self.crt_resources.as_ref().map(|resources| resources.view.clone());
        let crt_everything = self.crt_scope == ui::CrtScope::Everything;
        let crt_before_ui = crt_active && !crt_everything;

        // Lazy lightning initialization happens BEFORE the lighting upload so
        // BSP contact flashes can light actual surfaces in the same frame.
        if crate::fx::system::force_lightning_style() != 2 {
            self.dynamic_model_renderer.lightning_gpu = None;
            self.dynamic_model_renderer.lightning_gpu_attempted = false;
        } else if !self.dynamic_model_renderer.lightning_gpu_attempted
            && dynamic_models.iter().any(|surface| surface.fx_gpu_sprites.as_ref()
                .is_some_and(|fx| fx.lightning))
        {
            self.dynamic_model_renderer.lightning_gpu_attempted = true;
            if let Some(source) = self.world.as_ref().and_then(|world| world.static_ao_source.as_ref()) {
                self.dynamic_model_renderer.init_lightning_gpu(&self.device, source);
            }
        }
        // CGame/FX submits the original lights. Add at most three true opaque
        // BSP hit lights from the same lightning sources; ordinary FX and maps
        // without a compute BVH retain the original fast path.
        prepare_laps.lap("menu backdrop/CRT/lightning");
        let mut impact_lights = if self.runtime_transient_lights_enabled() {
            self.dynamic_model_renderer.lightning_gpu.as_mut()
                .map(|gpu| gpu.impact_lights(dynamic_models)).unwrap_or_default()
        } else { Vec::new() };
        // r_tidewaterDiveLamp: one camera spot light under Tidewater water (the reef shades it itself).
        let dive_lamp = self.dive_lamp(camera.position, camera.forward());
        if self.runtime_transient_lights_enabled() {
            self.ninja_fire.append_lights(&mut impact_lights);
            self.ninja_lava.append_lights(&mut impact_lights);
            impact_lights.extend(dive_lamp.map(|lamp| lamp.transient(self.dynamic_light_brightness)));
        }
        if impact_lights.is_empty() {
            self.set_transient_lights(transient_lights);
        } else {
            let mut combined = Vec::with_capacity(transient_lights.len()+impact_lights.len());
            combined.extend_from_slice(transient_lights);
            combined.extend(impact_lights);
            self.set_transient_lights(&combined);
        }
        // Forward+: players and other models take these lights per pixel; empty otherwise.
        let dive_transient = dive_lamp.map(|lamp| lamp.transient(self.dynamic_light_brightness));
        let model_lights = self.model_forward_lights(dive_transient.as_ref());
        self.dynamic_model_renderer.set_studio_lights(&model_lights, &self.queue);

        // Snowflow state advances only when new brushes/window movement/relaxation
        // require it. This is deliberately before the fast-path early return.
        // Its 2048^2 relax pass only ever shades authored snow, so maps without
        // snow surfaces skip it entirely.
        prepare_laps.lap("transient lights");
        // JKA snow weather's drift volumes also run the Stage 2 sim
        // (`weather_composite`), on maps with or without snow surfaces.
        let snowflow = self.surface_deformation_shader_needed();
        if snowflow || self.surface_deformation.weather_composite() {
            // Stage 2 DirectVelocity (authored (0, .4) sim UV) follows the weather wind.
            let (heading, strength) = self.weather_wind.ue_heading(self.snow_wind_seconds());
            self.surface_deformation.set_ninja_direct_velocity(
                heading.map(|d| d * super::super::ninja_snow_volume::STAGE2_DIRECT_SPEED * strength));
            let actors = self.river_ninja_entities.as_deref().map(Vec::as_slice).unwrap_or(&[]);
            self.surface_deformation.prepare_frame(
                &self.device, &self.queue, self.weather_server_time_ms, player_position, camera.position, snowflow, actors,
            );
        }
        prepare_laps.lap("snow");
        self.update_world_videos();
        prepare_laps.lap("world videos");
        if let Some(world) = self.world.as_mut() {
            advance_world_animations(world, self.scene_time.unwrap_or_else(||self.started.elapsed().as_secs_f32()));
        }
        prepare_laps.lap("world pre-update");
        self.ensure_lazy_scene_pipelines();
        // Compile only on demand; the normal world rendering path is untouched.
        prepare_laps.lap("lazy scene pipelines");
        if collision_world_only {
            self.ensure_collision_world_pipeline();
        }
        if let Some(world) = self.world.as_mut() {
            world.shitter_precomputed_active = false;
            if collision_world_only && world.shitter_prepared && crate::renderer::shitter_precompute_enabled() {
                if !world.shitter_precomputed_attempted {
                    world.shitter_precomputed_attempted = true;
                    world.shitter_precomputed_vertices = crate::renderer::collision_world::upload_shitter_precomputed(
                        &self.device, &world.static_ao_gpu_vertices);
                }
                world.shitter_precomputed_active = !competitive_no_world && world.shitter_precomputed_vertices.is_some()
                    && self.collision_world_pipeline.as_ref().and_then(|p| p.textured.as_ref())
                        .is_some_and(|p| p.precomputed.is_some());
            } else {
                world.shitter_precomputed_vertices = None;
                world.shitter_precomputed_attempted = false;
                world.shitter_inline_draw = Default::default();
            }
        }

        // The main view always uses Unified. The lightweight separate-camera
        // shader remains for the optional companion spectator POV only.

        // Keep glow pipeline polling entirely outside the maximum-FPS path.
        prepare_laps.lap("collision-only setup");
        self.ensure_bloom_pipelines();

        // Underwater mode uses the existing per-frame, wave-aware camera/water
        // classification. The resources stay resident across the waterline, but
        // its expensive separable blur is skipped whenever we are above water.
        prepare_laps.lap("bloom pipelines");
        let dof_frame_active = self.depth_of_field_strength > 0.001
            && match self.dof_mode {
                DofMode::Off => false,
                DofMode::On => true,
                DofMode::UnderwaterOnly => self.dof_plan_underwater,
            };
        let dof_frame_active = dof_frame_active && self.ensure_dof_pipeline();
        let frame_time = fixed_shader_time().unwrap_or_else(|| self.scene_time.unwrap_or_else(||self.started.elapsed().as_secs_f32()));
        if !preparation_only && (self.sky_backend == 2 || self.ponlai_selection.active()) {
            self.tick_ponlai_selection(camera.position, frame_time);
            // Last frame's displayed cube: its environment and key for the relight readers.
            self.tick_ponlai_relight();
            self.tick_ponlai_bloom();
        }
        let frame_delta = if self.previous_frame_time > 0.0 {
            (frame_time - self.previous_frame_time).clamp(0.0, 0.25)
        } else {
            0.0
        };
        if dof_frame_active {
            // Fixed focal plane several feet ahead, never trace-based autofocus.
            const UNDERWATER_FOCUS_UNITS: f32 = 48.0;
            let target = if self.dof_mode == DofMode::UnderwaterOnly {
                UNDERWATER_FOCUS_UNITS
            } else {
                dof_focus_target.clamp(32.0, 16_384.0)
            };
            if self.dof_mode == DofMode::UnderwaterOnly || !self.dof_focus_valid || frame_delta <= 0.0 {
                self.dof_focus_distance = target;
                self.dof_focus_valid = true;
            } else {
                // Smooth autofocus like a physical focus pull instead of snapping
                // to every tiny collision-depth change under the crosshair.
                let alpha = 1.0 - (-frame_delta / 0.16).exp();
                self.dof_focus_distance += (target - self.dof_focus_distance) * alpha;
            }
        }
        if dof_frame_active {
            self.queue.write_buffer(
                &self.dof_buffer,
                0,
                bytemuck::bytes_of(&DofUniform {
                    focus_strength: [
                        self.dof_focus_distance,
                        self.depth_of_field_strength,
                        render_width.max(1) as f32,
                        render_height.max(1) as f32,
                    ],
                    quality: [self.dof_quality.shader_value(), 0.0, 0.0, 0.0],
                }),
            );
        }
        prepare_laps.lap("DoF setup");
        if !preparation_only {
            self.gpu_profiler.begin_frame(&self.device);
            self.frame_time_graph.begin_stats_frame(&self.device);
            if self.cull_debug_mode != CullDebugMode::Off {
                self.cull_diagnostics_readback.begin_frame(&self.device);
            }
            if render_ocean {
                self.ocean_visibility.begin_frame(&self.device);
                if self.photo_capture_active {
                    // The previous query describes a different capture view.
                    self.ocean_visibility.primed = false;
                    self.ocean_hidden_time = 0.0;
                }
            }
        }
        prepare_laps.lap("GPU profiler begin + ocean");
        // RC's first live consumer is an explicitly raw, world-only irradiance
        // diagnostic. Keep it separate from ordinary direct lighting and BRDFs.
        let rc_debug = crate::renderer::effective_rc_debug_mode(self.relighting_mode);
        let gi_sources = crate::renderer::effective_gi_sources(self.relighting_mode);
        let world_gi = gi_sources & crate::renderer::GI_WORLD != 0;
        let dynamic_gi = gi_sources & crate::renderer::GI_DYNAMIC != 0;
        let rc_shaded = rc_debug == 0 && gi_sources != 0;
        // Cached world transport and live transient transport have independent
        // lifetimes. Use the source-separated surfel method for the live lane
        // in Cached mode, regardless of the developer's experimental RC method.
        let cached_world_gi = crate::renderer::cached_world_gi_requested(self.sun_override,self.relighting_mode);
        let live_world_gi = world_gi && !cached_world_gi;
        let requested_rc_method = if cached_world_gi { 4 } else { crate::renderer::rc_method() };
        // Source bits: 1 local direct, 2 transient bounce, 4 sun/moon bounce,
        // 8 BSP emission, 16 skybox, 32 previous-frame multi-bounce.
        // Environmental map lamps are passed separately (surfel methods).
        // Keep raw diagnostic masks unchanged.
        let rc_mode = if rc_shaded {
            32 | (if live_world_gi { 4 | 16 } else { 0 }) | (if dynamic_gi { 2 } else { 0 })
        } else { rc_debug };
        // r_worldGI strength for live GI. Transport is linear, so it scales the
        // world lane's sources (sun/moon, sky, lamps); transient Dynamic GI
        // lights are not scaled.
        let live_gi_strength = if rc_shaded && live_world_gi { crate::renderer::world_gi_strength() } else { 1.0 };
        let rc_lamps = if rc_shaded && live_world_gi {
            let mut lamps = self.rc_lamps(Some(camera.position.to_array()));
            for lamp in &mut lamps {
                lamp.rgb = lamp.rgb.map(|c| c * live_gi_strength);
            }
            lamps
        } else {
            Vec::new()
        };
        // First blocking condition. Empty reasons are transient frame kinds
        // (loading, captures) and are not reported. The in-game menu backdrop
        // is the live world behind the menu: it keeps its GI, otherwise the
        // backdrop loses all RC light and the cache restarts on close.
        let mut cached_block = if !cached_world_gi { Some("WORLD GI: DISABLED") }
            else if !self.ray_tracing_supported { Some("WORLD GI: HARDWARE RAY QUERIES UNAVAILABLE") }
            else if self.world.is_none() { Some("WORLD GI: WAITING FOR MAP") }
            else if self.world.as_ref().is_some_and(|w| w.rc_hit_table_needs_upload) { Some("WORLD GI: APPLY VIDEO SETTINGS") }
            else if self.world.as_ref().is_none_or(|w| w.rc_static_scene.is_none()) { Some("WORLD GI: HIT TABLE UNAVAILABLE") }
            else if collision_world_only || self.photo_capture_active || self.studio_world_viewport.is_some() || competitive_no_world || self.thermal_vision != 0 { Some("WORLD GI: PAUSED (VIEW MODE)") }
            else { None };
        if cached_block.is_none() && !self.ensure_ray_traced_shadow_resources() {
            cached_block = Some("WORLD GI: RAY SCENE UNAVAILABLE");
        }
        let mut rc_block: Option<&'static str> = if rc_mode == 0 || (cached_world_gi && !dynamic_gi) {
            Some("")
        } else if (preparation_only && !cached_world_gi) || collision_world_only || self.photo_capture_active
            || self.studio_world_viewport.is_some() {
            Some("")
        } else if !self.ray_tracing_supported {
            Some("GI requires hardware ray queries on this GPU/backend")
        } else if self.hardware_rt_requested() != self.hardware_rt_active() {
            Some("waiting for the requested direct-lighting shader variant")
        } else if self.world.as_ref().is_some_and(|world| world.rc_hit_table_needs_upload) {
            Some("apply video settings or vid_restart to prepare the RC hit table")
        } else if self.world.as_ref().is_none_or(|world| world.rc_static_scene.is_none()) {
            Some("no RC hit table available for this map (see the [RC] map hit table line)")
        // Only the raw fullscreen diagnostic writes directly to the final output.
        // Shaded GI supplies scene-linear irradiance before AA and presentation.
        } else if !rc_shaded && self.smaa_enabled {
            Some("raw GI preview needs SMAA off")
        } else if !rc_shaded && crt_active {
            Some("raw GI preview needs the CRT filter off")
        } else if !rc_shaded && self.hdr_output.is_some() {
            Some("raw GI preview needs SDR output")
        } else if competitive_no_world {
            Some("competitive no-world mode is on")
        } else if self.thermal_vision != 0 {
            Some("thermal vision is on")
        } else if requested_rc_method >= 4 && !rc_shaded {
            Some("surfel atlas needs r_rcDebug 0 and r_worldGI or r_dynamicGI enabled")
        // GI depth/normals are single-sample attachments independent of scene MSAA.
        // Wait for the actual requested receiver variant. Hybrid has its own
        // generated live receiver; other experimental program modes are unchanged.
        } else if rc_shaded && !active_world_variant.is_some_and(|key| key.live_gi
            && !key.minimal_entries
            && if matches!(self.fragment_shader_mode, 5 | 6) {
                key.material_specialization && key.program_mode == crate::renderer::world::programs::WorldProgramMode::Hybrid
            } else {
                key.program_mode == crate::renderer::world::programs::WorldProgramMode::Specialized
            }) {
            Some("realtime shaded GI waiting for the mode 1 or Hybrid (mode 5) receiver variant")
        } else {
            None
        };
        if rc_block.is_none() && !self.ensure_ray_traced_shadow_resources() {
            rc_block = Some("could not create the shared GI ray-query scene");
        }
        {
            // Report each change of RC state once; turning RC off resets it.
            static LAST: std::sync::Mutex<(&'static str, bool, bool)> = std::sync::Mutex::new(("",false,false));
            let state = (rc_block.unwrap_or("active"), self.hardware_rt_active(),
                active_world_variant.is_some_and(|key| key.cascaded_shadows));
            if let Ok(mut last) = LAST.lock() {
                if rc_mode == 0 {
                    *last = ("",false,false);
                } else if !state.0.is_empty() && *last != state {
                    *last = state;
                    match rc_block {
                        None => eprintln!("[RC] active ({} mode {rc_mode}); direct RT={} CSM={} (GI uses shared ray-query scene)",
                            if rc_shaded { "shaded" } else { "raw preview" }, state.1, state.2),
                        Some(reason) => eprintln!("[RC] inactive: {reason}"),
                    }
                }
            }
        }
        let bench_run=crate::renderer::light_bench::gi_run();
        let cached_active = if cached_world_gi && cached_block.is_none() {
            use crate::renderer::lighting::radiance_cascades::{preview::PreviewCache, rnm_bake::BakeSource};
            // The cached key intentionally excludes screen size, live quality,
            // transient source selection and r_rcMethod. Only bake scale and
            // actual map identity affect this allocation.
            let mut quality=[0u32;10]; quality[6]=2; quality[9]=crate::renderer::world_gi_texel() | (crate::renderer::world_gi_surfel_stride()<<16); quality[0]=crate::renderer::world_gi_samples(); quality[1]=crate::renderer::world_gi_bounces();
            quality[2..5].copy_from_slice(&crate::renderer::world_gi_sampling_quality());
            quality[7]=bench_run as u32;quality[8]=(bench_run>>32) as u32;
            let key=([1,1],wgpu::TextureFormat::Rgba8Unorm,true,quality,1,crate::renderer::GI_WORLD);
            let atlas_map=self.world.as_ref().and_then(|w|w.rc_static_scene.as_ref()).map(|s|&s.words);
            let bake=self.world.as_ref().and_then(|w|w.static_ao_source.as_ref()).map(|s|BakeSource {
                triangles:&s.lightmap_triangles,sizes:&s.lightmap_sizes,
                visibility:self.world.as_ref().and_then(|w|w.visibility.as_ref()),
                grid:self.world.as_ref().and_then(|w|w.entity_light_grid.as_ref()).map(|g|g.layout()),
            });
            if self.rc_cached_preview.as_ref().is_none_or(|c|c.key!=key || c.atlas_map.as_ref()!=atlas_map) {
                let mut cache=PreviewCache::new(&self.device,&self.queue,&self.adapter,key,bake,self.world.as_ref());
                cache.atlas_map=atlas_map.cloned(); self.rc_cached_preview=Some(cache);
            }
            self.rc_cached_preview.as_mut().and_then(|c|c.preview.as_mut()).is_some_and(|p|
                p.prepare_sources(&self.device,&self.queue,&self.adapter,key,bake,self.world.as_ref(),crate::renderer::GI_WORLD,camera.position.to_array()))
        } else {
            // Pause without destroying the map-local cache. A changed map/key
            // is rejected on the next enable.
            false
        };
        let cached_shader_ready = active_world_variant.is_some_and(|key| key.cached_world_gi);
        if cached_shader_ready {
            let controls = [crate::renderer::world_gi_strength().to_bits(), crate::renderer::world_gi_debug()];
            if self.world_gi_receiver_controls != controls {
                self.world_gi_receiver_controls = controls;
                self.update_lighting_settings();
            }
        }
        self.world_gi_status = if !cached_world_gi { None } else if let Some(reason) = cached_block { Some(reason) }
            else if !cached_active { Some("WORLD GI: SETUP FAILED (SEE CONSOLE)") }
            else if self.rc_cached_preview.as_ref().and_then(|c|c.preview.as_ref()).is_some_and(|p|p.cached_failed()) { Some("WORLD GI: BAKE FAILED (SEE CONSOLE)") }
            else if !cached_shader_ready { Some("WORLD GI: WAITING FOR RECEIVER SHADERS") }
            else if self.rc_cached_preview.as_ref().and_then(|c|c.preview.as_ref()).is_some_and(|p|p.cached_resident()) { Some("WORLD GI: ACTIVE (CACHED)") }
            else { Some("WORLD GI: WAITING FOR BAKE") };
        if bench_run!=0 && bench_run==crate::renderer::light_bench::gi_run() {match self.world_gi_status {
            Some("WORLD GI: ACTIVE (CACHED)")=>crate::renderer::light_bench::ready(bench_run),
            Some(s) if s.contains("FAILED") || s.contains("UNAVAILABLE")=>crate::renderer::light_bench::fail(bench_run),
            _=>{}
        }}
        let cached_receiver=self.rc_cached_preview.as_ref().and_then(|c|c.preview.as_ref())
            .filter(|_|cached_active && cached_shader_ready && !self.rc_cached_preview.as_ref().and_then(|c|c.preview.as_ref()).is_some_and(|p|p.cached_failed())).and_then(|p|p.cached_receiver());
        let cached_id=cached_receiver.map_or(0,|(id,_,_)|id);
        if let Some(world)=self.world.as_mut().filter(|w|w.cached_gi.id!=cached_id) {
            world.cached_gi=crate::renderer::world::types::CachedGiReceiver::new(&self.device,&world.cached_gi_neutral,cached_receiver);
            self.rebuild_world_lighting_bind_groups();
        }
        let cached_ready=cached_active && self.rc_cached_preview.as_ref().and_then(|c|c.preview.as_ref()).is_some_and(|p|p.cached_resident());
        // Hidden preparation still admits the cached static solver. Live GI
        // must remain paused: its screen receivers require a real render.
        if preparation_only {
            if cached_active {
                self.tick_background_cached_world_gi();
            }
            rc_block = Some("");
        }
        let rc_quality = (rc_block.is_none() && (!cached_world_gi || dynamic_gi)).then(|| {
            let mut q=[0u32;10]; q[6]=requested_rc_method; q
        });
        let rc_method = requested_rc_method;
        let rc_active = if let Some(rc_quality) = rc_quality {
            let size = [render_width, render_height];
            let atlas_setting = match rc_method {
                4 => crate::renderer::surfel_atlas_size(),
                5 => crate::renderer::surfel_material_density(),
                _ => 0,
            };
            // Experimental screen/material receivers share a cache keyed by source mask. Method 4
            // owns independent lanes and must not reset the other on a toggle.
            let preview_format = if rc_shaded { wgpu::TextureFormat::Rgba8Unorm } else { self.config.format };
            let key = (size, preview_format, rc_shaded, rc_quality, atlas_setting,
                if rc_shaded && rc_method != 4 { gi_sources } else { 0 });
            let atlas_map = self.world.as_ref().and_then(|world| world.rc_static_scene.as_ref())
                .map(|scene| &scene.words);
            let needs_setup = self.rc_preview.as_ref().is_none_or(|cache|
                cache.key != key || cache.atlas_map.as_ref() != atlas_map);
            use crate::renderer::lighting::radiance_cascades::rnm_bake::BakeSource;
            let bake = self.world.as_ref().and_then(|world| world.static_ao_source.as_ref())
                .map(|source| BakeSource { triangles: &source.lightmap_triangles, sizes: &source.lightmap_sizes,
                    visibility: self.world.as_ref().and_then(|world| world.visibility.as_ref()),
                    grid: self.world.as_ref().and_then(|world| world.entity_light_grid.as_ref()).map(|grid| grid.layout()) });
            if needs_setup {
                let mut cache = crate::renderer::lighting::radiance_cascades::preview::PreviewCache::new(
                    &self.device, &self.queue, &self.adapter, key, bake, self.world.as_ref());
                cache.atlas_map = atlas_map.cloned();
                self.rc_preview = Some(cache);
            }
            let wanted = if rc_method == 4 && rc_shaded {
                let dynamic_active = dynamic_gi && self.runtime_transient_lights_enabled()
                    && crate::renderer::lighting::surfel_gi::live::has_dynamic_sources(&self.transient_lights,self.dynamic_light_brightness);
                (if live_world_gi {crate::renderer::GI_WORLD} else {0}) | (if dynamic_active {crate::renderer::GI_DYNAMIC} else {0})
            } else {gi_sources};
            self.rc_preview.as_mut().and_then(|cache| cache.preview.as_mut()).is_some_and(|preview|
                preview.prepare_sources(&self.device,&self.queue,&self.adapter,key,bake,self.world.as_ref(),wanted,camera.position.to_array()))
        } else {
            // Transient frame kinds skip RC for that frame only; dropping the
            // cache there would restart surfels/atlas on the next normal frame.
            if rc_mode == 0 || rc_block != Some("") || (cached_world_gi && !dynamic_gi) {
                self.rc_preview = None;
            }
            false
        };
        // Bind (or release) the RC lightmap bake's per-page layers in the
        // world material groups; a rebuild only happens when the bake changes.
        {
            let bake = self.rc_preview.as_ref().and_then(|cache| cache.preview.as_ref())
                .filter(|_| rc_active && rc_shaded).and_then(|preview| preview.bake_pages());
            let id = bake.map_or(0, |(id, _)| id);
            if self.world.as_ref().is_some_and(|world| world.rnm_lightmaps_id != id) {
                let pages = bake.map_or_else(Vec::new, |(_, pages)| pages.to_vec());
                let mut world = self.world.take().expect("checked above");
                world.rnm_lightmaps = pages;
                world.rnm_lightmaps_id = id;
                self.rebuild_world_surface_bind_groups(&mut world);
                self.world = Some(world);
            }
        }
        let entity_probes_enabled = rc_active && rc_shaded
            && (cached_ready || self.dynamic_model_renderer.entity_ambient_lighting == crate::renderer::EntityAmbientLightingMode::BevyIrradianceVolume);
        // Models: GI is additive indirect light on top of the authored
        // lightgrid, as the world bake is added to the BSP lightmap. The bake's
        // probe volume holds indirect light only, so it never replaces the
        // lightgrid volume. Live surfel probes take the slot when present.
        let entity_probes = self.rc_preview.as_ref().and_then(|cache| cache.preview.as_ref())
            .filter(|_| entity_probes_enabled).and_then(|preview| preview.entity_probe_volume())
            .or_else(|| self.rc_cached_preview.as_ref().and_then(|cache| cache.preview.as_ref())
                .filter(|_| cached_active).and_then(|preview| preview.bake_probe_volume())
                .or_else(|| self.rc_preview.as_ref().and_then(|cache| cache.preview.as_ref())
                    .filter(|_| rc_active && rc_shaded).and_then(|preview| preview.bake_probe_volume()))
                .map(|(_, view, info)| (view, info)));
        self.dynamic_model_renderer.install_indirect_probe_volume(&self.device, entity_probes);
        let rc_scene_active = rc_active && self.ray_traced_shadows.is_some();
        // A resident cached bake does not need per-frame dynamic caster updates.
        // A changed key starts loading/baking on a subsequent frame.
        let rt_scene_active = self.hardware_rt_active() || rc_scene_active || (cached_active && !cached_ready);
        let rc_screen = rc_active;
        if rc_screen { self.ensure_realtime_sky_normals_for(true); }
        else { self.ensure_realtime_sky_normals(); }
        let sky_normals_active = rc_screen || self.realtime_sky_normals_active();
        let mut plan = self.frame_plan;
        let ninja_fog_active = self.prepare_ninja_fog(!collision_world_only && !competitive_no_world);
        // The Fluid Ninja Snow level volume (snowdust and height fog) is its
        // own UE volumetric fog instance, like the Ninja fog.
        let ninja_snow_active = self.prepare_ninja_snow_volume(
            !collision_world_only && !competitive_no_world, camera.position,
        );
        let ninja_snow_berms_active = self.prepare_ninja_snow_berms(
            !collision_world_only && !competitive_no_world,
        );
        let ninja_lava_wanted = self.prepare_ninja_lava(!collision_world_only && !competitive_no_world, false);
        let ninja_slime_wanted = self.prepare_ninja_lava(!collision_world_only && !competitive_no_world, true);
        // Steam is selected per view here, before frame planning: with no visible body it
        // forces neither the post path nor linear depth.
        let ninja_lava_steam_active = self.prepare_ninja_lava_steam(ninja_lava_wanted, camera.position,
            camera.view_projection(render_width, render_height), area_mask);
        let ninja_lava_haze_active = self.prepare_ninja_lava_haze(ninja_lava_wanted, camera.position,
            camera.view_projection(render_width, render_height), area_mask);
        let ninja_fire_active = self.ninja_fire.wants_frame() && self.world.is_some()
            && !collision_world_only && !competitive_no_world;
        if !ninja_fire_active {
            self.ninja_fire.track_idle_clock();
        }
        let ninja_fire_volume_active = ninja_fire_active && self.ninja_fire.volume_wanted();
        // Transient-only HVOL cluster lists exist only while a smoke volume is
        // live, so Legacy/Vertex area-light clusters are otherwise unchanged.
        let hvol_cluster_lights = ninja_fire_volume_active && self.runtime_transient_lights_enabled();
        if self.ninja_fire.hvol_cluster_lights != hvol_cluster_lights {
            self.ninja_fire.hvol_cluster_lights = hvol_cluster_lights;
            self.update_lighting_settings();
        }
        // The veil and analytical haze read hardware depth directly. Keep a
        // scene target for the blend, with linear depth only for the swirl march.
        if ninja_snow_active && !plan.use_post {
            plan.use_post = true;
            plan.gamma_only_post = true;
        }
        if self.ninja_snow_volume.trail_active {
            plan.needs_linear_depth = true;
            plan.linear_depth_reasons |= 1 << 7;
            plan.rain_only_linear_depth = false;
            plan.hiz_early = false;
        }
        if ninja_fog_active || ninja_fire_volume_active || ninja_lava_steam_active || ninja_lava_haze_active {
            plan.use_post = true;
            plan.lut_post = false;
            plan.gamma_only_post = false;
            plan.rain_only_post = false;
            plan.needs_linear_depth = true;
            plan.linear_depth_reasons |= 1 << 4;
            plan.rain_only_linear_depth = false;
            plan.hiz_early = false;
        }
        if sky_normals_active {
            plan.needs_linear_depth = true;
            plan.rain_only_linear_depth = false;
            plan.hiz_early = false;
        }
        if !ninja_fire_active {
            // No fire pass will be encoded this frame. Leave the original
            // map-runner flame sprites visible rather than using stale ACKs.
            crate::ninja_fire_debug::publish_ready_promoted(std::iter::empty());
        }
        if !ninja_fire_volume_active {
            crate::ninja_fire_debug::publish_ready_smoke(std::iter::empty());
        }
        // Poll even with no pools. First enabling blood in-game starts media
        // preparation immediately, not on the first collision.
        if self.world.is_some() { let _ = self.poll_ninja_blood_media(); }
        let ninja_blood_active = self.ninja_blood.wants_frame() && self.world.is_some()
            && !collision_world_only && !competitive_no_world;
        if ninja_fire_active {
            plan.needs_linear_depth = true;
            plan.rain_only_linear_depth = false;
            plan.hiz_early = false;
        }
        prepare_laps.lap("sky normals");
        if self.thermal_vision != 0 { self.ensure_thermal_post_pipeline(); }
        let rt_taa_active = self.thermal_vision == 0 && self.rt_taa_active();
        if self.video_depth_capture_requested() {
            // Export the exact linear depth texture used by the compositor/DOF
            // path without making ordinary maximum-FPS frames pay for it.
            plan.needs_linear_depth = true;
            plan.hiz_early = false;
        }
        // Thermal builds its image from the prepass, not the TAA resolve, so a
        // jittered camera would make every heat edge crawl frame to frame.
        // DLSS also jitters (dlss_active excludes thermal), with NVIDIA's
        // phase count for its upscale ratio. Latched here: later passes hold
        // long borrows of `self`.
        prepare_laps.lap("thermal/RT-TAA/video depth");
        let dlss_active = self.dlss_active();
        self.dynamic_model_renderer.object_motion = dlss_active;
        let dlss_scene_format = self.scene_format();
        let jittered_camera = self.taa_enabled || dlss_active;
        let jitter = if !jittered_camera || self.thermal_vision != 0 {
            [0.0, 0.0]
        } else if dlss_active {
            dlss_jitter(self.taa_frame_index, render_width, self.config.width)
        } else {
            temporal_jitter(self.taa_frame_index)
        };
        // Full/advanced rendering has many camera-derived CPU uniforms and
        // reflection/visibility decisions. Latch once immediately before the
        // first of those so every dependent pass sees one coherent view.
        prepare_laps.lap("DLSS + jitter");
        let mut render_camera = *camera;
        let late_view_sample = latest_view
            .and_then(|state| sample_view_rotation(&mut render_camera, state, view_latch));
        let camera = &render_camera;
        // One conventional source camera, shared by every world-space effect.
        // The optional lens is only applied to the finished scene, not to its depth.
        let projection = self.prepare_view_projection(camera, render_width, render_height);
        if projection.is_some() && !plan.use_post {
            // Use the existing scene resolve so authored encoded blends never
            // accidentally write into the actual swapchain before the warp.
            plan.use_post = true;
            plan.gamma_only_post = true;
        }
        self.refresh_vanilla_water_tint(camera.position.to_array(), ocean_owners);
        // Underwater mode 5 (Fluid Ninja) reads the river host's sun and its
        // textures later, under target borrows.
        let ninja_underwater = self.ocean_settings.blue_water_underwater_mode == crate::ocean::NINJA_UNDERWATER_MODE;
        let source_underwater = self.ocean_settings.backend == 3
            && self.ocean_settings.blue_water_underwater_mode == crate::ocean::SOURCE_UNDERWATER_MODE;
        if ninja_underwater { self.ensure_ocean_ninja_underwater(); }
        let ninja_underwater_sun = ninja_underwater.then(|| self.river_scene_sun()).flatten();
        let view_proj = if jittered_camera {
            camera.view_projection_jittered(render_width, render_height, jitter)
        } else {
            camera.view_projection(render_width, render_height)
        };
        // +16: cache six homogeneous clip planes for the *late-latched* camera.
        // Unlike a multi-frame cache, this is correct for every subframe view
        // update. 0/3 retain the reference eight-corner Mat4 test unchanged.
        let cached_main_frustum = (self.igpu_ab_mode & 16 != 0)
            .then(|| ClipFrustum::from_view_proj(view_proj));
        let main_view_aabb_visible = |min: [f32; 3], max: [f32; 3]| {
            match cached_main_frustum.as_ref() {
                Some(planes) => planes.intersects_aabb(min, max),
                None => aabb_intersects_clip_frustum(min, max, view_proj),
            }
        };
        // Decide whether glass forces a sampleable scene using the *current*
        // camera's PVS, rather than a map-wide flag or last frame's PVS.
        // This follows the late-latched camera used by the world renderer.
        let world_glass_possible = self.world.as_ref().is_some_and(|world|
            world_glass_may_be_visible(world, self.pvs_mode, camera, view_proj,
                self.gpu_driven_enabled, cached_main_frustum.as_ref()));
        let dynamic_glass_possible = dynamic_models.iter().any(|surface|
            surface.alpha_mode == crate::renderer::DynamicModelAlphaMode::Glass);
        let glass_scene_possible = world_glass_possible || dynamic_glass_possible;
        // Mode 4 draws legacy shells into a UNORM view of the same SDR
        // swapchain image used through its sRGB view. Incompatible paths fall
        // back to the exact mode-0 transfer path.
        let requested_mode4 = self.dynamic_model_renderer.legacy_blend_mode == 4;
        let mut legacy_scene_alias = false;
        if requested_mode4 {
            static FORCE_SRGB_SURFACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            let force_srgb_surface = *FORCE_SRGB_SURFACE.get_or_init(||
                std::env::var_os("JKA_SURFACE_SRGB_DIRECT").is_some_and(|v| v == "1"));
            let compatible = !plan.use_post && !glass_scene_possible
                && self.msaa_samples == 1 && !self.smaa_enabled
                && self.hdr_output.is_none() && self.offscreen_output.is_none()
                && ((self.config.format.is_srgb() && self.surface_linear_present
                    && !force_srgb_surface) || self.config.format == wgpu::TextureFormat::Rgb565Unorm)
                && self.gameplay_scene_format() == self.config.format
                && self.dynamic_model_renderer.fx_sprite_surface_format == self.config.format
                && !menu_backdrop_active
                && self.crt_scope == ui::CrtScope::Off
                && self.studio_world_viewport.is_none()
                && !self.early_submit_frame(menu_backdrop_active)
                && !self.present_copy_frame(menu_backdrop_active);
            // Not the swapchain, but an 8-bit sRGB scene target that the
            // world already aliases as UNORM for its encoded stages (targets.rs
            // declares the view format on the scene and MSAA textures). Post
            // makes scene_output that target; MSAA aliases its MSAA texture.
            let scene_format = self.gameplay_scene_format();
            legacy_scene_alias = !compatible
                && (plan.use_post || self.msaa_samples > 1)
                && scene_format.is_srgb()
                && self.dynamic_model_renderer.fx_sprite_surface_format == scene_format
                && !glass_scene_possible && !self.smaa_enabled
                && self.hdr_output.is_none()
                && !menu_backdrop_active
                && self.studio_world_viewport.is_none();
            self.dynamic_model_renderer.legacy_blend_mode =
                if compatible || legacy_scene_alias { 4 } else { 0 };
        }
        self.dynamic_model_renderer.legacy_scene_alias = legacy_scene_alias;
        // Keep mode 0 as the unmodified, full-frame visual reference. When
        // requested mode 4 cannot use the SDR swapchain alias, only its
        // fallback may narrow the HDR/offscreen legacy transfers.
        let legacy_mode4_fallback = requested_mode4
            && self.dynamic_model_renderer.legacy_blend_mode == 0;
        // Modes 0/1 use encoded transfers and force a sampleable target;
        // mode 2 keeps that resolve, while modes 3/4 skip this legacy force.
        let legacy_models_possible = !matches!(self.dynamic_model_renderer.legacy_blend_mode, 3 | 4)
            && dynamic_models.iter().any(|surface|
            surface.fx_gpu_sprites.is_none() && crate::renderer::models::legacy_blend::eligible(surface.alpha_mode));
        // SMAA owns its scene target inside the vendored library; it does NOT
        // advertise the UNORM view needed by encoded world blending. Render
        // into our regular scene target and resolve through the existing post
        // path instead of creating an invalid alias of the SMAA texture.
        // Shitter/no-world paths skip every authored world batch (see the
        // batch loop's `continue`), so encoded world blending never runs and
        // must not force an offscreen scene + gamma copy (e.g. RGB565 swapchain).
        let legacy_world_possible = !collision_world_only && !competitive_no_world
            && (!self.scene_format().is_srgb()
            || !self.surface_unorm_alias_supported || self.smaa_enabled) && (self.world.as_ref().is_some_and(|world|
            !world.pipeline_variants[&world.active_pipeline_variant].encoded_world_pipelines.is_empty()));
        // A WGPU swapchain is not necessarily a texture-binding resource.
        // The native Blue Water copy samples color for atmospheric lighting,
        // aerial perspective, weather and water transmission. On surfaces that
        // cannot be bound as textures, use the existing sampleable scene target
        // and inexpensive gamma/presentation resolve, just like legacy glass.
        // Only do this when we would otherwise draw directly into that
        // non-bindable surface; MSAA, Studio, and offscreen color can be sampled.
        // Pure native clouds without world lighting use depth-only capture.
        let blue_water_color_reader = self.blue_water_sky.as_ref().is_some_and(|_| {
            self.blue_water_environment.world_lighting > 0.0
                || (self.clouds_enabled && self.cloud_shadows_enabled && !self.forward_cloud_shadows_active())
                || (native_sky_visible
                    && self.blue_water_environment.aerial_perspective)
                || self.blue_water_environment.weather_backend == 1
        });
        let blue_water_water_reader = render_ocean
            && self.ocean.as_ref().is_some_and(|ocean| ocean.backend() != 0
                && (self.ocean_settings.surface_pixels
                    || self.camera_water_surface > crate::renderer::NO_WATER_SURFACE
                    || ocean.original_caustic_receivers_active()));
        let blue_water_needs_sampleable_scene = self.msaa_samples == 1
            && self.offscreen_output.is_none()
            && !self.config.usage.contains(wgpu::TextureUsages::TEXTURE_BINDING)
            && (blue_water_color_reader || blue_water_water_reader);
        // WP14: do not stack Tidewater's marine atmosphere on map/native fog.
        let tw_map_fog = self.weather.fog.legacy_effective() || self.weather.fog.has_global_fog()
            || self.weather.fog.local_fog_count() != 0;
        let tw_native_aerial = matches!(self.sky_backend, 1 | 2)
            && self.blue_water_environment.aerial_perspective;
        // r_tidewaterPonlaiSea lays Ponlai's own haze over the sea (WaterMaterial `ponlaiSeaHaze`).
        let tw_ponlai_sea_haze = self.sky_backend == 2 && self.ocean_settings.tidewater.ponlai_sea;
        let tw_haze_allowed = !tw_map_fog && !tw_native_aerial && !ninja_fog_active && !tw_ponlai_sea_haze
            && self.thermal_vision == 0 && !collision_world_only;
        let tw_post_active = render_ocean && self.ocean_settings.backend == 4 && self.thermal_vision == 0
            && !collision_world_only && !competitive_no_world;
        let tw_need_post = self.ocean.as_mut().is_some_and(|ocean| ocean.prepare_tidewater_wp14(
            &mut self.pipeline_jobs, &self.device, tw_post_active, tw_haze_allowed, self.config.format));
        let forced_scene_copy = !plan.use_post && (tw_need_post || glass_scene_possible
            || legacy_models_possible || legacy_world_possible
            || blue_water_needs_sampleable_scene);
        if forced_scene_copy {
            // Reuse the existing lazy scene transfer path; neither add a
            // second Blue Water color copy nor allocate a texture each frame.
            plan.use_post = true;
            plan.gamma_only_post = true;
        }
        // The full post PSO compiles only for a consuming effect. The request is
        // queued by rebuild_frame_plan, but its worker result must also be
        // polled while the settings stay unchanged.
        if plan.use_post && !plan.gamma_only_post && !plan.rain_only_post
            && self.post_pipeline.is_none()
        {
            self.ensure_post_pipeline(true);
        }
        prepare_laps.lap("camera/glass/legacy-blend gates");
        self.refresh_water_boxes(camera.position);
        self.classify_camera_water(camera, render_width, render_height);
        prepare_laps.lap("water boxes");
        let mut optical_volumes = None;
        // Godot receiver caustics only exist within `caustic_max_distance_m` of
        // a water volume. Out of range the receiver target, its capture pass
        // and the surface's read of it are all dead weight: false there.
        let mut godot_receiver_live = false;
        if render_ocean
            && self
                .world
                .as_ref()
                .is_some_and(|w| !w.ocean_surfaces.is_empty())
        {
            let key = (
                render_width.max(1),
                render_height.max(1),
                self.msaa_samples,
                self.scene_format(),
            );
            if self.ocean_optics.key != key {
                self.ocean_optics = crate::ocean::optics::Resources::new(
                    &self.device,
                    &self.ocean_optics_layout,
                    &self.ocean_layout,
                    key,
                );
            }
            let optical = self.ocean_settings.optics;
            let fog = crate::ocean::optics::linear_color(optical.fog_color);
            let mut uniform = crate::ocean::optics::Uniform {
                inverse_view_projection: view_proj.inverse().to_cols_array_2d(),
                eye: camera.position.extend(1.0).to_array(),
                forward: camera.forward().extend(0.0).to_array(),
                fog: [fog[0], fog[1], fog[2], optical.absorption_distance()],
                params: [
                    optical.absorption_distance() * optical.depth_darkening,
                    optical.refraction,
                    self.ocean_settings.godot_capture_caustics_strength(),
                    0.0,
                ],
                minimum: [[0.0; 4]; 8],
                maximum: [[0.0; 4]; 8],
                sky_regions: [crate::ocean::optics::SkyFogRegion::default(); 8],
                sky_info: [0.0; 4],
                caustic_tuning: [1.0, 1.0, 0.0,
                    optical.caustic_max_distance_m * crate::ocean::OCEAN_UNITS_PER_METER],
                procedural_params: [0.0; 4],
                eye_wave: self.eye_wave_correction.map_or([0.0; 4], |c| [c, 1.0, 0.0, 0.0]),
            };
            // Hybrid alone can tune pattern frequency and focus while keeping
            // Godot (backend 0) and pure native Blue Water (backend 1) untouched.
            if self.ocean_settings.backend == 2 && self.ocean_settings.blue_water_caustics_mode == 3 {
                uniform.caustic_tuning = [
                    self.ocean_settings.hybrid_caustics_scale,
                    self.ocean_settings.hybrid_caustics_gain,
                    if self.ocean_settings.hybrid_caustics_fast { 1.0 } else { 0.0 },
                    optical.caustic_max_distance_m * crate::ocean::OCEAN_UNITS_PER_METER,
                ];
            }
            if self.ocean_settings.backend == 2 && self.ocean_settings.blue_water_caustics_mode == 4 {
                let chop = self.ocean_settings.blue_water_waves.choppiness.clamp(0.0, 4.0);
                uniform.procedural_params = [
                    frame_time,
                    self.ocean_settings.hybrid_procedural_scale * (1.0 + 0.10 * chop),
                    self.ocean_settings.hybrid_procedural_speed * (0.55 + 0.35 * chop),
                    1.0 + 0.15 * chop,
                ];
                uniform.caustic_tuning[1] = self.ocean_settings.hybrid_caustics_gain;
            }
            for (i, volume) in self.water_boxes.iter().enumerate() {
                let [x, y, z] = volume.minimum;
                uniform.minimum[i] = [
                    x,
                    y,
                    z,
                    if optical.masks { volume.mask_lane() } else { 0.0 },
                ];
                let [x, y, z] = volume.maximum;
                uniform.maximum[i] = [x, y, z, 0.0];
            }
            uniform.params[3] = self.water_boxes.len() as f32;
            // Submerged Hybrid mode 4 fogs by ray length up to the water top over
            // the eye (`ensure_submerged_fog_capture`); eye.w is otherwise unused.
            if self.camera_water_surface > crate::renderer::NO_WATER_SURFACE {
                uniform.eye[3] = self.camera_water_surface + self.eye_wave_offset;
                uniform.forward[3] = self.water_boxes.iter().filter(|volume| {
                    (volume.maximum[1] - self.camera_water_surface).abs() < 0.75
                        && volume.contains_displaced(camera.position.to_array(),
                            self.world.as_ref().unwrap().ocean_masks.as_ref(), self.eye_wave_offset)
                }).map(|volume| volume.minimum[1]).reduce(f32::min)
                    .unwrap_or(self.camera_water_surface);
            }
            godot_receiver_live = self.ocean_settings.backend != 0
                && matches!(self.ocean_settings.blue_water_caustics_mode, 3 | 4)
                && self.ocean_settings.godot_capture_caustics_strength() > 0.0
                && {
                    let limit = uniform.caustic_tuning[3];
                    // Receivers sit under the (animated) surface of a volume, so
                    // lift each box top by a generous crest bound. The 0.75 unit
                    // margin matches the shader's receiver margin.
                    let crest = (self.ocean_settings.blue_water_waves.height * 4.0 + 1.0)
                        * crate::ocean::OCEAN_UNITS_PER_METER;
                    limit <= 0.0 || self.water_boxes.iter().any(|volume| {
                        let eye = camera.position.to_array();
                        let mut squared = 0.0f32;
                        for axis in 0..3 {
                            let lo = volume.minimum[axis] - 0.75;
                            let hi = volume.maximum[axis] + 0.75 + if axis == 1 { crest } else { 0.0 };
                            let gap = (lo - eye[axis]).max(eye[axis] - hi).max(0.0);
                            squared += gap * gap;
                        }
                        squared < limit * limit
                    })
                };
            if self.ocean_sky_extend {
                if let Some(world) = self.world.as_ref() {
                    for (slot, region) in world.ocean_sky_regions.iter().enumerate().take(8) {
                        let (Some(region), Some(surface)) = (region.as_ref(), world.ocean_surfaces.get(slot)) else {
                            continue;
                        };
                        if !self.ocean_extension_active(slot) {
                            continue;
                        }
                        let [min_x, min_z, max_x, max_z] = region.bounds;
                        let mut corner_bits = 0u32;
                        for c in 0..4 {
                            let x = if c & 1 != 0 { max_x + 4.0 } else { min_x - 4.0 };
                            let z = if c & 2 != 0 { max_z + 4.0 } else { min_z - 4.0 };
                            if region.contains([x, z]) { corner_bits |= 1 << c; }
                        }
                        let next = uniform.sky_info[0] as usize;
                        if (surface.plane_height - self.camera_water_surface).abs() < 0.75
                            && region.contains([camera.position.x, camera.position.z]) {
                            uniform.forward[3] = world.ocean_bottoms[slot];
                        }
                        uniform.sky_regions[next] = crate::ocean::optics::SkyFogRegion {
                            bounds: region.bounds,
                            plane: [surface.plane_height, region.count as f32, corner_bits as f32, world.ocean_bottoms[slot]],
                            segments: region.segments,
                        };
                        uniform.sky_info[0] += 1.0;
                    }
                }
            }
            self.queue
                .write_buffer(&self.ocean_optics.uniform, 0, bytemuck::bytes_of(&uniform));
            // Compile Hybrid's wave-aware capture BEFORE world draw closures
            // borrow self.ocean_optics.bind_group for the rest of the frame.
            // This also avoids a mutable-vs-immutable borrow regression.
            if self.ocean_settings.backend == 2
                && self.ocean_settings.blue_water_underwater_mode == 4
                && self.ocean_settings.blue_water_adapter
                && self.ocean.as_ref().is_some_and(|gpu| gpu.backend() != 0)
            {
                self.ocean_optics.ensure_hybrid_wave_capture(&self.device, &self.ocean_layout);
            }
            if self.ocean_settings.uses_godot_fog_capture() {
                self.ocean_optics.ensure_submerged_fog_capture(&self.device, &self.ocean_layout);
            }
            if godot_receiver_live && self.ocean_settings.optics_receiver_only {
                self.ocean_optics.ensure_receiver_only_capture(&self.device, &self.ocean_layout);
            }
            optical_volumes = Some(uniform);
        }
        prepare_laps.lap("ocean optics/receivers");
        let cloud_view_proj = if self.clouds_enabled {
            camera.view_projection(render_width, render_height)
        } else {
            Mat4::IDENTITY
        };
        let cloud_inv_view_proj = if self.clouds_enabled {
            cloud_view_proj.inverse()
        } else {
            Mat4::IDENTITY
        };
        let cloud_prev_view_proj = if self.clouds_enabled && self.cloud_history_valid {
            self.previous_cloud_view_proj
        } else {
            cloud_view_proj
        };
        let motion_prev_view_proj =
            motion_reference_camera.view_projection(render_width, render_height);
        let motion_blur_scale =
            if self.motion_blur_strength > 0.001 && motion_camera_sample_age <= (1.0 / 60.0) {
                // A conventional 180-degree shutter at 60 Hz is ~1/120 s. Scale
                // camera-snapshot displacement to that exposure, then decay after
                // the last camera update so stopping the mouse doesn't leave a smear.
                let exposure = 1.0 / 120.0;
                let sample_dt = motion_camera_sample_dt.clamp(1.0 / 10_000.0, 0.05);
                let fade = (1.0 - motion_camera_sample_age / (1.0 / 60.0)).clamp(0.0, 1.0);
                (self.motion_blur_strength * exposure / sample_dt * fade).clamp(0.0, 32.0)
            } else {
                0.0
            };
        self.motion_blur_runtime_scale = motion_blur_scale;
        let inv_view_proj = if plan.use_post && !plan.gamma_only_post {
            view_proj.inverse()
        } else {
            Mat4::IDENTITY
        };
        let camera_pos_time = [
            camera.position.x,
            camera.position.y,
            camera.position.z,
            frame_time,
        ];
        let unjittered_view_proj = camera.view_projection(render_width, render_height);
        let crosshair_world = late_view_sample
            .map(|measurement| measurement.crosshair_world)
            .unwrap_or(dynamic_crosshair_world);
        // Reuse the existing water classification and wave sample, including
        // Tidewater's asynchronous eye query. No HUD-specific GPU readback.
        let depth_m = (depth_hud && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE)
            .then(|| (self.camera_water_surface + self.eye_wave_offset - camera.position.y)
                / crate::ocean::OCEAN_UNITS_PER_METER);
        self.rebuild_player_name_tail(unjittered_view_proj, crosshair_world, projection, depth_m);
        let previous_unjittered_view_proj = if self.camera_history_valid {
            self.previous_unjittered_view_proj
        } else {
            unjittered_view_proj
        };
        let uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos_time,
            clip_plane: [0.0; 4],
            render_flags: [
                0,
                frame_probe.bsp_shader_flags
                | (u32::from(self.static_bsp_ao_enabled)
                    | (u32::from(self.sky_fractal_override) << 1)
                    | (u32::from(self.motion_vectors_wanted() || self.rt_local_cache_wanted()) << 2)
                    | (u32::from(self.sky_perf_probe) << 8)
                    | self.ocean_sky_horizon_flag()
                    | self.overbright_sky_flag()),
                self.classic_world_render_flags(),
                if self.motion_vectors_wanted() {
                    self.taa_frame_index
                } else {
                    0
                },
            ],
            camera_forward: camera.forward().extend(0.0).to_array(),
            unjittered_view_proj: unjittered_view_proj.to_cols_array_2d(),
            previous_unjittered_view_proj: previous_unjittered_view_proj.to_cols_array_2d(),
            jump_shade: self.jump_shade.uniform(),
            foliage_wind: crate::foliage::wind_uniform(self.weather_wind, frame_time, self.foliage_wind_enabled),
        };
        prepare_laps.lap("camera matrices");
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
        // `misc_skyportal`: the same view re-anchored at the sky camera. Only the
        // translation differs from the main view, so shifting the (possibly
        // jittered) main matrix keeps TAA jitter and projection identical.
        prepare_laps.lap("camera uniform write");
        let sky_portal_view =
            self.world
                .as_ref()
                .filter(|_| !competitive_no_world && self.fast_sky == 0
                    && competitive_mask & probe::SKY_PORTAL == 0)
                .and_then(|world| world.sky_portal)
                .map(|portal| {
                    let position =
                        Vec3::from_array(portal.camera_position(camera.position.to_array()));
                    let shift = Mat4::from_translation(camera.position - position);
                    let portal_view_proj = view_proj * shift;
                    let portal_unjittered = (unjittered_view_proj * shift).to_cols_array_2d();
                    let portal_uniform = CameraUniform {
                        view_proj: portal_view_proj.to_cols_array_2d(),
                        camera_pos_time: [position.x, position.y, position.z, frame_time],
                        previous_unjittered_view_proj: portal_unjittered,
                        unjittered_view_proj: portal_unjittered,
                        jump_shade: [0.0; 4],
                        foliage_wind: uniform.foliage_wind,
                        ..uniform
                    };
                    self.queue.write_buffer(
                        &self.sky_portal_camera_buffer,
                        0,
                        bytemuck::bytes_of(&portal_uniform),
                    );
                    (position, portal_view_proj)
                });
        // r_cloudPortalDepth: let the cloud passes treat sky-portal geometry as
        // solid. 1 redraws the portal batches depth-only; 2 has the portal pass
        // itself write the shared texture, which needs it single-sampled (the
        // depth is sampled afterwards), so MSAA falls back to the redraw.
        // A portal with no scale (no misc_skyportal_orient) keeps its camera
        // fixed, i.e. it is infinitely far: its geometry has no distance to
        // convert, so it simply hides the clouds (inverse_scale -1 = mask).
        let portal_scale = self
            .world
            .as_ref()
            .filter(|_| sky_portal_view.is_some())
            .and_then(|world| world.sky_portal)
            .map_or(0.0, |portal| portal.scale);
        let portal_depth_mode = if self.clouds_enabled
            && sky_portal_view.is_some()
        {
            match self.cloud_portal_depth {
                0 => 0,
                2 if self.msaa_samples <= 1 => 2,
                _ => 1,
            }
        } else {
            0
        };
        let portal_depth_rebuilt = self.portal_depth.ensure(
            &self.device,
            (render_width, render_height),
            portal_depth_mode != 0,
        );
        if portal_depth_rebuilt {
            self.rebuild_color_lut_bind_groups();
        }
        self.portal_depth.inverse_scale = match portal_depth_mode {
            0 => 0.0,
            _ if portal_scale > 1.0e-4 => 1.0 / portal_scale,
            _ => -1.0,
        };
        // The sky flares bind whichever depth the portal pass wrote; rebind when
        // that choice (or the texture) changes.
        let portal_pass_uses_target = portal_depth_mode == 2;
        if portal_depth_rebuilt || self.portal_depth.pass_uses_target != portal_pass_uses_target {
            self.portal_depth.pass_uses_target = portal_pass_uses_target;
            self.world_flares_sky.invalidate_depth_binding();
        }
        prepare_laps.lap("sky portal depth");
        self.ensure_wireframe_pipelines();
        self.ensure_shader_complexity_target();
        self.ensure_shader_complexity_pipelines();
        prepare_laps.lap("wireframe/complexity pipelines");
        self.update_sun_ray_preview(camera, player_position);
        self.prepare_rt_local_rate(view_proj, camera.position);
        self.prepare_rt_receiver_flags();
        prepare_laps.lap("sun ray + RT prep");
        if self.blue_water_environment.weather_backend == 1 || native_sky_visible
            || (self.ocean_enabled && self.ocean_settings.backend != 0) {
            self.ensure_weather_occlusion();
        }
        if let Some(ocean) = self.ocean.as_mut() {
            ocean.set_sky_admission(self.weather.rain.sky_admission());
        }
        if self.weather.rain.enabled {
            self.prepare_rain_frame(camera, frame_time);
        }
        if self.weather.snow.enabled {
            self.prepare_snow_frame(camera, frame_time);
        }
        if self.weather.atmosphere.active() {
            self.weather
                .atmosphere
                .ensure_pipeline(&mut self.pipeline_jobs, &self.device);
            self.weather
                .atmosphere
                .prepare_frame(&self.queue, frame_time, self.weather_wind);
        }
        if self.weather.wind_visuals.active() {
            self.prepare_wind_visuals_frame(frame_time);
        }
        if update_weather_surface {
            self.update_weather_surface_uniform();
        }
        prepare_laps.lap("weather/ocean/atmosphere update");
        let previous_view_proj =
            if !plan.gamma_only_post && plan.use_post && self.camera_history_valid {
                self.previous_view_proj
            } else {
                view_proj
            };
        // r_postSpecialize: the POST_FEATURES mask of this frame's uniform.
        prepare_laps.lap("previous view proj");
        let mut post_feature_mask = None;
        if plan.use_post && !plan.gamma_only_post {
            let mask = self.write_post_uniform(
                view_proj,
                inv_view_proj,
                cloud_inv_view_proj,
                cloud_prev_view_proj,
                previous_view_proj,
                motion_prev_view_proj,
                motion_blur_scale,
                camera_pos_time,
                self.temporal_resolve_active() && self.history_valid
                    && (!self.rt_taa_active() || camera.position.distance(self.previous_camera_position) <= 96.0),
                dof_frame_active,
            );
            post_feature_mask = self.ensure_post_specialized(mask).then_some(mask);
        } else if plan.use_post {
            self.write_gamma_ponlai_grade();
        }
        if self.ssao_enabled {
            self.write_ssao_temporal_uniform(view_proj, inv_view_proj, camera_pos_time);
        }
        if self.ssr_enabled {
            self.write_ssr_temporal_uniform(view_proj, inv_view_proj, camera_pos_time);
        }

        prepare_laps.lap("post features/SSAO/SSR");
        let prep_shadow_started = Instant::now();
        let prep_camera_ms = prep_shadow_started
            .duration_since(frame_started)
            .as_secs_f64()
            * 1000.0;
        let moving_csm = self.cascaded_shadow_mode == DynamicShadowsMode::CascadedShadowMapsEntities;
        let entity_shadow_frame = (self.cascaded_shadow_mode == DynamicShadowsMode::EntityMap
            && competitive_mask & probe::SHADOW_PASSES == 0)
            .then(|| self.prepare_entity_shadow(camera, player_position, frame_delta));
        let mut capsule_current_csm = None;
        let shadow_matrices = if competitive_mask & probe::SHADOW_PASSES != 0 {
            None
        } else if entity_shadow_frame.is_some() {
            // No cascades: the map is entity-only, so froxel fog and the BSP/grass
            // caster loop below correctly see "no cascade matrices". The receiver
            // uniform is written after dynamic models are prepared, because
            // whether anything casts decides if receivers sample the map at all.
            None
        } else if self.cascaded_shadows_enabled {
            let shadow_direction = self.shadow_celestial_direction();
            let shadow_direction_key = shadow_direction.to_array();
            let (mut matrices, splits, mut texel_sizes) = bevy_cascade_shadow_matrices(
                camera,
                render_width,
                render_height,
                shadow_direction,
                self.shadow_resources.size,
            );
            // Static CSM baking: capture enlarged projections once, then keep
            // the exact cached light matrix while the new camera frustum fits.
            // It must never be rewritten to the new camera matrix without also
            // rebuilding the depth texture, or stationary shadows will slide.
            let world_key = self.world.as_ref().map(|world| world.remap_asset_hash).unwrap_or(0);
            if !moving_csm { for cascade in 0..SHADOW_CASCADES {
                let retained = self.shadow_resources.static_cascades[cascade].filter(|cached| {
                    cached.map_id == world_key
                        && cached.sun_direction == shadow_direction_key
                        && cached.visibility == self.sun_visibility
                        && cached.draw_inline_models == self.draw_inline_models
                        && cached.draw_bsp_model_surfaces == self.draw_bsp_model_surfaces
                        && cached.tinted_glass == self.tinted_glass_enabled
                        && static_shadow_covers_camera(cached.matrix, camera,
                            render_width, render_height, cascade)
                });
                if let Some(cached) = retained {
                    matrices[cascade] = cached.matrix;
                    texel_sizes[cascade] = cached.texel_size;
                } else {
                    matrices[cascade] = padded_static_shadow_matrix(matrices[cascade]);
                    texel_sizes[cascade] /= 0.80;
                    self.shadow_resources.next_generation =
                        self.shadow_resources.next_generation.wrapping_add(1).max(1);
                    self.shadow_resources.static_cascades[cascade] = Some(CachedStaticCascade {
                        matrix: matrices[cascade],
                        texel_size: texel_sizes[cascade],
                        map_id: world_key,
                        sun_direction: shadow_direction_key,
                        visibility: self.sun_visibility,
                        draw_inline_models: self.draw_inline_models,
                        draw_bsp_model_surfaces: self.draw_bsp_model_surfaces,
                        tinted_glass: self.tinted_glass_enabled,
                        generation: self.shadow_resources.next_generation,
                    });
                }
            }
            }
            if self.sun_override && !moving_csm && self.capsule_shadow_mode & 1 != 0 {
                capsule_current_csm = Some(crate::renderer::lighting::capsule_shadows::CapsuleSunCascades {
                    matrices, texel_sizes, splits, forward: camera.forward(),
                    toward: -shadow_direction.normalize_or_zero(),
                    sky_admission: self.sun_visibility != SunVisibilityMode::Legacy,
                });
            }
            self.write_shadow_uniforms(
                &matrices,
                &splits,
                &texel_sizes,
                true,
                camera.forward(),
                camera_pos_time,
                true,
            );
            Some(matrices)
        } else {
            None
        };
        prepare_laps.lap("shadow matrices");
        // The Ninja flame smoke and lava steam volumes' lighting caches read the same uniform.
        if self.weather_froxels_needed() || self.ninja_snow_volume.needs_lighting() || ninja_fire_volume_active || ninja_lava_steam_active {
            self.write_froxel_uniform(inv_view_proj, camera_pos_time, shadow_matrices.as_ref());
        }

        prepare_laps.lap("weather froxels");
        let prep_world_started = Instant::now();
        let mut prep_shadow_ms = prep_world_started
            .duration_since(prep_shadow_started)
            .as_secs_f64()
            * 1000.0;
        // One relaxed check per frame; the disabled path does no per-call work.
        let capture_api_calls = crate::renderer::diagnostics::perf_capture::enabled();
        let mut info = FrameInfo {
            world_path: "unified",
            prep_camera_ms,
            effective_post: plan.use_post,
            scene_copy_forced: forced_scene_copy,
            world_glass_pvs: world_glass_possible,
            dynamic_glass: dynamic_glass_possible,
            legacy_blend_scene_copy: legacy_models_possible,
            ..FrameInfo::default()
        };
        info.perf_prepare_early_checks_ms = perf_early_checks_ms;
        info.perf_effective_post = plan.use_post;
        info.perf_forced_post = forced_scene_copy;
        info.perf_forced_post_glass = forced_scene_copy && glass_scene_possible;
        info.perf_forced_post_legacy = forced_scene_copy && legacy_models_possible;
        info.world_shader_programs.requested = self.fragment_shader_mode;
        info.world_shader_programs.active = active_world_variant.map_or(0, crate::renderer::world::programs::active_mode);
        info.world_shader_programs.pending = self.world_variant_pending.is_some();
        if let Some(world) = self.world.as_ref() {
            if let Some(pipelines) = world.pipeline_variants.get(&world.active_pipeline_variant) {
                info.world_pipeline_counts = (
                    pipelines.pipelines.len() as u32,
                    pipelines.specialized_pipelines.len() as u32,
                );
            }
        }
        info.ocean.topology_ms=ocean_topology_ms;
        info.late_latch = late_view_sample;
        info.gpu_ms = self.gpu_profiler.latest_frame_ms();
        if self.cull_debug_mode != CullDebugMode::Off {
            info.cull_visible = self.cull_diagnostics_readback.latest[0];
            info.cull_frustum_rejected = self.cull_diagnostics_readback.latest[1];
            info.cull_hiz_rejected = self.cull_diagnostics_readback.latest[2];
        }
        prepare_laps.lap("frame info setup");
        let mut active_selection_changed = false;
        let mut prepared_grass = None;
        let mut prepared_surface_sprite_effects = None;
        let snow_deform_center = self.surface_deformation.field_center();
        let ninja_snow = self.surface_deformation.mode().ninja_profile() == Some(jka_ninja::SnowProfile::Minimal);
        // Mode 10 skips CPU PVS, patch/model LOD, cull-indirect uploads and
        // grass/sprite preparation, not just raster draws. All world draw
        // sites are suppressed independently below; switching back repairs
        // stale visibility on the first normal frame.
        // Flat BSP rendering needs the normal PVS, inline-model visibility,
        // map patch LOD and AUTO-4 index selection prepared below.
        if !frame_probe.skip_world_prepare {
        if let Some(world) = &mut self.world {
            // Shell fragments are discarded unless footprints are in 3D mode, so
            // outside it there is nothing to build, hold or draw.
            if self.surface_deformation.shell_enabled() {
                world.snow_shell.stream(&self.device, snow_deform_center);
            } else {
                world.snow_shell.release();
            }
            // Map-local slope classification is built only for textured ShitteR.
            // Do this before patch and AUTO4 cache updates so any newly written
            // mutable index ranges are classified when installed, not per frame.
            if collision_world_only
                && !world.shitter_prepared && world.shitter_slope_cache.is_none()
            {
                world.shitter_slope_cache = Some(
                    crate::renderer::collision_world::ShitterSlopeCache::for_world(world),
                );
                crate::renderer::collision_world::cache_active_shitter_lod(world);
            }
            if competitive_mask & probe::PVS == 0 { update_visibility(world, camera); }
            let auto4_area_mask = effective_area_mask(world, self.pvs_mode, area_mask).copied();
            if competitive_mask & probe::AUTO4 == 0 { refresh_auto4_lazy_collapse(
                &self.queue,
                world,
                self.pvs_mode,
                auto4_area_mask,
                self.cull_debug_mode != CullDebugMode::Off,
            ); }
            if competitive_mask & probe::INLINE_PVS == 0 {
                crate::renderer::visibility::pvs::refresh_inline_pvs(world, self.pvs_mode, area_mask);
            }
            if competitive_mask & probe::PATCH_LOD == 0 {
            info.patch_lod = crate::renderer::world::patch_lod::update(
                &self.queue, world, camera, self.pvs_mode, area_mask, camera.view_projection(render_width,render_height),
                self.patch_curve_error, self.patch_no_curves, self.dynamic_lights_mode == DynamicLightsMode::Legacy,
            );
            }
            // Compiled model LOD only changes primary raster index selections;
            // static original indices remain available to every other consumer.
            if competitive_mask & probe::BSP_MODEL_LOD == 0 { crate::renderer::world::bsp_model_lod::update(
                &self.queue, world, camera, render_width, render_height,
                self.bsp_model_lod_scale, self.bsp_model_lod_bias, self.bsp_model_lod_debug,
                self.bsp_model_lod_enabled,
            ); }
            // Streamed HMM relief (r_hmm != 0): after AUTO 4 picked its plan,
            // before dlight lists and culling read the draw ranges.
            crate::renderer::world::hmm::update(&self.queue, world, camera.position, self.hmm_fade);
            if world.active_pipeline_variant.legacy_dlights
                && competitive_mask & probe::LEGACY_DLIGHT_LISTS == 0 {
                crate::renderer::lighting::legacy_dlight_lists::prepare_legacy_dlight_draws(
                    &self.device, &self.queue, world, self.pvs_mode, view_proj,
                );
            }
            let active = active_batch_selection(world, self.pvs_mode);
            let effective_area_mask = effective_area_mask(world, self.pvs_mode, area_mask);
            if self.cull_debug_mode != CullDebugMode::Off {
                info.cull_pvs_rejected =
                    u32::try_from(active.candidate_count.saturating_sub(active.indices.len())
                        .saturating_sub(world.inline_pvs.area_rejected_count))
                        .unwrap_or(u32::MAX);
                info.cull_area_rejected = u32::try_from(
                    active
                        .indices
                        .iter()
                        .filter(|&&batch_index| {
                            !batch_area_visible(&active.batches[batch_index], effective_area_mask)
                        })
                        .count().saturating_add(world.inline_pvs.area_rejected_count),
                )
                .unwrap_or(u32::MAX);
            }
            if (self.gpu_driven_enabled || self.cull_debug_mode != CullDebugMode::Off)
                && competitive_mask & probe::ACTIVE_CULL_UPLOAD == 0 {
                active_selection_changed = update_active_cull_indices(
                    &self.queue,
                    world,
                    self.pvs_mode,
                    area_mask,
                    self.cull_debug_mode != CullDebugMode::Off,
                );
            }
            if collision_world_only && !competitive_no_world {
                // Lazy and strictly ShitteR-only. Switching back to ordinary
                // rendering never computes another triangle classification.
                // This list is drawn as ONE native indexed multi-draw. Its
                // ranges are the original world.index_buffer offsets, and it
                // inherits exactly the normal cluster/AUTO PVS and areaportals.
                // Build it only in Shitter; normal presets have zero work here.
                // Reuse the existing CPU compaction scratch allocation: Shitter
                // never executes the normal material-group compaction below.
                // No heap allocation is needed on steady-state frames.
                let mut draws = std::mem::take(&mut self.cpu_compact_indirect_scratch);
                draws.clear();
                let mut gray_draws = std::mem::take(&mut self.shitter_gray_draw_scratch);
                gray_draws.clear();
                let precomputed = world.shitter_precomputed_active;
                let mut inline_draws = std::mem::take(&mut self.shitter_inline_draw_scratch);
                inline_draws.iter_mut().for_each(Vec::clear);
                {
                    let active = active_batch_selection(world, self.pvs_mode);
                    let mask = effective_area_mask;
                    for &batch_index in active.indices {
                        let batch = &active.batches[batch_index];
                        if !batch.source.competitive_primary_stage
                            || batch.patch_suppressed
                            || batch.indexed_range.is_empty()
                            || batch.source.pipeline.class == DrawClass::Sky
                            || (batch.source.force_sight_only && !force_sight_on)
                            || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug)
                            || (!self.draw_inline_models && batch.is_inline_entity)
                            || hidden_inline_batch(batch, &world.inline_models)
                            || !batch_area_visible(batch, mask)
                            || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                            || batch.river_replaced || ocean_suppresses_batch(ocean_owners, batch)
                        {
                            continue;
                        }
                        if world.shitter_prepared {
                            // Map prep already grouped every face under the gray
                            // or orange stand-in: one range per AUTO recipe.
                            let first = batch.indexed_range.start;
                            let count = batch.indexed_range.end - first;
                            let gray = batch.source.shitter_grid == 2;
                            let target = if precomputed && batch.is_inline_entity {
                                &mut inline_draws[gray as usize]
                            } else if gray { &mut gray_draws } else { &mut draws };
                            crate::renderer::collision_world::push_shitter_draw(target, first, count);
                        } else {
                            world.shitter_slope_cache.as_ref().expect("ShitteR classification built")
                                .append_draws(batch.indexed_range.start,
                                    batch.indexed_range.end - batch.indexed_range.start,
                                    &mut draws, &mut gray_draws);
                        }
                    }
                }
                crate::renderer::collision_world::update_native_grid_draw(
                    &self.device, &self.queue, &mut world.native_grid_draw, &draws,
                );
                crate::renderer::collision_world::update_native_grid_draw(
                    &self.device, &self.queue, &mut world.native_grid_draw_gray, &gray_draws,
                );
                self.cpu_compact_indirect_scratch = draws;
                self.shitter_gray_draw_scratch = gray_draws;
                if precomputed {
                    for (cached, draws) in world.shitter_inline_draw.iter_mut().zip(&inline_draws) {
                        crate::renderer::collision_world::update_native_grid_draw(
                            &self.device, &self.queue, cached, draws);
                    }
                }
                self.shitter_inline_draw_scratch = inline_draws;
            }
            if self.grass_enabled && !frame_probe.skip_legacy_world_effects
                && competitive_mask & probe::GRASS == 0 {
                let pvs_cluster = world.last_cluster.flatten();
                if let Some(grass) = world.grass.as_ref() {
                    self.grass_renderer.ensure_ninja_material(
                        &self.device,
                        &self.camera_layout,
                        &self.shadow_receiver_layout,
                        &self.shadow_caster_layout,
                        |images| crate::renderer::textures::load_ninja_grass_views(
                            &self.device, &self.queue, &self.base, self.detail_texture_game.as_deref(), images,
                        ),
                    );
                    prepared_grass = Some(self.grass_renderer.prepare_draw(
                        &mut self.pipeline_jobs,
                        &self.device,
                        &self.queue,
                        grass,
                        self.weather_server_time_ms,
                        camera.position,
                        player_position,
                        view_proj,
                        pvs_cluster,
                        frame_time,
                        self.grass_precompute_enabled,
                        self.grass_mid_lod_enabled,
                        self.grass_front_to_back_enabled,
                        true, // The grass caster is used by the reverse-Z CSM pass.
                    ));
                }
            }
            if !frame_probe.skip_legacy_world_effects
                && competitive_mask & probe::SURFACE_SPRITES == 0 && !world.surface_sprite_effects.is_empty() {
                let pvs_cluster = if matches!(self.pvs_mode, PvsMode::Off) {
                    None
                } else {
                    world.last_cluster.flatten()
                };
                prepared_surface_sprite_effects =
                    Some(self.surface_sprite_effect_renderer.prepare_draw(
                        &mut self.pipeline_jobs,
                        &self.device,
                        &self.queue,
                        &world.surface_sprite_effects,
                        world.surface_sprite_resident.as_ref(),
                        camera,
                        view_proj,
                        pvs_cluster,
                        frame_time * 1000.0,
                        self.grass_enabled && world.grass.is_some(),
                        self.weather_wind,
                    ));
                info.surface_sprites = prepared_surface_sprite_effects
                    .as_ref().map(|prepared| prepared.stats).unwrap_or_default();
            }
        }
        } // End optional world preparation.
        if active_selection_changed {
            self.update_gpu_cull_settings();
        }
        prepare_laps.lap("world prepare (PVS/cull/grass)");
        let prep_reflection_started = Instant::now();
        info.prep_world_ms = prep_reflection_started
            .duration_since(prep_world_started)
            .as_secs_f64()
            * 1000.0;

        let planar_views = if self.planar_reflection.active && !competitive_no_world
            && competitive_mask & probe::PLANAR_REFLECTIONS == 0 {
            self.world
                .as_ref()
                .map_or([None; PLANAR_REFLECTION_SLOTS], |world| {
                    select_planar_reflection_views(
                        world,
                        camera,
                        view_proj,
                        self.pvs_mode,
                        area_mask,
                        self.planar_reflection_mode,
                        self.reflection_quality,
                        render_ocean,
                        (self.ocean_settings.backend == 3).then(|| self.lake_planar_enabled()),
                        &self.planar_slot_history,
                        frame_time,
                    )
                })
        } else {
            [None; PLANAR_REFLECTION_SLOTS]
        };
        for (slot, planar) in planar_views.iter().enumerate() {
            if self.planar_slot_history[slot] != planar.map(|view| view.plane) {
                self.world_flares_planar[slot].invalidate_history();
            }
        }
        self.planar_slot_history = planar_views.map(|view| view.map(|view| view.plane));

        if self.planar_reflection_debug_mode != PlanarReflectionDebugMode::Off {
            let selected: Vec<usize> = planar_views
                .iter()
                .flatten()
                .map(|view| view.coarse_batch_index)
                .collect();
            if self.last_planar_debug_selection.as_ref() != Some(&selected) {
                if selected.is_empty() {
                    println!("[PLANAR DEBUG] no eligible visible reflector selected");
                } else if let Some(world) = self.world.as_ref() {
                    println!(
                        "[PLANAR DEBUG] mode={} active slots={}",
                        self.planar_reflection_debug_mode.label(),
                        selected.len()
                    );
                    for (slot, view) in planar_views.iter().enumerate() {
                        let Some(view) = view else { continue };
                        let reflector = world.planar_reflectors.iter().find(|reflector| {
                            reflector.coarse_batch_index == view.coarse_batch_index
                        });
                        let source = world.coarse_batches.get(view.coarse_batch_index);
                        if let Some(reflector) = reflector {
                            println!(
                                "[PLANAR DEBUG] slot={} selected {:?} view={} batch={} plane=[{:.4}, {:.4}, {:.4}, {:.2}] area={:.1} cluster={:?} tcGen={:?} authored={} env_candidate={} texture={:?} bounds=[{:.1},{:.1},{:.1}]..[{:.1},{:.1},{:.1}]",
                                slot,
                                view.kind,
                                if view.camera_portal { "CAMERA PORTAL" } else { "MIRROR/PLANAR" },
                                view.coarse_batch_index,
                                view.plane[0],
                                view.plane[1],
                                view.plane[2],
                                view.plane[3],
                                reflector.area,
                                view.cluster,
                                source.map(|batch| batch.source.tc_gen),
                                source.is_some_and(|batch| batch.source.planar_reflection),
                                source.is_some_and(|batch| batch.source.planar_environment_candidate),
                                source.and_then(|batch| batch.source.texture),
                                reflector.bounds_min[0],
                                reflector.bounds_min[1],
                                reflector.bounds_min[2],
                                reflector.bounds_max[0],
                                reflector.bounds_max[1],
                                reflector.bounds_max[2],
                            );
                        }
                    }
                }
                self.last_planar_debug_selection = Some(selected);
            }
        } else {
            self.last_planar_debug_selection = None;
        }

        if self.planar_reflection.active {
            let mut planes = [[0.0; 4]; PLANAR_REFLECTION_SLOTS];
            let mut active_count = 0usize;
            for (slot, view) in planar_views.iter().enumerate() {
                if let Some(view) = view {
                    planes[slot] = view.plane;
                    active_count += 1;
                }
            }
            let settings = PlanarReflectionUniform {
                planes,
                // Portal fragments use their main-frame pixel coordinates to
                // address the downscaled reflection texture array.
                viewport: [
                    render_width.max(1) as f32,
                    render_height.max(1) as f32,
                    active_count as f32,
                    if self.planar_reflection_mode == PlanarReflectionMode::Environment {
                        1.0
                    } else {
                        0.0
                    },
                ],
                debug: [
                    self.planar_reflection_debug_mode.shader_value(),
                    if self.reflection_debug_enabled {
                        1.0
                    } else {
                        0.0
                    },
                    self.reflection_quality.shader_value() as f32,
                    0.0,
                ],
            };
            self.queue.write_buffer(
                &self.planar_reflection.uniform_buffer,
                0,
                bytemuck::bytes_of(&settings),
            );
            for (slot, view) in planar_views.iter().enumerate() {
                let Some(view) = view else { continue };
                let reflected_camera = CameraUniform {
                    view_proj: view.view_proj.to_cols_array_2d(),
                    camera_pos_time: [
                        view.camera_position.x,
                        view.camera_position.y,
                        view.camera_position.z,
                        camera_pos_time[3],
                    ],
                    clip_plane: view.clip_plane,
                    render_flags: [
                        1,
                        (u32::from(self.static_bsp_ao_enabled) | (u32::from(self.sky_fractal_override) << 1)
                            | (u32::from(self.sky_perf_probe) << 8)
                            | self.ocean_sky_horizon_flag()
                            | self.overbright_sky_flag()),
                        self.classic_world_render_flags(),
                        0,
                    ],
                    camera_forward: view.camera_forward.extend(0.0).to_array(),
                    unjittered_view_proj: view.view_proj.to_cols_array_2d(),
                    previous_unjittered_view_proj: view.view_proj.to_cols_array_2d(),
                    jump_shade: [0.0; 4],
                    foliage_wind: uniform.foliage_wind,
                };
                self.queue.write_buffer(
                    &self.planar_camera_buffers[slot],
                    0,
                    bytemuck::bytes_of(&reflected_camera),
                );
            }
        } else if self.reflection_debug_enabled {
            let settings = PlanarReflectionUniform {
                planes: [[0.0; 4]; PLANAR_REFLECTION_SLOTS],
                viewport: [
                    render_width.max(1) as f32,
                    render_height.max(1) as f32,
                    0.0,
                    0.0,
                ],
                debug: [
                    self.planar_reflection_debug_mode.shader_value(),
                    1.0,
                    self.reflection_quality.shader_value() as f32,
                    0.0,
                ],
            };
            self.queue.write_buffer(
                &self.planar_reflection.uniform_buffer,
                0,
                bytemuck::bytes_of(&settings),
            );
        }

        prepare_laps.lap("planar reflections");
        let prep_local_shadow_started = Instant::now();
        info.prep_reflection_ms = prep_local_shadow_started
            .duration_since(prep_reflection_started)
            .as_secs_f64()
            * 1000.0;
        if competitive_mask & probe::SHADOW_PASSES == 0 {
            self.update_local_shadow_selection(camera, player_position);
            self.ensure_local_shadow_cache();
        }
        // Static lights are PVS-culled against the camera cluster.
        if self.world.as_ref().is_some_and(|world| world.light_pvs_cluster.get() != world.last_cluster) {
            self.upload_light_buffer();
        }
        prep_shadow_ms += prep_local_shadow_started.elapsed().as_secs_f64() * 1000.0;
        info.prep_shadow_ms = prep_shadow_ms;

        // Prepare dynamic geometry before command encoding. With RT Shadows enabled,
        // Ghoul2 is compute-skinned once into the shared raster/BLAS buffer; the
        // ordinary RT-off vertex-shader skinning path remains unchanged.
        prepare_laps.lap("local shadows + fixture lighting");
        let dynamic_prepare_started = Instant::now();
        self.ensure_rt_model_receivers();
        self.dynamic_model_renderer.install_celestial_shadows(&self.device,
            &self.shadow_resources._array_view, &self.shadow_resources.bevy_sampler,
            &self.shadow_resources.receiver_buffer);
        self.sync_entity_lightgrid_relight();
        self.dynamic_model_renderer.entity_sun_relight = self.entity_sun_relight();
        self.sync_entity_cloud_shadow_sun();
        self.sync_forward_cloud_binding();
        self.sync_water_caustics();
        let model_sky_enabled = self.sun_override && self.relight_environment().is_some()
            && self.sky_world_lighting_strength > 0.0;
        self.dynamic_model_renderer.retire_sky_world(&self.queue, model_sky_enabled);
        self.sync_vanilla_model_sky();
        let ray_traced_shadows = self.hardware_rt_active();
        // Mirrors the draw_phase calls below: the RT receivers (which add these
        // lights per pixel) are bound only in the ocean-split branch.
        let rt_model_receivers = optical_volumes.is_some()
            && ray_traced_shadows
            && self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware
            && self
                .ray_traced_shadows
                .as_ref()
                .is_some_and(|rt| rt.model_receivers.is_some());
        self.sync_entity_dlights(rt_model_receivers);
        let local_occlusion_visible = self.world.is_some()
            && !self.asset_preview_mode
            && !collision_world_only
            && !competitive_no_world
            && !frame_probe.skip_dynamic_models;
        // Prepare skeletal light lists before model uploads so the existing
        // contact-mark projector can use the same choices. The actual GPU
        // authored-sun map is bound after its normal cached encode below.
        let capsule_mapped_sun = self.world.as_ref()
            .filter(|w| self.baked_sun_shadow_map && !w.source_map)
            .and_then(|w| w.sun_bake.baked_direction())
            .map(|sun| -Vec3::from_array(sun.direction).normalize_or_zero());
        let capsule_started = Instant::now();
        // A rejected Slang map pipeline leaves characters to the ordinary
        // entity shadow casters (no exclusion list) rather than no shadow.
        let prepare_capsules = local_occlusion_visible && self.capsule_shadow_mode != 0
            && self.capsule_shadows.maps_usable()
            && competitive_mask & probe::SHADOW_PASSES == 0;
        let capsule_frame = if prepare_capsules {
            let relight = self.entity_sun_relight();
            let sun = if self.sun_override {
                let key = self.relit_celestial();
                (key.intensity > 0.0).then(|| -Vec3::from_array(key.direction))
            } else {
                self.world.as_ref().and_then(|world| world.sun)
                    .map(|key| -Vec3::from_array(key.direction))
            };
            let transient_count = if self.runtime_transient_lights_enabled() {
                self.transient_lights.len().min(self.dynamic_model_renderer.entity_dlights.len()).min(crate::renderer::MAX_ENTITY_DLIGHTS)
            } else { 0 };
            let lamp_sources = if self.cascaded_shadow_mode.character_maps() { self.baked_local_sources } else { 0 };
            self.capsule_shadows.prepare(
                dynamic_models, self.world.as_ref(), relight, self.sun_override, sun,
                &self.dynamic_model_renderer.entity_dlights, transient_count, lamp_sources,
                capsule_mapped_sun, self.capsule_shadow_max_lights,
                self.capsule_shadow_mode, self.capsule_shadow_direct_strength,
                crate::renderer::lighting::capsule_shadows::MapConfig {
                    tile: self.character_shadow_map_size,
                    max_tiles: usize::from(self.character_shadow_max_tiles),
                    softness: self.character_shadow_softness,
                    quality: self.character_shadow_blur_quality,
                },
                camera.position, view_proj, render_width, render_height,
            )
        } else {
            None
        };
        let capsule_prepare_ms = capsule_started.elapsed().as_secs_f64() * 1000.0;
        let blob_started = Instant::now();
        self.build_blob_shadow_marks(dynamic_models, capsule_frame.as_ref());
        let blob_marks_ms = blob_started.elapsed().as_secs_f64() * 1000.0;
        let entity_light_grid = self
            .world
            .as_ref()
            .and_then(|world| world.entity_light_grid.as_ref());
        let split_dynamic_wireframe = self.wireframe_requires_dynamic_class_split();
        prepare_laps.lap("model receivers/lights/lightgrid");
        self.dynamic_model_renderer.prepare(
            &mut self.baked_brightness,
            &mut self.pipeline_jobs,
            &self.device,
            &self.queue,
            dynamic_models,
            camera.position,
            entity_light_grid,
            self.world.as_ref().map(|world| &world.reflection_probes),
            split_dynamic_wireframe,
            rt_scene_active,
            ray_traced_shadows && self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware,
            self.glow_mode.authored(),
        );
        self.dynamic_model_renderer.prepare_static_impostors(&mut self.pipeline_jobs, &self.device, &self.queue,
            self.baked_brightness.upload_gamma(), entity_light_grid, render_height);
        self.dynamic_model_renderer.perf_prepare.capsule_prepare_ms = capsule_prepare_ms;
        self.dynamic_model_renderer.perf_prepare.blob_marks_ms = blob_marks_ms;
        self.dynamic_model_renderer.perf_prepare.capsule = if prepare_capsules {
            self.capsule_shadows.stats
        } else { Default::default() };
        if self.planar_reflection.active {
            let planar_format = crate::renderer::reflections::planar::PLANAR_COLOR_FORMAT;
            self.dynamic_model_renderer.ensure_planar_model_pipelines(
                &mut self.pipeline_jobs, &self.device, planar_format,
                planar_views.iter().flatten().any(|view| view.kind == PlanarReflectorKind::Authored),
                planar_views.iter().flatten().any(|view| view.camera_portal));
        }
        prepare_laps.lap("dynamic model prepare");
        let glass_capture_needed = world_glass_possible
            || self.dynamic_model_renderer.draws.iter().any(|draw| draw.alpha_mode == crate::renderer::DynamicModelAlphaMode::Glass)
            || self.dynamic_model_renderer.skin_draws.iter().any(|draw| draw.alpha_mode == crate::renderer::DynamicModelAlphaMode::Glass);
        // Unlike authored transparent glass, the modern Force shockwave is
        // composited after the deferred BSP stage queue. The original glass
        // snapshot is older than that queue and contains only stage 0 of
        // multi-stage materials (e.g. Korriban's gray environment base).
        // Refresh only when a live force wave needs the finished scene.
        let force_shockwave_present = dynamic_models.iter().any(|surface| {
            surface.alpha_mode == crate::renderer::DynamicModelAlphaMode::Glass
                && surface.vertices.first().is_some_and(|v| v.color[3] <= -6.0)
        });

        if glass_capture_needed && optical_volumes.is_none() {
            let key = (
                render_width.max(1),
                render_height.max(1),
                self.msaa_samples,
                self.scene_format(),
            );
            if self.ocean_optics.key != key {
                self.ocean_optics = crate::ocean::optics::Resources::new(
                    &self.device, &self.ocean_optics_layout, &self.ocean_layout, key,
                );
            }
            let uniform = crate::ocean::optics::Uniform {
                inverse_view_projection: view_proj.inverse().to_cols_array_2d(),
                eye: camera.position.extend(1.0).to_array(),
                forward: camera.forward().extend(0.0).to_array(),
                fog: [0.0; 4],
                params: [0.0; 4],
                minimum: [[0.0; 4]; 8],
                maximum: [[0.0; 4]; 8],
                sky_regions: [crate::ocean::optics::SkyFogRegion::default(); 8],
                sky_info: [0.0; 4],
                caustic_tuning: [1.0, 1.0, 0.0, 0.0],
                procedural_params: [0.0; 4],
                eye_wave: [0.0; 4],
            };
            self.queue.write_buffer(&self.ocean_optics.uniform, 0, bytemuck::bytes_of(&uniform));
        }
        if glass_capture_needed {
            self.prepare_glass();
        }
        self.dynamic_model_renderer.glass_bind_group =
            glass_capture_needed.then(|| self.ocean_optics.bind_group.clone());
        prepare_laps.lap("glass capture");
        self.ensure_prepared_wireframe_pipelines(
            prepared_grass.as_ref(),
            prepared_surface_sprite_effects.as_ref(),
        );
        prepare_laps.lap("prepared wireframe pipelines");
        self.dynamic_model_renderer.prepare_model_bundles(&self.device, &self.camera_bind_group);
        prepare_laps.lap("model bundles");
        // Opaque, depth-writing water (Source lakes, Ninja FFT) hides translucent
        // FX under it, such as a submerged saber blade, from an eye above it.
        // Those are drawn before the water (refracted and fogged by it) and the
        // rest after. An eye under the water needs no split.
        let split_fx = optical_volumes.is_some()
            && self.camera_water_surface <= crate::renderer::NO_WATER_SURFACE;
        let tidewater_blades = if self.ocean_settings.backend == 4 {
            // Queue before prepare_original_surface records WaterQuery. No
            // extra dispatch, readback, synchronization or shader variant.
            self.ocean.as_mut().map_or_else(Vec::new, |ocean| {
                ocean.tidewater_saber_water_split(
                    if split_fx { &self.cloud_foreground } else { &[] },
                    &self.water_boxes, camera.position.to_array(),
                )
            })
        } else { Vec::new() };
        let fx_water_split = split_fx
            && self.ocean_settings.submerged_blend_crest().is_some_and(|crest|
                self.dynamic_model_renderer.classify_submerged_fx(&self.water_boxes, crest, &tidewater_blades));
        info.dynamic_model_prepare_ms = dynamic_prepare_started.elapsed().as_secs_f64() * 1000.0;
        let (ghoul2_gpu_instances, ghoul2_gpu_draw_calls) =
            self.dynamic_model_renderer.ghoul2_draw_stats();
        info.ghoul2_gpu_instances = ghoul2_gpu_instances;
        info.ghoul2_gpu_draw_calls = ghoul2_gpu_draw_calls;
        info.dynamic_model_surfaces = u32::try_from(dynamic_models.len()).unwrap_or(u32::MAX);
        info.dynamic_model_vertices = dynamic_models
            .iter()
            .map(|surface| surface.vertex_count() as u64)
            .sum();
        info.dynamic_model_indices = dynamic_models
            .iter()
            .map(|surface| surface.index_count() as u64)
            .sum();

        prepare_laps.lap("model stats");
        info.prepare_laps = std::mem::take(&mut prepare_laps);
        info.cpu_prepare_ms = frame_started.elapsed().as_secs_f64() * 1000.0;
        // r_earlySubmit: record into an offscreen frame and acquire the
        // swapchain image only after the main submit (see early_submit.rs).
        // Studio's world owns its own color surface. The window is only the
        // compositor destination, never the world render target. Unsupported
        // presentation variants temporarily use the existing scene path; this
        // stays off for all ordinary gameplay and animation-only Studio frames.
        let studio_composite = self.studio_world_viewport.filter(|_| {
            !self.asset_preview_mode
                && self.config.usage.contains(wgpu::TextureUsages::COPY_DST)
                && self.hdr_output.is_none()
                && self.crt_scope == ui::CrtScope::Off
        });
        // Spout: only a frame due for OBS (<= STREAM_FPS) may differ from the
        // streaming-off layout. Inline capture encodes the scene copy in the
        // main encoder before the local HUD and rides the main submission.
        // Deferred capture is kept for layouts whose scene is only final after
        // the main submit (SMAA, CRT, menu backdrop) and for the HDR/Studio
        // pause paths; those frames draw the local HUD late, as before.
        let stream_now = Instant::now();
        let stream_due = !preparation_only && self.stream_output.capture_due(stream_now);
        let stream_inline = stream_due && self.hdr_output.is_none() && !self.smaa_enabled
            && !crt_active && !menu_backdrop_active
            && self.studio_world_viewport.is_none() && self.studio_export_size.is_none();
        let stream_deferred = stream_due && !stream_inline;
        let early_submit = studio_composite.is_none() && self.early_submit_frame(menu_backdrop_active);
        info.early_submit = early_submit;
        // r_presentCopy: acquire as usual, render offscreen, copy at the end of
        // the main encoder (see present_copy_frame).
        // Deferred streaming draws the local HUD after the scene copy. The
        // present-copy path copies earlier, so it uses acquire-first then.
        let present_copy = studio_composite.is_none() && !early_submit
            && !stream_deferred && self.present_copy_frame(menu_backdrop_active);
        info.present_copy = present_copy;
        // Reuse the actual visible-frame admission/selection logic above. No
        // swapchain acquisition, scene encoder or presentation while hidden.
        if preparation_only {
            if studio_composite.is_none() && (self.hdr_output.is_none() || !crt_active)
                && self.native_2d_encoded_surface_eligible() {
                let _ = self.ensure_encoded_2d_pipelines();
            }
            self.flush_staged_queue_writes();
            return Err(RenderError::PreparationOnly);
        }
        let (frame, surface_view) = if studio_composite.is_some() {
            let frame = self.acquire_render_frame(&mut info)?;
            (Some(frame), self.early_present_view())
        } else if early_submit {
            (None, self.early_present_view())
        } else if present_copy {
            let frame = self.acquire_render_frame(&mut info)?;
            (Some(frame), self.early_present_view())
        } else {
            let frame = self.acquire_render_frame(&mut info)?;
            let surface_view = self.surface_texture_view(&frame);
            (Some(frame), surface_view)
        };
        // Direct SDR legacy shell pass uses a second *view*, not a second
        // texture. Under mode 4 eligibility the frame is acquired normally and
        // `surface_view` is the sRGB view of this same UNORM swapchain image.
        let legacy_unorm_view = if self.dynamic_model_renderer.legacy_blend_mode == 4
            && !self.dynamic_model_renderer.legacy_scene_alias
        {
            frame.as_ref().map(|frame| self.surface_texture_unorm_view(frame))
        } else {
            None
        };
        // One legacy color-space policy for implicit and authored HUD art.
        // View aliases use the SAME GPU image even with CRT, early-submit,
        // present-copy and independent offscreen render. No copy or extra pass.
        // A CRT source under native HDR is linear FP16, not an encoded 2D
        // destination. Native HDR without CRT uses its existing UNORM UI layer.
        let legacy_ui_ready = studio_composite.is_none()
            && (self.hdr_output.is_none() || !crt_active)
            && self.native_2d_encoded_surface_eligible()
            && self.ensure_encoded_2d_pipelines();
        let legacy_hdr_ui = legacy_ui_ready && self.hdr_output.is_some();
        let native_ui_hdr_view = if legacy_hdr_ui {
            self.hdr_output.as_ref().map(|output| output.ui_view.clone())
        } else { None };
        let native_ui_surface_view = if legacy_ui_ready && !legacy_hdr_ui && !early_submit && !present_copy {
            if self.offscreen_output.is_some() {
                frame.as_ref().map(|frame| self.surface_texture_unorm_view(frame))
            } else if legacy_unorm_view.is_some() {
                legacy_unorm_view.clone()
            } else {
                frame.as_ref().map(|frame| self.surface_texture_unorm_view(frame))
            }
        } else { None };
        let native_ui_early_view = if legacy_ui_ready && (early_submit || present_copy) {
            self.early_present_target.as_ref().map(|target| target.encoded_view.clone())
        } else { None };
        let native_ui_crt_view = if legacy_ui_ready && crt_active {
            self.crt_resources.as_ref().map(|resources| resources.encoded_view.clone())
        } else { None };
        // SMAA owns an inaccessible intermediate inside its third-party crate.
        // Keep correct legacy blending by placing HUD *after* SMAA resolution;
        // this only moves the existing HUD draw and does not copy the scene.
        let native_ui_main_encoded_view = if self.smaa_enabled { None }
            else if legacy_hdr_ui { native_ui_hdr_view.as_ref() }
            else if crt_active && !(crt_everything && menu_backdrop_active) {
                native_ui_crt_view.as_ref()
            } else if early_submit || present_copy {
                native_ui_early_view.as_ref()
            } else {
                native_ui_surface_view.as_ref()
            };
        let native_ui_late_encoded_view = if legacy_hdr_ui {
            native_ui_hdr_view.as_ref()
        } else if crt_everything {
            native_ui_crt_view.as_ref()
        } else {
            native_ui_surface_view.as_ref()
        };
        let frame_view = self.hdr_output.as_ref().map_or_else(|| surface_view.clone(), |output| output.view.clone());
        let mut screenshot_readback = self.prepare_screenshot_readback();
        // A Studio world capture must never silently fall back to copying the
        // whole editor swapchain (including UI). HDR/CRT need a dedicated
        // offscreen resolve before they can be supported here.
        if self.studio_world_viewport.is_some() && !self.asset_preview_mode
            && studio_composite.is_none() && screenshot_readback.as_ref().is_some_and(|r|
                matches!(r.destination, crate::renderer::ScreenshotDestination::VideoFrame {..}))
        {
            screenshot_readback = None;
            self.screenshot_result = Some(Err(
                "Render Studio demo export requires SDR and CRT Off".into()));
        }

        // One-shot validation capture for the first diagnostic frame. The first
        // surface acquisition succeeds, while later acquisitions report
        // CurrentSurfaceTexture::Validation. That strongly indicates that a
        // validation error is being generated while recording/submitting the
        // preceding frame. Keep one scope around the entire first timed frame
        // so wgpu can report the exact offending API/resource.
        let frame_validation_scope = self
            .frame_diag_pending
            .then(|| self.device.push_error_scope(wgpu::ErrorFilter::Validation));
        if self.frame_diag_pending {
            eprintln!(
                "[JKA FRAME DIAG] begin first diagnostic frame: plan={:?} gpu_profiler={} config={}x{}",
                plan,
                self.gpu_profiler.enabled(),
                self.config.width,
                render_height,
            );
        }

        let perf_timing = crate::renderer::diagnostics::perf_capture::enabled();
        let encode_started = Instant::now();
        let perf_setup_started = perf_timing.then(Instant::now);
        let mut prefix_command_buffer = None;
        let mut prefix_finish_pending = false;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("JKA frame encoder"),
            });
        // r_waterReflectedLight without Tidewater: this frame's caustic maps.
        self.shadow_resources.water_caustics.encode(&self.queue, &mut encoder, self.weather_wind);
        // Timestamp only admitted foreground bake work. Keep the existing
        // two-frame queue bound and the unrestricted hidden/unpaced path.
        if cached_active {
            self.world_gi_background_in_flight.retain(|done| !done.load(std::sync::atomic::Ordering::Acquire));
        }
        let cached_gi_recorded = cached_active && self.world_gi_background_in_flight.len() < 2;
        let gi_timing_slot = if cached_gi_recorded && crate::renderer::world_gi_bake_fps() >= 0 {
            let stage = self.world_gi_compute_stage();
            stage.and_then(|stage| self.world_gi_timing.begin(&self.device, &self.queue,
                &mut encoder, stage, self.world_gi_bake_budget))
        } else { None };
        // Same bounded normal-atlas rasterization as Source lakes. No BSP buffer writes.
        if let Some(world) = self.world.as_mut() {
            self.vanilla_wake_gpu.encode(&self.queue, &mut encoder, &mut world.vanilla_wakes,
                if collision_world_only || competitive_no_world { 0 } else { self.vanilla_wake_mode },
                &self.vanilla_wake_contacts, frame_time, camera.position.to_array(),
                self.ocean_settings.interaction_strength);
        } else {
            self.vanilla_wake_gpu.disable(&self.queue);
        }
        let mut river_eyes_classified = false;
        if let Some(started) = perf_setup_started {
            info.perf_encode_setup_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        let perf_pre_world_started = perf_timing.then(Instant::now);
        self.gpu_profiler
            .write_encoder_timestamp(&mut encoder, GpuPass::Frame, false);
        self.encode_inline_transforms(&mut encoder);
        // HMM distance fade of the streamed relief vertices, before any pass
        // reads them. The static RT BLAS keeps the authored (flat) surfaces.
        if let Some(hmm) = self.world.as_ref().and_then(|world| world.hmm.as_ref()) {
            hmm.encode(&mut encoder);
        }
        // Outputs cosmetic ribbons and surface contacts into the existing
        // FX instance buffer. Must precede every main/companion render pass.
        self.dynamic_model_renderer.encode_lightning(&mut encoder, &self.camera_bind_group);
        // GPU cloth writes its garments into the dynamic vertex buffer; it must
        // precede every pass (and RT BLAS build) that reads those vertices.
        self.dynamic_model_renderer.cloth_gpu.encode(&mut encoder);
        // Hardware RT skinned casters are deformed once before acceleration
        // structures consume the shared skinned vertex buffer. The following
        // dynamic-caster build then reconstructs deforming BLASes/TLAS before
        // the first ray-querying world pass.
        let rc_relight_key = self.cached_relight_environment_key().filter(|&k| self.relight_environment_current(k));
        let rc_shared_slot = self.uses_resolved_sky_slot();
        let rc_celestial = (rc_active || cached_active).then(|| self.relit_celestial());
        let rc_night = (rc_active || cached_active) && self.sun_override && self.blue_water_night();
        let mut rc_output = None;
        let mut rc_forward_group = None;
        if rt_scene_active {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RtBuild, false);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RtSkin, false);
            self.dynamic_model_renderer.encode_rt_skinning(&mut encoder);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RtSkin, true);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RtAcceleration, false);
            self.encode_ray_traced_dynamic_casters(dynamic_models, &mut encoder);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RtAcceleration, true);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RtBuild, true);
        }
        // The visible path uses the same static bake state machine as hidden
        // compute, but keeps its work in the existing frame submission.
        if cached_gi_recorded {
            if let Some(slot) = gi_timing_slot { self.world_gi_timing.begin_bake(slot, &mut encoder); }
            self.record_cached_world_gi(&mut encoder);
            if let Some(slot) = gi_timing_slot {
                let stage = self.world_gi_compute_stage();
                self.world_gi_timing.end_bake(slot, &mut encoder, stage);
            }
        }
        // Two foreground batches can overlap CPU encoding and GPU execution.
        // Hidden compute still admits only one, including across minimize/restore.
        let cached_gi_in_flight = cached_gi_recorded && self.background_world_gi_pending();
        // Encode the companion POV before any long-lived post-process borrows
        // (notably SMAA) are established. It shares the prepared world/model
        // resources but has its own color/depth target and camera bind groups.
        let companion_scene_frame = companion_scene
            .and_then(|view| self.encode_companion_scene(&mut encoder, view, area_mask));

        // Set when this frame's ocean pass wrapped its draws in an occlusion
        // query, so the resolve after the last render pass knows to run.
        let mut ocean_query_encoded = false;
        let mut ocean_sun = self.active_sun();
        self.ponlai_solar_tint(&mut ocean_sun);
        let cached_relight_environment_key = self.native_relight_environment_key();
        // Only these small values must survive the mutable live-river call.
        // Borrow geometry and masks in each consumer's scope instead.
        let ocean_environment = self.world.as_ref()
            .map(|world| (world.sky_average, world.primary_skybox.is_some()));
        // The FFT cascade generation and the wind-foam transport are their own
        // frame interval: they run whether or not any water is on screen, so
        // they must be measurable separately from the surface draw
        // (`GpuPass::OceanSurface`) and the underwater capture
        // (`GpuPass::OceanOptics`), both of which only cover visible water.
        // Freeze the wave field while no water has been on screen for a moment.
        // `ocean_hidden_time` is last frame's answer because the cascades are
        // encoded here, before this frame's culling; OCEAN_SIM_GRACE_SECONDS of
        // slack means turning past a pond does not stall the waves.
        const OCEAN_SIM_GRACE_SECONDS: f32 = 0.25;
        let ocean_sim_hidden = self.ocean_settings.surface_pixels
            && !self.ocean_settings.simulate_when_hidden
            && self.ocean_hidden_time > OCEAN_SIM_GRACE_SECONDS;
        let ocean_sim_measured = competitive_mask & probe::NATIVE_OCEAN == 0
            && !ocean_sim_hidden && (self.ocean.is_some() || !self.authored_oceans.is_empty());
        if ocean_sim_measured {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::OceanSim, false);
        }
        if render_ocean && !ocean_sim_hidden && self.ocean_settings.interaction {
            if let Some(world) = self.world.as_ref() {
                let empty = crate::ocean::OceanSurface { plane_height: 0.0, minimum: [0.0;2], maximum: [0.0;2] };
                let mut bodies = [(empty, None); crate::ocean::OCEAN_MAX_SURFACES * 2];
                let mut body_count = 0;
                for (i, surface) in world.ocean_surfaces.iter().enumerate() {
                    let centre = [(surface.minimum[0]+surface.maximum[0])*0.5,
                        surface.plane_height, (surface.minimum[1]+surface.maximum[1])*0.5];
                    if !self.authored_oceans.iter().any(|(a,_)| a.contains_render_point(centre)) && body_count < bodies.len() {
                        bodies[body_count] = (*surface, Some(i)); body_count += 1;
                    }
                }
                // Authored rendering uses descriptor bounds and independent FFT
                // instances; the local interaction field is renderer-global.
                for (authored, _) in &self.authored_oceans {
                    if body_count < bodies.len() {
                        bodies[body_count] = (crate::ocean::OceanSurface { plane_height: authored.height,
                            minimum: [authored.mins[0], -authored.maxs[1]], maximum: [authored.maxs[0], -authored.mins[1]] }, None);
                        body_count += 1;
                    }
                }
                self.ocean_interaction.encode_frame(&self.queue, &mut encoder, frame_delta,
                    self.ocean_settings.updates_per_second, camera.position, &bodies[..body_count], &world.ocean_masks);
            }
        }
        if competitive_mask & probe::NATIVE_OCEAN == 0 {
        let mut sky_regions = [None; crate::ocean::OCEAN_MAX_SURFACES];
        if self.ocean.is_some() {
            if let Some(world) = self.world.as_ref() {
                for (slot, (selected, region)) in sky_regions.iter_mut()
                    .zip(&world.ocean_sky_regions).enumerate() {
                    if self.ocean_extension_active(slot) { *selected = *region; }
                }
            }
        }
        if let Some(ocean) = &mut self.ocean {
            if let Some(world) = self.world.as_ref() {
                ocean.set_sky_extension(&self.queue, self.ocean_sky_extend, self.ocean_sky_infinite, &sky_regions);
                ocean.set_masks(&self.queue, &world.ocean_masks);
                ocean.set_environment(
                    &self.queue,
                    ocean_sun.direction,
                    ocean_sun.color,
                    ocean_sun.intensity,
                    world.sky_average,
                    world.primary_skybox.is_some(),
                );
                // World upload and OceanGpu both cap this list at OCEAN_MAX_SURFACES.
                let empty = crate::ocean::OceanSurface { plane_height: 0.0, minimum: [0.0; 2], maximum: [0.0; 2] };
                let mut fallback = [empty; crate::ocean::OCEAN_MAX_SURFACES];
                let mut fallback_count = 0;
                for (selected, surface) in fallback.iter_mut().zip(world.ocean_surfaces
                    .iter()
                    .filter(|s| {
                        let centre = [
                            (s.minimum[0] + s.maximum[0]) * 0.5,
                            s.plane_height,
                            (s.minimum[1] + s.maximum[1]) * 0.5,
                        ];
                        !self
                            .authored_oceans
                            .iter()
                            .any(|(a, _)| a.contains_render_point(centre))
                    })) {
                    *selected = *surface;
                    fallback_count += 1;
                }
                let fallback = &fallback[..fallback_count];
                ocean.set_surfaces(&self.queue, fallback);
                let promoted = world.promoted_oceans.iter().filter(|p| fallback.contains(&p.surface));
                ocean.configure_coastal(&self.device, &self.queue, self.coastal_enabled,
                    self.coastal_pool, self.coastal_atlas.as_ref(), promoted.clone(), &self.promoted_ocean_overrides);
                ocean.set_promoted_surfaces(&self.device, &self.queue, promoted, &self.promoted_ocean_overrides);
                if self.ocean_settings.backend == 2 {
                    let maps=if self.ocean_settings.blue_water_coast {
                        self.upstream_shore_source.as_ref().and_then(|s|s.request(self.ocean_settings.blue_water_waves.direction.to_radians()))
                    } else {None};
                    ocean.set_blue_water_shore(&self.device,&self.queue,maps);
                    ocean.set_ninja_terrain_source(self.upstream_shore_source.as_ref());
                }
            }
            // Re-centre the clipmap before the wave step so the geometry the
            // frame draws and the field it samples come from the same tick.
            let coarsest = self
                .world
                .as_ref()
                .map(|world| world.ocean_coarsest_spacing)
                .unwrap_or(0.0);
            if coarsest > 0.0 {
                ocean.set_clipmap_center(&self.queue, camera.position.to_array(), coarsest);
            }
            if !ocean_sim_hidden {
                if self.photo_capture_active {
                    ocean.encode_capture_frame(&self.queue, &mut encoder);
                } else {
                    ocean.encode_frame(&self.queue, &mut encoder, frame_delta);
                }
                if !ninja_ocean {
                    // Ocean2 instead samples after its per-pool solver is prepared.
                    ocean.encode_eye_wave_probe(
                        &self.device, &self.queue, &mut encoder,
                        camera.position.to_array(), self.eye_wave_slot,
                    );
                    ocean.encode_fishing_wave_probe(&self.device,&self.queue,&mut encoder);
                }
            }
        }
        if !self.live_rivers.is_empty() {
            // The scene pass target: post scene, else the swapchain format.
            let river_format = if plan.use_post { self.scene_format() } else { self.config.format };
            let copyable = plan.use_post || self.msaa_samples > 1;
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RiverSim, false);
            let allow_replacement = !collision_world_only && !frame_probe.skip_primary_bsp;
            self.encode_live_rivers(
                &mut encoder, frame_delta, camera, river_format, copyable, allow_replacement, area_mask,
            );
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RiverSim, true);
        }
        for (authored, ocean) in &mut self.authored_oceans {
            if let Some((sky_average, has_skybox)) = ocean_environment.as_ref() {
                ocean.set_environment(
                    &self.queue,
                    ocean_sun.direction,
                    ocean_sun.color,
                    ocean_sun.intensity,
                    *sky_average,
                    *has_skybox,
                );
                let selected = [crate::ocean::OceanSurface {
                    plane_height: authored.height,
                    minimum: [authored.mins[0], -authored.maxs[1]],
                    maximum: [authored.maxs[0], -authored.mins[1]],
                }];
                ocean.set_surfaces(&self.queue, &selected);
            }
            let coarsest = self
                .world
                .as_ref()
                .map(|w| w.ocean_coarsest_spacing)
                .unwrap_or(0.0);
            ocean.set_clipmap_center(&self.queue, camera.position.to_array(), coarsest);
            if !ocean_sim_hidden {
                if self.photo_capture_active {
                    ocean.encode_capture_frame(&self.queue, &mut encoder);
                } else {
                    ocean.encode_frame(&self.queue, &mut encoder, frame_delta);
                }
            }
        }
        } // End optional native-ocean wave/river simulation.
        if ocean_sim_measured {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::OceanSim, true);
        }
        info.ocean.authored_oceans =
            u32::try_from(self.authored_oceans.len()).unwrap_or(u32::MAX);
        // Coastal compute has its own GPU interval, separate from FFT work.
        if render_ocean && !ocean_sim_hidden {
            if let Some(ocean)=self.ocean.as_mut().filter(|o|o.coastal.is_some()) {
                self.gpu_profiler.write_encoder_timestamp(&mut encoder,GpuPass::CoastalSim,false);
                ocean.encode_coastal(&self.queue,&mut encoder,frame_delta);
                self.gpu_profiler.write_encoder_timestamp(&mut encoder,GpuPass::CoastalSim,true);
            }
        }
        info.ocean.promoted_surfaces = self
            .world
            .as_ref()
            .map(|world| u32::try_from(world.promoted_oceans.len()).unwrap_or(u32::MAX))
            .unwrap_or(0);
        info.ocean.sim_hidden = ocean_sim_hidden;
        info.ocean.visible_samples = self.ocean_visibility.latest_samples;
        info.ocean.visibility_primed = self.ocean_visibility.primed;
        if let Some(started) = perf_pre_world_started {
            info.perf_pre_world_ocean_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        let perf_shadows_started = perf_timing.then(Instant::now);

        // Grass preparation has to precede the first sun-shadow cascade because
        // nearby blades reuse the prepared wind/trample transform as a cheap
        // one-triangle shadow caster. This is the same compute work the color
        // pass already needed; it is merely scheduled earlier.
        if self.grass_enabled && !frame_probe.skip_legacy_world_effects
                && competitive_mask & probe::GRASS == 0 {
            if let (Some(world), Some(prepared)) = (&self.world, prepared_grass.as_ref()) {
                if let Some(grass) = world.grass.as_ref() {
                    self.gpu_profiler.write_encoder_timestamp(
                        &mut encoder,
                        GpuPass::GrassPrepare,
                        false,
                    );
                    self.grass_renderer.encode_prepare(
                        &mut encoder,
                        grass,
                        prepared,
                        &self.shadow_resources.receiver_bind_group,
                    );
                    self.gpu_profiler.write_encoder_timestamp(
                        &mut encoder,
                        GpuPass::GrassPrepare,
                        true,
                    );
                }
            }
        }

        if let Some(frame) = entity_shadow_frame.as_ref() {
            let casters = frame.active && self.dynamic_model_renderer.has_depth_casters();
            self.write_entity_shadow_uniforms(frame, camera, casters);
            self.encode_entity_shadow_pass(&mut encoder, frame);
        }
        // Build the authored-sun static visibility once per BSP, independently
        // of the user's current sun angle and of the four runtime cascades.
        if competitive_mask & probe::SHADOW_PASSES == 0 {
            self.encode_original_sun_shadow(&mut encoder, camera_pos_time);
        }
        let capsule_sun_map = if local_occlusion_visible && self.capsule_shadow_mode & 1 != 0 { self.original_sun_map() } else { None };
        // Valid direct capsule proxies own their entity shadows, even if unlit.
        // Unsupported CPU skinning, absent proxies, and rigid models keep
        // the existing map path. Do not double-shadow capsule casters.
        // Entity cascades exist for moving casters: include the models too.
        let map_entities: std::collections::HashSet<u16> = if matches!(self.cascaded_shadow_mode,
            DynamicShadowsMode::Realistic | DynamicShadowsMode::CascadedShadowMapsEntities) {
            dynamic_models.iter().filter(|m| m.raster_visible && !m.portal_only
                && matches!(m.alpha_mode, crate::renderer::DynamicModelAlphaMode::Opaque | crate::renderer::DynamicModelAlphaMode::Mask)
                && !capsule_frame.as_ref().is_some_and(|f| f.direct_caster_entities.contains(&m.entity_num)))
                .map(|m| m.entity_num).collect()
        } else { std::collections::HashSet::new() };
        if competitive_mask & probe::SHADOW_PASSES == 0 {
            self.encode_baked_local_moving_shadows(&mut encoder, dynamic_models, Some(&map_entities));
        }
        let csm_entity_casters = match shadow_matrices.as_ref() {
            Some(matrices) if !map_entities.is_empty() => self.prepare_entity_cascade_casters(matrices),
            _ => false,
        };

        let mut live_csm_coverage = [[0;4]; SHADOW_CASCADES];
        if let Some(shadow_matrices) = shadow_matrices.as_ref() {
            if !moving_csm { self.shadow_resources.ensure_sky_snapshot(&self.device); }
            if let Some(world) = &self.world {
                for cascade in 0..SHADOW_CASCADES {
                    let cache_generation = self.shadow_resources.static_cascades[cascade]
                        .map_or(0, |cached| cached.generation);
                    let rebuild_static = !moving_csm && self.shadow_resources.rendered_generations[cascade] != cache_generation;
                    self.shadow_resources.cache_debug_captures += u32::from(rebuild_static);
                    let inline_casters = world.coarse_batches.iter()
                        .any(|batch| ((batch.is_inline_entity && self.draw_inline_models)
                            || (!moving_csm && !batch.is_inline_entity && crate::renderer::lighting::lightmap_sun::moving_static_material(&batch.source,self.sun_visibility)))
                            && !hidden_inline_batch(batch, &world.inline_models)
                            && aabb_intersects_shadow_frustum(batch.bounds_min, batch.bounds_max,
                                shadow_matrices[cascade], true));
                    let inline_sky_casters = !moving_csm && self.draw_inline_models && self.sun_visibility != SunVisibilityMode::Legacy
                        && world.coarse_batches.iter().any(|b| b.is_inline_entity
                            && b.source.pipeline.class == DrawClass::Sky
                            && !matches!(b.source.tc_gen, TcGen::SkyCloud(_))
                            && !hidden_inline_batch(b, &world.inline_models));
                    let models_in_cascade = csm_entity_casters && cascade < ENTITY_SHADOW_CAMERAS;
                    let grass_in_cascade = !moving_csm && cascade == 0 && self.grass_enabled
                        && world.grass.is_some() && prepared_grass.is_some();
                    let dynamic_overlay = inline_casters || models_in_cascade || grass_in_cascade;
                    live_csm_coverage[cascade] = crate::renderer::lighting::entity_shadows::live_csm_region(
                        world, &self.dynamic_model_renderer, shadow_matrices[cascade], dynamic_models,
                        models_in_cascade, Some(&map_entities), inline_casters, grass_in_cascade, !moving_csm).map(f32::to_bits);
                    // Static world depth and live caster depth have separate layers.

                    if rebuild_static && self.sun_visibility != SunVisibilityMode::Legacy {
                        if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                        let mut sky_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("JKA shader-sun sky admission"),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(
                                wgpu::RenderPassDepthStencilAttachment {
                                    view: &self.shadow_resources.sky_snapshot.as_ref().expect("static CSM cache initialized").sky_layer_views[cascade],
                                    depth_ops: Some(wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(0.0),
                                        store: wgpu::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                            multiview_mask: None,
                        });
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        sky_pass.set_pipeline(&self.shadow_resources.bevy_sky_pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        sky_pass.set_bind_group(
                            0,
                            &self.shadow_resources.caster_bind_groups[cascade],
                            &[],
                        );
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        sky_pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        sky_pass
                            .set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                        sky_pass.set_index_buffer(
                            world.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        for batch in &world.coarse_batches {
                            if batch.is_inline_entity || (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                || (batch.is_inline_entity && !self.draw_inline_models)
                                || hidden_inline_batch(batch, &world.inline_models) {
                                continue;
                            }
                            // Cloud-layer batches share the outer box's geometry;
                            // one admission draw per sky surface is enough.
                            if batch.source.pipeline.class != DrawClass::Sky
                                || matches!(batch.source.tc_gen, TcGen::SkyCloud(_))
                            {
                                continue;
                            }
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch_secondary(&mut sky_pass, batch, 0..1, None);
                        }
                    }

                    if !moving_csm && (rebuild_static || inline_sky_casters || (self.shadow_resources.dynamic_sky_layers & (1u32 << cascade)) != 0
                        || self.shadow_resources.last_csm_mode != Some(self.cascaded_shadow_mode))
                        && self.sun_visibility != SunVisibilityMode::Legacy {
                        self.shadow_resources.cache_debug_sky_copies += 1;
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &self.shadow_resources.sky_snapshot.as_ref().expect("static CSM cache initialized").sky_depth,
                                mip_level: 0,
                                origin: wgpu::Origin3d { x: 0, y: 0, z: cascade as u32 },
                                aspect: wgpu::TextureAspect::DepthOnly,
                            },
                            wgpu::TexelCopyTextureInfo {
                                texture: &self.shadow_resources._sky_texture,
                                mip_level: 0,
                                origin: wgpu::Origin3d { x: 0, y: 0, z: cascade as u32 },
                                aspect: wgpu::TextureAspect::DepthOnly,
                            },
                            wgpu::Extent3d { width: self.shadow_resources.size,
                                height: self.shadow_resources.size, depth_or_array_layers: 1 },
                        );
                    }
                    if inline_sky_casters {
                        // Reapply mover sky admission every frame over the
                        // static sky snapshot, without polluting the cache.
                        let mut sky_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("JKA CSM dynamic inline sky admission"),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &self.shadow_resources.sky_layer_views[cascade],
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load,
                                    store: wgpu::StoreOp::Store }),
                                stencil_ops: None,
                            }),
                            timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                        });
                        sky_pass.set_pipeline(&self.shadow_resources.bevy_sky_pipeline);
                        sky_pass.set_bind_group(0, &self.shadow_resources.caster_bind_groups[cascade], &[]);
                        sky_pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        sky_pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        sky_pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        for batch in &world.coarse_batches {
                            if batch.is_inline_entity && self.draw_inline_models
                                && batch.source.pipeline.class == DrawClass::Sky
                                && !matches!(batch.source.tc_gen, TcGen::SkyCloud(_))
                                && !hidden_inline_batch(batch, &world.inline_models)
                            { draw_world_batch_secondary(&mut sky_pass, batch, 0..1, None); }
                        }
                    }
                    if inline_sky_casters { self.shadow_resources.dynamic_sky_layers |= 1u32 << cascade; }
                    else { self.shadow_resources.dynamic_sky_layers &= !(1u32 << cascade); }
                    if rebuild_static {
                    if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("JKA cascaded sun shadow"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.shadow_resources.layer_views[cascade],
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(&self.shadow_resources.bevy_pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &self.shadow_resources.caster_bind_groups[cascade], &[]);
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    let mut mask_pipeline_active = false;
                    for batch in &world.coarse_batches {
                        if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                            || (batch.is_inline_entity && !self.draw_inline_models)
                            || hidden_inline_batch(batch, &world.inline_models) {
                            continue;
                        }
                        // Cache static casters here; movers render into the live layer.
                        if batch.is_inline_entity || crate::renderer::lighting::lightmap_sun::moving_static_material(&batch.source,self.sun_visibility) { continue; }
                        // A depthFunc equal stage is only an overlay on pixels admitted
                        // by an earlier stage. Rendering it as an independent caster
                        // would fill the holes of an alpha-tested first stage.
                        if batch.source.pipeline.depth_equal {
                            continue;
                        }
                        if self.tinted_glass_enabled && crate::renderer::lighting::glass_transmission::classify_glass(
                            &batch.source,
                            batch.source.texture.and_then(|index| world.glass_texture_names.get(index)).map(String::as_str),
                            None, true,
                        ).is_some() { continue; }
                        if (batch.source.pipeline.blend != BlendMode::Opaque
                            && self.sun_visibility != SunVisibilityMode::Filtered)
                            || !aabb_intersects_shadow_frustum(
                                batch.bounds_min,
                                batch.bounds_max,
                                shadow_matrices[cascade],
                                true,
                            )
                        {
                            continue;
                        }
                        match batch.source.pipeline.class {
                            DrawClass::Opaque if batch.source.alpha_cutoff == 0.0 => {
                                if mask_pipeline_active {
                                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                    pass.set_pipeline(&self.shadow_resources.bevy_pipeline);
                                    mask_pipeline_active = false;
                                }
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch_secondary(&mut pass, batch, 0..1, None);
                            }
                            DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => {
                                if !mask_pipeline_active {
                                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                    pass.set_pipeline(&self.shadow_resources.bevy_mask_pipeline);
                                    mask_pipeline_active = true;
                                }
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch_secondary(&mut pass, batch, 0..1, None);
                            }
                            DrawClass::Transparent
                                if self.sun_visibility == SunVisibilityMode::Filtered
                                    && crate::renderer::lighting::lightmap_sun::translucent_sun_caster(&batch.source) =>
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(&self.shadow_resources.bevy_translucent_pipeline);
                                mask_pipeline_active = true;
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch_secondary(&mut pass, batch, 0..1, None);
                            }
                            _ => {}
                        }
                    }
                    self.shadow_resources.rendered_generations[cascade] = cache_generation;
                }

                    let has_live_casters = dynamic_overlay;
                    let render_live_layer = crate::renderer::lighting::shadow_coverage::update_live_layer(
                        &mut self.shadow_resources.live_layers_initialized,
                        &mut self.shadow_resources.live_layers_occupied, cascade, has_live_casters);
                    if !moving_csm || render_live_layer {
                        if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("JKA CSM live casters"),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &self.shadow_resources.layer_views[SHADOW_CASCADES + 1 + cascade],
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0),
                                    store: wgpu::StoreOp::Store }),
                                stencil_ops: None,
                            }),
                            timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                        });
                        pass.set_pipeline(&self.shadow_resources.bevy_pipeline);
                        pass.set_bind_group(0, &self.shadow_resources.caster_bind_groups[cascade], &[]);
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        // Inline BSP movers are *not* baked, even in regular CSM.
                        // They have to be redrawn over the static snapshot.
                        if dynamic_overlay && inline_casters {
                            let mut mask_pipeline_active = false;
                            for batch in &world.coarse_batches {
                                if (!batch.is_inline_entity && (moving_csm || !crate::renderer::lighting::lightmap_sun::moving_static_material(&batch.source,self.sun_visibility)))
                                    || (batch.is_inline_entity && !self.draw_inline_models)
                                    || (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                    || hidden_inline_batch(batch, &world.inline_models)
                                    || batch.source.pipeline.depth_equal
                                    || (self.tinted_glass_enabled
                                        && crate::renderer::lighting::glass_transmission::classify_glass(
                                            &batch.source,
                                            batch.source.texture.and_then(|index| world.glass_texture_names.get(index)).map(String::as_str),
                                            None, true).is_some())
                                    || (batch.source.pipeline.blend != BlendMode::Opaque
                                        && self.sun_visibility != SunVisibilityMode::Filtered)
                                    || !aabb_intersects_shadow_frustum(
                                        batch.bounds_min, batch.bounds_max, shadow_matrices[cascade], true)
                                { continue; }
                                match batch.source.pipeline.class {
                                    DrawClass::Opaque if batch.source.alpha_cutoff == 0.0 => {
                                        if mask_pipeline_active {
                                            pass.set_pipeline(&self.shadow_resources.bevy_pipeline);
                                            mask_pipeline_active = false;
                                        }
                                        draw_world_batch_secondary(&mut pass, batch, 0..1, None);
                                    }
                                    DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => {
                                        if !mask_pipeline_active {
                                            pass.set_pipeline(&self.shadow_resources.bevy_mask_pipeline);
                                            mask_pipeline_active = true;
                                        }
                                        pass.set_bind_group(1, &batch.bind_group, &[]);
                                        draw_world_batch_secondary(&mut pass, batch, 0..1, None);
                                    }
                                    DrawClass::Transparent
                                        if self.sun_visibility == SunVisibilityMode::Filtered
                                            && crate::renderer::lighting::lightmap_sun::translucent_sun_caster(&batch.source) => {
                                            pass.set_pipeline(&self.shadow_resources.bevy_translucent_pipeline);
                                            mask_pipeline_active = true;
                                            pass.set_bind_group(1, &batch.bind_group, &[]);
                                            draw_world_batch_secondary(&mut pass, batch, 0..1, None);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if grass_in_cascade {
                            if let (Some(grass), Some(prepared)) =
                                (world.grass.as_ref(), prepared_grass.as_ref())
                            {
                                self.grass_renderer.draw_shadow(&mut pass,
                                    &self.shadow_resources.caster_bind_groups[cascade], grass,
                                    prepared, true);
                            }
                        }
                        if models_in_cascade {
                            self.dynamic_model_renderer.draw_entity_shadow(&mut pass,
                                &self.entity_shadow.cameras[cascade].1, true, Some(&map_entities));
                        }
                    }
                }
            }
            self.queue.write_buffer(&self.shadow_resources.receiver_buffer,
                std::mem::offset_of!(crate::renderer::ShadowReceiverUniform, dynamic_coverage) as u64,
                bytemuck::cast_slice(&live_csm_coverage));
            // The full receiver upload starts at enabled=1. Promote to 2 only
            // when the already-computed live layers have a caster. Other
            // consumers test >= 0.5; cached receivers can skip the entire
            // cascade lookup when no moving layer is occupied.
            if self.shadow_resources.live_layers_occupied != 0 {
                self.queue.write_buffer(&self.shadow_resources.receiver_buffer,
                    std::mem::offset_of!(crate::renderer::ShadowReceiverUniform, light_direction_enabled) as u64 + 12,
                    bytemuck::bytes_of(&2.0f32));
            }
            self.shadow_resources.last_csm_mode = Some(self.cascaded_shadow_mode);
            self.shadow_resources.cache_debug_frames += 1;
            static CSM_DEBUG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *CSM_DEBUG.get_or_init(|| std::env::var("JKA_CSM_CACHE_DEBUG").ok().as_deref() == Some("1"))
                && self.shadow_resources.cache_debug_epoch.elapsed().as_secs_f32() >= 1.0
            {
                println!("[CSM STATIC CACHE] mode={:?} frames={} static_passes_skipped={} static_recaptures={} depth_copies=0 sky_copies={} sky_snapshot={}",
                    self.cascaded_shadow_mode,
                    self.shadow_resources.cache_debug_frames,
                    self.shadow_resources.cache_debug_frames.saturating_mul(SHADOW_CASCADES as u32)
                        .saturating_sub(self.shadow_resources.cache_debug_captures),
                    self.shadow_resources.cache_debug_captures,
                    self.shadow_resources.cache_debug_sky_copies,
                    self.shadow_resources.sky_snapshot.is_some());
                self.shadow_resources.cache_debug_epoch = std::time::Instant::now();
                self.shadow_resources.cache_debug_frames = 0;
                self.shadow_resources.cache_debug_captures = 0;
                self.shadow_resources.cache_debug_sky_copies = 0;
            }
        }

        if let Some(started) = perf_shadows_started {
            info.perf_pre_world_shadows_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        let perf_remaining_pre_world_started = perf_timing.then(Instant::now);
        if self.weather.rain.enabled && !self.weather.rain.frozen {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RainSim, false);
        }
        self.weather.rain.dispatch_simulation(&mut encoder);
        if self.weather.rain.enabled && !self.weather.rain.frozen {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RainSim, true);
        }
        self.weather.snow.dispatch_simulation(&mut encoder);

        // Only these late consumers can use the one-target radial-depth
        // pipelines. Keep the full MRT contract for native sky, thermal,
        // reflection/temporal consumers, RC, and frame-specific effects.
        const RADIAL_ONLY_REASONS: u32 = (1 << 0) | (1 << 3) | (1 << 12);
        // Bit 7 is shared with legacy snow, which keeps its original prepass.
        let radial_reasons = RADIAL_ONLY_REASONS | if self.ninja_snow_volume.trail_active { 1 << 7 } else { 0 };
        let radial_only_depth = plan.needs_linear_depth
            && plan.linear_depth_reasons != 0
            && plan.linear_depth_reasons & !radial_reasons == 0
            && self.thermal_vision == 0 && !sky_normals_active
            && !self.video_depth_capture_requested()
            && !ninja_fire_active && !ninja_fog_active
            && !ninja_lava_steam_active && !ninja_lava_haze_active
            && !self.motion_vectors_wanted()
            && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off
            && !(self.clouds_enabled && self.cloud_shadows_enabled && !self.forward_cloud_shadows_active())
            && self.sky_backend != 1 && !self.sun_override
            && self.blue_water_environment.world_lighting <= 0.0
            && self.blue_water_sky.as_ref().is_none_or(|sky| sky.flash() <= 0.0)
            && !self.native_display_mapping_active();
        if plan.needs_linear_depth {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::Depth, false);
            let lean_rain_depth = plan.rain_only_linear_depth && self.weather.rain.lean_depth;
            let lean_radial_depth = lean_rain_depth || radial_only_depth;
            let lean_attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &self.targets.linear_depth_render_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1_000_000.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })];
            let full_attachments = [
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.linear_depth_render_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 1_000_000.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.motion_vector_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.reflection_mask_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                }),
                self.realtime_sky_normals.as_ref().filter(|_| sky_normals_active).map(|sky|
                    wgpu::RenderPassColorAttachment {
                        view: &sky.view, depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color { r: 2.0, g: 2.0, b: 0.0, a: 0.0 }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
            ];
            let color_attachments = if lean_radial_depth {
                &lean_attachments[..]
            } else {
                &full_attachments[..if sky_normals_active { 4 } else { 3 }]
            };
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if lean_radial_depth {
                    "JKA radial-only depth prepass"
                } else {
                    "JKA AO depth prepass"
                }),
                color_attachments,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.ao_depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(camera_depth_clear()),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
            pass.set_pipeline(if lean_radial_depth {
                &self.rain_depth_prepass_pipeline
            } else if sky_normals_active {
                &self.realtime_sky_normals.as_ref().unwrap().opaque
            } else if self.thermal_vision == 6 && self.nir_depth_pipeline.is_some() {
                self.nir_depth_pipeline.as_ref().unwrap()
            } else if (1..=5).contains(&self.thermal_vision) && self.thermal_depth_pipeline.is_some() {
                self.thermal_depth_pipeline.as_ref().unwrap()
            } else {
                &self.depth_prepass_pipeline
            });
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            // The reflection-policy attachment records whether this particular
            // surface actually won a planar slot this frame. Surfaces that were
            // merely eligible but lost the budget remain free to fall back to SSR.
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(2, &self.planar_reflection.bind_group, &[]);
            if let Some(world) = &self.world {
                let active = active_batch_selection(world, self.pvs_mode);
                let effective_area_mask = effective_area_mask(world, self.pvs_mode, area_mask);
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, if sky_normals_active {
                    world.sky_normal_buffer.as_ref().unwrap().slice(..)
                } else { world.legacy_dlight_surface_id_buffer.slice(..) });
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                let mut mask_pipeline_active = false;
                for &batch_index in active.indices {
                    let batch = &active.batches[batch_index];
                    if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                        || !batch_area_visible(batch, effective_area_mask)
                        || (self.face_plane_cull && batch_face_plane_rejected(batch, camera.position.to_array())) {
                        continue;
                    }
                    if batch.river_replaced || ocean_suppresses_batch(ocean_owners, batch) {
                        continue;
                    }
                    // The shared depth-only vertex shader has no authored
                    // `deformVertexes move` input. Never render a phantom
                    // static occluder at the surface's undeformed location.
                    if batch.source.pipeline.deform_move {
                        continue;
                    }
                    // The linear-depth target must record only stages that
                    // actually establish scene depth. An opaque lightmap stage
                    // using depthFunc equal is NOT an independent depth writer:
                    // replaying it here would turn the transparent holes from
                    // an earlier GE128 stage into a solid fog receiver.
                    // Lava is opaque to thermal imaging even when the authored
                    // visible-color stage is transparent. Give that surface a
                    // depth/heat receiver only in the active thermal prepass;
                    // normal transparency and all other depth users are unchanged.
                    let thermal_lava_sheet = (1..=5).contains(&self.thermal_vision)
                        && self.thermal_depth_pipeline.is_some()
                        && batch.source.thermal_lava
                        && batch.source.pipeline.class == DrawClass::Transparent;
                    if (!batch.source.pipeline.depth_write && !thermal_lava_sheet)
                        || batch.source.pipeline.depth_equal
                    {
                        continue;
                    }
                    if batch.source.pipeline.class != DrawClass::Sky
                        && !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                    {
                        continue;
                    }
                    match batch.source.pipeline.class {
                        DrawClass::Opaque | DrawClass::Transparent if batch.source.pipeline.class == DrawClass::Opaque || thermal_lava_sheet => {
                            if mask_pipeline_active {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(if lean_radial_depth {
                                    &self.rain_depth_prepass_pipeline
                                } else if sky_normals_active {
                                    &self.realtime_sky_normals.as_ref().unwrap().opaque
                                } else if self.thermal_vision == 6 && self.nir_depth_pipeline.is_some() {
                                    self.nir_depth_pipeline.as_ref().unwrap()
                                } else if (1..=5).contains(&self.thermal_vision) && self.thermal_depth_pipeline.is_some() {
                                    self.thermal_depth_pipeline.as_ref().unwrap()
                                } else {
                                    &self.depth_prepass_pipeline
                                });
                                mask_pipeline_active = false;
                            }
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(1, &batch.bind_group, &[]);
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch(&mut pass, batch, 0..1, None);
                        }
                        DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => {
                            if plan.rain_only_linear_depth && self.weather.rain.opaque_depth {
                                continue;
                            }
                            if !mask_pipeline_active {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(if lean_radial_depth {
                                    &self.rain_depth_prepass_mask_pipeline
                                } else if sky_normals_active {
                                    &self.realtime_sky_normals.as_ref().unwrap().masked
                                } else if self.thermal_vision == 6 && self.nir_depth_mask_pipeline.is_some() {
                                    self.nir_depth_mask_pipeline.as_ref().unwrap()
                                } else if (1..=5).contains(&self.thermal_vision) && self.thermal_depth_mask_pipeline.is_some() {
                                    self.thermal_depth_mask_pipeline.as_ref().unwrap()
                                } else {
                                    &self.depth_prepass_mask_pipeline
                                });
                                mask_pipeline_active = true;
                            }
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(1, &batch.bind_group, &[]);
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch(&mut pass, batch, 0..1, None);
                        }
                        _ => {}
                    }
                }
            }
            // Players, vehicles and other depth-writing entities. Without them
            // every post consumer saw the BSP behind an entity, which washed
            // third-person players in background fog.
            if sky_normals_active {
                // Keep the existing entity pipeline attachment contract. No
                // geometry is redrawn: the usual model phase follows the world
                // phase with three loaded targets instead of four. Model policy
                // and a depth match keep the underlying world normals hidden.
                drop(pass);
                // At this exact boundary hardware depth and the world-only
                // octahedral normal attachment describe the same receivers.
                // Never reconstruct after model depth overwrites this target.
                if rc_screen && rc_scene_active {
                    if let (Some(preview), Some(world), Some(rt), Some(normals)) = (
                        self.rc_preview.as_mut().and_then(|cache| cache.preview.as_mut()),
                        self.world.as_ref().filter(|world| world.rc_static_scene.is_some()),
                        self.ray_traced_shadows.as_ref(), self.realtime_sky_normals.as_ref(),
                    ) {
                        let scene = world.rc_static_scene.as_ref().expect("filtered above");
                        // The map's compiled sky light (what its
                        // baked lightmaps used), else its primary skybox faces.
                        use crate::renderer::lighting::radiance_cascades::sky_bake::SkySource;
                        let authored = world.authored_sky_light
                            .map(|rgb| SkySource::Uniform(world.remap_asset_hash, rgb));
                        let rc_sky = if self.sun_override { rc_relight_key.and_then(|key| {
                            let map = if rc_shared_slot { self.relight_sky.environment() }
                                else if self.sky_backend == 2 { self.ponlai_relight.environment() }
                                else { self.blue_water_sky.as_ref().map(|a| a.sky.environment()) };
                            map.map(|m| SkySource::Atmosphere(key, m))
                        }) } else { authored.or_else(|| world.primary_skybox.and_then(|indices| {
                            let [Some(rt), Some(bk), Some(lf), Some(ft), Some(up), Some(dn)] =
                                indices.map(|index| world.textures.get(index).map(|image| &image.view)) else { return None };
                            let identity = indices.iter().fold(world.remap_asset_hash, |hash, &index|
                                hash.rotate_left(7) ^ index as u64);
                            Some(SkySource::Faces(identity, [rt, bk, lf, ft, up, dn]))
                        })) };
                        // Relit celestial key has the exact day/night and cloud
                        // attenuation conventions used by ordinary live lighting.
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RcTrace, false);
                        let profiler = &mut self.gpu_profiler;
                        let mut rc_timer = |encoder: &mut wgpu::CommandEncoder, stage: u8, end: bool| {
                            let pass = [
                                GpuPass::RcSplitCache, GpuPass::RcSplitRays, GpuPass::RcSplitResolve,
                                GpuPass::RcSplitSecondary, GpuPass::SurfelGather, GpuPass::SurfelDenoise,
                                GpuPass::SurfelResolve, GpuPass::SurfelPlacement,
                            ][usize::from(stage)];
                            profiler.write_encoder_timestamp(encoder, pass, end);
                        };
                        let rc_sky_scale = live_gi_strength * if self.sun_override { self.sky_world_lighting_strength * 0.5 } else { 1.0 };
                        let rc_celestial = rc_celestial.map(|mut sun| { sun.intensity *= live_gi_strength; sun });
                        rc_output = preview.record(&self.device, &self.queue, &mut encoder,
                            Some((&self.targets.ao_depth_view, &normals.view)), view_proj.inverse().to_cols_array_2d(),
                            scene, rt, None, rc_mode, camera_pos_time,
                            rc_celestial, rc_night, &self.transient_lights, &rc_lamps,
                            // r_dynamicGI strength: brightness only scales the transient GI lights.
                            self.dynamic_light_brightness * if rc_shaded { crate::renderer::dynamic_gi_strength() } else { 1.0 }, rc_sky, rc_sky_scale, entity_probes_enabled, None, None, &mut rc_timer);
                        if rc_shaded && rc_output.is_some() {
                            if let Some(world) = self.world.as_ref() {
                                rc_forward_group = preview.forward_group(&self.device, &self.lighting_layout,
                                    &self.lighting_layout_lean, world, &self.lighting_settings_buffer, &self.pbr_settings_buffer);
                            }
                        }
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RcTrace, true);
                    }
                }
                let model_attachments = [
                    &self.targets.linear_depth_render_view,
                    &self.targets.motion_vector_view,
                    &self.targets.reflection_mask_view,
                ].map(|view| Some(wgpu::RenderPassColorAttachment {
                    view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                }));
                if capture_api_calls { info.perf_encode_calls.render_passes += 1; }
                let mut models = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA model depth prepass after sky normals"),
                    color_attachments: &model_attachments,
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.ao_depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                self.dynamic_model_renderer.draw_prepass(&mut models, &self.camera_bind_group);
            } else {
                if lean_radial_depth {
                    if !lean_rain_depth || (self.weather.rain.lean_models && !self.weather.rain.static_depth) {
                        self.dynamic_model_renderer
                            .draw_rain_prepass(&mut pass, &self.camera_bind_group);
                    }
                } else if !(plan.rain_only_linear_depth && self.weather.rain.static_depth) {
                    self.dynamic_model_renderer
                        .draw_prepass(&mut pass, &self.camera_bind_group);
                }
                drop(pass);
            }
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::Depth, true);
        }

        // Before the colour passes: decides whether lava replaces the authored sheets.
        // spawnlava / spawnslime patches step the same material without authored sheets.
        let lava_patches = self.fluid_patches_wanted(false);
        let slime_patches = self.fluid_patches_wanted(true);
        let ninja_lava_active = (ninja_lava_wanted || lava_patches) && {
            let lava_format = if plan.use_post { self.scene_format() } else { self.config.format };
            let active = self.encode_ninja_lava(&mut encoder, camera.position, camera.forward(), view_proj, area_mask,
                lava_format, frame_delta, false);
            if active {
                self.prepare_lava_spark_curl();
                self.ninja_lava_embers.encode(&self.device, &self.queue, &mut encoder, &self.ninja_lava,
                    camera.position, camera.forward(), view_proj, (lava_format, self.msaa_samples), frame_delta);
            }
            active
        };
        let ninja_slime_active = (ninja_slime_wanted || slime_patches) && {
            let format = if plan.use_post { self.scene_format() } else { self.config.format };
            self.encode_ninja_lava(&mut encoder, camera.position, camera.forward(), view_proj, area_mask, format, frame_delta, true)
        };
        if ninja_fire_active {
            let flame_format = if plan.use_post { self.scene_format() } else { self.config.format };
            self.encode_ninja_fire(&mut encoder, camera, view_proj, unjittered_view_proj, flame_format, frame_delta);
            self.ninja_fire.plan_heat_haze(plan.use_post);
        }
        if ninja_blood_active {
            let format = if plan.use_post { self.scene_format() } else { self.config.format };
            self.encode_ninja_blood(&mut encoder, camera, view_proj, format);
        }

        let hiz_world_active = self
            .world
            .as_ref()
            .is_some_and(|world| world.active_cull_count > 0 && world.cull_bind_group.is_some());

        // Bevy-style early phase. Hi-Z is the only depth consumer, so instead
        // of the full prepass draw just last frame's visible batches (a
        // compute pass turns the visibility `cs_main` left in `instance_count`
        // into an indirect draw list) into the depth buffer, depth-only. The
        // pyramid built from that is a conservative subset of the true depth,
        // and everything the main-pass cull then keeps is drawn by the main
        // pass itself; there is no late prepass because nothing reads it.
        if plan.hiz_early && hiz_world_active {
            if let Some(world) = &self.world {
                if let Some(cull_bind_group) = &world.cull_bind_group {
                    self.gpu_profiler
                        .write_encoder_timestamp(&mut encoder, GpuPass::Depth, false);
                    {
                        if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: Some("JKA Hi-Z early draw list"),
                            timestamp_writes: None,
                        });
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(&self.gpu_cull_early_pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, cull_bind_group, &[]);
                        pass.dispatch_workgroups(world.active_cull_count.div_ceil(64), 1, 1);
                    }
                    if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("JKA Hi-Z early depth"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.targets.ao_depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(camera_depth_clear()),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    let active = active_batch_selection(world, self.pvs_mode);
                    let effective_area_mask = effective_area_mask(world, self.pvs_mode, area_mask);
                    let mut current_is_mask: Option<bool> = None;
                    for &batch_index in active.indices {
                        let batch = &active.batches[batch_index];
                        if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                            || !batch_area_visible(batch, effective_area_mask)
                            || (self.face_plane_cull && batch_face_plane_rejected(batch, camera.position.to_array())) {
                            continue;
                        }
                        if batch.river_replaced || ocean_suppresses_batch(ocean_owners, batch) {
                            continue;
                        }
                        // Moving world geometry is drawn with a specialized
                        // color vertex shader; the common Hi-Z depth shader
                        // would otherwise write its original static location.
                        if batch.source.pipeline.deform_move {
                            continue;
                        }
                        // Same depth-seeding rule as the linear-depth pass:
                        // sibling blend/depth-equal stages must not independently
                        // occlude geometry through an earlier alpha mask.
                        if !batch.source.pipeline.depth_write || batch.source.pipeline.depth_equal {
                            continue;
                        }
                        if !main_view_aabb_visible(batch.bounds_min, batch.bounds_max) {
                            continue;
                        }
                        let is_mask = match batch.source.pipeline.class {
                            DrawClass::Opaque => false,
                            DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => true,
                            _ => continue,
                        };
                        if current_is_mask != Some(is_mask) {
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(if is_mask {
                                &self.hiz_prepass_mask_pipeline
                            } else {
                                &self.hiz_prepass_pipeline
                            });
                            current_is_mask = Some(is_mask);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.draw_indexed_indirect = info.perf_encode_calls.draw_indexed_indirect.saturating_add(1); }
                        pass.draw_indexed_indirect(
                            &world.early_indirect_buffer,
                            u64::from(batch.cull_index)
                                * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                        );
                    }
                    drop(pass);
                    self.gpu_profiler
                        .write_encoder_timestamp(&mut encoder, GpuPass::Depth, true);
                }
            }
        }

        if plan.use_hiz && hiz_world_active {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::HiZ, false);
            {
                if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("JKA Hi-Z build"),
                    timestamp_writes: None,
                });
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(&self.hiz_build_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.hiz_build_bind_group, &[]);
                pass.dispatch_workgroups(
                    self.targets.hiz_width.div_ceil(8),
                    self.targets.hiz_height.div_ceil(8),
                    1,
                );
            }
            for (mip_index, bind_group) in self.hiz_reduce_bind_groups.iter().enumerate() {
                let destination_mip = u32::try_from(mip_index + 1).unwrap_or(u32::MAX);
                let width = (self.targets.hiz_width >> destination_mip).max(1);
                let height = (self.targets.hiz_height >> destination_mip).max(1);
                if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("JKA Hi-Z reduce"),
                    timestamp_writes: None,
                });
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(&self.hiz_reduce_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, bind_group, &[]);
                pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            }
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::HiZ, true);
        }

        if plan.use_gpu_culling && !competitive_no_world {
            if let Some(world) = &self.world {
                let debug_culling = self.cull_debug_mode != CullDebugMode::Off;
                if debug_culling {
                    encoder.clear_buffer(&world.cull_debug_count_buffer, 0, None);
                }
                if world.active_cull_count > 0 {
                    if let Some(cull_bind_group) = &world.cull_bind_group {
                        if self.gpu_compaction_supported && !world.compact_groups.is_empty() {
                            encoder.clear_buffer(&world.compact_count_buffer, 0, None);
                            // GPU culling now owns the contents.
                            self.cpu_compact_uploaded = None;
                        }
                        self.gpu_profiler.write_encoder_timestamp(
                            &mut encoder,
                            GpuPass::Cull,
                            false,
                        );
                        {
                            if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                                label: Some("JKA GPU world culling"),
                                timestamp_writes: None,
                            });
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(&self.gpu_cull_pipeline);
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(0, &self.camera_bind_group, &[]);
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(1, cull_bind_group, &[]);
                            pass.dispatch_workgroups(world.active_cull_count.div_ceil(64), 1, 1);
                        }
                        self.gpu_profiler.write_encoder_timestamp(
                            &mut encoder,
                            GpuPass::Cull,
                            true,
                        );
                    }
                }
                if debug_culling {
                    self.cull_diagnostics_readback
                        .encode_copy(&mut encoder, &world.cull_debug_count_buffer);
                }
            }
        }

        // Ninja smoke uses the existing cluster buffers even in Legacy/Vertex
        // mode. This pass builds their transient-only list for HVOL without
        // switching the world's actual dynamic-lighting renderer.
        if self.runtime_world_clusters_needed()
            || hvol_cluster_lights
        {
            if let Some(world) = &self.world {
                if self.active_light_count() > 0 {
                    self.gpu_profiler.write_encoder_timestamp(
                        &mut encoder,
                        GpuPass::Cluster,
                        false,
                    );
                    if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("JKA clustered-light build"),
                        timestamp_writes: None,
                    });
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(&self.cluster_compute_pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(1, &world.cluster_compute_bind_group, &[]);
                    pass.dispatch_workgroups(CLUSTER_COUNT.div_ceil(64), 1, 1);
                    drop(pass);
                    self.gpu_profiler
                        .write_encoder_timestamp(&mut encoder, GpuPass::Cluster, true);
                }
            }
        }

        let rt_visibility_cache = self.rt_local_cache_wanted();
        if rt_visibility_cache { self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RtVisibility, false); }
        self.encode_rt_local_rate(&mut encoder);
        if rt_visibility_cache { self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RtVisibility, true); }

        if ninja_fog_active {
            self.encode_ninja_fog(&mut encoder);
        }
        // Ninja snow reads the lighting inputs directly. It never samples
        // the ordinary weather grid built here.
        if self.weather_froxels_needed() {
            if let Some(world) = &self.world {
                if let Some(bind_group) = &world.froxel_bind_group {
                    self.gpu_profiler
                        .write_encoder_timestamp(&mut encoder, GpuPass::WeatherFog, false);
                    if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("JKA froxel volumetric fog build"),
                        timestamp_writes: None,
                    });
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(&self.weather.fog.resources.pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.dispatch_workgroups(
                        weather::FROXEL_X.div_ceil(8),
                        weather::FROXEL_Y.div_ceil(8),
                        1,
                    );
                    drop(pass);
                    self.gpu_profiler
                        .write_encoder_timestamp(&mut encoder, GpuPass::WeatherFog, true);
                }
            }
        }
        if ninja_fog_active {
            self.encode_ninja_fog_volume(
                &mut encoder,
                unjittered_view_proj,
                previous_unjittered_view_proj,
                self.camera_history_valid,
                camera.position,
            );
        }
        if ninja_snow_active {
            self.encode_ninja_snow_volume(
                &mut encoder,
                unjittered_view_proj,
                previous_unjittered_view_proj,
                self.camera_history_valid,
                camera.position,
            );
        }

        self.encode_generated_cubemaps(&mut encoder, camera_pos_time[3]);

        // Render up to four distinct visible planar views at half resolution.
        // Coplanar surfaces share one texture-array layer. Each reflection pass
        // still receives the recursion-disabled bind group, so mirrors do not
        // recursively explode when several reflective planes face each other.
        if let Some(world) = self.world.as_ref() {
            let active_pipeline_variant = &world.pipeline_variants[&world.active_pipeline_variant];
            let planar_binding_test =
                self.planar_reflection_debug_mode == PlanarReflectionDebugMode::BindingTest;
            // Same conditions as the main pass's CPU compaction: single-surface,
            // single-state opaque/masked batches in a compact group share one
            // representative bind group, so they can be drawn as one multi-draw.
            let use_reflection_compaction = !planar_binding_test
                && !render_ocean
                && self.gpu_compaction_supported
                && !world.compact_groups.is_empty();
            let use_reflection_inline_grouping =
                !planar_binding_test && !render_ocean && self.gpu_compaction_supported;
            // r_planarReflectionMask A/B: 1 scissors each view to its reflector's
            // screen rectangle; 2 also carves the reflector's screen polygon into
            // depth cleared to near, so early-Z rejects every reflected pixel the
            // mirror never samples. The reflected camera shares main clip space.
            let planar_mask_mode = if planar_binding_test { 0 } else { crate::renderer::planar_reflection_mask() };
            let planar_mask_size = (self.planar_reflection._width, self.planar_reflection._height);
            // Four target texels: texel-floor addressing plus the 3-texel
            // environment filter stay inside the mask.
            let planar_mask_margin = glam::Vec2::new(
                8.0 / planar_mask_size.0 as f32,
                8.0 / planar_mask_size.1 as f32,
            );
            let mut planar_mask_ranges = [None::<(u32, u32)>; PLANAR_REFLECTION_SLOTS];
            if planar_mask_mode == 2 && self.planar_reflection.mask_pipeline.is_some() {
                let mut mask_vertices = Vec::new();
                for (slot, view) in planar_views.iter().enumerate() {
                    let Some(view) = view else { continue };
                    let first = mask_vertices.len();
                    if append_planar_mask_triangles(&world.planar_reflectors, view.plane,
                        view_proj, planar_mask_margin, &mut mask_vertices)
                        && mask_vertices.len() > first
                    {
                        planar_mask_ranges[slot] = Some((first as u32, mask_vertices.len() as u32));
                    }
                }
                if !mask_vertices.is_empty() {
                    self.queue.write_buffer(&self.planar_reflection.mask_vertex_buffer, 0,
                        bytemuck::cast_slice(&mask_vertices));
                }
            }
            // Lake captures draw the map's sky box at infinity first, as the
            // main view does: the BSP sky brushes alone leave every reflected
            // ray that misses them (all sky-extended water outside the map)
            // on the blurred env fallback. The outer box stage in the PVS
            // carries the faces; BSP sky and cloud stages still draw on top.
            let planar_sky_box_batch = self.planar_sky_box_pipelines.as_ref()
                .filter(|_| sky_box_allowed && !planar_binding_test && self.ocean_settings.backend == 3)
                .and_then(|_| {
                    let active = active_batch_selection(world, self.pvs_mode);
                    active.indices.iter().map(|&index| &active.batches[index]).find(|batch| {
                        batch.source.pipeline.class == DrawClass::Sky && batch.source.pipeline.sky_outer
                            && batch.source.pipeline.blend == BlendMode::Opaque
                    })
                });
            let mut reflection_packed = 0_u32;
            for (slot, reflection_view) in planar_views.iter().enumerate() {
                let Some(reflection_view) = reflection_view else {
                    continue;
                };
                let reflection_pipelines = if reflection_view.camera_portal {
                    &active_pipeline_variant.camera_portal_pipelines
                } else { &active_pipeline_variant.reflection_pipelines };
                let reflection_fog_pipelines = if reflection_view.camera_portal {
                    &active_pipeline_variant.camera_portal_fog_pass_pipelines
                } else { &active_pipeline_variant.reflection_fog_pass_pipelines };
                let cluster = reflection_view.cluster.filter(|_| self.pvs_mode != PvsMode::Off);
                // Coarse batches union their pieces' PVS bits. A visible piece
                // can bring geometry from another room into the lake capture.
                let full_lake_indices = cluster
                    .filter(|_| reflection_view.kind == PlanarReflectorKind::Ocean
                        && self.ocean_settings.backend == 3)
                    .and_then(|cluster| world.full_visible_batches_by_cluster.get(cluster));
                let (reflection_batches, indices) = if let Some(indices) = full_lake_indices {
                    (&world.full_batches, indices.as_slice())
                } else {
                    let indices = cluster
                        .and_then(|cluster| world.coarse_visible_batches_by_cluster.get(cluster))
                        .unwrap_or(&world.coarse_all_batches);
                    (&world.coarse_batches, indices.as_slice())
                };
                let reflection_area_mask =
                    if self.pvs_mode == PvsMode::Off || reflection_view.cluster.is_none()
                        || reflection_view.camera_portal {
                        // A remote portal can look into a different area; the
                        // *main* camera's area mask must not hide its geometry.
                        None
                    } else {
                        area_mask
                    };
                // Omit this reflector's own geometry. Other reflective planes
                // render through the recursion-disabled path.
                let selected_range = world.coarse_batches[reflection_view.coarse_batch_index]
                    .source
                    .vertices
                    .clone();
                // Procedural skies are not authored BSP stages. Leave the lake's
                // sky texels empty (alpha -1) so its selected environment fills
                // them, retaining actual reflected geometry and the existing mask.
                let lake_sky = reflection_view.kind == PlanarReflectorKind::Ocean
                    && self.ocean_settings.backend == 3 && self.fast_sky == 0
                    && ((self.sky_backend == 1 && self.blue_water_sky.is_some())
                        || (self.sky_backend == 2 && self.ponlai_relight.environment().is_some()));
                let reflection_visible = |batch: &WorldBatch| {
                    let sky = batch.source.pipeline.class == DrawClass::Sky;
                    !(batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                        && (!sky || (self.fast_sky == 0 && !lake_sky))
                        && (!batch.is_inline_entity || self.draw_inline_models)
                        && !hidden_inline_batch(batch, &world.inline_models)
                        && batch_area_visible(batch, reflection_area_mask)
                        && (!self.face_plane_cull || !batch_face_plane_rejected(
                            batch, reflection_view.camera_position.to_array(),
                        ))
                        && !ocean_suppresses_batch(ocean_owners, batch)
                        // The reflection shader discards every fragment behind
                        // the mirror plane (OpenJK's portal clip plane), so a
                        // batch wholly behind it cannot contribute a pixel.
                        && (sky || !aabb_behind_plane(batch.bounds_min, batch.bounds_max, reflection_view.clip_plane))
                        && batch.source.vertices != selected_range
                        && (sky
                            || aabb_intersects_clip_frustum(
                                batch.bounds_min,
                                batch.bounds_max,
                                reflection_view.cull_view_proj,
                            ))
                };
                let compact_group_of = |position: usize, batch: &WorldBatch| {
                    let group = batch.compact_group? as usize;
                    let same_surface_neighbour = (position > 0
                        && same_world_surface(batch, &reflection_batches[indices[position - 1]]))
                        || indices.get(position + 1).is_some_and(|&next| {
                            same_world_surface(batch, &reflection_batches[next])
                        });
                    (!batch.is_inline_entity
                        && batch.source.pipeline.class != DrawClass::Sky
                        && !same_surface_neighbour)
                        .then_some(group)
                };
                self.reflection_compact_groups.clear();
                if use_reflection_compaction {
                    self.reflection_compact_groups
                        .resize(world.compact_groups.len(), (0, 0));
                    // Two passes keep each group's members contiguous: count,
                    // assign packed offsets, then fill.
                    let mut members = 0_u32;
                    for (position, &batch_index) in indices.iter().enumerate() {
                        let batch = &reflection_batches[batch_index];
                        if let Some(group) = compact_group_of(position, batch) {
                            if reflection_visible(batch) {
                                self.reflection_compact_groups[group].1 += 1;
                                members += 1;
                            }
                        }
                    }
                    if reflection_packed.saturating_add(members) > world.reflection_compact_capacity
                    {
                        self.reflection_compact_groups.clear();
                    } else {
                        let mut next = reflection_packed;
                        for entry in &mut self.reflection_compact_groups {
                            entry.0 = next;
                            next += entry.1;
                            entry.1 = 0;
                        }
                        self.reflection_compact_scratch.clear();
                        self.reflection_compact_scratch
                            .resize(members as usize, DrawIndexedIndirectArgs::zeroed());
                        for (position, &batch_index) in indices.iter().enumerate() {
                            let batch = &reflection_batches[batch_index];
                            let Some(group) = compact_group_of(position, batch) else {
                                continue;
                            };
                            if !reflection_visible(batch) {
                                continue;
                            }
                            let entry = &mut self.reflection_compact_groups[group];
                            let packed = (entry.0 + entry.1 - reflection_packed) as usize;
                            self.reflection_compact_scratch[packed] = DrawIndexedIndirectArgs {
                                index_count: secondary_batch_range(batch)
                                    .end
                                    .saturating_sub(secondary_batch_range(batch).start),
                                instance_count: 1,
                                first_index: secondary_batch_range(batch).start,
                                base_vertex: 0,
                                first_instance: 0,
                            };
                            entry.1 += 1;
                        }
                        if members != 0 {
                            self.queue.write_buffer(
                                &world.reflection_compact_indirect_buffer,
                                u64::from(reflection_packed)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                bytemuck::cast_slice(&self.reflection_compact_scratch),
                            );
                        }
                        reflection_packed += members;
                    }
                }
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA planar reflection"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.planar_reflection.color_views[slot],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(if planar_binding_test {
                                wgpu::Color {
                                    r: 0.0,
                                    g: 1.0,
                                    b: 0.12,
                                    a: 1.0,
                                }
                            } else if self.fast_sky != 0 {
                                self.fast_sky_clear()
                            } else if reflection_view.kind == PlanarReflectorKind::Ocean
                                && self.ocean_settings.backend == 3
                            {
                                // Every unwritten lake texel takes the lake's own sky
                                // (alpha -1), not only under the Blue Water sky. Authored
                                // sky is drawn only on the map's sky brushes, so reflected
                                // rays off sky-extended water outside the map miss it and
                                // would otherwise keep the fog clear colour.
                                wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: -1.0 }
                            } else {
                                self.weather.fog.clear_color()
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.planar_reflection.depth_view,
                        depth_ops: Some(wgpu::Operations {
                            // Masked views clear to the reversed-Z near plane;
                            // only the carved polygon is reset to far.
                            load: wgpu::LoadOp::Clear(if planar_mask_ranges[slot].is_some() {
                                1.0
                            } else {
                                camera_depth_clear()
                            }),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                if planar_mask_mode != 0 {
                    let [x, y, width, height] = planar_mask_scissor(
                        reflection_view.ndc_rect.0,
                        reflection_view.ndc_rect.1,
                        planar_mask_margin,
                        planar_mask_size.0,
                        planar_mask_size.1,
                    );
                    pass.set_scissor_rect(x, y, width, height);
                }
                if let (Some((first, last)), Some(mask_pipeline)) =
                    (planar_mask_ranges[slot], self.planar_reflection.mask_pipeline.as_ref())
                {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(mask_pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(0, self.planar_reflection.mask_vertex_buffer.slice(..));
                    pass.draw(first..last, 0..1);
                }
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.planar_camera_bind_groups[slot], &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(
                    2,
                    if enhanced_world_shader {
                        &world.lighting_bind_group
                    } else {
                        &world.lighting_bind_group_lean
                    },
                    &[],
                );
                let shadow_receiver_bind_group = if world.active_pipeline_variant.ray_traced_shadows
                {
                    self.ray_traced_shadows
                        .as_ref()
                        .map(|rt| &rt.receiver_bind_group)
                        .unwrap_or(&self.shadow_resources.receiver_bind_group)
                } else {
                    &self.shadow_resources.receiver_bind_group
                };
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(3, shadow_receiver_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(4, &self.planar_reflection.reflection_pass_bind_group, &[]);
                if enhanced_world_shader {
                    let ocean_bind_group = self
                        .ocean
                        .as_ref()
                        .filter(|ocean| ocean.native_surface_available())
                        .map(|ocean| &ocean.render_bind_group)
                        .unwrap_or(&self.ocean_inert_bind_group);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(6, ocean_bind_group, &[]);
                }
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                if let (Some(sky), Some((_, faces))) = (
                    planar_sky_box_batch.filter(|_| reflection_view.kind == PlanarReflectorKind::Ocean),
                    self.planar_sky_box_pipelines.as_ref(),
                ) {
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(1, &sky.bind_group, &[]);
                    for face in faces {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(face);
                        if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                        pass.draw(0..6, 0..1);
                    }
                }
                let mut current_pipeline = None;
                // Movers are grouped per draw state exactly like the main pass.
                let inline_grouping =
                    use_reflection_inline_grouping && world.inline_group_count != 0;
                let mut inline_visible = std::mem::take(&mut self.inline_visible_scratch);
                inline_visible.clear();
                if !planar_binding_test {
                    for (reflection_pos, &batch_index) in indices.iter().enumerate() {
                        let batch = &reflection_batches[batch_index];
                        if !reflection_visible(batch) {
                            continue;
                        }
                        if inline_grouping
                            && batch.is_inline_entity
                            && batch.inline_group != u32::MAX
                        {
                            inline_visible.push(batch_index);
                            continue;
                        }
                        if let Some(group) = compact_group_of(reflection_pos, batch)
                            .filter(|_| !self.reflection_compact_groups.is_empty())
                        {
                            // Members share this batch's pipeline state; the
                            // group's representative owns the shared bind group.
                            let (first, count) = self.reflection_compact_groups[group];
                            if count != 0 {
                                let compact = &world.compact_groups[group];
                                let representative = match compact.representative_set {
                                    WorldBatchSet::Coarse => {
                                        &world.coarse_batches[compact.representative_index]
                                    }
                                    WorldBatchSet::Full => {
                                        &world.full_batches[compact.representative_index]
                                    }
                                };
                                if current_pipeline != Some(representative.source.pipeline) {
                                    let Some(pipeline) = reflection_pipelines
                                        .get(&representative.source.pipeline)
                                    else {
                                        continue;
                                    };
                                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                    pass.set_pipeline(pipeline);
                                    current_pipeline = Some(representative.source.pipeline);
                                }
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &representative.bind_group, &[]);
                                if enhanced_world_shader {
                                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                    pass.set_bind_group(
                                        6,
                                        Self::ocean_bind_group_for(
                                            representative,
                                            &self.authored_oceans,
                                            &self.ocean,
                                            &self.ocean_inert_bind_group,
                                        ),
                                        &[],
                                    );
                                }
                                if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                                pass.multi_draw_indexed_indirect(
                                    &world.reflection_compact_indirect_buffer,
                                    u64::from(first)
                                        * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                    count,
                                );
                                self.reflection_compact_groups[group].1 = 0;
                            }
                            continue;
                        }
                        if current_pipeline != Some(batch.source.pipeline) {
                            if let Some(pipeline) = reflection_pipelines
                                .get(&batch.source.pipeline)
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(pipeline);
                            } else {
                                continue;
                            }
                            current_pipeline = Some(batch.source.pipeline);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                        }
                        if !batch.source.fog_only {
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch_secondary(&mut pass, batch, 0..1, ocean_clipmap);
                        }

                        let next_is_same_surface =
                            indices.get(reflection_pos + 1).is_some_and(|&next_index| {
                                same_world_surface(batch, &reflection_batches[next_index])
                            });
                        let surface_writes_depth = indices[..=reflection_pos]
                            .iter()
                            .rev()
                            .map(|&index| &reflection_batches[index])
                            .take_while(|sibling| same_world_surface(batch, sibling))
                            .any(|sibling| sibling.source.pipeline.depth_write);
                        let needs_fog_pass = !next_is_same_surface
                            && batch.source.pipeline.class != DrawClass::Sky
                            // GodotOcean fogs itself (bsp.wgsl apply_ocean_legacy_fog).
                            && !(legacy_ocean && batch.ocean_clipmap.is_some())
                            && batch.source.legacy_fog_pass
                            && self.weather.fog.legacy_uses_separate_pass(
                                batch.source.fog_is_global,
                                batch.source.blend_local_fog_in_stage,
                                batch.source.global_fog_post_eligible,
                                batch.source.legacy_additive_only,
                            )
                            && (batch.source.fog[3] > 0.001
                                || self.weather.fog.legacy_drawfog_value() == 1);
                        if needs_fog_pass {
                            if let Some(fog_pipeline) = reflection_fog_pipelines
                                .get(&(batch.source.pipeline, surface_writes_depth))
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(fog_pipeline);
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if enhanced_world_shader {
                                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                    pass.set_bind_group(
                                        6,
                                        Self::ocean_bind_group_for(
                                            batch,
                                            &self.authored_oceans,
                                            &self.ocean,
                                            &self.ocean_inert_bind_group,
                                        ),
                                        &[],
                                    );
                                }
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch_secondary(&mut pass, batch, 0..1, ocean_clipmap);
                                current_pipeline = None;
                            }
                        }
                    }
                }
                if !inline_visible.is_empty() {
                    let region_base = world.inline_indirect_capacity * (slot as u32 + 1);
                    let packed = pack_inline_draws(
                        &self.queue,
                        reflection_batches,
                        &inline_visible,
                        &mut self.inline_draw_scratch,
                        world.inline_group_count,
                        &world.inline_indirect_buffer,
                        region_base,
                        world.inline_indirect_capacity,
                        true,
                    );
                    let scratch = &self.inline_draw_scratch;
                    // Unpacked fallback: one run per batch, in list order.
                    let fallback: Vec<(u32, u32)> = if packed {
                        Vec::new()
                    } else {
                        (0..inline_visible.len() as u32)
                            .map(|position| (position, 1))
                            .collect()
                    };
                    let runs: &[(u32, u32)] = if packed { &scratch.runs } else { &fallback };
                    let fallback_kinds = if packed {
                        Vec::new()
                    } else {
                        inline_stage_info(reflection_batches, &inline_visible).1
                    };
                    for (run_index, &(first, count)) in runs.iter().enumerate() {
                        let position = if packed {
                            scratch.order[first as usize]
                        } else {
                            first
                        };
                        let batch = &reflection_batches[inline_visible[position as usize]];
                        if current_pipeline != Some(batch.source.pipeline) {
                            let Some(pipeline) = reflection_pipelines
                                .get(&batch.source.pipeline)
                            else {
                                continue;
                            };
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(pipeline);
                            current_pipeline = Some(batch.source.pipeline);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                        }
                        if count == 1 {
                            if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                            pass.draw_indexed(secondary_batch_range(batch).clone(), 0, 0..1);
                        } else {
                            if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                            pass.multi_draw_indexed_indirect(
                                &world.inline_indirect_buffer,
                                u64::from(region_base + first)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                count,
                            );
                        }
                        // Legacy fog redraws every surface whose last stage is in
                        // this run, so the run repeats as one multi-draw.
                        let kind = if packed {
                            scratch.run_class[run_index] as u8 & 3
                        } else {
                            fallback_kinds[position as usize]
                        };
                        if let Some(writes_depth) =
                            inline_run_fog_depth(&self.weather.fog, legacy_ocean, batch, kind)
                        {
                            if let Some(fog_pipeline) = reflection_fog_pipelines
                                .get(&(batch.source.pipeline, writes_depth))
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(fog_pipeline);
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if enhanced_world_shader {
                                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                    pass.set_bind_group(
                                        6,
                                        Self::ocean_bind_group_for(
                                            batch,
                                            &self.authored_oceans,
                                            &self.ocean,
                                            &self.ocean_inert_bind_group,
                                        ),
                                        &[],
                                    );
                                }
                                if count == 1 {
                                    if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                    pass.draw_indexed(secondary_batch_range(batch).clone(), 0, 0..1);
                                } else {
                                    if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                                    pass.multi_draw_indexed_indirect(
                                        &world.inline_indirect_buffer,
                                        u64::from(region_base + first)
                                            * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                        count,
                                    );
                                }
                                current_pipeline = None;
                            }
                        }
                    }
                }
                self.inline_visible_scratch = inline_visible;
                // Portal views render the dynamic scene with a secondary
                // camera, not a BSP-only texture. The first-person body has
                // portal_only=true and is invisible to the main camera.
                let authored_portal = reflection_view.kind == PlanarReflectorKind::Authored;
                self.dynamic_model_renderer.draw_planar_scene_phase(
                    &mut pass, &self.planar_camera_bind_groups[slot], true, authored_portal, !reflection_view.camera_portal);
                self.dynamic_model_renderer.draw_planar_scene_phase(
                    &mut pass, &self.planar_camera_bind_groups[slot], false, authored_portal, !reflection_view.camera_portal);
                drop(pass);
                // Per-view world flares use this reflection's just-rendered depth
                // before the next slot clears the shared depth attachment.
                if self.world_flares_mode != 0 && !frame_probe.skip_legacy_world_effects
                    && competitive_mask & probe::WORLD_FLARES == 0 {
                    let flare_format = crate::renderer::reflections::planar::PLANAR_COLOR_FORMAT;
                    self.world_flares_planar[slot].draw_planar(
                        &self.device,
                        &self.queue,
                        &mut encoder,
                        &self.planar_reflection.color_views[slot],
                        &self.planar_reflection.depth_view,
                        flare_format,
                        reflection_view,
                        self.planar_reflection._width,
                        self.planar_reflection._height,
                        world.visibility.as_ref(),
                        self.pvs_mode != PvsMode::Off,
                        self.weather.fog.legacy_drawfog_value(),
                    );
                }
            }
        }

        // SMAA owns a single-sample color target and resolves it to the
        // swapchain with the reference three-pass SMAA 1x algorithm. Keep it
        // completely out of the frame when disabled. If no renderer post pass
        // is needed, the world can render straight into this target and avoid
        // an otherwise-pointless fullscreen copy.
        if self.smaa_enabled {
            self.ensure_smaa_target();
        }
        // Own a cheap view handle instead of borrowing `self.menu_backdrop`
        // across late mutable HUD/CRT submissions.
        let menu_backdrop_presentation_view = if menu_backdrop_active {
            Some(self
                .menu_backdrop
                .as_ref()
                .expect("menu backdrop resources must exist while active")
                .view.clone())
        } else {
            None
        };
        let direct_presentation_output = menu_backdrop_presentation_view
            .as_ref()
            .unwrap_or(&frame_view);
        // Scene and Scene + HUD run CRT before the native menu/egui layers.
        // Everything with no menu can render straight into the CRT source; with
        // a menu, the backdrop first has to finish composing the scene.
        let crt_scene_target = crt_active && !(crt_everything && menu_backdrop_active);
        let presentation_output = if crt_scene_target {
            crt_view.as_ref().expect("CRT resources must exist while enabled")
        } else {
            direct_presentation_output
        };
        // Computed before the mutable `smaa_target` borrow below starts, since
        // `scene_format()` takes `&self` and the borrow lives until the frame
        // resolves much later.
        let flare_scene_format = if plan.use_post {
            self.scene_format()
        } else {
            self.config.format
        };
        // r_tidewaterFrozen: from above, the slush hides everything under the surface (the water
        // shader paints the cover over all of it), so the fish and the reef stop until the eye goes
        // under (`camera_water_surface`, refreshed above whenever the ocean renders).
        let hidden_under_ice = self.ocean_enabled && self.ocean_settings.backend == 4
            && self.ocean_settings.tidewater.frozen > 0.0
            && self.camera_water_surface <= crate::renderer::NO_WATER_SURFACE;
        if self.ocean_settings.marine_fish && !hidden_under_ice && optical_volumes.is_some() && !frame_probe.skip_legacy_world_effects && !competitive_no_world {
            let sun = self.relit_celestial();
            if let Some(world) = self.world.as_ref() {
                self.marine_fish.prepare(&self.device, &self.queue, self.upstream_shore_source.as_ref(),
                    &world.ocean_surfaces, camera.position, view_proj, render_height, frame_delta, frame_time,
                    sun, flare_scene_format, self.msaa_samples, self.wireframe_mask & ui::wireframe::FISH != 0,
                    self.ocean_settings.marine_fish_density, !self.free_spectator);
            } else { self.marine_fish.clear(); }
        } else { self.marine_fish.pause(); }
        let reef_visible = self.ocean_enabled && self.ocean_settings.reef.enabled() && !collision_world_only && !hidden_under_ice
            && !competitive_no_world && !frame_probe.skip_legacy_world_effects
            && competitive_mask & probe::GRASS == 0 && self.thermal_vision == 0 && !self.shader_complexity_enabled;
        // Set where the ocean copies the opaque scene before its surface, eye above water: the reef glow then tests
        // against that copy, since the scene depth it would test against holds the water surface.
        let mut reef_glow_over_water = false;
        let reef_ao_active = reef_visible && self.ao_fields_enabled && local_occlusion_visible && optical_volumes.is_some();
        // Each metre of water between the eye and a coral or model counts as 1 + this metres of LOD distance.
        let reef_tidewater_ready = self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_medium_ready());
        let reef_water_extra = self.ocean_settings.water_lod_extra(reef_tidewater_ready);
        // The reef's default draw distance: how far the underwater medium lets you see, in metres.
        let reef_visibility = Some(self.ocean_settings.underwater_cull_distance_for_medium(reef_tidewater_ready)
            / crate::ocean::OCEAN_UNITS_PER_METER).filter(|m| m.is_finite() && *m > 0.0).map_or(110.0, |m| m.min(400.0));
        if reef_visible {
            let reef_sun = self.relit_celestial();
            // The authored corals' emissive replays into the JKA glow source when it exists.
            let reef_glow_source = if self.glow_mode.authored() {
                self.targets.authored_glow.as_ref().map(|t| (t._texture.format(), if t.msaa_view.is_some() { self.msaa_samples } else { 1 }))
            } else { None };
            if let Some(world) = self.world.as_mut() {
                if let Some(reef) = world.reef.as_mut() {
                    reef.prepare_frame(&self.device, &self.queue, flare_scene_format, self.msaa_samples,
                        self.ocean_settings.reef, view_proj, camera.position, camera_pos_time[3], reef_sun,
                        world.visibility.as_ref(), world.last_cluster.flatten(), self.pvs_mode != PvsMode::Off, world.view_contents_collision.as_mut(),
                        self.wireframe_mask & ui::wireframe::REEF != 0, &self.shadow_resources.tidewater_receiver, reef_ao_active,
                        self.pbr_enabled && crate::renderer::PBR_PROFILE_MATERIALS,
                        reef_glow_source, (self.bsp_model_lod_scale, self.bsp_model_lod_bias, reef_water_extra, reef_visibility), dive_lamp,
                        self.ocean_settings.blue_water_waves.height, render_height);
                    // Above water the glow tests against the ocean's pre-surface depth copy (see draw_glow).
                    if self.camera_water_surface <= crate::renderer::NO_WATER_SURFACE {
                        if let Some(depth) = self.ocean.as_ref().and_then(|ocean| ocean.opaque_scene_depth()) {
                            reef.prepare_glow_copy(&self.device, depth);
                        }
                    }
                }
            }
        }
        // Only a host-supplied frozen request creates this controller.
        let ponlai_target = crate::renderer::environment::ponlai::bsp_display::Target {
            format: flare_scene_format, samples: self.msaa_samples,
            sdr: !self.hdr_enabled && !self.ponlai_frame_grade_wanted(), frame: self.ponlai_frame_grade_wanted(),
        };
        if let Some(host) = self.ponlai_host.as_mut().filter(|_| self.sky_backend == 2 && self.fast_sky == 0) {
            host.tick(&self.device, &self.queue, &mut self.pipeline_jobs, ponlai_target, &mut self.ponlai_cached_sky,
                self.blue_water_environment.ponlai_night_grade());
        }
        // While the time of day changes the live Ponlai sky draws this camera (live.rs).
        if !preparation_only && self.sky_backend == 2 && self.fast_sky == 0 {
            self.tick_ponlai_live(camera, render_width, render_height);
        }
        // Ponlai owns the BSP sky only when its published cube and target pipeline
        // are both compatible. First-generation and resize must not mask vanilla sky.
        let ponlai_sky_visible = self.sky_backend == 2 && self.fast_sky == 0 && !self.sky_fractal_override
            && !crate::renderer::collision_world_only()
            && self.ponlai_cached_sky.as_ref().is_some_and(|sky| sky.ready(ponlai_target, self.clouds_enabled));
        if ponlai_sky_visible {
            if let Some(sky) = self.ponlai_cached_sky.as_ref() {
                sky.update_camera(&self.queue, view_proj, [render_width, render_height], false);
                if let Some((_, matrix)) = sky_portal_view {
                    sky.update_camera(&self.queue, matrix, [render_width, render_height], true);
                }
            }
        }
        // Evaluate before SMAA mutably borrows self.smaa_target for the rest of
        // the frame. Calling an &self helper after start_frame() triggers E0502.
        let precipitation_haze_mask_active = plan.use_post
            && !plan.gamma_only_post
            && self.precipitation_haze_mask_needed();
        let native_eye_adaptation = self.native_display_mapping_active();
        let auto_exposure_effective = self.effective_auto_exposure_strength() > 0.0;
        // Check before SMAA takes a long-lived mutable borrow of self.smaa_target.
        let native_ui_gamma_active = self.ui_gamma_active();
        // Compute once before SMAA holds a mutable borrow of self.smaa_target.
        // The moon-shadow state is stable for this frame and is used by both
        // Blue Water lighting paths below.
        // Moving models share one live sky gain in Baked and Realtime. The
        // fullscreen sky pass skips those pixels to avoid a second application.
        let sky_world_baked = false;
        let model_sky_world = self.sky_backend != 0 && model_sky_enabled;
        let model_sky_shared_slot = rc_shared_slot;
        // r_skyWorldGainMode calibration; also needs &self, so read before any field borrow below.
        let sky_gain = self.sky_gain_calibration();
        let blue_water_moon_csm_active = shadow_matrices.is_some()
            && (self.blue_water_environment.world_lighting > 0.0
                || self.blue_water_moon_shadow_direction().is_some());
        // At night explicitly override the direct solar light even when there
        // is no visible moon (new moon, moon below horizon, or intensity zero).
        let blue_water_moon_light = self.relight_moon_light();
        // Inline Spout: record the filtered stream HUD + transport now, while
        // `&mut self` is still available (the SMAA borrow below forbids it).
        // Only the scene copy is encoded later, before the local HUD.
        let mut stream_capture = if stream_inline {
            let source = if early_submit || present_copy {
                self.early_present_target.as_ref().map(|target| target.texture.clone())
            } else {
                frame.as_ref().map(|frame| frame.texture.clone())
            };
            source.and_then(|source| {
                let mut stream = std::mem::take(&mut self.stream_output);
                let capture = stream.prepare(self, &source, stream_now);
                self.stream_output = stream;
                capture
            })
        } else { None };
        // Night-toned fastsky clear, taken before `smaa_frame` mutably borrows
        // `self.smaa_target` for the rest of the frame.
        let fast_sky_color = self.fast_sky_clear();
        let ponlai_bloom = self.prepare_ponlai_bloom();
        let mut smaa_frame = if self.smaa_enabled {
            self.smaa_target
                .as_mut()
                .map(|target| target.start_frame(&self.device, &self.queue, presentation_output))
        } else {
            None
        };
        let unwarped_destination: &wgpu::TextureView = match smaa_frame.as_ref() {
            Some(smaa_frame) => smaa_frame,
            None => presentation_output,
        };
        let projection_source = projection.and_then(|_| self.view_projection_gpu.as_ref()
            .and_then(|gpu| gpu.source_view()).cloned());
        let final_output = projection_source.as_ref().unwrap_or(unwarped_destination);
        // RainyGlass is the WGPU equivalent of the upstream GrabPass: normal
        // post first resolves into its private full-resolution source, then the
        // lens pass refracts that finished scene into the real presentation
        // target. HUD/debug/UI remain after it and therefore stay undistorted.
        let rain_glass_active = plan.use_post && self.weather.rain.lens_glass_active();

        self.dynamic_model_renderer.resize_legacy_blend(&self.device,
            render_width,render_height,self.msaa_samples,flare_scene_format);
        crate::renderer::models::legacy_blend::LegacyModelBlend::resize_world(
            &mut self.world_encoded_blend, &self.device, render_width, render_height,
            self.msaa_samples, flare_scene_format,
            legacy_world_possible && !flare_scene_format.is_srgb());
        // While DLSS upscales, the world draws into a render-size target and
        // DLSS fills `scene_view` (window size) for everything after it.
        let scene_output = if plan.use_post {
            self.targets.world_color_view.as_ref().unwrap_or(&self.targets.scene_view)
        } else {
            final_output
        };
        // Same source the world_encoding! encode receives; a mismatch there
        // falls back to a fresh bind group, so this can never bind stale data.
        if let Some(blend) = self.world_encoded_blend.as_mut() {
            let encode_source = if self.msaa_samples > 1 {
                self.targets.msaa_view.as_ref()
            } else {
                Some(scene_output)
            };
            blend.prepare_world_sources(&self.device, encode_source);
        }

        let mut compact_group_drawn = std::mem::take(&mut self.compact_group_scratch);
        let mut face_plane_cull_scratch = std::mem::take(&mut self.face_plane_cull_scratch);
        if let Some(started) = perf_pre_world_started {
            info.perf_encode_pre_world_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        if let Some(started) = perf_remaining_pre_world_started {
            info.perf_pre_world_remaining_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        let perf_scene_started = perf_timing.then(Instant::now);
        // These exclusive subdivisions explain a large `encode_scene_ms` even
        // when the main BSP draw is only one multi_draw_indexed_indirect.
        let perf_scene_branch_started = perf_timing.then(Instant::now);
        let menu_scene_trace = crate::renderer::diagnostics::perf_capture::first_world_frame_trace();
        let mut menu_scene_checkpoint = menu_scene_trace.then(Instant::now);
        self.gpu_profiler
            .write_encoder_timestamp(&mut encoder, GpuPass::World, false);
        // Enhanced paths with scene continuations can postpone the resolve until
        // the final MSAA writer. Keep the simple one-pass path fused as before.
        let mut defer_scene_resolve = false;
        if let Some(world) = &self.world {
            let active_pipeline_variant = &world.pipeline_variants[&world.active_pipeline_variant];
            // SMAA keeps self.smaa_target mutably borrowed until the frame resolves.
            // Borrow only the disjoint shadow fields instead of all of self.
            let world_shadow_receiver_bind_group =
                if world.active_pipeline_variant.ray_traced_shadows {
                    self.ray_traced_shadows
                        .as_ref()
                        .map(|rt| &rt.receiver_bind_group)
                        .unwrap_or(&self.shadow_resources.receiver_bind_group)
                } else {
                    &self.shadow_resources.receiver_bind_group
                };
            let (color_view, resolve_target) = if let Some(msaa_view) = &self.targets.msaa_view {
                (msaa_view, Some(scene_output))
            } else {
                (scene_output, None)
            };
            let original_active = active_batch_selection(world, self.pvs_mode);
            // Preserve the active PVS/AUTO-4 representation. Only the CPU
            // path supports original face-run culling within mixed batches.
            // Geometry that water absorption already hides (see ocean/optics/cull.rs).
            let water_cull = optical_volumes.as_ref().and_then(|_| {
                crate::ocean::optics::WaterCull::new(
                    camera.position.to_array(),
                    &self.water_boxes,
                    world.ocean_masks.as_ref(),
                    self.ocean_settings.underwater_cull_distance_for_medium(plan.use_post && self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_medium_ready())),
                    if self.ocean_settings.backend == 4 {
                        self.ocean.as_ref().filter(|ocean| ocean.backend() == 4)
                            .map_or_else(|| self.ocean_settings.surface_cull_depth(),
                                |ocean| ocean.tidewater_surface_cull_depth().max(self.ocean_settings.surface_cull_depth()))
                    } else { self.ocean_settings.surface_cull_depth() },
                    self.eye_wave_offset,
                )
            });
            // Per-surface water culling needs the CPU partial-draw path; the
            // GPU-driven path keeps the whole-batch test in the loop below.
            let face_cull_cpu = (self.face_plane_cull || water_cull.is_some()) && !self.gpu_driven_enabled
                && competitive_mask & probe::FACE_CULL == 0;
            let camera_position = camera.position.to_array();
            let run_cull = RunCull {
                camera: camera_position,
                face_planes: self.face_plane_cull && competitive_mask & probe::FACE_CULL == 0,
                water: if self.gpu_driven_enabled || competitive_mask & probe::FACE_CULL != 0 {
                    None
                } else { water_cull.as_ref() },
            };
            let selected_indices: &[usize] = if competitive_no_world {
                &[]
            } else if face_cull_cpu
                || (world.has_force_sight_surfaces && !force_sight_on)
            {
                face_plane_cull_scratch.clear();
                for &index in original_active.indices {
                    let batch = &original_active.batches[index];
                    if batch.source.force_sight_only && !force_sight_on {
                        continue;
                    }
                    if !face_cull_cpu {
                        face_plane_cull_scratch.push(index);
                        continue;
                    }
                    let (selection, by_water) = selection_stats(batch, &run_cull);
                    info.world_ocean_culled_triangles += by_water / 3;
                    if selection == FacePlaneSelection::Reject {
                        if by_water > 0 {
                            info.world_ocean_culled += 1;
                        } else {
                            info.world_face_plane_rejected_batches += 1;
                            info.world_face_plane_rejected_triangles +=
                                batch.indexed_range.end.saturating_sub(batch.indexed_range.start) / 3;
                        }
                    } else {
                        face_plane_cull_scratch.push(index);
                    }
                }
                face_plane_cull_scratch.as_slice()
            } else {
                original_active.indices
            };
            // The opt-in sorter changes ONLY the per-frame submission view.
            // All PVS plans, index ranges, indirect recipes and compact-group
            // identities remain immutable. Every later consumer in this frame
            // (fog, transparency, culling, glow) sees the SAME ordered list.
            let pipeline_order = (self.world_sort_mode == 1 && !competitive_no_world
                && competitive_mask & probe::WORLD_SORT == 0).then(|| {
                super::world_sort::pipeline_order(
                    original_active.batches, selected_indices, active_pipeline_variant,
                )
            });
            if let Some((_, stats)) = &pipeline_order {
                info.world_sort_candidates = stats.candidates;
                info.world_sort_runs = stats.runs;
                info.world_sort_moved = stats.moved;
                info.world_sort_binds_before = stats.binds_before;
                info.world_sort_binds_after = stats.binds_after;
            }
            let active = ActiveBatchSelection {
                batches: original_active.batches,
                indices: pipeline_order.as_ref().map_or(selected_indices, |(order, _)| order.as_slice()),
                candidate_count: original_active.candidate_count,
            };
            let glass_capture_needed = glass_capture_needed && (
                active.indices.iter().any(|&index| active.batches[index].source.glass_primary)
                    || self.dynamic_model_renderer.draws.iter().any(|draw| draw.alpha_mode == crate::renderer::DynamicModelAlphaMode::Glass)
                    || self.dynamic_model_renderer.skin_draws.iter().any(|draw| draw.alpha_mode == crate::renderer::DynamicModelAlphaMode::Glass)
            );
            let effective_area_mask = effective_area_mask(world, self.pvs_mode, area_mask);
            // A valid FULL BSP cluster with no sky source is a sealed-sky view.
            // Suppress dome shading and the opaque aerial compute/composite;
            // tables, environment, entity lighting, and weather stay current.
            // Other readers (portals, planar mirrors, water) fail open.
            let blue_water_indoor_skip = native_sky_visible
                && self.pvs_mode != PvsMode::Off && world.visibility.is_some()
                && world.last_cluster.flatten().and_then(|cluster|
                    world.sky_reachable_by_cluster.get(cluster).copied()) == Some(false)
                && sky_portal_view.is_none()
                && !render_ocean && optical_volumes.is_none()
                && !planar_views.iter().any(Option::is_some)
                && !(self.clouds_enabled)
                && self.blue_water_environment.weather_backend != 1;
            // A water reflection or aerial receiver can remain visible when this PVS has no sky polygons.
            // Keep the physical sky's camera/time current; the draw below still uses exact BSP sky admission.
            // Follow the compiled world variant: the shaders that read the uniform.
            let forward_cloud_shadows = world.active_pipeline_variant.forward_cloud_shadows;
            if let Some(atmosphere) = self.blue_water_sky.as_mut() {
                let first_sky_prepare_started = menu_scene_trace.then(Instant::now);
                self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterSkyPrepare, false);
                let key = (render_width, render_height, self.msaa_samples, flare_scene_format);
                let sea_plane = world.ocean_surfaces.iter().max_by(|a, b| {
                    let area = |s: &crate::ocean::OceanSurface| (s.maximum[0] - s.minimum[0]) * (s.maximum[1] - s.minimum[1]);
                    area(a).total_cmp(&area(b))
                }).map_or(0.0, |surface| surface.plane_height);
                atmosphere.set_server_time_ms(
                    self.weather_server_time_ms.map(i64::from), world.weather_anchor,
                );
                // r_cloudShadows 0: no ground-map march at all, and no receiver reads the stale map.
                atmosphere.clouds.set_ground_shadows(self.cloud_shadows_enabled);
                atmosphere.time_live = self.sun_bake_deferred;
                // Authored JKA sky polygons also receive the cached cloud panorama (clouds only).
                atmosphere.set_vanilla_sky_surfaces((self.sky_backend == 0 || self.sky_backend == 2) && self.fast_sky == 0
                    && !(crate::renderer::collision_world_only() && self.world.is_some()));
                // Ponlai's key names its own environment; the atmosphere's is not relit by it.
                if atmosphere.cached_relight_environment_key != cached_relight_environment_key
                    && cached_relight_environment_key.is_some() && self.sky_backend == 1 {
                    atmosphere.sky.refresh_environment();
                    atmosphere.force_relight_environment_update();
                }
                atmosphere.prepare(&self.device, &self.queue, &mut encoder,
                    Some(&mut self.gpu_profiler), self.blue_sky_diag & 2 != 0
                        || !self.blue_water_environment.aerial_perspective,
                    key, camera, jitter,
                    camera_pos_time[3], ocean_sun.direction.map(|value| -value), sea_plane,
                    native_sky_visible && !blue_water_indoor_skip,
                    self.clouds_enabled, self.cloud_coverage,
                    [self.weather_wind.speed, self.weather_wind.direction], self.blue_water_environment, self.cloud_render_resolution.scale(), ocean_sun.intensity, frame_delta, self.weather.rain.native_sheltered(camera.position.to_array()));
                atmosphere.cached_relight_environment_key = cached_relight_environment_key;
                if forward_cloud_shadows {
                    // The vendor writes its shadow uniform in prepare; mirror it
                    // plus the render-to-cloud-space transform for the world pass.
                    let forward = &mut self.shadow_resources.forward_cloud;
                    encoder.copy_buffer_to_buffer(&atmosphere.clouds.shadow().uniforms, 0, &forward.uniform, 0,
                        crate::renderer::lighting::shadow_resources::FORWARD_CLOUD_SOURCE_SIZE);
                    let metres = 1.0 / crate::ocean::OCEAN_UNITS_PER_METER;
                    let transform = [metres, -atmosphere.map_height() * metres, 1.0, 0.0f32];
                    self.queue.write_buffer(&forward.uniform,
                        crate::renderer::lighting::shadow_resources::FORWARD_CLOUD_SOURCE_SIZE,
                        bytemuck::cast_slice(&transform));
                    forward.active = true;
                }
                info.native_thunder.extend(atmosphere.take_thunder());
                if let Some((_, matrix)) = sky_portal_view { atmosphere.write_portal_camera(&self.queue, matrix); }
                self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterSkyPrepare, true);
                if let Some(started) = first_sky_prepare_started {
                    rverbose!(2, "[MAP FIRST SCENE SKY] atmosphere prepare {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                }
            }
            if optical_volumes.is_some() {
                // Reuse the frame's solar snapshot: calling active_sun() here
                // would borrow all of self while SMAA holds smaa_target mutably.
                // The sky's selected key light may be the moon instead.
                let ocean_sky_gains = crate::ocean::night_sky_reflection_gains(
                    ocean_sun.direction[1], self.sky_backend != 2 && (self.sun_override || self.sky_backend == 1));
                // Ponlai frame grade: the dome is physical x 2^EV, the relight atlas and
                // key light physical x SUN_REFERENCE_INTENSITY / (11/16).
                // Field reads only (smaa_target is mutably borrowed); frame_grade() is Some
                // only for a frame-target cube, which ponlai_frame_grade_wanted() selected.
                let ocean_exposure = if self.sky_backend == 2 && self.blue_water_environment.ponlai_frame_grade {
                    self.ponlai_cached_sky.as_ref().filter(|sky| sky.frame_grade().is_some())
                        .and_then(|sky| sky.sky_exposure())
                        .map_or(1.0, |e| e * (11.0 / 16.0) / crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY)
                } else { 1.0 };
                if let Some(ocean) = self.ocean.as_mut().filter(|gpu| gpu.backend() != 0) {
                    ocean.tidewater_exposure = ocean_exposure;
                    ocean.prepare_shorebreak_source(&mut self.pipeline_jobs, &self.device, self.upstream_shore_source.as_ref());
                    ocean.prepare_tidewater_water_variants(&mut self.pipeline_jobs, &self.device);
                    ocean.tidewater_sky_lift = if self.sky_backend == 2 { self.ponlai_relight.water_sky_lift() } else { 1.0 };
                    ocean.tidewater_haze = if self.sky_backend == 2 && self.ocean_settings.tidewater.ponlai_sea {
                        self.ponlai_relight.sea_haze().map(|(view, params)| (view.clone(), *params))
                    } else { None };
                    // Share Godot's *exact* PVS tile admission with the native
                    // Blue Water mesh. An absent cluster means outside the BSP,
                    // NOT "PVS disabled": that case must receive empty tiles.
                    // None is reserved for PVS Off / maps with no vis data.
                    let pvs = if self.pvs_mode == PvsMode::Off || world.visibility.is_none() {
                        [None; crate::ocean::OCEAN_MAX_SURFACES]
                    } else {
                        match world.visibility.as_ref().and_then(|visibility|
                            visibility.cluster_at(scene::jka_position(camera.position.to_array()))) {
                            Some(cluster) => {
                                let visible = world.full_visible_batches_by_cluster.get(cluster)
                                    .map_or(&[][..], |batches| batches.as_slice());
                                world.ocean_pvs_footprints.visible_tiles(visible)
                            }
                            // Outside BSP: unlike an unknown *piece*, an invalid
                            // cluster is definitively not in any water PVS.
                            None => [Some([0; crate::ocean::OCEAN_PRUNE_TILE_AXIS]); crate::ocean::OCEAN_MAX_SURFACES],
                        }
                    };
                    let sky_faces = crate::renderer::visibility::pvs::water_skybox(
                        world, self.pvs_mode, area_mask,
                    ).and_then(|indices| {
                        let views: Option<Vec<_>> = indices.iter().map(|&index| world.textures.get(index).map(|image| &image.view)).collect();
                        views.and_then(|views| views.try_into().ok())
                    });
                    let first_native_surface_started = menu_scene_trace.then(Instant::now);
                    let native_prepare_started = perf_timing.then(Instant::now);
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::OceanPrepare, false);
                    ocean.prepare_original_surface(&self.device, &self.queue, &mut encoder, camera,
                        (render_width, render_height, self.msaa_samples, flare_scene_format),
                        jitter, frame_delta, self.taa_frame_index,
                        self.wireframe_mask & ui::wireframe::OCEAN != 0,
                        self.ocean_settings.backend == 2
                            && self.ocean_settings.blue_water_underwater_mode == 4
                            && self.ocean_settings.hybrid_waterline_debug == 3,
                        &pvs, self.ocean_extension_mask, sky_faces,
                        &self.ocean_optics.water_distance, self.camera_water_surface,
                        match self.camera_water { crate::renderer::CameraWater::Air { slot } => Some(slot), _ => None },
                        // r_tidewaterPonlaiSea: the sea reflects Ponlai's seen panorama, as upstream's does.
                        if self.sky_backend == 2 && self.ocean_settings.backend == 4 && self.ocean_settings.tidewater.ponlai_sea { self.ponlai_relight.sea_environment() }
                            else if self.sky_backend == 2 { self.ponlai_relight.environment() }
                            else { self.blue_water_sky.as_ref().filter(|_| self.sun_override || self.sky_backend == 1).map(|sky| sky.sky.environment()) },
                        if self.sky_backend == 2 { self.ponlai_relight.water_light() }
                            else { self.blue_water_sky.as_ref().filter(|_| self.sun_override || self.sky_backend == 1).map(|sky| sky.sky.light()) },
                        ocean_sky_gains,
                        self.blue_water_sky.as_ref().filter(|_| self.sky_backend == 1).map(|sky| &sky.aerial),
                        self.blue_water_sky.as_ref().filter(|_| self.clouds_enabled && self.cloud_shadows_enabled).map(|sky| sky.clouds.shadow()), optical_volumes.as_ref().expect("active water volumes"),
                        godot_receiver_live.then_some(&self.ocean_optics.receiver_color), self.weather.fog.legacy_self_fog(),
                        if self.blue_water_environment.weather_backend == 1 { self.blue_water_environment.rain } else { 0.0 },
                        &mut info.ocean.native_cpu, perf_timing, frame_time,
                        self.planar_reflection.active.then_some((&self.planar_reflection._color_array_view,
                            &self.planar_reflection._sampler, &self.planar_slot_history)),
                        Some(self.ocean_optics.submerged_scene()),
                        self.ocean_settings.interaction.then_some(&self.ocean_interaction.render),
                        self.river_ninja_entities.as_deref().map(Vec::as_slice).unwrap_or(&[]),
                        |coast| super::super::live_river::load_ninja_ocean_assets(&self.device,&self.queue,&self.base,self.detail_texture_game.as_deref(),coast),
                        &self.ocean_vortices,
                        || super::super::live_river::load_ninja_vortex_assets(&self.device, &self.queue, &self.base, self.detail_texture_game.as_deref()),
                        &mut self.gpu_profiler);
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::OceanPrepare, true);
                    if let Some(started) = native_prepare_started {
                        info.ocean.native_cpu.prepare_ms += started.elapsed().as_secs_f64() * 1000.0;
                    }
                    if let Some(started) = first_native_surface_started {
                        rverbose!(2, "[MAP FIRST SCENE OCEAN] prepare_original_surface {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                    }
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterCausticsCompute, false);
                    ocean.prepare_original_caustics(&mut encoder);
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterCausticsCompute, true);
                    ocean.prepare_original_probe(&mut encoder);
                    if ninja_ocean && !ocean_sim_hidden {
                        ocean.encode_eye_wave_probe(
                            &self.device, &self.queue, &mut encoder,
                            camera.position.to_array(), self.eye_wave_slot,
                        );
                        ocean.encode_fishing_wave_probe(&self.device,&self.queue,&mut encoder);
                    }
                }
            }
            if ninja_ocean {
                ocean_owners = self.ocean.as_ref()
                    .map_or(0, crate::ocean::OceanGpu::ninja_surface_owners);
            }
            if let Some(atmosphere) = self.blue_water_sky.as_mut().filter(|_| self.sky_backend == 1 || self.blue_water_environment.world_lighting > 0.0 || self.blue_water_environment.weather_backend==1 || (self.clouds_enabled)) {
                let probe = self.ocean.as_ref().filter(|ocean|ocean.backend()!=0).and_then(|ocean| ocean.original_underwater_probe());
                let first_atmosphere_render_started = menu_scene_trace.then(Instant::now);
                atmosphere.render_image(&self.device, &self.queue, &mut encoder, probe);
                if let Some(started) = first_atmosphere_render_started {
                    rverbose!(2, "[MAP FIRST SCENE SKY] atmosphere render_image {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                }
            }
            if let Some(started) = menu_scene_checkpoint.take() {
                rverbose!(2, "[MAP FIRST SCENE CHECKPOINT] scene entry -> sky/native ocean {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                menu_scene_checkpoint = Some(Instant::now());
            }
            info.world_pvs_batches = u32::try_from(active.indices.len()).unwrap_or(u32::MAX);
            if capture_api_calls {
                info.perf_world_material_stages =
                    vec![crate::renderer::api::WorldStagePerf::default(); world.material_debug.entries.len()];
                info.perf_world_cpu_visibility = !self.gpu_driven_enabled;
                for mover in &world.inline_models {
                    match mover.uploaded {
                        Some(Some(_)) => info.perf_inline_models_active += 1,
                        Some(None) => info.perf_inline_models_hidden += 1,
                        None => info.perf_inline_models_uninitialized += 1,
                    }
                }
            }

            // OpenJK batches visible drawsurfs by shader/fog state after BSP/PVS
            // visibility has been resolved. Mirror that submission property on
            // the normal CPU-culling path with our existing same-state groups:
            // retain per-batch frustum precision, then pack only safe, single-
            // stage opaque/masked survivors into indirect multi-draws. Authored
            // multi-stage and transparent ordering remains on the conservative
            // per-draw path.
            let use_cpu_compaction = !collision_world_only && !competitive_no_world
                && competitive_mask & probe::CPU_COMPACTION == 0
                && !self.gpu_driven_enabled
                && !render_ocean
                && self.gpu_compaction_supported
                && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off
                && !world.compact_groups.is_empty();
            if use_cpu_compaction {
                info.world_cpu_compaction_active = true;
                let compact_capacity = world
                    .compact_groups
                    .iter()
                    .map(|group| group.output_base.saturating_add(group.max_count))
                    .max()
                    .unwrap_or(0) as usize;
                self.cpu_compact_indirect_scratch
                    .resize(compact_capacity.max(1), DrawIndexedIndirectArgs::zeroed());
                self.cpu_compact_count_scratch
                    .resize(world.compact_groups.len().max(1), 0);
                self.cpu_compact_count_scratch.fill(0);

                for (active_pos, &batch_index) in active.indices.iter().enumerate() {
                    let batch = &active.batches[batch_index];
                    if batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug) {
                        continue;
                    }
                    let Some(group_index) = batch.compact_group.map(|value| value as usize) else {
                        continue;
                    };
                    if face_cull_cpu && run_cull.water.is_some() && face_plane_selection(batch, &run_cull) == FacePlaneSelection::Partial {
                        // This member will be drawn as filtered subranges below.
                        // Do not also upload it into its group's multi-draw.
                        continue;
                    }
                    if batch.is_inline_entity
                        || !batch_area_visible(batch, effective_area_mask)
                        || batch.source.pipeline.class == DrawClass::Sky
                        || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                    {
                        continue;
                    }
                    let previous_same = active_pos > 0
                        && same_world_surface(
                            batch,
                            &active.batches[active.indices[active_pos - 1]],
                        );
                    let next_same = active
                        .indices
                        .get(active_pos + 1)
                        .is_some_and(|&next_index| {
                            same_world_surface(batch, &active.batches[next_index])
                        });
                    if previous_same || next_same {
                        if capture_api_calls {
                            info.world_cpu_compact_multistage_excluded_batches += 1;
                        }
                        continue;
                    }
                    let Some(group) = world.compact_groups.get(group_index) else {
                        continue;
                    };
                    let count = self.cpu_compact_count_scratch[group_index];
                    if count >= group.max_count {
                        continue;
                    }
                    let output = group.output_base.saturating_add(count) as usize;
                    let Some(slot) = self.cpu_compact_indirect_scratch.get_mut(output) else {
                        continue;
                    };
                    *slot = DrawIndexedIndirectArgs {
                        index_count: batch
                            .indexed_range
                            .end
                            .saturating_sub(batch.indexed_range.start),
                        instance_count: 1,
                        first_index: batch.indexed_range.start,
                        base_vertex: 0,
                        first_instance: 0,
                    };
                    self.cpu_compact_count_scratch[group_index] = count.saturating_add(1);
                    if capture_api_calls {
                        info.world_cpu_compact_visible_members += 1;
                    }
                }

                if capture_api_calls {
                    info.world_cpu_compact_singleton_groups = self.cpu_compact_count_scratch
                        .iter().filter(|&&count| count == 1).count() as u32;
                }
                if compact_capacity != 0 {
                    let args: &[u8] = bytemuck::cast_slice(
                        &self.cpu_compact_indirect_scratch[..compact_capacity],
                    );
                    let counts: &[u8] = bytemuck::cast_slice(
                        &self.cpu_compact_count_scratch[..world.compact_groups.len()],
                    );
                    let unchanged = self.cpu_compact_uploaded.as_ref().is_some_and(|(buffer, bytes)| {
                        *buffer == world.compact_indirect_buffer
                            && bytes.len() == args.len() + counts.len()
                            && bytes[..args.len()] == *args
                            && bytes[args.len()..] == *counts
                    });
                    if !unchanged {
                        self.queue.write_buffer(&world.compact_indirect_buffer, 0, args);
                        self.queue.write_buffer(&world.compact_count_buffer, 0, counts);
                        let (_, bytes) = self.cpu_compact_uploaded.get_or_insert_with(|| {
                            (world.compact_indirect_buffer.clone(), Vec::new())
                        });
                        bytes.clear();
                        bytes.extend_from_slice(args);
                        bytes.extend_from_slice(counts);
                        self.cpu_compact_uploaded.as_mut().unwrap().0 = world.compact_indirect_buffer.clone();
                    }
                }
            }

            // Sky portal view (OpenJK renders it before the main scene and the
            // main view sky surfaces then draw nothing). It owns its own PVS
            // cluster and depth; the main pass loads its color.
            let sky_portal_drawn = if let Some((portal_position, portal_view_proj)) =
                sky_portal_view
            {
                let cluster = world.visibility.as_ref().and_then(|vis| {
                    vis.cluster_at(scene::jka_position(portal_position.to_array()))
                });
                // Do not use coarse batches in the sky-portal view. Their PVS
                // bitset is the OR of all merged BSP polygons: a single visible
                // beach_sky polygon can pull in a remote sky from another area.
                // FULL keeps the exact per-piece PVS and still shares vertex /
                // index buffers and materials with the ordinary world path.
                let (portal_batches, indices): (&[WorldBatch], &[usize]) =
                    if !world.full_batches.is_empty() {
                        let indices = match cluster {
                            Some(cluster) if self.pvs_mode != PvsMode::Off => world
                                .full_visible_batches_by_cluster
                                .get(cluster)
                                .unwrap_or(&world.full_all_batches),
                            _ => &world.full_all_batches,
                        };
                        (&world.full_batches, indices)
                    } else {
                        let indices = match cluster {
                            Some(cluster) if self.pvs_mode != PvsMode::Off => world
                                .coarse_visible_batches_by_cluster
                                .get(cluster)
                                .unwrap_or(&world.coarse_all_batches),
                            _ => &world.coarse_all_batches,
                        };
                        (&world.coarse_batches, indices)
                    };
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                // r_cloudPortalDepth 2: the portal pass writes the texture the
                // cloud passes read, instead of the depth the main pass clears.
                let portal_pass_depth_view = if portal_pass_uses_target {
                    self.portal_depth.target_view().unwrap_or(&self.targets.depth_view)
                } else {
                    &self.targets.depth_view
                };
                let mut sky_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA sky portal"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            // Mode 2 must also bypass the sky-portal prepass
                            // clear, not just the later primary world clear.
                            load: if self.color_clear_mode == 2 {
                                wgpu::LoadOp::Load
                            } else {
                                wgpu::LoadOp::Clear(if self.fast_sky != 0 {
                                    fast_sky_color
                                } else {
                                    self.weather.fog.clear_color()
                                })
                            },
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: portal_pass_depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(camera_depth_clear()),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut sky_pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                sky_pass.set_bind_group(0, &self.sky_portal_camera_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                sky_pass.set_bind_group(
                    2,
                    if enhanced_world_shader {
                        &world.lighting_bind_group
                    } else {
                        &world.lighting_bind_group_lean
                    },
                    &[],
                );
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                sky_pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                sky_pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                if enhanced_world_shader {
                    let ocean_bind_group = self
                        .ocean
                        .as_ref()
                        .filter(|ocean| ocean.native_surface_available())
                        .map(|ocean| &ocean.render_bind_group)
                        .unwrap_or(&self.ocean_inert_bind_group);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    sky_pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    sky_pass.set_bind_group(6, ocean_bind_group, &[]);
                }
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                sky_pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                sky_pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                sky_pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                let mut current_pipeline = None;
                // TaystJK CG_DrawSkyBoxPortal calls CG_AddPacketEntities(qtrue):
                // the server marks each eligible entity with isPortalEnt. BSP
                // inline movers are already skinned/posed by the normal CGame
                // upload. Render exactly these instances in the portal's camera,
                // NOT all movers and NOT only the main-camera PVS candidates.
                // Each instance has its own surface ranges even when several
                // movers share the same BSP model handle.
                let portal_inline_indices = world.inline_models.iter()
                    .filter(|model| self.draw_inline_models
                        && sky_portal_inline_eligible(model.uploaded))
                    .flat_map(|model| {
                        if !world.full_batches.is_empty() {
                            model.full_batches.iter().copied()
                        } else {
                            model.coarse_batches.iter().copied()
                        }
                    });
                let portal_candidates = indices.iter().copied()
                    // World PVS tables can also include inline stages. Those
                    // must be considered exactly once, through the independent
                    // per-instance isPortalEnt selection below.
                    .filter(|&i| !portal_batches[i].is_inline_entity)
                    .chain(portal_inline_indices);
                // Mode 1 replays the survivors depth-only below; no allocation
                // otherwise.
                let mut portal_depth_candidates: Vec<usize> = Vec::new();
                for batch_index in portal_candidates {
                    let batch = &portal_batches[batch_index];
                    if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                        || (batch.is_inline_entity && (
                            !self.draw_inline_models
                            || !world.inline_models.get(batch.inline_model_slot as usize)
                                .is_some_and(|model| sky_portal_inline_eligible(model.uploaded))
                        ))
                        || ocean_suppresses_batch(ocean_owners, batch)
                        || ((batch.is_inline_entity || batch.source.pipeline.class != DrawClass::Sky)
                            && !aabb_intersects_clip_frustum(
                                batch.bounds_min,
                                batch.bounds_max,
                                portal_view_proj,
                            ))
                    {
                        continue;
                    }
                    if portal_depth_mode == 1 {
                        portal_depth_candidates.push(batch_index);
                    }
                    if (ponlai_sky_visible || (self.sky_backend == 1 && self.blue_water_sky.is_some())) && batch.source.pipeline.class == DrawClass::Sky && !batch.is_inline_entity {
                        continue;
                    }
                    if current_pipeline != Some(batch.source.pipeline) {
                        let Some(pipeline) = active_pipeline_variant
                            .pipelines
                            .get(&batch.source.pipeline)
                        else {
                            continue;
                        };
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        sky_pass.set_pipeline(pipeline);
                        current_pipeline = Some(batch.source.pipeline);
                    }
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    sky_pass.set_bind_group(1, &batch.bind_group, &[]);
                    if enhanced_world_shader {
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        sky_pass.set_bind_group(
                            6,
                            Self::ocean_bind_group_for(
                                batch,
                                &self.authored_oceans,
                                &self.ocean,
                                &self.ocean_inert_bind_group,
                            ),
                            &[],
                        );
                    }
                    if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                    draw_world_batch_secondary(&mut sky_pass, batch, 0..1, None);
                }
                let physical_portal_bound = if ponlai_sky_visible {
                    self.ponlai_cached_sky.as_ref().is_some_and(|sky| sky.bind(&mut sky_pass, true))
                } else {
                    self.blue_water_sky.as_ref().filter(|_| self.sky_backend == 1 || self.clouds_enabled)
                        .is_some_and(|atmosphere| if self.sky_backend == 2 { atmosphere.bind_clouds_only(&mut sky_pass, true) } else { atmosphere.bind_portal(&mut sky_pass) })
                };
                if physical_portal_bound {
                    for &index in indices {
                        let batch = &portal_batches[index];
                        if !batch.is_inline_entity && batch.source.pipeline.class == DrawClass::Sky
                            && !(batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug)) {
                            draw_world_batch_secondary(&mut sky_pass, batch, 0..1, None);
                        }
                    }
                }
                if ponlai_sky_visible && self.clouds_enabled && self.blue_water_sky.as_ref().is_some_and(|s| s.bind_clouds_only(&mut sky_pass, true)) {
                    for &index in indices {
                        let batch = &portal_batches[index];
                        if !batch.is_inline_entity && batch.source.pipeline.class == DrawClass::Sky
                            && !(batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug)) {
                            draw_world_batch_secondary(&mut sky_pass, batch, 0..1, None);
                        }
                    }
                }
                drop(sky_pass);
                if self.world_flares_mode != 0 && !frame_probe.skip_legacy_world_effects
                    && competitive_mask & probe::WORLD_FLARES == 0 {
                    let flare_format = flare_scene_format;
                    self.world_flares_sky.draw_sky(
                        &self.device,
                        &self.queue,
                        &mut encoder,
                        color_view,
                        portal_pass_depth_view,
                        flare_format,
                        self.msaa_samples,
                        portal_position,
                        portal_view_proj,
                        camera,
                        render_width,
                        render_height,
                        world.visibility.as_ref(),
                        self.pvs_mode != PvsMode::Off,
                        self.weather.fog.legacy_drawfog_value(),
                    );
                }
                // r_cloudPortalDepth 1: depth-only replay of the portal batches
                // into the texture the cloud passes read. Opaque and alpha-tested
                // depth writers only, matching the main linear-depth prepass.
                if portal_depth_mode == 1 {
                    if let Some(portal_depth_view) = self.portal_depth.target_view() {
                        if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                        let mut depth_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("JKA sky portal cloud depth"),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: portal_depth_view,
                                depth_ops: Some(wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(camera_depth_clear()),
                                    store: wgpu::StoreOp::Store,
                                }),
                                stencil_ops: None,
                            }),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                            multiview_mask: None,
                        });
                        depth_pass.set_bind_group(0, &self.sky_portal_camera_bind_group, &[]);
                        depth_pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        depth_pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        depth_pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        let mut current_is_mask: Option<bool> = None;
                        for &batch_index in &portal_depth_candidates {
                            let batch = &portal_batches[batch_index];
                            if batch.source.pipeline.class == DrawClass::Sky
                                || batch.source.pipeline.deform_move
                                || !batch.source.pipeline.depth_write
                                || batch.source.pipeline.depth_equal
                            {
                                continue;
                            }
                            let is_mask = match batch.source.pipeline.class {
                                DrawClass::Opaque => false,
                                DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => true,
                                _ => continue,
                            };
                            if current_is_mask != Some(is_mask) {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                depth_pass.set_pipeline(if is_mask {
                                    &self.hiz_prepass_mask_pipeline
                                } else {
                                    &self.hiz_prepass_pipeline
                                });
                                current_is_mask = Some(is_mask);
                            }
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            depth_pass.set_bind_group(1, &batch.bind_group, &[]);
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch_secondary(&mut depth_pass, batch, 0..1, None);
                        }
                    }
                }
                true
            } else {
                false
            };
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            // Keep the cloned QuerySet alive for the full render-pass lifetime.
            // Blend the authored source against encoded destination values.
            // SDR aliases share storage, including individual MSAA samples.
            // Shitter/no-world draw no authored world batch, so they must not
            // create the per-frame display-space alias view or drop the stats query.
            let encoded_world = !collision_world_only && !competitive_no_world
                && (flare_scene_format.is_srgb() || self.world_encoded_blend.is_some())
                && !active_pipeline_variant.encoded_world_pipelines.is_empty();
            // All these continuations operate on the original MSAA color/depth,
            // not scene_output. Shader-complexity retains its old debug path.
            defer_scene_resolve = resolve_target.is_some() && !self.shader_complexity_enabled
                && (optical_volumes.is_some() || glass_capture_needed || force_shockwave_present
                    || (encoded_world && active.indices.iter().any(|&index| {
                        let batch = &active.batches[index];
                        (batch.source.pipeline.class == DrawClass::Transparent || batch.is_inline_entity)
                            && active_pipeline_variant.encoded_world_pipelines.contains_key(&batch.source.pipeline)
                    }))
                    || blue_water_color_reader || (self.clouds_enabled)
                    || self.blue_water_environment.weather_backend == 1
                    || self.weather.fog.legacy_global_fog_active()
                    || (self.river_surface.is_some() && !self.live_rivers.is_empty())
                    || (self.ocean_enabled && self.ocean.as_ref().is_some_and(|gpu| gpu.original_spindrift_active())));
            let resolve_target = if defer_scene_resolve { None } else { resolve_target };
            // Bounds are only used on the floating-point transfer path. Avoid
            // uncertain projection/geometry paths (including developer probes).
            let can_bound_world_transfers = encoded_world && self.world_encoded_blend.is_some()
                && self.msaa_samples > 1 && !world.active_pipeline_variant.surface_deformation
                && !self.gpu_driven_enabled && self.studio_world_viewport.is_none()
                && tile_cost::probe_rect(render_width, render_height).is_none();
            // Inline movers keep full-frame transfers. Once the exact static
            // transparency queues are selected, bound each queue separately.
            let mut world_transfer_rect = None;
            // A hardware query cannot span attachment/pass transitions. Avoid
            // reporting a partial world sample or changing the image to profile it.
            let stats_query = if encoded_world { None } else { self.frame_time_graph.stats_query_set() };
            let encoded_alias = |view: &wgpu::TextureView| view.texture().create_view(&wgpu::TextureViewDescriptor {
                label: Some("JKA world display-space alias"),
                format: Some(flare_scene_format.remove_srgb_suffix()),
                ..Default::default()
            });
            // Created on the first switch into encoded blending, not every frame.
            let mut encoded_color_view: Option<wgpu::TextureView> = None;
            let mut encoded_world_active = false;
            // With BSP global fog, distanceCull clips world geometry that the
            // skybox does not cover; OpenJK always clears to the fog colour then.
            info.perf_world_skip_clear = skip_world_color_clear(
                self.color_clear_mode, self.fast_sky, sky_portal_drawn,
                world.sky_covers_background && !self.weather.fog.has_global_fog(),
            );
            info.perf_world_clear = !info.perf_world_skip_clear;
            if let Some(started) = perf_scene_branch_started {
                info.perf_scene_before_world_ms = started.elapsed().as_secs_f64() * 1000.0;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        // Mode 1 conservatively skips beneath authored sky.
                        // Mode 2 always skips, including fast sky; uncovered
                        // pixels are intentionally left without a defined fill.
                        load: if info.perf_world_skip_clear {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(if self.fast_sky != 0 {
                                fast_sky_color
                            } else {
                                self.weather.fog.clear_color()
                            })
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(camera_depth_clear()),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::WorldMainPass, false);
            tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            // Opt-in WGPU 30 hardware pipeline stats for the primary BSP pass.
            // This is one draw-pass scope, not a whole-frame texture counter.
            if let Some(query) = stats_query.as_ref() {
                pass.begin_pipeline_statistics_query(query, 0);
            }
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(
                2,
                if enhanced_world_shader {
                    rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                } else {
                    &world.lighting_bind_group_lean
                },
                &[],
            );
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
            if enhanced_world_shader {
                let ocean_bind_group = self
                    .ocean
                    .as_ref()
                    .filter(|ocean| ocean.native_surface_available())
                        .map(|ocean| &ocean.render_bind_group)
                    .unwrap_or(&self.ocean_inert_bind_group);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(6, ocean_bind_group, &[]);
            }
            if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
            pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
            if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
            pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
            if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
            pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            if collision_world_only && !competitive_no_world {
                if let Some(pipeline) = self.collision_world_pipeline.as_ref() {
                    let orange = world.native_grid_draw.as_ref().filter(|d| d.count != 0);
                    let textured = pipeline.textured.as_ref();
                    if let Some(textured) = textured {
                        pass.set_bind_group(1, &textured.bind_group, &[]);
                        if capture_api_calls {
                            info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1);
                        }
                        // Draw gray walkable surfaces first. Strict depth test
                        // makes any exact coplanar decorative duplicates unable
                        // to overwrite the walkable face with orange.
                        let packed = if world.shitter_precomputed_active {
                            world.shitter_precomputed_vertices.as_ref().zip(textured.precomputed.as_ref())
                        } else { None };
                        let mut packed_bound = false;
                        for (grid, draw, original_shader) in [
                            (1, world.native_grid_draw_gray.as_ref(), &textured.gray_pipeline),
                            (0, orange, &textured.pipeline),
                        ] {
                            let static_draw = draw.filter(|d| d.count != 0);
                            let inline_draw = packed.and_then(|_| world.shitter_inline_draw[grid].as_ref())
                                .filter(|d| d.count != 0);
                            for (draw, use_packed) in [(static_draw, packed.is_some()), (inline_draw, false)] {
                                let Some(draw) = draw else { continue; };
                                let shader = if use_packed { &packed.expect("packed pipeline").1[grid] } else { original_shader };
                                if packed_bound != use_packed {
                                    let buffer = if use_packed { packed.expect("packed vertices").0 } else { &world.vertex_buffer };
                                    pass.set_vertex_buffer(0, buffer.slice(..));
                                    packed_bound = use_packed;
                                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer += 1; }
                                }
                                pass.set_pipeline(shader);
                                pass.multi_draw_indexed_indirect(&draw.buffer, 0, draw.count);
                                info.world_encoded_batches += draw.count;
                                info.world_multidraw_groups += 1;
                                info.world_multidraw_batches += draw.count;
                                if capture_api_calls {
                                    info.perf_encode_calls.set_pipeline += 1;
                                    info.perf_encode_calls.multi_draw_indexed_indirect_count += 1;
                                }
                            }
                        }
                        if packed_bound {
                            pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                            if capture_api_calls { info.perf_encode_calls.set_vertex_buffer += 1; }
                        }
                    }
                }
            }
            let mut current_pipeline = None;
            macro_rules! world_encoding {
                ($encoded:expr) => {{
                    let requested = $encoded && encoded_world;
                    if requested != encoded_world_active {
                        drop(pass);
                        if requested && encoded_color_view.is_none() && flare_scene_format.is_srgb() {
                            encoded_color_view = Some(encoded_alias(color_view));
                        }
                        if let Some(blend) = &self.world_encoded_blend {
                            if requested { blend.encode_world(&self.device, &mut encoder,
                                if self.msaa_samples > 1 { color_view } else { scene_output }, &self.targets.depth_view, world_transfer_rect); }
                            else { blend.decode_world(&self.device, &mut encoder, color_view, world_transfer_rect); }
                        }
                        pass = crate::renderer::world::legacy_blend::resume(
                            &mut encoder,
                            if requested { encoded_color_view.as_ref().unwrap_or_else(|| self.world_encoded_blend.as_ref().unwrap().color_view()) } else { color_view },
                            // Encoded passes never resolve; normal passes follow the scene schedule.
                            if requested { None } else { resolve_target },
                            &self.targets.depth_view, world, &self.camera_bind_group,
                            if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean },
                            world_shadow_receiver_bind_group, &self.planar_reflection.bind_group,
                            enhanced_world_shader.then_some(&self.ocean_optics.bind_group),
                            enhanced_world_shader.then_some(&self.ocean_inert_bind_group));
                        tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                        current_pipeline = None;
                        encoded_world_active = requested;
                        if capture_api_calls {
                            let transfers = if self.world_encoded_blend.is_some() { 1 } else { 0 };
                            info.perf_encode_calls.render_passes += 1 + transfers;
                            info.perf_encode_calls.draw += transfers;
                            info.perf_encode_calls.set_pipeline += transfers;
                            info.perf_encode_calls.set_bind_group += transfers;
                            info.perf_encode_calls.set_bind_group += if enhanced_world_shader { 6 } else { 4 };
                            info.perf_encode_calls.set_vertex_buffer += 2;
                            info.perf_encode_calls.set_index_buffer += 1;
                        }
                    }
                }};
            }
            let mut blood_clouds_pending = ninja_blood_active && self.ninja_blood.has_clouds();
            macro_rules! draw_blood_clouds {
                () => {
                    world_encoding!(false);
                    if self.ninja_blood.draw(&mut pass, true) {
                        current_pipeline = None;
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(2, if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean }, &[]);
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        if enhanced_world_shader { pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]); }
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    }
                };
            }
            // Grass no longer interleaves mid-loop (see the comment at its one
            // remaining call site below), so this never flips true inside the
            // loop; it only gates that single post-loop draw.
            let grass_drawn = false;
            let mut snow_shell_pending = world.active_pipeline_variant.surface_deformation
                && self.surface_deformation.shell_enabled();
            let mut ninja_berms_pending = ninja_snow_berms_active;
            let fluid_patches_drawn = self.ninja_lava.patches_wanted() || self.ninja_slime.patches_wanted();
            let mut ninja_lava_pending = ninja_lava_active || ninja_slime_active || fluid_patches_drawn;
            // A separate OpenJK-style fog redraw must occur after the final
            // material stage of each surface. GPU compaction can merge/reorder
            // those stages, so keep it only when this frame needs no fog pass.
            // Depth-writing global-fog surfaces are fogged by the fullscreen
            // legacy global fog pass in both modes, so a global-fog-only map
            // keeps compaction.
            let separate_legacy_fog_pass = match self.weather.fog.legacy_drawfog_value() {
                1 | 2 => active.indices.iter().any(|&batch_index| {
                    let batch = &active.batches[batch_index];
                    batch.source.fog[3] > 0.001
                        && (!batch.source.fog_is_global || !batch.source.global_fog_post_eligible)
                }),
                _ => false,
            };
            let use_compaction = !collision_world_only && self.gpu_driven_enabled
                && !render_ocean
                // Compact groups share one representative material bind group.
                // Legacy carries a per-draw source-triangle base in that bind
                // group, so compacting different source ranges would alias the
                // OpenJK-style surface dlight masks. Keep Legacy correct until
                // compaction has an explicit per-draw metadata index.
                && self.dynamic_lights_mode != DynamicLightsMode::Legacy
                && self.gpu_compaction_supported
                && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off
                && !separate_legacy_fog_pass
                && !world.compact_groups.is_empty();
            compact_group_drawn.clear();
            compact_group_drawn.resize(world.compact_groups.len(), false);
            // Movers are drawn after the world/grass as one multi-draw per draw
            // state (see `plan_inline_runs`); GPU-driven culling, the ocean,
            // underwater optics and planar debug views keep the ordered path.
            let inline_grouping = !self.gpu_driven_enabled
                && !render_ocean
                && self.gpu_compaction_supported
                && optical_volumes.is_none()
                && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off
                && world.inline_group_count != 0;
            let mut inline_visible = std::mem::take(&mut self.inline_visible_scratch);
            inline_visible.clear();
            // Alpha-blended BSP stages must render AFTER opaque dynamic models:
            // transparent world shaders (e.g. lakewater_other) do not write depth,
            // so rendering a medpack later would overwrite the water even when
            // the model is behind it. Reuse the ocean-path deferred draw queue for
            // both ordinary and ocean frames. Keep the already PVS/frustum-selected
            // active-list order, without a new render pass or visibility traversal.
            let mut deferred_transparent =
                std::mem::take(&mut self.post_ocean_transparent_scratch);
            deferred_transparent.clear();
            let mut transparency_order = super::plan::WorldTransparencyOrder::default();
            // Blended stages of opaque materials only need to finish before the
            // cloud multiplier when it is drawn. Otherwise keep them deferred
            // together: drawn inline they interleave opaque and blend pipelines
            // (about 8 extra set_pipeline per frame on mp/ffa3).
            let cloud_multiplier_active = false;
            // The ocean optics capture absorbs everything drawn before it, so
            // an opaque surface's blended stages must finish before it too, or
            // they show unabsorbed over a darkened base.
            let optics_active = optical_volumes.is_some();
            let mut pre_optics_overlay = std::mem::take(&mut self.pre_optics_overlay_scratch);
            pre_optics_overlay.clear();
            // Track consecutive surviving sibling stages without counting their
            // shared geometry as a new logical BSP surface for each stage.
            let mut perf_last_selected_world_stage: Option<usize> = None;
            // TaystJK RB_StageIteratorSky: when the visible sky is one opaque outer
            // box and/or up to four cloud layers, skip the BSP sky polygons and
            // draw the box faces, then the cloud layers on the subdivided box,
            // after the opaque world (see the skybox code in bsp_lean.wgsl).
            // Anything else keeps the per-pixel BSP sky for this frame.
            let mut sky_box_batch: Option<&WorldBatch> = None;
            let blue_sky_path = (ponlai_sky_visible || (native_sky_visible
                && self.blue_water_sky.is_some())) && !sky_portal_drawn;
            let mut sky_cloud_batches: [Option<&WorldBatch>; 4] = [None; 4];
            let mut sky_box_path = false;
            // A sky portal view already filled the background (the BSP sky
            // stages are skipped below as well).
            if sky_box_allowed && !sky_portal_drawn && !ponlai_sky_visible {
                let mut eligible = true;
                let mut clouds = 0usize;
                let mut any_sky = false;
                for &index in active.indices.iter() {
                    let batch = &active.batches[index];
                    if batch.source.pipeline.class != DrawClass::Sky
                        || !batch_area_visible(batch, effective_area_mask)
                    {
                        continue;
                    }
                    any_sky = true;
                    if is_sky_cloud_stage(&batch.source) {
                        if clouds == sky_cloud_batches.len()
                            || !self.sky_cloud_pipelines.contains_key(&batch.source.pipeline.blend)
                        {
                            eligible = false;
                            break;
                        }
                        sky_cloud_batches[clouds] = Some(batch);
                        clouds += 1;
                        continue;
                    }
                    if !batch.source.pipeline.sky_outer
                        || batch.source.pipeline.blend != BlendMode::Opaque
                        || sky_box_batch.is_some_and(|sky| sky.source.skybox != batch.source.skybox)
                    {
                        eligible = false;
                        break;
                    }
                    sky_box_batch.get_or_insert(batch);
                }
                sky_box_path = eligible && any_sky;
                if !sky_box_path {
                    sky_box_batch = None;
                    sky_cloud_batches = [None; 4];
                }
            }
            for (active_pos, &batch_index) in active.indices.iter().enumerate() {
                let batch = &active.batches[batch_index];
                // Deliberately destructive competitive renderer experiments:
                // primary_stage is assigned at map preparation (not a hash set
                // or per-frame shader-name lookup). A/B 0 does nothing.
                if collision_world_only || frame_probe.skip_primary_bsp
                    || (frame_probe.primary_stage_only && !batch.source.competitive_primary_stage)
                    || (frame_probe.hide_bsp_props
                        && hidden_bsp_model_surface(false, batch, &world.material_debug))
                    || (frame_probe.hide_transparent
                        && batch.source.pipeline.class == DrawClass::Transparent
                        && !batch.source.water && !batch.source.glass_primary)
                {
                    continue;
                }
                // Opt-in render-only A/B: no new render pass or GPU readback.
                // Sky is intentionally retained so the diagnostic preserves the
                // background; transparent-only lacks authored opaque depth.
                if batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug) {
                    continue;
                }
                if ((self.fast_sky != 0 || sky_box_path || (blue_sky_path && !batch.is_inline_entity))
                    && batch.source.pipeline.class == DrawClass::Sky)
                    || world_stage_probe_excludes(
                        self.world_stage_probe,
                        batch.source.pipeline,
                        batch.source.water,
                    ) {
                    continue;
                }
                if batch.source.fog_only && self.weather.fog.legacy_drawfog_value() == 0 {
                    continue;
                }
                // Explicit hidden-mover visibility is handled without collapsing
                // geometry. Filter BEFORE inline packing,
                // transparent deferral, perf geometry and glow replay.
                if !self.gpu_driven_enabled && !self.draw_inline_models && batch.is_inline_entity {
                    continue;
                }
                if !self.gpu_driven_enabled && hidden_inline_batch(batch, &world.inline_models) {
                    if capture_api_calls {
                        info.perf_count_hidden_world_stage(
                            batch.source.material_debug_index,
                            batch.indexed_range.end.saturating_sub(batch.indexed_range.start),
                        );
                    }
                    continue;
                }
                if !batch_area_visible(batch, effective_area_mask) {
                    continue;
                }
                if batch.promotion_replaced() || ocean_suppresses_batch(ocean_owners, batch) {
                    continue;
                }
                // The sky portal view already filled the background.
                if sky_portal_drawn && batch.source.pipeline.class == DrawClass::Sky {
                    continue;
                }
                // OpenJK performs view-frustum rejection after PVS marking.
                // Do the CPU equivalent whenever indirect GPU culling is off.
                // This must apply to compiled BSP maps too; limiting it to the
                // direct source-.map path made large-PVS maps encode thousands
                // of off-camera draws.
                if !self.gpu_driven_enabled
                    && batch.source.pipeline.class != DrawClass::Sky
                    && !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                {
                    info.world_frustum_rejected = info.world_frustum_rejected.saturating_add(1);
                    continue;
                }
                info.world_encoded_batches = info.world_encoded_batches.saturating_add(1);
                if let Some(cull) = &water_cull {
                    if batch.source.pipeline.class != DrawClass::Sky
                        && cull.culls(batch.bounds_min, batch.bounds_max)
                    {
                        info.world_ocean_culled = info.world_ocean_culled.saturating_add(1);
                        info.world_ocean_culled_triangles = info.world_ocean_culled_triangles.saturating_add(
                            batch.indexed_range.end.saturating_sub(batch.indexed_range.start) / 3,
                        );
                        continue;
                    }
                }
                let capture_decal = super::plan::WorldTransparencyOrder::capture_decal(
                    glass_capture_needed, batch.source.pipeline.offset, batch.source.late_sorted_material,
                );
                let defer_batch = batch.source.glass_primary || (!capture_decal && transparency_order.defer_stage(
                    &batch.source.vertices,
                    batch.source.bsp_shader_index,
                    batch.source.pipeline.class,
                    batch.source.opaque_composite_before_clouds && cloud_multiplier_active,
                    batch.source.late_sorted_material,
                    batch.source.authored_sort_priority < crate::scene::SS_OPAQUE_SORT_PRIORITY,
                ));
                // Unpromoted water blends over the cloud. Promoted water
                // receives it in the pre-optics scene capture below.
                if blood_clouds_pending && !defer_batch && (batch.source.water || batch.source.acid_slime) {
                    draw_blood_clouds!();
                    blood_clouds_pending = false;
                }
                if inline_grouping
                    && batch.is_inline_entity
                    && batch.inline_group != u32::MAX
                    && !defer_batch
                {
                    if capture_api_calls {
                        let distinct = perf_last_selected_world_stage
                            .is_none_or(|previous| !same_world_surface(batch, &active.batches[previous]));
                        info.perf_count_world_stage(
                            batch.source.material_debug_index,
                            batch.indexed_range.end.saturating_sub(batch.indexed_range.start),
                            distinct, true, batch.source.pipeline.class,
                            if batch.source.pipeline.legacy_srgb_three_stage { 3 }
                            else { batch.source.pipeline.additive_fusion_count.max(1) },
                        );
                        perf_last_selected_world_stage = Some(batch_index);
                    }
                    inline_visible.push(batch_index);
                    continue;
                }
                // Grass previously interleaved its draw here, at the first
                // transparent batch, sharing this RenderPass's bind-group slots
                // with the BSP batch-draw state machine below (compact groups,
                // cpu compaction, inline grouping) right as it switches pipelines
                // and bind groups for other batches. That interleaving is a
                // reproducible source of a wgpu bind-group/pipeline mismatch
                // panic (grass's pipeline left paired with a stale BSP surface
                // bind group), which a double-panic during the resulting cleanup
                // then escalates to a hard process abort. Keep grass fully out of
                // this loop; the unconditional `!grass_drawn` draw after the loop
                // (below) is now its only call site. Grass now draws just after
                // the world's opaque+masked geometry instead of mid-transparency;
                // since grass blades are alpha-tested/depth-writing, not blended,
                // this is a minor depth-sort difference, not a visual regression.
                if snow_shell_pending && batch.source.pipeline.class == DrawClass::Transparent {
                    world_encoding!(false);
                    draw_snow_shell(
                        &mut pass,
                        world,
                        active_pipeline_variant,
                        view_proj,
                        snow_deform_center,
                        ninja_snow || self.surface_deformation.weather_ground(),
                        self.draw_bsp_model_surfaces,
                        &mut current_pipeline,
                    );
                    snow_shell_pending = false;
                }
                if ninja_berms_pending && batch.source.pipeline.class == DrawClass::Transparent {
                    world_encoding!(false);
                    draw_ninja_snow_berms(
                        &mut pass, &self.ninja_snow_berms, world,
                        active_pipeline_variant, view_proj, self.draw_bsp_model_surfaces,
                        &mut current_pipeline,
                    );
                    ninja_berms_pending = false;
                }
                if ninja_lava_pending && batch.source.pipeline.class == DrawClass::Transparent {
                    world_encoding!(false);
                    draw_ninja_lava(&mut pass, &self.ninja_lava, &self.camera_bind_group, world, view_proj, false);
                    draw_ninja_lava(&mut pass, &self.ninja_slime, &self.camera_bind_group, world, view_proj, false);
                    if fluid_patches_drawn {
                        let water = self.river_surface.as_ref();
                        let lava = draw_fluid_patches(&mut pass, &self.ninja_lava, &self.live_rivers, water, &self.camera_bind_group, world, false);
                        let slime = draw_fluid_patches(&mut pass, &self.ninja_slime, &self.live_rivers, water, &self.camera_bind_group, world, false);
                        if lava || slime {
                            pass.set_bind_group(2, if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean }, &[]);
                            pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        }
                    }
                    current_pipeline = None;
                    ninja_lava_pending = false;
                }
                if matches!(
                    self.planar_reflection_debug_mode,
                    PlanarReflectionDebugMode::Candidates
                        | PlanarReflectionDebugMode::SelectedPlane
                        | PlanarReflectionDebugMode::AppliedSample
                        | PlanarReflectionDebugMode::BindingTest
                ) {
                    // In surface-debug modes draw only the stage that can
                    // actually own the planar source substitution. Do not rely
                    // on propagated sibling-plane metadata here: AUTO/FULL PVS
                    // may render a finer sub-batch than the coarse reflector
                    // selected for the reflected camera.
                    let planar_stage = batch.source.planar_reflection
                        || (self.planar_reflection_mode == PlanarReflectionMode::Environment
                            && matches!(batch.source.tc_gen, TcGen::Environment));
                    if !planar_stage {
                        continue;
                    }
                }
                if capture_api_calls {
                    let distinct = perf_last_selected_world_stage
                        .is_none_or(|previous| !same_world_surface(batch, &active.batches[previous]));
                    info.perf_count_world_stage(
                        batch.source.material_debug_index,
                        batch.indexed_range.end.saturating_sub(batch.indexed_range.start),
                        distinct,
                        batch.is_inline_entity,
                        batch.source.pipeline.class,
                        if batch.source.pipeline.legacy_srgb_three_stage { 3 }
                        else { batch.source.pipeline.additive_fusion_count.max(1) },
                    );
                    perf_last_selected_world_stage = Some(batch_index);
                }
                if defer_batch {
                    // A deferred stage of an opaque surface still belongs to the
                    // pre-water scene: it goes in the ordered queue drawn just
                    // before the optics capture, not after it.
                    // Lakes and the Ninja FFT surface: the opaque, depth-writing
                    // water would hide a blended surface lying beneath it (even
                    // an inch down) if it were drawn after the water; before it,
                    // the water refracts and fogs it like the bed.
                    let lake_submerged = batch.source.pipeline.class == DrawClass::Transparent
                        && !batch.source.late_sorted_material
                        && self.ocean_settings.submerged_blend_crest().is_some_and(|crest|
                            crate::ocean::optics::under_water_plane(
                                &self.water_boxes, batch.bounds_min, batch.bounds_max, crest));
                    if optics_active
                        && !batch.source.glass_primary
                        && (batch.source.opaque_composite_before_clouds
                            || batch.source.lit_overlay
                            || batch.source.late_depth_seed
                            || lake_submerged)
                    {
                        pre_optics_overlay.push(active_pos);
                    } else {
                        deferred_transparent.push(active_pos);
                    }
                    continue;
                }
                world_encoding!(false);
                if use_cpu_compaction {
                    if let Some(group_index) = batch.compact_group {
                        let group_index = group_index as usize;
                        let previous_same = active_pos > 0
                            && same_world_surface(
                                batch,
                                &active.batches[active.indices[active_pos - 1]],
                            );
                        let next_is_same_surface =
                            active
                                .indices
                                .get(active_pos + 1)
                                .is_some_and(|&next_index| {
                                    same_world_surface(batch, &active.batches[next_index])
                                });
                        let cpu_compactable = !batch.is_inline_entity
                            && !(face_cull_cpu && run_cull.water.is_some() && face_plane_selection(batch, &run_cull) == FacePlaneSelection::Partial)
                            && !previous_same
                            && !next_is_same_surface
                            && self
                                .cpu_compact_count_scratch
                                .get(group_index)
                                .copied()
                                .unwrap_or(0)
                                != 0;
                        if cpu_compactable {
                            if !compact_group_drawn[group_index] {
                                let group = &world.compact_groups[group_index];
                                let representative = match group.representative_set {
                                    WorldBatchSet::Coarse => {
                                        &world.coarse_batches[group.representative_index]
                                    }
                                    WorldBatchSet::Full => {
                                        &world.full_batches[group.representative_index]
                                    }
                                };
                                let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(representative);
                                if current_pipeline != Some(base_binding) {
                                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                    pass.set_pipeline(
                                        base_pso,
                                    );
                                    current_pipeline = Some(base_binding);
                                    count_world_program_bind(&mut info, base_binding);
                                }
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &representative.bind_group, &[]);
                                let compacted_count = self.cpu_compact_count_scratch[group_index];
                                let direct_singleton = compacted_count < self.world_compact_min_draws;
                                // Keep the exact representative bindings and fog
                                // replay even for singleton direct submission.
                                // Falling through to per-batch state could change
                                // legacy per-surface dlight metadata.
                                if direct_singleton {
                                    if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed += 1; }
                                    draw_world_batch(&mut pass, batch, 0..1, None);
                                } else {
                                    // The CPU compacted this group, so the count is
                                    // known here. *_indirect_count with max_count is
                                    // emulated on Intel Gen9 by walking every slot up
                                    // to max_count; pass the exact count instead.
                                    if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect_count = info.perf_encode_calls.multi_draw_indexed_indirect_count.saturating_add(1); }
                                    pass.multi_draw_indexed_indirect(
                                        &world.compact_indirect_buffer,
                                        u64::from(group.output_base)
                                            * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                        compacted_count,
                                    );
                                    info.world_multidraw_groups =
                                        info.world_multidraw_groups.saturating_add(1);
                                    info.world_multidraw_batches =
                                        info.world_multidraw_batches.saturating_add(compacted_count);
                                }

                                // A single-stage surface can carry its Legacy fog
                                // redraw as the same multi-draw immediately after
                                // the material pass. This preserves OpenJK's
                                // material-then-fog ordering without disabling
                                // batching for an entire foggy map.
                                let needs_group_fog = batch.source.pipeline.class != DrawClass::Sky
                                    && batch.source.legacy_fog_pass
                                    && self.weather.fog.legacy_uses_separate_pass(
                                        batch.source.fog_is_global,
                                        batch.source.blend_local_fog_in_stage,
                                        batch.source.global_fog_post_eligible,
                                        batch.source.legacy_additive_only,
                                    )
                                    && (batch.source.fog[3] > 0.001
                                        || self.weather.fog.legacy_drawfog_value() == 1);
                                if needs_group_fog {
                                    if let Some(fog_pipeline) =
                                        active_pipeline_variant.fog_pass_pipelines.get(&(
                                            batch.source.pipeline,
                                            batch.source.pipeline.depth_write,
                                        ))
                                    {
                                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                        pass.set_pipeline(fog_pipeline);
                                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                        pass.set_bind_group(1, &representative.bind_group, &[]);
                                        if direct_singleton {
                                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed += 1; }
                                            draw_world_batch(&mut pass, batch, 0..1, None);
                                        } else {
                                            if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect_count = info.perf_encode_calls.multi_draw_indexed_indirect_count.saturating_add(1); }
                                            pass.multi_draw_indexed_indirect(
                                                &world.compact_indirect_buffer,
                                                u64::from(group.output_base)
                                                    * std::mem::size_of::<DrawIndexedIndirectArgs>()
                                                        as u64,
                                                compacted_count,
                                            );
                                        }
                                        current_pipeline = None;
                                    }
                                }
                                compact_group_drawn[group_index] = true;
                            }
                            continue;
                        }
                    }
                }

                if use_compaction {
                    if let Some(group_index) = batch.compact_group {
                        let group_index = group_index as usize;
                        if !compact_group_drawn[group_index] {
                            let group = &world.compact_groups[group_index];
                            let representative = match group.representative_set {
                                WorldBatchSet::Coarse => {
                                    &world.coarse_batches[group.representative_index]
                                }
                                WorldBatchSet::Full => {
                                    &world.full_batches[group.representative_index]
                                }
                            };
                            let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(representative);
                            if current_pipeline != Some(base_binding) {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(
                                    base_pso,
                                );
                                current_pipeline = Some(base_binding);
                                count_world_program_bind(&mut info, base_binding);
                            }
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(1, &representative.bind_group, &[]);
                            if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect_count = info.perf_encode_calls.multi_draw_indexed_indirect_count.saturating_add(1); }
                            pass.multi_draw_indexed_indirect_count(
                                &world.compact_indirect_buffer,
                                u64::from(group.output_base)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                &world.compact_count_buffer,
                                group_index as u64 * std::mem::size_of::<u32>() as u64,
                                group.max_count,
                            );
                            compact_group_drawn[group_index] = true;
                        }
                        continue;
                    }
                }
                world_encoding!(false);
                let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(batch);
                let base_pso = if encoded_world_active {
                    &active_pipeline_variant.encoded_world_pipelines[&batch.source.pipeline]
                } else { base_pso };
                if current_pipeline != Some(base_binding) {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(base_pso);
                    current_pipeline = Some(base_binding);
                    count_world_program_bind(&mut info, base_binding);
                }
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(1, &batch.bind_group, &[]);
                if enhanced_world_shader {
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        6,
                        Self::ocean_bind_group_for(
                            batch,
                            &self.authored_oceans,
                            &self.ocean,
                            &self.ocean_inert_bind_group,
                        ),
                        &[],
                    );
                }
                if self.gpu_driven_enabled && !(legacy_ocean && batch.ocean_clipmap.is_some()) {
                    let offset = u64::from(batch.cull_index)
                        * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                    if capture_api_calls { info.perf_encode_calls.draw_indexed_indirect = info.perf_encode_calls.draw_indexed_indirect.saturating_add(1); }
                    pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                } else {
                    // Only partially rejected batches use finer indexed ranges;
                    // unaffected groups retain their existing compact/indirect path.
                    if face_cull_cpu && run_cull.water.is_some() && face_plane_selection(batch, &run_cull) == FacePlaneSelection::Partial {
                        let (draws, triangles) = draw_partial_face_batch(&mut pass, batch, &run_cull);
                        info.world_face_plane_partial_batches += 1;
                        info.world_face_plane_rejected_triangles += triangles;
                        info.world_face_plane_direct_draws += draws;
                        if capture_api_calls {
                            info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(draws);
                        }
                    } else {
                        // Promoted water uses its separately generated dense index range.
                        if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                        draw_world_batch(&mut pass, batch, 0..1, ocean_clipmap);
                    }
                }

                // OpenJK r_drawfog 1 redraws fog after all material stages.
                // r_drawfog 2 does the same only for local brush fog. Batches for
                // a multi-stage shader share the exact vertex range, so emit the
                // pass only after the last sibling stage instead of fogging each
                // stage independently.
                // Do not compare sibling stages (or scan backwards through a
                // surface's depth-writing stages) when legacy fog is disabled.
                // The backwards walk is needed only for an actual fog redraw.
                let needs_fog_pass = batch.source.pipeline.class != DrawClass::Sky
                    // The displaced GodotOcean cannot pass this depth-EQUAL
                    // redraw; it fogs itself (bsp.wgsl apply_ocean_legacy_fog).
                    && !(legacy_ocean && batch.ocean_clipmap.is_some())
                    && batch.source.legacy_fog_pass
                    && self.weather.fog.legacy_uses_separate_pass(
                        batch.source.fog_is_global,
                        batch.source.blend_local_fog_in_stage,
                        batch.source.global_fog_post_eligible,
                        batch.source.legacy_additive_only,
                    )
                    && (batch.source.fog[3] > 0.001
                        || self.weather.fog.legacy_drawfog_value() == 1)
                    && !active.indices.get(active_pos + 1).is_some_and(|&next_index| {
                        same_world_surface(batch, &active.batches[next_index])
                    });
                if needs_fog_pass {
                    let surface_writes_depth = active.indices[..=active_pos]
                        .iter()
                        .rev()
                        .map(|&index| &active.batches[index])
                        .take_while(|sibling| same_world_surface(batch, sibling))
                        .any(|sibling| sibling.source.pipeline.depth_write);
                    if let Some(fog_pipeline) = active_pipeline_variant
                        .fog_pass_pipelines
                        .get(&(batch.source.pipeline, surface_writes_depth))
                    {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(fog_pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                        }
                        if self.gpu_driven_enabled
                            && !(legacy_ocean && batch.ocean_clipmap.is_some())
                        {
                            let offset = u64::from(batch.cull_index)
                                * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                            if capture_api_calls { info.perf_encode_calls.draw_indexed_indirect = info.perf_encode_calls.draw_indexed_indirect.saturating_add(1); }
                            pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                        } else {
                            if face_cull_cpu && run_cull.water.is_some() && face_plane_selection(batch, &run_cull) == FacePlaneSelection::Partial {
                                let (draws, _) = draw_partial_face_batch(&mut pass, batch, &run_cull);
                                if capture_api_calls {
                                    info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(draws);
                                }
                            } else {
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch(&mut pass, batch, 0..1, ocean_clipmap);
                            }
                        }
                        // The next authored stage uses a different pipeline object
                        // even when its PipelineKey matches this batch. Force the
                        // normal pipeline to be rebound after the fog pass.
                        current_pipeline = None;
                    }
                }
            }
            if snow_shell_pending {
                draw_snow_shell(
                    &mut pass,
                    world,
                    active_pipeline_variant,
                    view_proj,
                    snow_deform_center,
                    ninja_snow || self.surface_deformation.weather_ground(),
                    self.draw_bsp_model_surfaces,
                    &mut current_pipeline,
                );
            }
            world_encoding!(false);
            if ninja_lava_pending {
                draw_ninja_lava(&mut pass, &self.ninja_lava, &self.camera_bind_group, world, view_proj, false);
                draw_ninja_lava(&mut pass, &self.ninja_slime, &self.camera_bind_group, world, view_proj, false);
                if fluid_patches_drawn {
                    let water = self.river_surface.as_ref();
                    let lava = draw_fluid_patches(&mut pass, &self.ninja_lava, &self.live_rivers, water, &self.camera_bind_group, world, false);
                    let slime = draw_fluid_patches(&mut pass, &self.ninja_slime, &self.live_rivers, water, &self.camera_bind_group, world, false);
                    if lava || slime {
                        pass.set_bind_group(2, if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean }, &[]);
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                    }
                }
                current_pipeline = None;
            }
            if ninja_berms_pending {
                draw_ninja_snow_berms(
                    &mut pass, &self.ninja_snow_berms, world,
                    active_pipeline_variant, view_proj, self.draw_bsp_model_surfaces,
                    &mut current_pipeline,
                );
            }
            world_encoding!(false);
            if !grass_drawn && self.grass_enabled && !frame_probe.skip_legacy_world_effects
                && competitive_mask & probe::GRASS == 0 {
                if let (Some(grass), Some(prepared)) = (&world.grass, prepared_grass.as_ref()) {
                    self.gpu_profiler
                        .write_render_pass_timestamp(&mut pass, GpuPass::Grass, false);
                    info.grass = self.grass_renderer.draw(
                        &mut pass,
                        &self.camera_bind_group,
                        &self.shadow_resources.receiver_bind_group,
                        grass,
                        prepared,
                    );
                    self.gpu_profiler
                        .write_render_pass_timestamp(&mut pass, GpuPass::Grass, true);
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    // Keep the parent world pass in a valid state even when grass is
                    // the final opaque draw. This also protects later debug/wireframe
                    // draws from inheriting grass's bind-group slot 2.
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        2,
                        if enhanced_world_shader {
                            rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                        } else {
                            &world.lighting_bind_group_lean
                        },
                        &[],
                    );
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                    // Grass replaces the RenderPass pipeline, so the cached BSP key is
                    // no longer authoritative. Force the next BSP/inline draw to bind
                    // its pipeline even when its PipelineKey matches the pre-grass one.
                    current_pipeline = None;
                    if enhanced_world_shader {
                        let ocean_bind_group = self
                            .ocean
                            .as_ref()
                            .filter(|ocean| ocean.native_surface_available())
                        .map(|ocean| &ocean.render_bind_group)
                            .unwrap_or(&self.ocean_inert_bind_group);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(6, ocean_bind_group, &[]);
                    }
                }
            }
            if !inline_visible.is_empty() {
                let inline_encoded = inline_visible.iter().any(|&index|
                    crate::renderer::world::legacy_blend::additive_pipeline(active.batches[index].source.pipeline));
                let packed = pack_inline_draws(
                    &self.queue,
                    active.batches,
                    &inline_visible,
                    &mut self.inline_draw_scratch,
                    world.inline_group_count,
                    &world.inline_indirect_buffer,
                    0,
                    world.inline_indirect_capacity,
                    false,
                );
                let scratch = &self.inline_draw_scratch;
                if packed {
                    for (run_index, &(first, count)) in scratch.runs.iter().enumerate() {
                        let batch =
                            &active.batches[inline_visible[scratch.order[first as usize] as usize]];
                        world_encoding!(inline_encoded && active_pipeline_variant.encoded_world_pipelines.contains_key(&batch.source.pipeline));
                let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(batch);
                let base_pso = if encoded_world_active {
                    &active_pipeline_variant.encoded_world_pipelines[&batch.source.pipeline]
                } else { base_pso };
                        if current_pipeline != Some(base_binding) {
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(
                                base_pso,
                            );
                            current_pipeline = Some(base_binding);
                            count_world_program_bind(&mut info, base_binding);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                        }
                        if count == 1 {
                            if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                            pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                        } else {
                            if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                            pass.multi_draw_indexed_indirect(
                                &world.inline_indirect_buffer,
                                u64::from(first)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                count,
                            );
                        }
                        info.world_encoded_batches = info.world_encoded_batches.saturating_add(1);
                        // Legacy fog redraws every surface whose last stage is in
                        // this run, so the run repeats as one multi-draw.
                        if let Some(writes_depth) = inline_run_fog_depth(
                            &self.weather.fog,
                            render_ocean,
                            batch,
                            scratch.run_class[run_index] as u8 & 3,
                        ) {
                            if let Some(fog_pipeline) = active_pipeline_variant
                                .fog_pass_pipelines
                                .get(&(batch.source.pipeline, writes_depth))
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(fog_pipeline);
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if enhanced_world_shader {
                                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                    pass.set_bind_group(
                                        6,
                                        Self::ocean_bind_group_for(
                                            batch,
                                            &self.authored_oceans,
                                            &self.ocean,
                                            &self.ocean_inert_bind_group,
                                        ),
                                        &[],
                                    );
                                }
                                if count == 1 {
                                    if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                    pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                                } else {
                                    if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                                    pass.multi_draw_indexed_indirect(
                                        &world.inline_indirect_buffer,
                                        u64::from(first)
                                            * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                        count,
                                    );
                                }
                                current_pipeline = None;
                                info.world_encoded_batches =
                                    info.world_encoded_batches.saturating_add(1);
                            }
                        }
                    }
                } else {
                    let kinds = inline_stage_info(active.batches, &inline_visible).1;
                    for (position, &batch_index) in inline_visible.iter().enumerate() {
                        let batch = &active.batches[batch_index];
                        world_encoding!(inline_encoded && active_pipeline_variant.encoded_world_pipelines.contains_key(&batch.source.pipeline));
                let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(batch);
                let base_pso = if encoded_world_active {
                    &active_pipeline_variant.encoded_world_pipelines[&batch.source.pipeline]
                } else { base_pso };
                        if current_pipeline != Some(base_binding) {
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(
                                base_pso,
                            );
                            current_pipeline = Some(base_binding);
                            count_world_program_bind(&mut info, base_binding);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                        }
                        if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                        pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                        info.world_encoded_batches = info.world_encoded_batches.saturating_add(1);
                        if let Some(writes_depth) = inline_run_fog_depth(
                            &self.weather.fog,
                            render_ocean,
                            batch,
                            kinds[position],
                        ) {
                            if let Some(fog_pipeline) = active_pipeline_variant
                                .fog_pass_pipelines
                                .get(&(batch.source.pipeline, writes_depth))
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(fog_pipeline);
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if enhanced_world_shader {
                                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                    pass.set_bind_group(
                                        6,
                                        Self::ocean_bind_group_for(
                                            batch,
                                            &self.authored_oceans,
                                            &self.ocean,
                                            &self.ocean_inert_bind_group,
                                        ),
                                        &[],
                                    );
                                }
                                if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                                current_pipeline = None;
                            }
                        }
                    }
                }
            }
            world_encoding!(false);
            if (blue_sky_path || (self.clouds_enabled && !sky_portal_drawn))
                && self.blue_sky_diag & 1 == 0 {
                if ponlai_sky_visible || self.blue_water_sky.is_some() {
                    self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::BlueWaterSkyDraw, false);
                    let bound = if ponlai_sky_visible {
                        self.ponlai_cached_sky.as_ref().is_some_and(|sky| sky.bind(&mut pass, false))
                    } else {
                        self.blue_water_sky.as_ref().is_some_and(|sky| if self.sky_backend == 2 { sky.bind_clouds_only(&mut pass, false) } else { sky.bind(&mut pass) })
                    };
                    if bound {
                    for &index in active.indices {
                        let batch = &active.batches[index];
                        if batch.source.pipeline.class != DrawClass::Sky || batch.is_inline_entity
                            || !batch_area_visible(batch, effective_area_mask)
                            || (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug)) { continue; }
                        draw_world_batch(&mut pass, batch, 0..1, None);
                        if capture_api_calls {
                            info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1);
                        }
                    }
                    }
                    if ponlai_sky_visible && self.clouds_enabled && self.blue_water_sky.as_ref().is_some_and(|s| s.bind_clouds_only(&mut pass, false)) {
                        for &index in active.indices {
                            let batch = &active.batches[index];
                            if batch.source.pipeline.class != DrawClass::Sky || batch.is_inline_entity
                                || !batch_area_visible(batch, effective_area_mask)
                                || (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug)) { continue; }
                            draw_world_batch(&mut pass, batch, 0..1, None);
                        }
                    }
                    self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::BlueWaterSkyDraw, true);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    if capture_api_calls {
                        info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1);
                        info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(2);
                    }
                }
            }
            if let (Some(sky), Some((_, faces))) = (sky_box_batch, self.sky_box_pipelines.as_ref()) {
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(1, &sky.bind_group, &[]);
                if enhanced_world_shader {
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        6,
                        Self::ocean_bind_group_for(
                            sky,
                            &self.authored_oceans,
                            &self.ocean,
                            &self.ocean_inert_bind_group,
                        ),
                        &[],
                    );
                }
                for face in faces {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(face);
                    if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                    pass.draw(0..6, 0..1);
                }
            }
            // Cloud layers in authored stage order over the box: 8x8 cells per
            // face (6 vertices each), faces rt, bk, lf, ft, up (no bottom).
            for cloud in sky_cloud_batches.iter().flatten() {
                let Some(pipeline) = self.sky_cloud_pipelines.get(&cloud.source.pipeline.blend) else {
                    continue;
                };
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(1, &cloud.bind_group, &[]);
                if enhanced_world_shader {
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        6,
                        Self::ocean_bind_group_for(
                            cloud,
                            &self.authored_oceans,
                            &self.ocean,
                            &self.ocean_inert_bind_group,
                        ),
                        &[],
                    );
                }
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(pipeline);
                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                pass.draw(0..8 * 8 * 6, 0..5);
            }
            self.inline_visible_scratch = inline_visible;
            // Keep projected lighting after authored world stages. The ocean
            // capture needs it before water; ordinary frames need it after the
            // deferred world queue, including any final opaque replacement.
            let legacy_dlight_optics_group = self.ocean_optics.bind_group.clone();
            let draw_legacy_dlights = |pass: &mut wgpu::RenderPass<'_>,
                gpu_profiler: &mut crate::renderer::GpuProfiler, info: &mut FrameInfo,
                ocean: &Option<crate::ocean::OceanGpu>| {
                if world.active_pipeline_variant.legacy_dlights
                    && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off
                    && !active_pipeline_variant.legacy_dlight_pipelines.is_empty()
                {
                    let lists = &world.legacy_dlight;
                    if !lists.is_empty() {
                        gpu_profiler.write_render_pass_timestamp(
                            pass,
                            GpuPass::LegacyDlights,
                            false,
                        );
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(
                            2,
                            if enhanced_world_shader {
                                rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                            } else {
                                &world.lighting_bind_group_lean
                            },
                            &[],
                        );
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(5, &legacy_dlight_optics_group, &[]);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        let mut current_dlight_pipeline = None;
                        let mut bind_batch = |pass: &mut wgpu::RenderPass<'_>, info: &mut FrameInfo, batch: &WorldBatch| -> bool {
                            if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                || !batch_area_visible(batch, effective_area_mask)
                                || batch.promotion_replaced() || ocean_suppresses_batch(ocean_owners, batch)
                            {
                                return false;
                            }
                            let Some(dlight_pipeline) = active_pipeline_variant
                                .legacy_dlight_pipelines
                                .get(&batch.source.pipeline)
                            else {
                                return false;
                            };
                            if current_dlight_pipeline != Some(batch.source.pipeline) {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(dlight_pipeline);
                                current_dlight_pipeline = Some(batch.source.pipeline);
                            }
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(1, &batch.bind_group, &[]);
                            if enhanced_world_shader {
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(
                                    6,
                                    Self::ocean_bind_group_for(
                                        batch,
                                        &self.authored_oceans,
                                        ocean,
                                        &self.ocean_inert_bind_group,
                                    ),
                                    &[],
                                );
                            }
                            true
                        };
                        // Movers keep the conservative unknown-surface fallback
                        // (all transient dlights) over their whole live range.
                        if !lists.inline_batches.is_empty() {
                            if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                            pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                            for &batch_index in &lists.inline_batches {
                                let batch = &world.coarse_batches[batch_index as usize];
                                if bind_batch(pass, info, batch) {
                                    if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                    pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                                }
                            }
                        }
                        // Static lit surfaces: one draw per material over this
                        // frame's lit-triangle list.
                        if let Some(buffer) = lists.index_buffer.as_ref().filter(|_| !lists.draws.is_empty()) {
                            if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                            pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint32);
                            for draw in &lists.draws {
                                let batch = &world.coarse_batches[draw.batch as usize];
                                if bind_batch(pass, info, batch) {
                                    if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                    pass.draw_indexed(draw.indices.clone(), 0, 0..1);
                                }
                            }
                        }
                        gpu_profiler.write_render_pass_timestamp(
                            pass,
                            GpuPass::LegacyDlights,
                            true,
                        );
                    }
                }

            };
            if let Some(prepared) = prepared_surface_sprite_effects.as_ref() {
                self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::SurfaceSprites, false);
                self.surface_sprite_effect_renderer.draw(
                    &mut pass,
                    &self.camera_bind_group,
                    &world.surface_sprite_effects,
                    world.surface_sprite_resident.as_ref(),
                    prepared,
                );
                self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::SurfaceSprites, true);
            }
            self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::WorldMainPass, true);
            world_encoding!(false);
            // Reefs are depth-writing receivers: submit before the water/optics scene copy.
            if reef_visible {
                if let Some(reef) = world.reef.as_ref() {
                    self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::ReefMeshes, false);
                    reef.draw(&mut pass);
                    self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::ReefMeshes, true);
                    self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::ReefImpostors, false);
                    reef.draw_impostors(&mut pass);
                    self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::ReefImpostors, true);
                    // Keep reef lines in the submerged scene: the ocean depth
                    // and refraction composite must see them, just like coral.
                    if self.wireframe_mask & ui::wireframe::REEF != 0 {
                        reef.draw_wireframe(&mut pass);
                    }
                }
            }
            if stats_query.is_some() {
                pass.end_pipeline_statistics_query();
                self.frame_time_graph.stats_query_ended(info.world_shader_programs.active);
            }
            if super::finish::eligible(
                effective_finish_mode, self.msaa_samples, self.ocean_enabled,
                optical_volumes.is_some(), ray_traced_shadows,
                self.planar_reflection_mode, self.planar_reflection_debug_mode,
                self.gpu_driven_enabled,
            ) {
                // End all passes before transferring ownership of the prefix.
                // The next pass loads exactly the same stored color/depth and
                // records models/post/UI while the world prefix can finalize.
                drop(pass);
                self.frame_time_graph.resolve_stats(&mut encoder);
                let started = perf_timing.then(Instant::now);
                let prefix = std::mem::replace(&mut encoder,
                    self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("JKA model/post tail after world split"),
                    }));
                info.perf_encoder_split_active = true;
                if effective_finish_mode == 2 {
                    if let Err(error) = self.encoder_finisher.as_mut().expect("mode 2 worker initialized")
                        .dispatch(prefix, perf_timing)
                    {
                        eprintln!("Encoder finish dispatch failed: {error}");
                        return Err(RenderError::DeviceLost);
                    }
                    prefix_finish_pending = true;
                    if let Some(started) = started {
                        info.perf_encoder_dispatch_ms = started.elapsed().as_secs_f64() * 1000.0;
                    }
                } else {
                    let started = perf_timing.then(Instant::now);
                    prefix_command_buffer = Some(prefix.finish());
                    if let Some(started) = started {
                        info.perf_encoder_prefix_finish_ms = started.elapsed().as_secs_f64() * 1000.0;
                        info.perf_encoder_finish_ms += info.perf_encoder_prefix_finish_ms;
                    }
                }
                if capture_api_calls { info.perf_encode_calls.render_passes += 1; }
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA models after threaded-finish world split"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view, depth_slice: None, resolve_target,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            }
            if glass_capture_needed && self.glass_world.as_ref().is_some_and(|glass| glass.settings.needs_background()) {
                drop(pass);
                self.ocean_optics.capture_background(&self.device, &mut encoder, color_view,
                    &self.targets.depth_view, &self.ocean_inert_bind_group);
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA models after glass background capture"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view, depth_slice: None, resolve_target,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }), ..Default::default()
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            }
            let split_dynamic_for_ocean = optical_volumes.is_some();
            self.gpu_profiler
                .write_render_pass_timestamp(&mut pass, GpuPass::DynamicModels, false);
            if split_dynamic_for_ocean {
                // Only depth-writing entities belong in the pre-water scene.
                // Additive/alpha FX (especially saber core + glow) must be
                // composited after the ocean surface and spray, otherwise the
                // opaque water pass overwrites them because they do not write
                // depth themselves.
                self.dynamic_model_renderer.draw_scene_phase(
                    &mut pass,
                    &self.camera_bind_group,
                    true,
                    self.ray_traced_shadows
                        .as_ref()
                        .filter(|_| {
                            self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware
                        })
                        .and_then(|rt| {
                            rt.model_receivers
                                .as_ref()
                                .map(|models| (models, &rt.receiver_bind_group))
                        }),
                    Some(&mut self.gpu_profiler),
                    None,
                    false,
                );
            } else {
                // On the non-ocean path, postpone the non-depth-writing entity
                // phase until after the deferred transparent world shaders.
                self.dynamic_model_renderer.draw_scene_phase(
                    &mut pass,
                    &self.camera_bind_group,
                    true,
                    None,
                    Some(&mut self.gpu_profiler),
                    None,
                    false,
                );
            }
            self.gpu_profiler
                .write_render_pass_timestamp(&mut pass, GpuPass::DynamicModels, true);

            // Blended stages of opaque terrain (splats, caustics, height haze)
            // follow the cloud multiplier when it ran (it must not darken the
            // haze) but precede the optics capture, so the water absorbs them
            // with the surface beneath. Same ordered stream, state and fog
            // replay as the deferred queue.
            if !pre_optics_overlay.is_empty() {
                world_transfer_rect = if can_bound_world_transfers {
                    bounded_world_transfer_rect(pre_optics_overlay.iter().map(|&position|
                        &active.batches[active.indices[position]]), active_pipeline_variant,
                        view_proj, render_width, render_height)
                } else { None };
                current_pipeline = None;
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(5); }
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_bind_group(
                    2,
                    if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean },
                    &[],
                );
                pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                if enhanced_world_shader {
                    pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                for (overlay_index, &active_pos) in pre_optics_overlay.iter().enumerate() {
                    let batch = &active.batches[active.indices[active_pos]];
                    world_encoding!(active_pipeline_variant.encoded_world_pipelines.contains_key(&batch.source.pipeline));
                let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(batch);
                let base_pso = if encoded_world_active {
                    &active_pipeline_variant.encoded_world_pipelines[&batch.source.pipeline]
                } else { base_pso };
                    if current_pipeline != Some(base_binding) {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(base_pso);
                        current_pipeline = Some(base_binding);
                        count_world_program_bind(&mut info, base_binding);
                    }
                    pass.set_bind_group(1, &batch.bind_group, &[]);
                    if enhanced_world_shader {
                        pass.set_bind_group(
                            6,
                            Self::ocean_bind_group_for(
                                batch,
                                &self.authored_oceans,
                                &self.ocean,
                                &self.ocean_inert_bind_group,
                            ),
                            &[],
                        );
                    }
                    if self.gpu_driven_enabled {
                        let offset = u64::from(batch.cull_index)
                            * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                        if capture_api_calls { info.perf_encode_calls.draw_indexed_indirect = info.perf_encode_calls.draw_indexed_indirect.saturating_add(1); }
                        pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                    } else {
                        if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                        draw_world_batch(&mut pass, batch, 0..1, None);
                    }
                    let next_is_same_surface = pre_optics_overlay
                        .get(overlay_index + 1)
                        .is_some_and(|&next_pos| {
                            same_world_surface(batch, &active.batches[active.indices[next_pos]])
                        });
                    let needs_fog_pass = !next_is_same_surface
                        && batch.source.legacy_fog_pass
                        && self.weather.fog.legacy_uses_separate_pass(
                            batch.source.fog_is_global,
                            batch.source.blend_local_fog_in_stage,
                            batch.source.global_fog_post_eligible,
                            batch.source.legacy_additive_only,
                        )
                        && (batch.source.fog[3] > 0.001
                            || self.weather.fog.legacy_drawfog_value() == 1);
                    if needs_fog_pass {
                        if let Some(fog_pipeline) = (if encoded_world_active {
                            &active_pipeline_variant.encoded_fog_pipelines
                        } else { &active_pipeline_variant.fog_pass_pipelines })
                            .get(&(batch.source.pipeline, true))
                        {
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(fog_pipeline);
                            pass.set_bind_group(1, &batch.bind_group, &[]);
                            if self.gpu_driven_enabled {
                                let offset = u64::from(batch.cull_index)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                                pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                            } else {
                                draw_world_batch(&mut pass, batch, 0..1, None);
                            }
                            current_pipeline = None;
                        }
                    }
                }
            }

            world_encoding!(false);
            if blood_clouds_pending { draw_blood_clouds!(); }
            // Translucent FX lying under the water (a submerged saber blade and
            // glow): drawn here, before the water captures the scene, so it
            // refracts and fogs them; the water's depth would hide them after.
            if fx_water_split {
                self.dynamic_model_renderer.fx_water_split.set(crate::renderer::models::types::FxWaterSplit::SubmergedOnly);
                self.dynamic_model_renderer.draw_scene_phase(
                    &mut pass, &self.camera_bind_group, false, None, None, None, false,
                );
                self.dynamic_model_renderer.fx_water_split.set(crate::renderer::models::types::FxWaterSplit::DryOnly);
                current_pipeline = None;
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_bind_group(
                    2,
                    if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean },
                    &[],
                );
                pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                if enhanced_world_shader {
                    pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            // Legacy projected point/dynamic lights are not sunlight: draw
            // them after the cloud multiplier, including in the ocean path.
            if optical_volumes.is_some() {
                draw_legacy_dlights(&mut pass, &mut self.gpu_profiler, &mut info, &self.ocean);
            }

            // Avoid the native scene capture when there are no clouds, world
            // lighting, entity sky lighting, or live native lightning flashes.
            // Weather splashes are applied later, independently of this pass.
            let blue_sky_scene_active = self.blue_sky_diag & 8 == 0 && (
                (self.clouds_enabled)
                || self.blue_water_environment.world_lighting > 0.0
                || model_sky_world
                || self.blue_water_sky.as_ref().is_some_and(|sky| sky.flash() > 0.0)
            );
            // The sky dome is NOT affected by this haze toggle. Preserve the
            // existing PVS-indoor gate and diagnostic A/B override.
            let blue_sky_air_active = self.blue_sky_diag & 6 == 0
                && native_sky_visible
                && self.blue_water_environment.aerial_perspective
                && !blue_water_indoor_skip;

            if optical_volumes.is_some() {
                if self.ocean_settings.marine_fish { self.marine_fish.draw(&mut pass); }
                // MarineSnow is opaque and depth-writing. Include it in the scene capture
                // before the water (Tidewater App.js / MarineSnow.js), not as a post overlay.
                if let Some(ocean) = self.ocean.as_ref() {
                    ocean.draw_tidewater_snow(&mut pass, flare_scene_format, self.msaa_samples);
                }
                drop(pass);
                // Coral fields must affect the scene before water refraction,
                // haze and underwater optics sample it. No extra scene copy.
                if reef_ao_active {
                    if let Some(reef)=world.reef.as_ref() {
                        self.ao_fields.draw_reef(&self.device,&self.queue,&mut encoder,reef.ao_casters(),
                            &self.targets.depth_view,color_view,resolve_target,view_proj,
                            (render_width,render_height),flare_scene_format,self.msaa_samples);
                    }
                }
                let bw_portal_depth = self.portal_depth.target_view().filter(|_| self.portal_depth.inverse_scale != 0.0).map(|view| (view, self.portal_depth.inverse_scale));
                // Reuse the existing sun CSM for moonlit native world lighting.
                // No second depth pass, shadow textures, or daytime change.
                let moon_csm = if blue_water_moon_csm_active {
                    Some((&self.shadow_resources._array_view, &self.shadow_resources.bevy_sampler,
                        &self.shadow_resources.receiver_buffer))
                } else { None };
                if blue_sky_scene_active {
                    if let Some(atmosphere) = self.blue_water_sky.as_mut().filter(|_| self.sky_backend == 1 || model_sky_world
                        || self.blue_water_environment.world_lighting > 0.0
                        || (self.clouds_enabled)
                        || self.blue_water_environment.weather_backend == 1) {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterClouds, false);
                        let model_sky_lit = atmosphere.apply_scene(&self.device, &self.queue, &mut encoder,
                            color_view, resolve_target, &self.targets.depth_view, self.cloud_shadows_enabled && !self.world.as_ref().is_some_and(|w| w.active_pipeline_variant.forward_cloud_shadows),
                            bw_portal_depth, blue_water_moon_light, moon_csm,
                            (&self.targets.reflection_mask_view, &self.targets.linear_depth_view, sky_world_baked,
                                self.realtime_sky_normals.as_ref().filter(|_| sky_normals_active).map(|s| &s.view)),
                            model_sky_world.then_some((&self.dynamic_model_renderer.entity_lighting_buffer,
                                crate::renderer::models::types::ENTITY_SKY_WORLD_OFFSET,
                                self.sky_world_lighting_strength, self.sky_world_light_isolation)),
                            sky_gain, if model_sky_shared_slot { self.relight_sky.environment() }
                                else if self.sky_backend == 2 { self.ponlai_relight.environment() } else { None },
                            Some(&mut self.gpu_profiler));
                        if self.sky_backend != 0 { self.dynamic_model_renderer.sky_world_refreshed = model_sky_lit; }
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterClouds, true);
                    }
                } else {
                    if self.sky_backend != 0 { self.dynamic_model_renderer.sky_world_refreshed = false; }
                }
                // Light submerged receivers before atmospheric scattering is added.
                if let Some(ocean) = self.ocean.as_ref().filter(|gpu| gpu.backend() != 0) {
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterCausticsReceiver, false);
                    ocean.apply_original_caustics(&self.device, &mut encoder, color_view, &self.targets.depth_view);
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterCausticsReceiver, true);
                }
                if blue_sky_air_active {
                    if let Some(atmosphere) = self.blue_water_sky.as_mut().filter(|_| self.sky_backend == 1) {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterAerial, false);
                        atmosphere.apply_opaque_air(&self.device, &self.queue, &mut encoder,
                            color_view, resolve_target, &self.targets.depth_view, &self.weather.rain.sky_admission());
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterAerial, true);
                    }
                }
                self.gpu_profiler.write_encoder_timestamp(
                    &mut encoder,
                    GpuPass::OceanOptics,
                    false,
                );
                // Only native visible surface fragments and the native
                // underwater composite sample this copy. The earlier caustic
                // receiver performs its own capture when actually enabled.
                // Surface-off above water is an important no-reader A/B: the
                // 3.7MP scene color+depth copy must not continue every frame.
                // Tidewater fogs its submerged lens after the water, at the post
                // anchor (`tidewater_underwater`), instead of the pre-water Godot composite.
                let tidewater_post = self.ocean_settings.backend == 4 && plan.use_post
                    && self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_post_ready(flare_scene_format));
                let native_submerged_capture = self.camera_water_surface
                    > crate::renderer::NO_WATER_SURFACE
                    && matches!(self.ocean_settings.blue_water_underwater_mode, 0 | 1 | 3 | crate::ocean::NINJA_UNDERWATER_MODE)
                    // Fluid Ninja over Hybrid draws the Godot underside, not the native surface;
                    // its post refreshes the scene copy itself (`draw_original_underwater`).
                    && !self.ocean_settings.uses_godot_submerged_mesh();
                // Submerged Hybrid mode 4 draws neither the native surface nor its
                // underwater medium: nothing reads the copy. Tidewater still draws
                // its surface, which refracts the copy from below as well.
                let hybrid_godot_submerged = self.camera_water_surface > crate::renderer::NO_WATER_SURFACE
                    && self.ocean_settings.uses_godot_fog_capture()
                    && self.ocean_settings.backend != 4;
                let native_capture_needed = (self.ocean_settings.surface_pixels && !hybrid_godot_submerged)
                    || native_submerged_capture;
                // Include the original material's scene copy in optics timing.
                if let Some(ocean) = self.ocean.as_ref().filter(|gpu| gpu.backend() != 0 && native_capture_needed) {
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterSceneCapture, false);
                    ocean.capture_original_scene(&self.device, &mut encoder, color_view, &self.targets.depth_view);
                    reef_glow_over_water = reef_visible && self.camera_water_surface <= crate::renderer::NO_WATER_SURFACE
                        && world.reef.as_ref().and_then(|reef| reef.glow_copy_view())
                            .zip(ocean.opaque_scene_depth()).is_some_and(|(bound, copied)| bound == copied);
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterSceneCapture, true);
                }
                let optical_ocean = self
                    .authored_oceans
                    .iter()
                    .find(|(a, _)| {
                        camera.position.x >= a.mins[0]
                            && camera.position.x <= a.maxs[0]
                            && -camera.position.z >= a.mins[1]
                            && -camera.position.z <= a.maxs[1]
                    })
                    .map(|(_, gpu)| &gpu.render_bind_group)
                    .or_else(|| self.ocean.as_ref().map(|gpu| &gpu.render_bind_group))
                    .unwrap_or(&self.ocean_inert_bind_group);
                // Inside the water's real outline, not just its bounding box
                // (`refresh_water_boxes` ran this frame for the same camera).
                let submerged = optical_volumes.is_some()
                    && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE;
                // The wave-aware capture + full-screen composite only matter
                // while the eye is under the rasterized surface (`submerged`
                // already includes the solved wave height at the eye). Above
                // water the Blue Water surface draws its own transmission;
                // running the optics too costs a full-screen pass and tints
                // shoreline pixels that the approximate wave height calls wet.
                let hybrid_wave_optics = self.ocean_settings.backend == 2
                    && self.ocean_settings.blue_water_underwater_mode == 4
                    && self.ocean_settings.blue_water_adapter
                    && submerged
                    && self.ocean.as_ref().is_some_and(|gpu| gpu.backend() != 0);
                // Preserve existing CPU-controlled Godot mesh selection.
                // Only the optical capture/composite becomes wave-aware.
                let hybrid_godot_surface = submerged
                    && self.ocean_settings.uses_godot_submerged_mesh();
                // Hybrid reuses its native mesh with the Godot material. Lakes
                // retains its animated lake mesh and ripple normals on both sides.
                let native_submerged = hybrid_godot_surface && native_submerged_mesh_ready;
                let mut submerged_batches = [None; 8];
                if self.ocean_settings.backend == 2 {
                    static LOG_EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                    let slot = self.eye_wave_slot;
                    let sample = slot.and_then(|slot| self.ocean.as_ref()?.eye_wave_sample(slot));
                    self.eye_wave_log.push(crate::ocean::eye_wave::EyeWaveRecord {
                        adapter_offset: sample.map_or(0.0, |s| s.adapter),
                        native_valid: sample.is_some_and(|s| s.native.is_some()),
                        seconds: LOG_EPOCH.get_or_init(std::time::Instant::now).elapsed().as_secs_f64(),
                        eye: camera.position.to_array(),
                        yaw_pitch: [camera.yaw, camera.pitch],
                        slot,
                        plane: slot
                            .and_then(|slot| world.ocean_surfaces.get(slot))
                            .map_or(f32::NAN, |surface| surface.plane_height),
                        probe_valid: self.eye_wave_correction.is_some(),
                        probe_offset: self.eye_wave_offset,
                        probe_correction: self.eye_wave_correction.unwrap_or(0.0),
                        camera_water_surface: self.camera_water_surface,
                        submerged,
                        godot_mesh: hybrid_godot_surface,
                        cull_radius: crate::ocean::optics::submerged_cull_radius(
                            camera.position.to_array(), &self.water_boxes, world.ocean_masks.as_ref(),
                            self.ocean_settings.underwater_cull_distance_for_medium(plan.use_post && self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_medium_ready())), self.eye_wave_offset,
                        ),
                    });
                }
                if self.ocean_settings.hybrid_waterline_debug > 0
                    && self.ocean_settings.backend == 2
                    && self.ocean_settings.blue_water_underwater_mode == 4
                {
                    // Deliberately no GPU readback, alternate displacement solver,
                    // or frame-dependent allocation. These are the REAL CPU decisions.
                    static DEBUG_EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                    static LAST_SECOND: std::sync::atomic::AtomicU64 =
                        std::sync::atomic::AtomicU64::new(0);
                    let second = DEBUG_EPOCH.get_or_init(std::time::Instant::now)
                        .elapsed().as_secs().saturating_add(1);
                    if LAST_SECOND.swap(second, std::sync::atomic::Ordering::Relaxed) != second {
                        // The pool's plane is reported EVEN IF the camera is
                        // above it. `camera_water_surface` is a wet-only sentinel.
                        let pool = world.ocean_surfaces.iter().enumerate().find(|(_, surface)| {
                            camera.position.x >= surface.minimum[0]
                                && camera.position.x <= surface.maximum[0]
                                && camera.position.z >= surface.minimum[1]
                                && camera.position.z <= surface.maximum[1]
                        });
                        let pool_label = if let Some((slot, surface)) = pool {
                            format!("{slot} plane={:.2} plane_minus_eye={:+.2}",
                                surface.plane_height, surface.plane_height - camera.position.y)
                        } else {
                            "none (outside promoted XZ bounding boxes)".to_string()
                        };
                        println!(
                            "[HYBRID WATERLINE] eye=({:.2},{:.2},{:.2}) pool={} cpu_wet={} cpu_water_surface={:.2} volumes={} optics_volumes={} mesh={} godot_composite={} wave_optics_active={} surface_pixels={} adapter={} gpu_probe_available={} wave_marker_sample=camera_xz display_forward=100_JKA_units gpu_probe_eye_excludes_wake=true debug_mode={}",
                            camera.position.x, camera.position.y, camera.position.z,
                            pool_label, submerged, self.camera_water_surface,
                            self.water_boxes.len(), optical_volumes.is_some(),
                            if hybrid_godot_surface { "Godot" } else { "BlueWater" },
                            submerged, hybrid_wave_optics, self.ocean_settings.surface_pixels,
                            self.ocean_settings.blue_water_adapter,
                            self.ocean.as_ref().and_then(|gpu| gpu.original_underwater_probe()).is_some(),
                            self.ocean_settings.hybrid_waterline_debug,
                        );
                    }
                }
                // The capture serves exactly two readers: the ocean surface
                // shader, which samples it where water is drawn, and the
                // submerged composite, which reads all of it. So the screen area
                // it must cover is the visible water's, or everything when the
                // camera is under water. Scan the same batches the surface pass
                // below will draw, with the same two culling tests, so the
                // rectangle can never be smaller than what gets sampled.
                let optical = self.ocean_settings.optics;
                let mut water_rect: Option<(f32, f32, f32, f32)> = None;
                let mut water_unbounded = false;
                let mut water_visible = false;
                for &batch_index in active.indices {
                    let batch = &active.batches[batch_index];
                    if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                        || batch.ocean_clipmap.is_none()
                        || !batch_area_visible(batch, effective_area_mask)
                        || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                    {
                        continue;
                    }
                    water_visible = true;
                    match aabb_screen_rect(
                        batch.bounds_min,
                        batch.bounds_max,
                        view_proj,
                        render_width.max(1),
                        render_height.max(1),
                    ) {
                        Some((x0, y0, x1, y1)) => {
                            let merged = water_rect
                                .map(|(ax0, ay0, ax1, ay1)| {
                                    (ax0.min(x0), ay0.min(y0), ax1.max(x1), ay1.max(y1))
                                })
                                .unwrap_or((x0, y0, x1, y1));
                            water_rect = Some(merged);
                        }
                        // Straddles the eye: nothing tighter than the full
                        // target is correct for this surface.
                        None => water_unbounded = true,
                    }
                }
                // The normal ocean capture culls using source BSP faces.
                // Extended water can be visible even when those faces are not.
                if self.ocean_sky_extend {
                    if self.ocean_extension_mask != 0 {
                        // A camera-following clipmap isn't bounded by the old
                        // water-face AABB; never scissor away its refraction.
                        water_visible = true;
                        water_unbounded = true;
                    }
                }
                // Nothing can observe the capture: no water on screen to sample
                // it and no submerged composite to blit it. `water_visible` (a
                // bounds test) cannot answer this - it reads true even when the
                // ocean pass puts zero samples on screen - so the occlusion
                // query from a previous frame decides, with the same grace
                // period the simulation gate uses.
                let water_hidden = self.ocean_settings.surface_pixels
                    && self.ocean_visibility.primed
                    && self.ocean_visibility.latest_samples == 0
                    && self.ocean_hidden_time > OCEAN_SIM_GRACE_SECONDS;
                // Native Blue Water has already copied the scene into its own
                // refraction/reflection textures. The legacy Godot copy is only
                // needed by JKA/author-authored water, Godot receiver caustics,
                // the Hybrid submerged surface/composite or glass. This opt-in
                // diagnostic eliminates one potential full-screen color/depth
                // capture without leaving any known legacy consumer unbound.
                let native_only = self.ocean_settings.backend != 0
                    && !godot_receiver_live
                    && (!submerged || tidewater_post)
                    && !hybrid_wave_optics
                    && self.authored_oceans.is_empty();
                let skip_capture = (native_only && !glass_capture_needed)
                    || (!glass_capture_needed && optical.cull && !submerged && !hybrid_wave_optics && water_hidden);
                // The same readers with Godot receiver caustics live: the prepared native surface reads only the
                // capture's `receiver` output, so the fogged colour, depth and their water spans can be skipped
                // (`r_oceanOpticsReceiverOnly`). The Godot fallback surface reads the fogged colour, so it opts out.
                let receiver_only = self.ocean_settings.optics_receiver_only
                    && godot_receiver_live
                    && self.ocean_settings.backend != 0
                    && !submerged
                    && !hybrid_wave_optics
                    && !hybrid_godot_surface
                    // Ocean2 may have a mixture of ready and failed pools, so
                    // BSP fallback optics must retain the full scene capture.
                    && !self.ocean_settings.ninja_requested()
                    && self.authored_oceans.is_empty()
                    && !glass_capture_needed
                    && self.ocean.as_ref().is_some_and(|gpu| gpu.original_surface_prepared());
                let _ = water_visible;
                let scissor = if optical.scissor && !submerged && !hybrid_wave_optics && !water_unbounded {
                    water_rect.map(|(x0, y0, x1, y1)| {
                        // The surface shader offsets its sample by at most
                        // `refraction` in normalized screen space (bsp.wgsl),
                        // so grow the rectangle by that much before clamping.
                        let width = render_width.max(1) as f32;
                        let height = render_height.max(1) as f32;
                        let pad_x = optical.refraction * width + 1.0;
                        let pad_y = optical.refraction * height + 1.0;
                        let x0 = (x0 - pad_x).clamp(0.0, width);
                        let y0 = (y0 - pad_y).clamp(0.0, height);
                        let x1 = (x1 + pad_x).clamp(0.0, width);
                        let y1 = (y1 + pad_y).clamp(0.0, height);
                        (
                            x0 as u32,
                            y0 as u32,
                            (x1 - x0).ceil().max(0.0) as u32,
                            (y1 - y0).ceil().max(0.0) as u32,
                        )
                    })
                } else {
                    None
                };
                // Pair each MSAA color sample with the matching depth sample in
                // the underwater optics capture. Sampling the resolved color with
                // a nearest-depth resolve produces a one-pixel halo at silhouettes.
                if !skip_capture {
                    if self.ocean_settings.backend == 2 && self.ocean_settings.blue_water_caustics_mode == 4
                        && self.ocean_settings.godot_capture_caustics_strength() > 0.0 {
                        self.ocean_optics.ensure_procedural_pattern(&self.device, &mut encoder);
                    }
                    if receiver_only {
                        self.ocean_optics.capture_receiver_only(
                            &self.device,
                            &mut encoder,
                            color_view,
                            &self.targets.depth_view,
                            optical_ocean,
                            scissor,
                        );
                    } else {
                        self.ocean_optics.capture_with_receiver(
                            &self.device,
                            &mut encoder,
                            color_view,
                            &self.targets.depth_view,
                            optical_ocean,
                            scissor,
                            godot_receiver_live,
                            hybrid_wave_optics,
                            submerged && self.ocean_settings.uses_godot_fog_capture() && !tidewater_post,
                        );
                    }
                }
                info.ocean.optics_unbounded = water_unbounded;
                if let Some((x0, y0, x1, y1)) = water_rect {
                    info.ocean.optics_rect =
                        [x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32];
                }
                info.ocean.optics_active = !skip_capture;
                info.ocean.submerged = submerged;
                info.ocean.optics_pixels = scissor
                    .map(|(_, _, w, h)| u64::from(w) * u64::from(h))
                    .unwrap_or_else(|| {
                        if skip_capture {
                            0
                        } else {
                            u64::from(render_width) * u64::from(render_height)
                        }
                    });
                // Hybrid needs the composite even on the DRY side of the flat
                // BSP plane: the GPU wave-aware capture writes an unchanged
                // pixel where the camera ray doesn't actually enter water.
                // Lake underwater modes 5 and 6 replace this medium with their own pass after water.
                let lake_ninja = self.ocean_settings.backend == 3 && (ninja_underwater || source_underwater);
                if !skip_capture && !lake_ninja && !tidewater_post && (hybrid_wave_optics ||
                    (submerged && (!self.ocean.as_ref().is_some_and(|gpu| gpu.original_underwater_active())
                        || self.ocean_settings.uses_godot_underwater()))) {
                    self.ocean_optics
                        .composite(&mut encoder, color_view, resolve_target);
                }
                self.gpu_profiler
                    .write_encoder_timestamp(&mut encoder, GpuPass::OceanOptics, true);
                // The native surface's expensive material is shaded on a true
                // 1/2 or 1/4 resolution attachment before the full-resolution
                // water geometry/depth pass. Match its admitted surface mask
                // to the main ocean pass rather than shading every hidden pool.
                let adaptive_surface_timing = self.ocean_settings.surface_pixels && !hybrid_godot_surface
                    && ninja_ocean && self.ocean_settings.ninja_coast_adaptive;
                let mut coast_adaptive = None;
                if adaptive_surface_timing {
                    self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::OceanSurface, false);
                }
                if self.ocean_settings.surface_pixels && !hybrid_godot_surface
                    && (self.ocean_settings.pixel_detail_mode != 0 || adaptive_surface_timing)
                {
                    let mut admitted_native = 0u8;
                    for &batch_index in active.indices {
                        let batch = &active.batches[batch_index];
                        if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                            || batch.ocean_clipmap.is_none()
                            || !batch_area_visible(batch, effective_area_mask)
                            || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                        { continue; }
                        claim_ocean_clipmap(&mut admitted_native, batch);
                    }
                    if let Some(ocean) = self.ocean.as_mut().filter(|gpu| gpu.backend() != 0) {
                        if adaptive_surface_timing {
                            coast_adaptive = ocean.encode_coast_adaptive(&mut encoder,
                                admitted_native | (self.ocean_extension_mask & ocean_owners), camera);
                        } else {
                            ocean.encode_reduced_original_surface(&mut encoder, admitted_native);
                        }
                    }
                }
                // Only run the query when something consumes it. An occlusion
                // query can suppress early-Z on a depth-writing, discarding
                // pass like this one, so turning both consumers off has to turn
                // the query off too - otherwise its cost is unmeasurable.
                let ocean_query = (self.ocean_settings.surface_pixels
                    && (optical.cull || !self.ocean_settings.simulate_when_hidden))
                    .then(|| self.ocean_visibility.query_index())
                    .flatten();
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA ocean surface and diagnostics"),
                    occlusion_query_set: ocean_query.map(|_| self.ocean_visibility.query_set()),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view,
                        depth_slice: None,
                        resolve_target,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                if !adaptive_surface_timing {
                    self.gpu_profiler
                        .write_render_pass_timestamp(&mut pass, GpuPass::OceanSurface, false);
                }
                // Same interval as the OceanSurface timestamps: hardware VS/FS
                // counts for every ocean surface draw (overshade diagnostic).
                if let Some(query) = stats_query.as_ref() {
                    pass.begin_pipeline_statistics_query(query, 1);
                }
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(active_pipeline_variant.ocean_surface_pipeline.as_ref().expect("render_ocean requires the ocean surface PSO"));
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(2, rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group), &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                // Count the water samples that actually reach the framebuffer.
                // This is the only honest answer to "is the ocean visible": the
                // shape mask discards and world geometry occludes after every
                // CPU test has already said yes.
                if let Some(index) = ocean_query {
                    pass.begin_occlusion_query(index);
                    ocean_query_encoded = true;
                }
                let mut ocean_drawn = 0u8;
                for &batch_index in active.indices {
                    let batch = &active.batches[batch_index];
                    if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                        || batch.ocean_clipmap.is_none() {
                        continue;
                    }
                    if !batch_area_visible(batch, effective_area_mask) {
                        info.ocean.rejected_area =
                            info.ocean.rejected_area.saturating_add(1);
                        continue;
                    }
                    // Note: this culls the water *faces*' bounds, not the mesh
                    // that gets drawn. The clipmap is camera-centred and far
                    // larger than the footprint, so any surviving sliver
                    // submits the whole clipmap for that surface.
                    if !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                    {
                        info.ocean.rejected_frustum =
                            info.ocean.rejected_frustum.saturating_add(1);
                        continue;
                    }
                    info.ocean.clipmap_batches =
                        info.ocean.clipmap_batches.saturating_add(1);
                    if !claim_ocean_clipmap(&mut ocean_drawn, batch) {
                        info.ocean.rejected_duplicate =
                            info.ocean.rejected_duplicate.saturating_add(1);
                        continue;
                    }
                    // Ocean2 uses this pass to collect admission for its native draw.
                    // Any authored fallback has already gone through the world pass.
                    if ninja_ocean && ocean_owners & (1u8 << batch.ocean_clipmap_id) == 0 { continue; }
                    // Keep visibility and simulation alive for the surface-pixels A/B.
                    if !self.ocean_settings.surface_pixels { continue; }
                    info.ocean.clipmaps_drawn = info.ocean.clipmaps_drawn.saturating_add(1);
                    if native_submerged {
                        if let Some(entry) = submerged_batches.get_mut(batch.ocean_clipmap_id as usize) {
                            *entry = Some(batch);
                        }
                        continue;
                    }
                    if let Some(ranges) = batch.ocean_clipmap.as_ref() {
                        let range = &ranges[ocean_clipmap.unwrap_or(0).min(1)];
                        let triangles = (!hybrid_godot_surface).then(|| self.ocean.as_ref()
                            .and_then(|gpu| gpu.original_surface_triangles(batch.ocean_clipmap_id as usize))).flatten()
                            .unwrap_or_else(|| u64::from(range.end.saturating_sub(range.start)) / 3);
                        info.ocean.triangles = info
                            .ocean
                            .triangles
                            .saturating_add(triangles);
                    }
                    let stats_quality = ocean_clipmap.unwrap_or(0).min(1);
                    if let Some(runtime) = world.runtime_ocean_clipmaps.iter().find(|runtime| {
                        runtime.slot == batch.ocean_clipmap_id && runtime.quality == stats_quality
                    }) {
                        info.ocean.minimum_level =
                            info.ocean.minimum_level.max(runtime.current_minimum_level);
                        info.ocean.half_cells =
                            info.ocean.half_cells.max(runtime.current_half_cells);
                    }
                    if ninja_ocean || (!hybrid_godot_surface && self.ocean.as_ref().is_some_and(|gpu|
                        gpu.original_surface_prepared())) {
                        continue;
                    }
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(1,batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group),&[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        6,
                        Self::ocean_bind_group_for(
                            batch,
                            &self.authored_oceans,
                            &self.ocean,
                            &self.ocean_inert_bind_group,
                        ),
                        &[],
                    );
                    if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                    draw_world_batch(&mut pass, batch, 0..1, ocean_clipmap);
                }
                // Sky-continuation geometry cannot depend on whether its
                // original water brush survived this frame's BSP PVS/area list.
                // Draw at most once per qualified pool through the SAME Unified
                // ocean pass, shader and material; depth still occludes land.
                if ninja_ocean {
                    ocean_drawn |= self.ocean_extension_mask & ocean_owners;
                } else if self.ocean_sky_extend && self.ocean_settings.surface_pixels {
                    for (slot, extension) in world.ocean_sky_regions.iter().enumerate() {
                        let Some(_extension) = extension else { continue; };
                        if slot >= 8 || self.ocean_extension_mask >> slot & 1 == 0 { continue; }
                        let bit = 1u8 << slot;
                        if ocean_drawn & bit != 0 { continue; }
                        // The clipmap is centered on the viewer, not bounded
                        // by the original (possibly off-PVS) BSP water face.
                        let Some(runtime) = world.runtime_ocean_clipmaps.iter().find(|runtime|
                            runtime.slot as usize == slot && runtime.quality == ocean_clipmap.unwrap_or(0).min(1))
                        else { continue; };
                        let radius = runtime.layout.coverage_radius(runtime.current_half_cells);
                        let plane = world.ocean_surfaces[slot].plane_height;
                        let lower = [runtime.current_centre[0]-radius, plane-512.0,
                            runtime.current_centre[1]-radius];
                        let upper = [runtime.current_centre[0]+radius, plane+512.0,
                            runtime.current_centre[1]+radius];
                        if !main_view_aabb_visible(lower, upper) { continue; }
                        let Some(batch) = world.ocean_sky_representatives[slot]
                            .and_then(|index| world.full_batches.get(index))
                        else { continue; };
                        let Some(ranges) = batch.ocean_clipmap.as_ref() else { continue; };
                        let range = &ranges[ocean_clipmap.unwrap_or(0).min(1)];
                        if range.is_empty() { continue; }
                        ocean_drawn |= bit;
                        info.ocean.clipmap_batches = info.ocean.clipmap_batches.saturating_add(1);
                        info.ocean.clipmaps_drawn = info.ocean.clipmaps_drawn.saturating_add(1);
                        if native_submerged {
                            submerged_batches[slot] = Some(batch);
                            continue;
                        }
                        let original = (!hybrid_godot_surface).then(|| self.ocean.as_ref()
                            .and_then(|gpu| gpu.original_surface_triangles(slot))).flatten();
                        info.ocean.triangles = info.ocean.triangles.saturating_add(
                            original.unwrap_or(u64::from(range.end-range.start)/3));
                        if let Some(runtime) = world.runtime_ocean_clipmaps.iter().find(|runtime|
                            runtime.slot as usize == slot && runtime.quality == ocean_clipmap.unwrap_or(0).min(1)) {
                            info.ocean.minimum_level = info.ocean.minimum_level.max(runtime.current_minimum_level);
                            info.ocean.half_cells = info.ocean.half_cells.max(runtime.current_half_cells);
                        }
                        if !hybrid_godot_surface && self.ocean.as_ref().is_some_and(|gpu|
                            gpu.original_surface_prepared()) { continue; }
                        if capture_api_calls {
                            info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(2);
                            info.perf_encode_calls.world_helper_draw_indexed =
                                info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1);
                        }
                        pass.set_bind_group(1, batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                        pass.set_bind_group(6, Self::ocean_bind_group_for(batch,
                            &self.authored_oceans, &self.ocean, &self.ocean_inert_bind_group), &[]);
                        draw_world_batch(&mut pass, batch, 0..1, ocean_clipmap);
                    }
                }
                if native_submerged {
                    if let (Some(pipeline), Some(ocean)) =
                        (active_pipeline_variant.ocean_native_mesh_pipeline.as_ref(), self.ocean.as_ref())
                    {
                        pass.set_pipeline(pipeline);
                        for (slot, batch) in submerged_batches.iter().enumerate() {
                            let Some(batch) = batch else { continue; };
                            pass.set_bind_group(1, batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                            pass.set_bind_group(6, Self::ocean_bind_group_for(batch,
                                &self.authored_oceans, &self.ocean, &self.ocean_inert_bind_group), &[]);
                            if let Some(triangles) = ocean.draw_submerged_native_mesh(&mut pass, slot) {
                                info.ocean.triangles = info.ocean.triangles.saturating_add(triangles);
                            }
                        }
                        if capture_api_calls {
                            let drawn = submerged_batches.iter().flatten().count() as u32;
                            info.perf_encode_calls.set_pipeline += 2;
                            info.perf_encode_calls.set_bind_group += drawn * 2;
                            info.perf_encode_calls.set_vertex_buffer += drawn + 2;
                            info.perf_encode_calls.set_index_buffer += drawn + 1;
                            info.perf_encode_calls.draw_indexed += drawn;
                        }
                        // Later translucent and diagnostic draws share this pass.
                        pass.set_pipeline(active_pipeline_variant.ocean_surface_pipeline.as_ref().expect("render_ocean requires the ocean surface PSO"));
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    }
                }
                // Draw the pre-existing geometric clipmap first. The analytic
                // tail then fills only the exterior and cannot occlude displaced
                // near-water triangles.
                if legacy_ocean && self.ocean_sky_infinite && self.ocean_settings.surface_pixels && !matches!(self.ocean_settings.backend, 3 | 4) {
                    if let Some(far_pipeline) = active_pipeline_variant.ocean_far_pipeline.as_ref() {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(far_pipeline);
                        for (slot, region) in world.ocean_sky_regions.iter().enumerate() {
                            if region.is_none() || slot >= 8 || self.ocean_extension_mask >> slot & 1 == 0 { continue; }
                            if (!hybrid_godot_surface || native_submerged)
                                && self.ocean.as_ref().is_some_and(|gpu| gpu.original_surface_prepared()) {
                                continue;
                            }
                            let Some(batch) = world.ocean_sky_representatives[slot]
                                .and_then(|index| world.full_batches.get(index)) else {continue;};
                            if capture_api_calls {
                                info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(2);
                                info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1);
                            }
                            pass.set_bind_group(1, batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                            pass.set_bind_group(6, Self::ocean_bind_group_for(batch,
                                &self.authored_oceans, &self.ocean, &self.ocean_inert_bind_group), &[]);
                            pass.draw(0..3, 0..1);
                            info.ocean.analytic_draws = info.ocean.analytic_draws.saturating_add(1);
                        }
                    }
                }
                if let Some(ocean) = self.ocean.as_ref().filter(|gpu| self.ocean_settings.surface_pixels
                    && gpu.backend() != 0 && !hybrid_godot_surface) {
                    let (mut drawn, horizon_only, horizon_triangles) = ocean.draw_original_surfaces(&mut pass, ocean_drawn, coast_adaptive);
                    // Tidewater ShoreBreak lip, directly after the water as before.
                    if ocean.tidewater_spray_active()
                        && self.ocean_settings.tidewater.ab & crate::ocean::AB_SHORE_NO_RIBBON == 0 {
                        use crate::ocean::{ShorePhase, ShoreTimer};
                        self.gpu_profiler.pass(&mut pass, ShorePhase::Ribbon, false);
                        drawn += ocean.draw_tidewater_shore(&mut pass, ocean_drawn);
                        self.gpu_profiler.pass(&mut pass, ShorePhase::Ribbon, true);
                    }
                    // Distance modes run the expensive original fragment only
                    // nearby, feathered over the genuine reduced far image.
                    ocean.draw_original_near_detail(&mut pass, ocean_drawn);
                    info.ocean.original_surfaces = drawn;
                    if self.ocean_settings.adaptive_mesh_debug {
                        let (baseline, selected, counted, missing) =
                            ocean.original_adaptive_mesh_counts(ocean_drawn);
                        info.ocean.adaptive_mesh_baseline_triangles = baseline;
                        info.ocean.adaptive_mesh_selected_triangles = selected;
                        info.ocean.adaptive_mesh_counted_slots = counted;
                        info.ocean.adaptive_mesh_uncounted_slots = missing;
                    }
                    info.ocean.clipmaps_drawn = info.ocean.clipmaps_drawn.saturating_add(horizon_only);
                    info.ocean.triangles = info.ocean.triangles.saturating_add(horizon_triangles);
                    if capture_api_calls {
                        info.perf_encode_calls.set_pipeline += drawn + 1;
                        info.perf_encode_calls.set_bind_group += drawn * 4 + 6;
                        info.perf_encode_calls.set_vertex_buffer += drawn + 2;
                        info.perf_encode_calls.set_index_buffer += drawn + 1;
                        info.perf_encode_calls.draw_indexed += drawn * 2;
                    }
                    // Later translucent and diagnostic draws share this pass.
                    // Restore the host pipeline's camera/resource contracts.
                    pass.set_pipeline(active_pipeline_variant.ocean_surface_pipeline.as_ref().expect("render_ocean requires the ocean surface PSO"));
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(2, rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group), &[]);
                    pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                    pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                    pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                }
                // GPU marker works in BOTH Hybrid mode-4 mesh branches; it
                // never changes the branch, optics, or any world shader binding.
                if self.ocean_settings.backend == 2
                    && self.ocean_settings.blue_water_underwater_mode == 4
                    && self.ocean_settings.hybrid_waterline_debug == 3
                {
                    if let Some(ocean) = &self.ocean {
                        ocean.draw_original_waterline_marker(&mut pass);
                    }
                }
                if ocean_query.is_some() {
                    pass.end_occlusion_query();
                }
                if stats_query.is_some() {
                    pass.end_pipeline_statistics_query();
                    self.frame_time_graph.ocean_stats_query_ended();
                }
                self.gpu_profiler
                    .write_render_pass_timestamp(&mut pass, GpuPass::OceanSurface, true);
            }

            // An all-off A/B can omit the render-pass split itself, not just
            // the shaders encoded inside it. Without this, a large pass-boundary
            // cost would remain hidden even when all sky work is suppressed.
            if optical_volumes.is_none() && (blue_sky_scene_active || blue_sky_air_active) {
                drop(pass);
                let bw_portal_depth = self.portal_depth.target_view().filter(|_| self.portal_depth.inverse_scale != 0.0).map(|view| (view, self.portal_depth.inverse_scale));
                // Reuse the existing sun CSM for moonlit native world lighting.
                // No second depth pass, shadow textures, or daytime change.
                let moon_csm = if blue_water_moon_csm_active {
                    Some((&self.shadow_resources._array_view, &self.shadow_resources.bevy_sampler,
                        &self.shadow_resources.receiver_buffer))
                } else { None };
                if blue_sky_scene_active {
                    if let Some(atmosphere) = self.blue_water_sky.as_mut() {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterClouds, false);
                        let model_sky_lit = atmosphere.apply_scene(&self.device, &self.queue,
                            &mut encoder, color_view, resolve_target, &self.targets.depth_view,
                            self.cloud_shadows_enabled && !self.world.as_ref().is_some_and(|w| w.active_pipeline_variant.forward_cloud_shadows), bw_portal_depth, blue_water_moon_light, moon_csm,
                            (&self.targets.reflection_mask_view, &self.targets.linear_depth_view, sky_world_baked,
                                self.realtime_sky_normals.as_ref().filter(|_| sky_normals_active).map(|s| &s.view)),
                            model_sky_world.then_some((&self.dynamic_model_renderer.entity_lighting_buffer,
                                crate::renderer::models::types::ENTITY_SKY_WORLD_OFFSET,
                                self.sky_world_lighting_strength, self.sky_world_light_isolation)),
                            sky_gain, if model_sky_shared_slot { self.relight_sky.environment() }
                                else if self.sky_backend == 2 { self.ponlai_relight.environment() } else { None },
                            Some(&mut self.gpu_profiler));
                        if self.sky_backend != 0 { self.dynamic_model_renderer.sky_world_refreshed = model_sky_lit; }
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterClouds, true);
                    }
                } else {
                    if self.sky_backend != 0 { self.dynamic_model_renderer.sky_world_refreshed = false; }
                }
                // The unsplit water path formerly attributed aerial compositing
                // to BlueWaterClouds; time it in the same bucket as the split path.
                if blue_sky_air_active {
                    if let Some(atmosphere) = self.blue_water_sky.as_mut().filter(|_| self.sky_backend == 1) {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterAerial, false);
                        atmosphere.apply_opaque_air(&self.device, &self.queue, &mut encoder,
                            color_view, resolve_target, &self.targets.depth_view, &self.weather.rain.sky_admission());
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterAerial, true);
                    }
                }
                pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor {label:Some("scene after native clouds"),color_attachments:&[Some(wgpu::RenderPassColorAttachment {view:color_view,depth_slice:None,resolve_target,ops:wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {view:&self.targets.depth_view,depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()});
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                pass.set_bind_group(0,&self.camera_bind_group,&[]);
                pass.set_bind_group(2,if enhanced_world_shader {rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)}else{&world.lighting_bind_group_lean},&[]);
                pass.set_bind_group(3,world_shadow_receiver_bind_group,&[]);
                pass.set_bind_group(4,&self.planar_reflection.bind_group,&[]);
                if enhanced_world_shader {pass.set_bind_group(5,&self.ocean_optics.bind_group,&[]);}
                pass.set_vertex_buffer(0,world.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1,world.legacy_dlight_surface_id_buffer.slice(..));
                pass.set_index_buffer(world.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
            }

            if glass_capture_needed {
                // Both BSP panes and translucent models sample the scene after
                // opaque geometry, never the attachment they are writing.
                drop(pass);
                if optical_volumes.is_none() {
                self.ocean_optics.capture(
                    &self.device,
                    &mut encoder,
                    color_view,
                    &self.targets.depth_view,
                    &self.ocean_inert_bind_group,
                    None,
                );
                }
                self.glass_world.as_ref().expect("glass pipeline").capture_geometry(
                    &self.queue, &mut encoder, &self.ocean_optics, &self.camera_bind_group, world,
                    &active.batches, &active.indices, &deferred_transparent,
                    &self.dynamic_model_renderer, self.gpu_driven_enabled,
                );
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA glass transmission"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view,
                        depth_slice: None,
                        resolve_target,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            }

            if !deferred_transparent.is_empty() {
                world_transfer_rect = if can_bound_world_transfers {
                    bounded_world_transfer_rect(deferred_transparent.iter().map(|&position|
                        &active.batches[active.indices[position]]), active_pipeline_variant,
                        view_proj, render_width, render_height)
                } else { None };
                // Opaque dynamic models have populated depth (and, when enabled,
                // the ocean has already rendered). Restore BSP state and draw the
                // transparency queue with its authored stage / fog ordering.
                // The visibility walk has already selected these exact batches.
                current_pipeline = None;
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(
                    2,
                    if enhanced_world_shader {
                        rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                    } else {
                        &world.lighting_bind_group_lean
                    },
                    &[],
                );
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                if enhanced_world_shader {
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                }
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

                // Reuse this *ordered* transparent command stream when its exact
                // pipelines, bindings, indices and target format are unchanged.
                // Unlike grouping by shader, the bundle cannot reorder alpha
                // blending or depth-equal siblings. Legacy fog replay is left on
                // the original direct path until it can be included in the key.
                // Encoded (display-space) blending is cached too when the whole
                // stream shares one encoding, so one pass switch precedes replay;
                // a mixed stream keeps the direct path's per-batch switches.
                let deferred_encoded = |position: usize| {
                    let batch = &active.batches[active.indices[position]];
                    encoded_world && !batch.source.glass_primary
                        && active_pipeline_variant.encoded_world_pipelines.contains_key(&batch.source.pipeline)
                };
                let cache_encoded = deferred_transparent.first().is_some_and(|&position| deferred_encoded(position));
                let cache_deferred = !glass_capture_needed && !self.gpu_driven_enabled
                    && !render_ocean
                    && optical_volumes.is_none()
                    && self.planar_reflection_debug_mode == PlanarReflectionDebugMode::Off
                    && deferred_transparent.len() >= 48
                    && deferred_transparent.iter().all(|&position| deferred_encoded(position) == cache_encoded)
                    && !deferred_transparent.iter().any(|&position| {
                        let batch = &active.batches[active.indices[position]];
                        batch.source.legacy_fog_pass && self.weather.fog.legacy_uses_separate_pass(
                            batch.source.fog_is_global,
                            batch.source.blend_local_fog_in_stage,
                            batch.source.global_fog_post_eligible,
                            batch.source.legacy_additive_only,
                        ) && (batch.source.fog[3] > 0.001
                            || self.weather.fog.legacy_drawfog_value() == 1)
                    });
                let mut used_deferred_bundle = false;
                if cache_deferred {
                    let bundle_cache = &mut self.deferred_world_bundles;
                    bundle_cache.scratch.clear();
                    for &active_pos in &deferred_transparent {
                        let batch = &active.batches[active.indices[active_pos]];
                        let (binding, pipeline) = active_pipeline_variant.base_pipeline(batch);
                        let pipeline = if cache_encoded {
                            &active_pipeline_variant.encoded_world_pipelines[&batch.source.pipeline]
                        } else { pipeline };
                        bundle_cache.scratch.push(DeferredCommand {
                            pipeline: pipeline.clone(),
                            binding,
                            surface: batch.bind_group.clone(),
                            ocean: enhanced_world_shader.then(||
                                Self::ocean_bind_group_for(
                                    batch, &self.authored_oceans, &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ).clone()),
                            indices: batch.indexed_range.clone(),
                        });
                    }
                    let resources = DeferredResources {
                        camera: self.camera_bind_group.clone(),
                        lighting: if enhanced_world_shader {
                            rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group).clone()
                        } else {
                            world.lighting_bind_group_lean.clone()
                        },
                        shadow: world_shadow_receiver_bind_group.clone(),
                        planar: self.planar_reflection.bind_group.clone(),
                        optical: enhanced_world_shader.then(|| self.ocean_optics.bind_group.clone()),
                        vertices: world.vertex_buffer.clone(),
                        dlight_ids: world.legacy_dlight_surface_id_buffer.clone(),
                        indices: world.index_buffer.clone(),
                        color_format: if cache_encoded {
                            crate::renderer::world::legacy_blend::encoded_format(flare_scene_format)
                        } else { flare_scene_format },
                        sample_count: self.msaa_samples,
                    };
                    let result = bundle_cache.update(&self.device, resources);
                    if capture_api_calls {
                        info.perf_deferred_bundle_hit = u32::from(result.reused);
                        info.perf_deferred_bundle_build = u32::from(result.built);
                    }
                    if let Some(bundle) = bundle_cache.bundle() {
                        world_encoding!(cache_encoded);
                        pass.execute_bundles(std::iter::once(bundle));
                        for (kind, binds) in result.program_binds.into_iter().enumerate() {
                            info.world_shader_programs.binds[kind] = info.world_shader_programs.binds[kind].saturating_add(binds);
                            if kind == 0 { info.world_general_binds = info.world_general_binds.saturating_add(binds); }
                            else { info.world_specialized_binds = info.world_specialized_binds.saturating_add(binds); }
                        }
                        if capture_api_calls {
                            info.perf_deferred_bundle_draws = result.represented_draws;
                        }
                        used_deferred_bundle = true;
                        // execute_bundles invalidates the render pass draw state.
                        // Restore the same baseline bindings as the direct path
                        // so following projected lights/FX never inherit stale
                        // or missing inputs. The next pipeline is bound by its
                        // own draw path.
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(2, if enhanced_world_shader {
                            rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                        } else {
                            &world.lighting_bind_group_lean
                        }, &[]);
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        if enhanced_world_shader {
                            pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                        }
                        current_pipeline = None;
                    }
                } else {
                    // Don't keep a cached plan across paths with different
                    // attachments/order (underwater, planar, GPU-driven, fog).
                    self.deferred_world_bundles.clear();
                }
                if !used_deferred_bundle {
                for &active_pos in &deferred_transparent {
                    let batch_index = active.indices[active_pos];
                    let batch = &active.batches[batch_index];
                    if batch.source.glass_primary {
                        world_encoding!(false);
                        pass.set_pipeline(&self.glass_world.as_ref().expect("glass pipeline").pipelines[&batch.source.pipeline.cull]);
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        pass.set_bind_group(2, &self.ocean_optics.bind_group, &[]);
                        if self.gpu_driven_enabled {
                            let offset = u64::from(batch.cull_index) * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                            pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                        } else {
                            draw_world_batch(&mut pass, batch, 0..1, None);
                        }
                        pass.set_bind_group(2, if enhanced_world_shader {
                            rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                        } else { &world.lighting_bind_group_lean }, &[]);
                        current_pipeline = None;
                        // The captured opaque scene already contains its fog.
                        continue;
                    }
                    world_encoding!(active_pipeline_variant.encoded_world_pipelines.contains_key(&batch.source.pipeline));
                    // Stageless fog boundaries have no base pass (TaystJK FP_LE).
                    if !batch.source.fog_only {
                        let (base_binding, base_pso) = active_pipeline_variant.base_pipeline(batch);
                        let base_pso = if encoded_world_active {
                            &active_pipeline_variant.encoded_world_pipelines[&batch.source.pipeline]
                        } else { base_pso };
                        if current_pipeline != Some(base_binding) {
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(
                                base_pso,
                            );
                            current_pipeline = Some(base_binding);
                            count_world_program_bind(&mut info, base_binding);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(1, &batch.bind_group, &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                        }
                        if self.gpu_driven_enabled {
                            let offset = u64::from(batch.cull_index)
                                * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                            if capture_api_calls { info.perf_encode_calls.draw_indexed_indirect = info.perf_encode_calls.draw_indexed_indirect.saturating_add(1); }
                            pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                        } else {
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch(&mut pass, batch, 0..1, None);
                        }
                    }

                    // Preserve the existing OpenJK material-then-fog ordering.
                    // `active_pos` points back into the original ordered list, so a
                    // depth-writing sibling stage that stayed pre-water still counts
                    // when selecting the depth-equal vs depth-test fog pipeline.
                    let next_is_same_surface =
                        active
                            .indices
                            .get(active_pos + 1)
                            .is_some_and(|&next_index| {
                                same_world_surface(batch, &active.batches[next_index])
                            });
                    let surface_writes_depth = active.indices[..=active_pos]
                        .iter()
                        .rev()
                        .map(|&index| &active.batches[index])
                        .take_while(|sibling| same_world_surface(batch, sibling))
                        .any(|sibling| sibling.source.pipeline.depth_write);
                    let needs_fog_pass = !next_is_same_surface
                        && batch.source.legacy_fog_pass
                        && self.weather.fog.legacy_uses_separate_pass(
                            batch.source.fog_is_global,
                            batch.source.blend_local_fog_in_stage,
                            batch.source.global_fog_post_eligible,
                            batch.source.legacy_additive_only,
                        )
                        && (batch.source.fog[3] > 0.001
                            || self.weather.fog.legacy_drawfog_value() == 1);
                    if needs_fog_pass {
                        if let Some(fog_pipeline) = (if encoded_world_active {
                            &active_pipeline_variant.encoded_fog_pipelines
                        } else { &active_pipeline_variant.fog_pass_pipelines })
                            .get(&(batch.source.pipeline, surface_writes_depth))
                        {
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            pass.set_pipeline(fog_pipeline);
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(1, &batch.bind_group, &[]);
                            if enhanced_world_shader {
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(
                                    6,
                                    Self::ocean_bind_group_for(
                                        batch,
                                        &self.authored_oceans,
                                        &self.ocean,
                                        &self.ocean_inert_bind_group,
                                    ),
                                    &[],
                                );
                            }
                            if self.gpu_driven_enabled {
                                let offset = u64::from(batch.cull_index)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
                                if capture_api_calls { info.perf_encode_calls.draw_indexed_indirect = info.perf_encode_calls.draw_indexed_indirect.saturating_add(1); }
                                pass.draw_indexed_indirect(&world.indirect_buffer, offset);
                            } else {
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch(&mut pass, batch, 0..1, None);
                            }
                            current_pipeline = None;
                        }
                    }
                }
                } // direct ordered transparent draws
            }
            world_encoding!(false);
            if optical_volumes.is_none() {
                draw_legacy_dlights(&mut pass, &mut self.gpu_profiler, &mut info, &self.ocean);
            }
            self.post_ocean_transparent_scratch = deferred_transparent;
            self.pre_optics_overlay_scratch = pre_optics_overlay;
            // Ground truth, for the next frame's gates. `clipmaps_drawn` is NOT
            // usable here: a promoted surface's bounds routinely surround the
            // camera, so it reads 1 while the mask and world occluders leave
            // nothing on screen. Until the first readback lands, assume visible.
            let water_on_screen = !self.ocean_settings.surface_pixels
                || !self.ocean_visibility.primed
                || self.ocean_visibility.latest_samples > 0
                || info.ocean.submerged;
            if water_on_screen {
                self.ocean_hidden_time = 0.0;
            } else {
                self.ocean_hidden_time += frame_delta.max(0.0);
            }

            // The surface-off A/B should retain simulation, but no visible
            // spray draw is needed when promoted water itself is invisible.
            if let Some(ocean) = self.ocean.as_ref().filter(|_| self.ocean_settings.surface_pixels) {
                ocean.draw_spray(
                    &mut pass,
                    &self.camera_bind_group,
                    self.ocean_spray_pipeline.as_ref(),
                );
            }
            for (_, ocean) in &self.authored_oceans {
                if !self.ocean_settings.surface_pixels { continue; }
                ocean.draw_spray(
                    &mut pass,
                    &self.camera_bind_group,
                    self.ocean_spray_pipeline.as_ref(),
                );
            }
            // Developer river patches: the Single Layer Water body over a copy of
            // the scene without the river, after world transparency. The swapchain
            // (no post, no MSAA) cannot be copied; encode_live_rivers reports it.
            if let Some(water) = self.river_surface.as_ref().filter(|water| {
                (plan.use_post || self.msaa_samples > 1 || self.wireframe_mask & ui::wireframe::RIVER != 0)
                    && ((water.ready_for(flare_scene_format, self.msaa_samples)
                        && self.live_rivers.iter().any(|river| river.draw_enabled() && river.body_group().is_some() && fluid_drawn_as_water(&self.ninja_lava, &self.ninja_slime, river.kind())))
                        || (thick_medium_candidate && water.submerged_ready_for(flare_scene_format, self.msaa_samples, crate::renderer::depth_format())))
            }) {
                drop(pass);
                // Encoder endpoints: the river breaks the world pass anyway.
                self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RiverDraw, false);
                let copyable = plan.use_post || self.msaa_samples > 1;
                water.classify_eyes(&mut encoder, &self.live_rivers);
                river_eyes_classified = true;
                let draw_water = water.ready_for(flare_scene_format, self.msaa_samples)
                    && self.live_rivers.iter().any(|r| r.draw_enabled() && fluid_drawn_as_water(&self.ninja_lava, &self.ninja_slime, r.kind()));
                if copyable && draw_water {
                    water.capture(&self.device, &mut encoder, color_view, &self.targets.depth_view);
                }
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("scene after river copy"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {view:color_view,depth_slice:None,resolve_target,ops:wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
                    depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {view:&self.targets.depth_view,depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                let environment = if self.sky_backend == 2 { self.ponlai_relight.environment().map(|e| &e.bind_group) }
                    else { self.blue_water_sky.as_ref().filter(|_| self.sun_override || self.sky_backend == 1)
                        .map(|atmosphere| &atmosphere.sky.environment().bind_group) };
                if copyable && draw_water {
                    for river in self.live_rivers.iter().filter(|r| r.draw_enabled() && fluid_drawn_as_water(&self.ninja_lava, &self.ninja_slime, r.kind())) {
                        water.draw(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                        // Water mesh quadtree tiles beyond the camera window.
                        water.draw_far(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                    }
                    for river in self.live_rivers.iter().filter(|r| r.draw_enabled() && fluid_drawn_as_water(&self.ninja_lava, &self.ninja_slime, r.kind())) {
                        water.draw_composite(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                        water.draw_composite_far(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                    }
                    // Whitewater sprites (r_riverWhitewater) over the finished water.
                    for river in self.live_rivers.iter().filter(|r| r.draw_enabled() && r.is_water()) {
                        water.draw_spray(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                    }
                }
                if copyable && self.live_rivers.iter().any(|river| river.draw_enabled() && river.contains_eye_xy(camera)) {
                    // Reuse the same copy allocation. The nearest depth now
                    // includes the exact displaced underside, ending absorption
                    // at the interface rather than fogging the air beyond it.
                    drop(pass);
                    water.capture_submerged(&self.device, &mut encoder, color_view, &self.targets.depth_view);
                    pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("river submerged optics"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {view:color_view,depth_slice:None,resolve_target,ops:wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
                        depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {view:&self.targets.depth_view,depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()
                    });
                    tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                    for river in self.live_rivers.iter().filter(|river| river.draw_enabled() && river.contains_eye_xy(camera)) {
                        water.draw_submerged(&mut pass, river);
                    }
                }
                if draw_water && self.wireframe_mask & ui::wireframe::RIVER != 0 {
                    for river in self.live_rivers.iter().filter(|r| r.draw_enabled()) {
                        water.draw_wire(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                        water.draw_wire_far(&mut pass, &self.camera_bind_group, &self.shadow_resources.receiver_bind_group, environment, river);
                    }
                }
                self.gpu_profiler.write_render_pass_timestamp(&mut pass, GpuPass::RiverDraw, true);
                // Restore the world pass's shared bindings for what follows.
                pass.set_bind_group(0,&self.camera_bind_group,&[]);
                pass.set_bind_group(2,if enhanced_world_shader {rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)}else{&world.lighting_bind_group_lean},&[]);
                pass.set_bind_group(3,world_shadow_receiver_bind_group,&[]);
                pass.set_bind_group(4,&self.planar_reflection.bind_group,&[]);
                if enhanced_world_shader {pass.set_bind_group(5,&self.ocean_optics.bind_group,&[]);}
                pass.set_vertex_buffer(0,world.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1,world.legacy_dlight_surface_id_buffer.slice(..));
                pass.set_index_buffer(world.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
            }

            let ninja_fire_drawn = ninja_fire_active && self.ninja_fire.draw(&mut pass);
            let ninja_blood_drawn = ninja_blood_active && self.ninja_blood.draw(&mut pass, false);
            let lava_embers_drawn = ninja_lava_active && self.ninja_lava_embers.draw(&mut pass);
            if ninja_fire_drawn || ninja_blood_drawn || lava_embers_drawn {
                pass.set_bind_group(0,&self.camera_bind_group,&[]);
                pass.set_bind_group(2,if enhanced_world_shader {rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)}else{&world.lighting_bind_group_lean},&[]);
                pass.set_bind_group(3,world_shadow_receiver_bind_group,&[]);
                pass.set_bind_group(4,&self.planar_reflection.bind_group,&[]);
                if enhanced_world_shader {pass.set_bind_group(5,&self.ocean_optics.bind_group,&[]);}
                pass.set_vertex_buffer(0,world.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1,world.legacy_dlight_surface_id_buffer.slice(..));
                pass.set_index_buffer(world.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
            }

            if force_shockwave_present {
                // The normal Glass capture preceded deferred BSP stages. A
                // replacement-color effect sampling it would repaint authored
                // overlays/lightmaps with stage-0 gray. Re-capture the *finished*
                // BSP scene immediately before the dynamic FX that sample it.
                // Force casts last only 500ms; zero extra pass otherwise.
                drop(pass);
                self.ocean_optics.capture(
                    &self.device, &mut encoder, color_view, &self.targets.depth_view,
                    &self.ocean_inert_bind_group, None,
                );
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA force shockwave over completed BSP materials"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view, depth_slice: None, resolve_target,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            }

            // OpenJK BSP global fog for Legacy 1/2: every world stage and
            // depth-writing entity is complete, while saber blades and other
            // blended entity FX (no fog pass in OpenJK) are drawn after it.
            if active_world_variant.is_none_or(|key| key.material_map_debug == 0)
                && self.weather.fog.legacy_global_fog_active()
            {
                let target = color_view.texture();
                if let Some(((format, _), pipeline)) = self.legacy_global_fog_pipeline.as_ref()
                    .filter(|((_, samples), _)| *samples == target.sample_count())
                {
                    let encoded = !format.is_srgb()
                        && target.format().is_srgb()
                        && target.format().remove_srgb_suffix() == *format;
                    if encoded {
                        // Blend on the stored display-space values through the
                        // UNORM alias, like OpenJK's LDR framebuffer. The alias
                        // pass never resolves; the pass resumed below does.
                        drop(pass);
                        let alias = target.create_view(&wgpu::TextureViewDescriptor {
                            label: Some("JKA legacy global fog display-space alias"),
                            format: Some(*format),
                            ..Default::default()
                        });
                        {
                            let mut fog_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("JKA legacy global fog"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &alias, depth_slice: None, resolve_target: None,
                                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                                })],
                                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                    view: &self.targets.depth_view,
                                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                                    stencil_ops: None,
                                }),
                                ..Default::default()
                            });
                            tile_cost::scissor(&mut fog_pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                            fog_pass.set_pipeline(pipeline);
                            fog_pass.set_bind_group(0, &self.legacy_fog_bind_group, &[]);
                            fog_pass.draw(0..3, 0..1);
                        }
                        if capture_api_calls { info.perf_encode_calls.render_passes += 2; }
                        pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("JKA entity FX after legacy global fog"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: color_view, depth_slice: None, resolve_target,
                                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                            })],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &self.targets.depth_view,
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                                stencil_ops: None,
                            }),
                            ..Default::default()
                        });
                        tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                    } else if target.format() == *format {
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0, &self.legacy_fog_bind_group, &[]);
                        pass.draw(0..3, 0..1);
                    }
                    if capture_api_calls {
                        info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1);
                        info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1);
                        info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1);
                    }
                }
            }

            // In the ordinary path this phase used to run immediately after
            // opaque models, before transparent BSP water. Match the ocean path:
            // composite non-depth-writing FX only after world transparency.
            {
                self.gpu_profiler.write_render_pass_timestamp(
                    &mut pass,
                    GpuPass::DynamicModelsTranslucent,
                    false,
                );
                self.dynamic_model_renderer.draw_scene_phase(
                    &mut pass,
                    &self.camera_bind_group,
                    false,
                    if split_dynamic_for_ocean {
                        self.ray_traced_shadows
                            .as_ref()
                            .filter(|_| {
                                self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware
                            })
                            .and_then(|rt| {
                                rt.model_receivers
                                    .as_ref()
                                    .map(|models| (models, &rt.receiver_bind_group))
                            })
                    } else {
                        None
                    },
                    Some(&mut self.gpu_profiler),
                    None,
                    false,
                );
                // The submerged FX were drawn before the water.
                self.dynamic_model_renderer.fx_water_split.set(crate::renderer::models::types::FxWaterSplit::Off);
                self.gpu_profiler.write_render_pass_timestamp(
                    &mut pass,
                    GpuPass::DynamicModelsTranslucent,
                    true,
                );
            }

            self.weather
                .atmosphere
                .render(&mut pass, &self.camera_bind_group);
            if self.weather.rain.enabled {
                self.gpu_profiler
                    .write_render_pass_timestamp(&mut pass, GpuPass::RainDraw, false);
            }
            self.weather.rain.render(&mut pass, &self.camera_bind_group);
            if self.weather.rain.enabled {
                self.gpu_profiler
                    .write_render_pass_timestamp(&mut pass, GpuPass::RainDraw, true);
            }
            self.weather.snow.render(&mut pass, &self.camera_bind_group);
            self.weather
                .wind_visuals
                .render(&mut pass, &self.camera_bind_group);

            // Native weather and underwater optics need their own captures,
            // but no scene draws occur between them. Close the shared pass
            // once, execute the active captures in their original order, and
            // reopen only for the actual diagnostics that follow.
            let native_spindrift = self.ocean_enabled && self.ocean.as_ref().is_some_and(|gpu| gpu.original_spindrift_active());
            let native_weather = self.blue_water_environment.weather_backend == 1 && self.blue_water_sky.is_some();
            let lake_ninja_active = ninja_underwater && optical_volumes.is_some() && self.ocean_settings.backend == 3
                && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE
                && self.ocean_ninja_underwater.as_ref().and_then(Option::as_ref).is_some();
            let lake_source_active = source_underwater && optical_volumes.is_some()
                && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE;
            let blue_underwater_active = optical_volumes.is_some()
                && self.ocean.as_ref().is_some_and(|gpu| gpu.original_underwater_active())
                && self.ocean_settings.blue_water_underwater_mode != 2
                && self.ocean_settings.blue_water_underwater_mode != 4
                && (self.ocean_settings.blue_water_underwater_mode != 3
                    || self.camera_water_surface > crate::renderer::NO_WATER_SURFACE);
            let tidewater_spray = render_ocean && self.ocean_settings.surface_pixels
                && self.ocean_settings.tidewater.ab & crate::ocean::AB_SHORE_NO_SPRAY == 0
                && self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_spray_active());
            if tidewater_spray || native_spindrift || native_weather || lake_ninja_active || lake_source_active || blue_underwater_active {
                drop(pass);
                if tidewater_spray {
                    if let Some(ocean) = self.ocean.as_mut() {
                        ocean.draw_tidewater_spray(&self.device, &mut encoder, color_view, resolve_target, &self.targets.depth_view, &mut self.gpu_profiler);
                    }
                }
                if native_spindrift {
                    let flash = self.blue_water_sky.as_ref().map_or(0.0, |sky| sky.flash());
                    if let Some(ocean) = self.ocean.as_mut() {
                        ocean.draw_original_spindrift(&self.device, &self.queue, &mut encoder, color_view, resolve_target, &self.targets.depth_view, flash);
                    }
                }
                if native_weather {
                    let rain_eye = self.blue_water_sky.as_ref().and_then(|sky| sky.weather_eye());
                    let heights = if self.blue_water_environment.rain > 0.0 && self.ocean_enabled {
                        rain_eye.and_then(|eye| self.ocean.as_mut().filter(|ocean| ocean.backend() != 0)
                            .and_then(|ocean| ocean.prepare_original_rain_heights(&self.device, &self.queue, &mut encoder, eye)))
                    } else { None };
                    if let Some(atmosphere)=self.blue_water_sky.as_mut() {
                        atmosphere.set_sea_heights(&self.device, &self.queue, heights);
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder,GpuPass::RainDraw,false);
                        atmosphere.draw_weather(&self.device,&self.queue,&mut encoder,color_view,resolve_target,&self.targets.depth_view,
                            (self.taa_enabled || rt_taa_active || dlss_active).then_some(&self.targets.motion_vector_view));
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder,GpuPass::RainDraw,true);
                    }
                }
                if let Some(textures) = self.ocean_ninja_underwater.as_ref().and_then(Option::as_ref).filter(|_| lake_ninja_active) {
                    let size = [self.targets._scene_texture.width(), self.targets._scene_texture.height()];
                    let view = crate::river_surface::ViewUniform::new(camera, size, ninja_underwater_sun, false, 0.0, 0.0);
                    let time = self.scene_time.or_else(|| self.weather_server_time_ms.map(|t| t as f32 / 1000.0)).unwrap_or(0.0);
                    if let Some(ocean) = self.ocean.as_mut() {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterUnderwater, false);
                        self.ocean_optics.capture_water_distance(&self.device, &self.queue, &mut encoder,
                            color_view, &self.targets.depth_view, &ocean.render_bind_group, [0.0; 4]);
                        ocean.draw_lake_ninja_underwater(&self.device, &self.queue, &mut encoder, color_view, resolve_target,
                            &self.targets.depth_view, &self.ocean_optics.water_distance,
                            (crate::ocean::NinjaUnderwaterView::from_river(&view, time, self.ocean_settings.ninja_underwater_distance_mult()), textures));
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterUnderwater, true);
                    }
                }
                if lake_source_active {
                    let seconds = self.scene_time.or_else(|| self.weather_server_time_ms.map(|t| t as f32 / 1000.0)).unwrap_or(0.0);
                    let fog = crate::ocean::source_underwater::Fog::of(&self.ocean_settings.lake);
                    if let Some(ocean) = self.ocean.as_mut() {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterUnderwater, false);
                        ocean.draw_lake_source_underwater(&self.device, &self.queue, &mut encoder, color_view, resolve_target,
                            &self.targets.depth_view, crate::ocean::source_underwater::View {
                                view_projection: view_proj, eye: camera.position, forward: camera.forward(), seconds, fog,
                                plane: self.camera_water_surface,
                            });
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterUnderwater, true);
                    }
                }
                if blue_underwater_active {
                    // Underwater mode 5: the river host's view (JKA cm axes, Ninja time).
                    let ninja_textures = self.ocean_ninja_underwater.as_ref().and_then(Option::as_ref).filter(|_| ninja_underwater);
                    let ninja_view = ninja_textures.map(|textures| {
                        let size = [self.targets._scene_texture.width(), self.targets._scene_texture.height()];
                        let view = crate::river_surface::ViewUniform::new(camera, size, ninja_underwater_sun, false, 0.0, 0.0);
                        let time = self.scene_time.or_else(|| self.weather_server_time_ms.map(|t| t as f32 / 1000.0)).unwrap_or(0.0);
                        (crate::ocean::NinjaUnderwaterView::from_river(&view, time, self.ocean_settings.ninja_underwater_distance_mult()), textures)
                    });
                    if let Some(ocean) = self.ocean.as_mut() {
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterUnderwater, false);
                        // Only Blue Water's own composite reads the water path; the
                        // Ninja post masks wet pixels with the underwater probe.
                        if ninja_view.is_none() {
                            self.ocean_optics.capture_water_distance(&self.device, &self.queue, &mut encoder,
                                color_view, &self.targets.depth_view, &ocean.render_bind_group, ocean.original_underwater_envelope());
                        }
                        ocean.draw_original_underwater(&self.device, &self.queue, &mut encoder,
                            color_view, resolve_target, &self.targets.depth_view, ninja_view);
                        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::BlueWaterUnderwater, true);
                        if capture_api_calls {
                            info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(3);
                        }
                    }
                }
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA diagnostics after native weather / underwater optics"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color_view,
                        depth_slice: None,
                        resolve_target,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            }

            // DynamicModelRenderer binds its own transient entity vertex/index
            // buffers. Everything below this point (wireframe, surface inspector, PVS
            // debug) addresses BSP/world index ranges, so restore the world geometry
            // bindings unconditionally before any of those debug draws run.
            if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
            pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
            if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
            pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
            if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
            pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

            if self.wireframe_mask != 0 {
                let mask = self.wireframe_mask;
                if mask & (ui::wireframe::MAP | ui::wireframe::ENTITIES) != 0 {
                    if self.wireframe_pipeline.iter().all(Option::is_some) {
                        let mut bound_cull = None;
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        for &batch_index in active.indices {
                            let batch = &active.batches[batch_index];
                            let category_enabled = if batch.is_inline_entity {
                                mask & ui::wireframe::ENTITIES != 0
                            } else {
                                mask & ui::wireframe::MAP != 0
                            };
                            if category_enabled
                                && (!batch.is_inline_entity || (self.draw_inline_models
                                    && !hidden_inline_batch(batch, &world.inline_models)))
                                // World wireframe must follow the resolved remap, not
                                // resurrect framebuffer/depth no-op shaders (e.g. clear).
                                && batch.source.contributes_to_world_wireframe()
                                && !(batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                // Replacement ownership includes sibling stages and overlays,
                                // even when they do not carry the primary face's clipmap.
                                && !batch.promotion_replaced() && !ocean_suppresses_batch(ocean_owners, batch)
                                && batch.source.pipeline.class != DrawClass::Sky
                                && batch_area_visible(batch, effective_area_mask)
                                && main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                            {
                                let slot = wireframe_cull_slot(batch.source.pipeline.cull);
                                if bound_cull != Some(slot) {
                                    if let Some(pipeline) = &self.wireframe_pipeline[slot] {
                                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                        pass.set_pipeline(pipeline);
                                    }
                                    bound_cull = Some(slot);
                                }
                                // Show what is actually drawn: the same water culls as the main pass
                                // (whole batches here too, since the GPU-driven path filters late).
                                if water_cull.as_ref().is_some_and(|water| water.culls(batch.bounds_min, batch.bounds_max))
                                {
                                    continue;
                                }
                                if face_cull_cpu && run_cull.water.is_some() && face_plane_selection(batch, &run_cull) == FacePlaneSelection::Partial {
                                    let (draws, _) = draw_partial_face_batch(&mut pass, batch, &run_cull);
                                    if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(draws); }
                                    continue;
                                }
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch(&mut pass, batch, 0..1, None);
                            }
                        }
                    }
                }

                let variant_key = world.active_pipeline_variant;
                let variant_family = variant_key.family();
                let hybrid_godot_surface = optical_volumes.is_some()
                    && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE
                    && self.ocean_settings.uses_godot_submerged_mesh();
                let native_submerged = hybrid_godot_surface && native_submerged_mesh_ready;
                {
                    // Until its native mesh can draw, submerged Hybrid falls back
                    // to the Godot clipmap; overlay the indices actually drawn.
                    // The clipmap uses the ocean's own (Enhanced) layout and
                    // wireframe PSO, whatever family the world is on.
                    let ocean_wireframe = if mask & ui::wireframe::OCEAN != 0
                        && render_ocean
                        && self.ocean_settings.surface_pixels
                        && (self.ocean_settings.backend == 0 || (hybrid_godot_surface && !native_submerged))
                    {
                        self.world_wireframe_pipelines.get(&variant_key.ocean_surface_variant())
                    } else {
                        None
                    };
                    if let Some(pipeline) = ocean_wireframe {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(2, rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group), &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                        pass.set_index_buffer(
                            world.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        let mut ocean_drawn = 0u8;
                        for &batch_index in active.indices {
                            let batch = &active.batches[batch_index];
                            if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                || batch.ocean_clipmap.is_none()
                                || !batch_area_visible(batch, effective_area_mask)
                                || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                                || !claim_ocean_clipmap(&mut ocean_drawn, batch)
                            {
                                continue;
                            }
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            // Match the shaded Godot water draw's material binding.
                            pass.set_bind_group(1,
                                batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            pass.set_bind_group(
                                6,
                                Self::ocean_bind_group_for(
                                    batch,
                                    &self.authored_oceans,
                                    &self.ocean,
                                    &self.ocean_inert_bind_group,
                                ),
                                &[],
                            );
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch(&mut pass, batch, 0..1, ocean_clipmap);
                        }
                        // The shaded Godot path also draws sky-continuation
                        // clipmaps when no original BSP batch was visible.
                        // Include those here, too, or r_showtris misleadingly
                        // suggests that the distant submitted mesh vanished.
                        if self.ocean_sky_extend {
                            for (slot, extension) in world.ocean_sky_regions.iter().enumerate() {
                                if extension.is_none() || slot >= 8
                                    || self.ocean_extension_mask >> slot & 1 == 0
                                    || ocean_drawn & (1u8 << slot) != 0
                                {
                                    continue;
                                }
                                let Some(runtime) = world.runtime_ocean_clipmaps.iter().find(|runtime|
                                    runtime.slot as usize == slot
                                        && runtime.quality == ocean_clipmap.unwrap_or(0).min(1))
                                else { continue; };
                                let radius = runtime.layout.coverage_radius(runtime.current_half_cells);
                                let plane = world.ocean_surfaces[slot].plane_height;
                                let lower = [runtime.current_centre[0] - radius, plane - 512.0,
                                    runtime.current_centre[1] - radius];
                                let upper = [runtime.current_centre[0] + radius, plane + 512.0,
                                    runtime.current_centre[1] + radius];
                                if !main_view_aabb_visible(lower, upper) { continue; }
                                let Some(batch) = world.ocean_sky_representatives[slot]
                                    .and_then(|index| world.full_batches.get(index))
                                else { continue; };
                                let Some(ranges) = batch.ocean_clipmap.as_ref() else { continue; };
                                if ranges[ocean_clipmap.unwrap_or(0).min(1)].is_empty() { continue; }
                                ocean_drawn |= 1u8 << slot;
                                pass.set_bind_group(1,
                                    batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                                pass.set_bind_group(6, Self::ocean_bind_group_for(batch,
                                    &self.authored_oceans, &self.ocean, &self.ocean_inert_bind_group), &[]);
                                draw_world_batch(&mut pass, batch, 0..1, ocean_clipmap);
                            }
                        }
                    }

                    if let Some(pipeline) = self.world_wireframe_pipelines.get(&variant_key)
                        .filter(|_| mask & ui::wireframe::DEFORMATION != 0)
                    {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        match variant_family {
                            WorldShaderFamily::Lean => {
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(2, &world.lighting_bind_group_lean, &[]);
                            }
                            WorldShaderFamily::Enhanced => {
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(2, rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group), &[]);
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                            }
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                        pass.set_vertex_buffer(
                            1,
                            world.snow_shell.legacy_dlight_surface_id_buffer.slice(..),
                        );
                        for chunk in world.snow_shell.chunks.values() {
                            let Some(vertex_buffer) = &chunk.vertex_buffer else {
                                continue;
                            };
                            if !chunk.near_center(snow_deform_center) {
                                continue;
                            }
                            if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                            for draw in &chunk.draws {
                                let (bounds_min, bounds_max) = draw.clip_bounds(ninja_snow);
                                if !snow_shell_draw_near_center(draw, snow_deform_center)
                                    || !main_view_aabb_visible(bounds_min, bounds_max)
                                {
                                    continue;
                                }
                                let Some(batch) = world.coarse_batches.get(draw.coarse_batch_index)
                                else {
                                    continue;
                                };
                                if batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug) {
                                    continue;
                                }
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if variant_family == WorldShaderFamily::Enhanced {
                                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                    pass.set_bind_group(
                                        6,
                                        Self::ocean_bind_group_for(
                                            batch,
                                            &self.authored_oceans,
                                            &self.ocean,
                                            &self.ocean_inert_bind_group,
                                        ),
                                        &[],
                                    );
                                }
                                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                                pass.draw(draw.vertices.clone(), 1..2);
                            }
                        }
                    }
                }

                    // Native debug geometry is not the surface actually drawn
                    // by submerged Hybrid mode 4. Never overlay the wrong mesh.
                    if mask & ui::wireframe::OCEAN != 0 && render_ocean
                        && self.ocean_settings.surface_pixels
                        && self.ocean_settings.backend != 0 && !hybrid_godot_surface {
                        if let Some(ocean) = self.ocean.as_ref() {
                            // Same PVS / area admission as the shaded Blue Water draw.
                            // Preserve the underlying world pipeline bindings after.
                            let mut ocean_drawn = 0u8;
                            for &batch_index in active.indices {
                                let batch = &active.batches[batch_index];
                                if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                    || batch.ocean_clipmap.is_none()
                                    || !batch_area_visible(batch, effective_area_mask)
                                    || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                                {
                                    continue;
                                }
                                claim_ocean_clipmap(&mut ocean_drawn, batch);
                            }
                            ocean.draw_original_wireframe(&mut pass, ocean_drawn);
                            pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                            pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                            pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        }
                    }
                    // Submerged Hybrid: the sparse native mesh it draws, placed by
                    // the same `vs_ocean_native` as the shaded surface.
                    let submerged_wireframe = world.pipeline_variants.get(&variant_key)
                        .and_then(|variant| variant.ocean_native_mesh_wireframe_pipeline.as_ref());
                    if let (true, Some(pipeline), Some(ocean)) = (
                        mask & ui::wireframe::OCEAN != 0 && render_ocean
                            && self.ocean_settings.surface_pixels && native_submerged,
                        submerged_wireframe,
                        self.ocean.as_ref(),
                    ) {
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(2, rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group), &[]);
                        pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                        let mut ocean_drawn = 0u8;
                        let mut pools = [None; 8];
                        for &batch_index in active.indices {
                            let batch = &active.batches[batch_index];
                            if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                                || batch.ocean_clipmap.is_none()
                                || !batch_area_visible(batch, effective_area_mask)
                                || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                                || !claim_ocean_clipmap(&mut ocean_drawn, batch)
                            {
                                continue;
                            }
                            if let Some(entry) = pools.get_mut(batch.ocean_clipmap_id as usize) {
                                *entry = Some(batch);
                            }
                        }
                        if self.ocean_sky_extend {
                            for slot in 0..world.ocean_sky_regions.len().min(8) {
                                if world.ocean_sky_regions[slot].is_none()
                                    || self.ocean_extension_mask >> slot & 1 == 0
                                    || ocean_drawn & (1u8 << slot) != 0
                                {
                                    continue;
                                }
                                let Some(batch) = world.ocean_sky_representatives[slot]
                                    .and_then(|index| world.full_batches.get(index))
                                else { continue; };
                                ocean_drawn |= 1u8 << slot;
                                pools[slot] = Some(batch);
                            }
                        }
                        for (slot, batch) in pools.iter().enumerate() {
                            let Some(batch) = batch else { continue; };
                            pass.set_bind_group(1, batch.ocean_surface_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                            pass.set_bind_group(6, Self::ocean_bind_group_for(batch,
                                &self.authored_oceans, &self.ocean, &self.ocean_inert_bind_group), &[]);
                            ocean.draw_submerged_native_mesh(&mut pass, slot);
                        }
                        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    }

                if mask & ui::wireframe::GRASS != 0 {
                    if let (Some(grass), Some(prepared)) = (&world.grass, prepared_grass.as_ref()) {
                        self.grass_renderer.draw_wireframe(
                            &mut pass,
                            &self.camera_bind_group,
                            &self.shadow_resources.receiver_bind_group,
                            grass,
                            prepared,
                        );
                    }
                }

                if mask & ui::wireframe::EFFECTS != 0 {
                    if let Some(prepared) = prepared_surface_sprite_effects.as_ref() {
                        self.surface_sprite_effect_renderer.draw_wireframe(
                            &mut pass,
                            &self.camera_bind_group,
                            &world.surface_sprite_effects,
                            world.surface_sprite_resident.as_ref(),
                            prepared,
                        );
                    }
                }

                let dynamic_mask =
                    ui::wireframe::PLAYERS | ui::wireframe::ENTITIES | ui::wireframe::EFFECTS;
                if mask & dynamic_mask != 0 {
                    self.dynamic_model_renderer.draw_wireframe(
                        &mut pass,
                        &self.camera_bind_group,
                        mask,
                    );
                }
                // Promoted lava: the chunks the colour pass drew (own bit, like ocean).
                if mask & ui::wireframe::LAVA != 0 {
                    crate::renderer::ninja_lava::draw_ninja_lava_wire(
                        &mut pass, &self.ninja_lava, &self.camera_bind_group, world, view_proj);
                    crate::renderer::ninja_lava::draw_ninja_lava_wire(
                        &mut pass, &self.ninja_slime, &self.camera_bind_group, world, view_proj);
                }

                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            if self.debug_volumes.draw(&mut pass, &self.camera_bind_group) {
                // The overlay bound its own buffers; the inspector below addresses BSP ranges.
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            if let (Some(vertices), Some(pipeline)) = (
                &self.inspector_vertex_range,
                self.surface_inspector_pipeline.as_ref(),
            ) {
                if let Some(indices) = inspector_index_range(active.batches, vertices) {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                    pass.draw_indexed(indices, 0, 0..1);
                }
            }
            if let (true, Some(cull_debug_pipeline)) =
                (self.cull_debug_mode.draws_overlay(), self.cull_debug_pipeline.as_ref())
            {
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(cull_debug_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(1, &world.cull_debug_bind_group, &[]);
                // A Hi-Z rejection can only come from the PVS candidate list.
                // Do not replay thousands of PVS-rejected batches just to discard
                // them in the Hi-Z-only fragment shader. All-reasons mode still
                // includes the full representation for its PVS/area diagnostics.
                let hiz_only = self.cull_debug_mode == CullDebugMode::HiZOnly;
                let overlay_count = if hiz_only { active.indices.len() } else { active.batches.len() };
                for index in 0..overlay_count {
                    let batch = &active.batches[if hiz_only { active.indices[index] } else { index }];
                    if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                        || batch.source.pipeline.class == DrawClass::Sky {
                        continue;
                    }
                    let first_instance = batch.cull_index;
                    if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                    draw_world_batch(
                        &mut pass,
                        batch,
                        first_instance..first_instance.saturating_add(1),
                        None,
                    );
                }
            }
            // Finish diagnostics before starting the glow pass.
            // This makes scene depth and color resolves available to the heatmap.
            drop(pass);

            // OpenJK Dynamic Glow is authored at shader-stage granularity: only
            // stages carrying the exact `glow` marker are replayed into a black
            // glow buffer while testing against the already-rendered scene depth.
            // Reuse the normal material pipelines so rgbGen/alphaGen, tcMods,
            // animation, blending and fog stay identical to the visible stage.
            if self.glow_mode.authored() {
                if let Some(glow_target) = self.targets.authored_glow.as_ref() {
                    let (glow_color_view, glow_resolve_target) =
                        if let Some(msaa_view) = glow_target.msaa_view.as_ref() {
                            (msaa_view, Some(&glow_target.view))
                        } else {
                            (&glow_target.view, None)
                        };
                    if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                    let mut glow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("JKA authored glow source"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: glow_color_view,
                            depth_slice: None,
                            resolve_target: glow_resolve_target,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                // Thermal flares may still load the MSAA glow source.
                                store: if glow_resolve_target.is_some() && !(1..=5).contains(&self.thermal_vision) {
                                    wgpu::StoreOp::Discard
                                } else { wgpu::StoreOp::Store },
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.targets.depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    tile_cost::scissor(&mut glow_pass, glow_target._texture.width(), glow_target._texture.height());
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    glow_pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    glow_pass.set_bind_group(
                        2,
                        if enhanced_world_shader {
                            rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group)
                        } else {
                            &world.lighting_bind_group_lean
                        },
                        &[],
                    );
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    glow_pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    glow_pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                    if enhanced_world_shader {
                        let ocean_bind_group = self
                            .ocean
                            .as_ref()
                            .filter(|ocean| ocean.native_surface_available())
                        .map(|ocean| &ocean.render_bind_group)
                            .unwrap_or(&self.ocean_inert_bind_group);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        glow_pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        glow_pass.set_bind_group(6, ocean_bind_group, &[]);
                    }
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    glow_pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    glow_pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                    glow_pass.set_index_buffer(
                        world.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    // Static stages, packed inline runs and direct inline draws share
                    // material state, but retain their distinct draw and diagnostic paths.
                    let authored_oceans = &self.authored_oceans;
                    let ocean = &self.ocean;
                    let ocean_inert = &self.ocean_inert_bind_group;
                    let bind_glow_batch = |glow_pass: &mut wgpu::RenderPass<'_>,
                                           batch: &WorldBatch,
                                           current_pipeline: &mut Option<crate::renderer::PipelineKey>,
                                           info: &mut FrameInfo| -> bool {
                        if *current_pipeline != Some(batch.source.pipeline) {
                            let Some(pipeline) = active_pipeline_variant.pipelines.get(&batch.source.pipeline) else {
                                return false;
                            };
                            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                            glow_pass.set_pipeline(pipeline);
                            *current_pipeline = Some(batch.source.pipeline);
                        }
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        glow_pass.set_bind_group(1, batch.authored_glow_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                        if enhanced_world_shader {
                            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                            glow_pass.set_bind_group(6, Self::ocean_bind_group_for(batch, authored_oceans, ocean, ocean_inert), &[]);
                        }
                        true
                    };
                    let mut current_glow_pipeline = None;
                    for &batch_index in active.indices {
                        let batch = &active.batches[batch_index];
                        if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                            || !(batch.source.authored_glow || ((1..=5).contains(&self.thermal_vision) && batch.source.thermal_source_stage))
                            || (self.fast_sky != 0 && batch.source.pipeline.class == DrawClass::Sky)
                            || batch.is_inline_entity
                            || !batch_area_visible(batch, effective_area_mask)
                            || batch.promotion_replaced() || ocean_suppresses_batch(ocean_owners, batch)
                        {
                            continue;
                        }
                        if batch.source.pipeline.class != DrawClass::Sky
                            && !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                        {
                            continue;
                        }
                        if !bind_glow_batch(&mut glow_pass, batch, &mut current_glow_pipeline, &mut info) {
                            continue;
                        }
                        if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                        draw_world_batch(&mut glow_pass, batch, 0..1, None);
                        if capture_api_calls {
                            info.perf_world_glow_replay_stages += 1;
                            if let Some(material) = info.perf_world_material_stages
                                .get_mut(batch.source.material_debug_index as usize)
                            {
                                material.glow_replay_draws += 1;
                            }
                            info.perf_world_glow_replay_indices += u64::from(
                                batch.indexed_range.end.saturating_sub(batch.indexed_range.start));
                        }
                    }

                    // Inline BSP movers are submitted as ordinary authored stages too.
                    // Re-pack just the visible `glow` stages so their normal mover
                    // transforms/order are preserved without a separate material path.
                    let glow_inline_visible = self
                        .inline_visible_scratch
                        .iter()
                        .copied()
                        .filter(|&index| {
                            let source = &active.batches[index].source;
                            source.authored_glow || ((1..=5).contains(&self.thermal_vision) && source.thermal_source_stage)
                        })
                        .collect::<Vec<_>>();
                    if !glow_inline_visible.is_empty() {
                        let packed = pack_inline_draws(
                            &self.queue,
                            active.batches,
                            &glow_inline_visible,
                            &mut self.inline_draw_scratch,
                            world.inline_group_count,
                            &world.inline_indirect_buffer,
                            0,
                            world.inline_indirect_capacity,
                            false,
                        );
                        let scratch = &self.inline_draw_scratch;
                        if packed {
                            for &(first, count) in &scratch.runs {
                                let batch = &active.batches[glow_inline_visible
                                    [scratch.order[first as usize] as usize]];
                                if !bind_glow_batch(&mut glow_pass, batch, &mut current_glow_pipeline, &mut info) {
                                    continue;
                                }
                                if count == 1 {
                                    if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                    glow_pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                                } else {
                                    if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                                    glow_pass.multi_draw_indexed_indirect(
                                        &world.inline_indirect_buffer,
                                        u64::from(first)
                                            * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                        count,
                                    );
                                }
                            }
                        } else {
                            for &batch_index in &glow_inline_visible {
                                let batch = &active.batches[batch_index];
                                if !bind_glow_batch(&mut glow_pass, batch, &mut current_glow_pipeline, &mut info) {
                                    continue;
                                }
                                if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                                glow_pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                            }
                        }
                    }

                    // Promoted lava replaces the authored glow stages it skipped above.
                    if ninja_lava_active || ninja_slime_active {
                        if let Some(world) = self.world.as_ref() {
                            draw_ninja_lava(&mut glow_pass, &self.ninja_lava, &self.camera_bind_group, world, view_proj, true);
                            draw_ninja_lava(&mut glow_pass, &self.ninja_slime, &self.camera_bind_group, world, view_proj, true);
                        }
                    }
                    self.dynamic_model_renderer
                        .draw_authored_glow(&mut glow_pass, &self.camera_bind_group);
                    // spawnlava / spawnslime emissive, last: it rebinds group 2.
                    if self.ninja_lava.patches_wanted() || self.ninja_slime.patches_wanted() {
                        if let Some(world) = self.world.as_ref() {
                            let water = self.river_surface.as_ref();
                            draw_fluid_patches(&mut glow_pass, &self.ninja_lava, &self.live_rivers, water, &self.camera_bind_group, world, true);
                            draw_fluid_patches(&mut glow_pass, &self.ninja_slime, &self.live_rivers, water, &self.camera_bind_group, world, true);
                        }
                    }
                    // Authored corals' emissive maps. Last: it rebinds groups 0 and 1.
                    if reef_visible {
                        if let Some(reef) = self.world.as_ref().and_then(|w| w.reef.as_ref()) {
                            reef.draw_glow(&mut glow_pass, reef_glow_over_water);
                        }
                    }
                }
            }
            // BSP shader complexity: real per-pixel accumulation of estimated stage cost.
            // Unlike v1, additive transparent layers increase the final cost.
            if self.shader_complexity_enabled {
                if let (Some(target), Some(pipelines)) = (
                    self.shader_complexity_target.as_ref(),
                    world.complexity_pipelines.get(&world.active_pipeline_variant),
                ) {
                    {
                        let color = target.multisampled_view.as_ref().unwrap_or(&target.resolved_view);
                        let resolve = target.multisampled_view.as_ref().map(|_| &target.resolved_view);
                        let mut cost_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("BSP cost accumulation (advanced)"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: color, depth_slice: None, resolve_target: resolve,
                                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                            })],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &self.targets.depth_view,
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                                stencil_ops: None,
                            }),
                            timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                        });
                        cost_pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        cost_pass.set_bind_group(2, if enhanced_world_shader { rc_forward_group.as_ref().unwrap_or(&world.lighting_bind_group) } else { &world.lighting_bind_group_lean }, &[]);
                        cost_pass.set_bind_group(3, world_shadow_receiver_bind_group, &[]);
                        cost_pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                        if enhanced_world_shader {
                            cost_pass.set_bind_group(5, &self.ocean_optics.bind_group, &[]);
                            cost_pass.set_bind_group(6, &self.ocean_inert_bind_group, &[]);
                        }
                        cost_pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                        cost_pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                        cost_pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        let mut last_key = None;
                        for &batch_index in active.indices {
                            let batch = &active.batches[batch_index];
                            if batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug) { continue; }
                            if batch.promotion_replaced() || ocean_suppresses_batch(ocean_owners, batch)
                                || world_stage_probe_excludes(self.world_stage_probe, batch.source.pipeline, batch.source.water)
                                || batch.source.pipeline.class == DrawClass::Sky
                                || batch.ocean_clipmap.is_some()
                                || (!self.draw_inline_models && batch.is_inline_entity)
                                || hidden_inline_batch(batch, &world.inline_models)
                                || !batch_area_visible(batch, effective_area_mask)
                                || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                            { continue; }
                            if last_key != Some(batch.source.pipeline) {
                                let Some(pipeline) = pipelines.get(&batch.source.pipeline) else { continue; };
                                cost_pass.set_pipeline(pipeline);
                                last_key = Some(batch.source.pipeline);
                            }
                            cost_pass.set_bind_group(1, &batch.bind_group, &[]);
                            draw_world_batch(&mut cost_pass, batch, 0..1, None);
                        }
                    }
                    target.composite(&mut encoder, self.targets.msaa_view.as_ref(), scene_output);
                }
            }
        } else {
            // Worldless live/demo sessions intentionally have no BSP, but their
            // CGame still produces players, sabers, missiles and FX. Render those
            // against an empty depth buffer instead of replacing the scene with
            // a clear-only pass.
            let (color_view, resolve_target) = if let Some(msaa_view) = &self.targets.msaa_view {
                (msaa_view, Some(scene_output))
            } else {
                (scene_output, None)
            };
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA worldless dynamic scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        // A frontend still waiting for its menu BSP has no
                        // authored sky or fog yet. Its safe fallback is black,
                        // not the gameplay fog color (nor undefined no-clear
                        // contents). Worldless live/demo modes keep their A/B.
                        load: if self.ui_state.frontend_main_scene {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        } else if self.color_clear_mode == 2 {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(if self.fast_sky != 0 {
                                fast_sky_color
                            } else {
                                self.weather.fog.clear_color()
                            })
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(camera_depth_clear()),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            self.gpu_profiler
                .write_render_pass_timestamp(&mut pass, GpuPass::DynamicModels, false);
            for depth_writing_phase in [true, false] {
                self.dynamic_model_renderer.draw_scene_phase(
                    &mut pass,
                    &self.camera_bind_group,
                    depth_writing_phase,
                    None,
                    Some(&mut self.gpu_profiler),
                    None,
                    false,
                );
            }
            self.gpu_profiler
                .write_render_pass_timestamp(&mut pass, GpuPass::DynamicModels, true);
            let dynamic_mask =
                ui::wireframe::PLAYERS | ui::wireframe::ENTITIES | ui::wireframe::EFFECTS;
            if self.wireframe_mask & dynamic_mask != 0 {
                self.dynamic_model_renderer.draw_wireframe(
                    &mut pass,
                    &self.camera_bind_group,
                    self.wireframe_mask,
                );
            }
            self.debug_volumes.draw(&mut pass, &self.camera_bind_group);
            if self.glow_mode.authored() {
                drop(pass);
                if let Some(glow_target) = self.targets.authored_glow.as_ref() {
                    let (glow_color_view, glow_resolve_target) =
                        if let Some(msaa_view) = glow_target.msaa_view.as_ref() {
                            (msaa_view, Some(&glow_target.view))
                        } else {
                            (&glow_target.view, None)
                        };
                    if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                    let mut glow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("JKA worldless authored glow source"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: glow_color_view,
                            depth_slice: None,
                            resolve_target: glow_resolve_target,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                // Thermal flares may still load the MSAA glow source.
                                store: if glow_resolve_target.is_some() && !(1..=5).contains(&self.thermal_vision) {
                                    wgpu::StoreOp::Discard
                                } else { wgpu::StoreOp::Store },
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.targets.depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    tile_cost::scissor(&mut glow_pass, glow_target._texture.width(), glow_target._texture.height());
                    self.dynamic_model_renderer
                        .draw_authored_glow(&mut glow_pass, &self.camera_bind_group);
                }
            }
        }
        if let Some(started) = perf_scene_branch_started {
            info.perf_scene_world_branch_ms = (started.elapsed().as_secs_f64() * 1000.0
                - info.perf_scene_before_world_ms).max(0.0);
        }
        let perf_scene_after_world_started = perf_timing.then(Instant::now);
        // Bound the legacy transfers and final MSAA resolve to the projected
        // legacy surfaces when their screen bounds can be determined safely.
        let scene_alias_msaa = self.dynamic_model_renderer.legacy_scene_alias
            && self.dynamic_model_renderer.legacy_blend_mode == 4 && self.msaa_samples > 1;
        let legacy_transfer_bound = if scene_alias_msaa && defer_scene_resolve {
            Err("deferred_scene_resolve")
        } else if scene_alias_msaa {
            // Scene alias: the rect only scissors its MSAA resolve.
            crate::renderer::models::legacy_blend::bounded_legacy_transfer_rect(
                dynamic_models, view_proj, render_width, render_height)
        } else if !legacy_mode4_fallback {
            Err("not_mode4_fallback")
        } else if self.studio_world_viewport.is_some() {
            Err("studio_viewport")
        } else {
            crate::renderer::models::legacy_blend::bounded_legacy_transfer_rect(
                dynamic_models, view_proj, render_width, render_height)
        };
        let legacy_transfer_rect = legacy_transfer_bound.ok();
        if self.dynamic_model_renderer.legacy_blend_active() {
            info.legacy_transfer_rect = legacy_transfer_rect;
            if perf_timing {
                info.legacy_transfer_reject = legacy_transfer_bound.err().unwrap_or("");
                info.legacy_eligible_surfaces =
                    crate::renderer::models::legacy_blend::describe_eligible_surfaces(dynamic_models);
            }
        }
        if !defer_scene_resolve && self.msaa_samples > 1 && legacy_transfer_rect.is_some()
            && self.dynamic_model_renderer.legacy_blend_active()
        {
            self.dynamic_model_renderer.ensure_legacy_scene_resolve(
                &self.device, flare_scene_format, self.msaa_samples,
            );
        }
        self.dynamic_model_renderer.composite_legacy_blend(&self.device,&mut encoder,
            scene_output,self.targets.msaa_view.as_ref(),&self.targets.depth_view,&self.camera_bind_group,
            legacy_unorm_view.as_ref(),legacy_transfer_rect,!defer_scene_resolve);
        // In non-threaded mode, resolve after the last main scene pass closes.
        // Threaded mode already resolved in the prefix before handing it off.
        self.frame_time_graph.resolve_stats(&mut encoder);
        self.frame_time_graph.resolve_ocean_stats(&mut encoder);
        self.gpu_profiler
            .write_encoder_timestamp(&mut encoder, GpuPass::World, true);
        // World flares are separate from BSP material geometry; sample the
        // completed opaque depth before screen-space post processing.
        if !frame_probe.skip_legacy_world_effects
            && competitive_mask & probe::WORLD_FLARES == 0
            && self.world_flares_mode != 0 && self.world.is_some() {
            let (flare_color_view, flare_resolve) = if let Some(view) = &self.targets.msaa_view {
                (view, (!defer_scene_resolve).then_some(scene_output))
            } else {
                (scene_output, None)
            };
            let flare_format = flare_scene_format;
            self.world_flares.draw(
                &self.device,
                &self.queue,
                &mut encoder,
                flare_color_view,
                flare_resolve,
                &self.targets.depth_view,
                flare_format,
                self.msaa_samples,
                &render_camera,
                render_width,
                render_height,
                self.world.as_ref().and_then(|world| world.visibility.as_ref()),
                self.pvs_mode != PvsMode::Off,
                self.weather.fog.legacy_drawfog_value(),
                if (1..=5).contains(&self.thermal_vision) {
                    self.targets.authored_glow.as_ref().map(|glow| {
                        (glow.msaa_view.as_ref().unwrap_or(&glow.view),
                         glow.msaa_view.as_ref().map(|_| &glow.view))
                    })
                } else { None },
            );
        }
        // Resolve after every possible MSAA scene writer, including legacy
        // model blending and flares, before AO/DLSS/post consume scene_output.
        // The legacy compositor must not perform a bounded resolve against a
        // stale single-sample scene when this scheduling path is active.
        if defer_scene_resolve {
            if let Some(msaa) = self.targets.msaa_view.as_ref() {
                if capture_api_calls { info.perf_encode_calls.render_passes += 1; }
                let _resolve = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA final deferred scene MSAA resolve"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: msaa, depth_slice: None, resolve_target: Some(scene_output),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            // Preserve intentional no-clear/HOM behavior and
                            // conservative sky-clear optimizations across frames.
                            store: if self.color_clear_mode == 0 {
                                wgpu::StoreOp::Discard
                            } else { wgpu::StoreOp::Store },
                        },
                    })],
                    ..Default::default()
                });
            }
        }
        self.compact_group_scratch = compact_group_drawn;
        self.face_plane_cull_scratch = face_plane_cull_scratch;
        if let Some(started) = menu_scene_checkpoint {
            rverbose!(2, "[MAP FIRST SCENE CHECKPOINT] remaining world scene {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        }
        if let Some(started) = perf_scene_after_world_started {
            info.perf_scene_after_world_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        if let Some(started) = perf_scene_started {
            // The serial split's prefix finish is reported in finish, rather
            // than double-counted in this mutually exclusive scene interval.
            let prefix_block = if effective_finish_mode == 1 { info.perf_encoder_prefix_finish_ms } else { 0.0 };
            info.perf_encode_scene_ms = (started.elapsed().as_secs_f64() * 1000.0 - prefix_block).max(0.0);
        }
        let perf_post_ui_started = perf_timing.then(Instant::now);

        // Apply localized occlusion to the resolved scene color before upscaling.
        if self.ao_fields_enabled && local_occlusion_visible {
            // Posed *N movers cast through their own cached field; the baked
            // world AO never contains them.
            let inline_casters = self.world.as_ref().map_or_else(Vec::new, |world| {
                world.inline_models.iter().filter_map(|model| {
                    let triangles = model.ao_field_triangles.as_ref()?;
                    if model.pvs_visible == Some(false) {
                        return None;
                    }
                    let pose = match model.uploaded {
                        None => crate::renderer::InlineModelInstance::compiled(model.model),
                        Some(None) => return None,
                        Some(Some(pose)) => pose,
                    };
                    (!pose.is_portal_entity).then(|| crate::renderer::ao_fields::InlineAoCaster {
                        triangles: std::sync::Arc::clone(triangles),
                        transform: pose.rt_transform(),
                    })
                }).collect()
            });
            let reef_casters = if reef_ao_active {
                self.world.as_ref().and_then(|w|w.reef.as_ref()).map_or(&[][..], |reef|reef.ao_casters())
            } else { &[] };
            self.ao_fields.draw(
                &self.device, &self.queue, &mut encoder, dynamic_models, &inline_casters, reef_casters,
                &self.targets.depth_view, scene_output, view_proj,
                camera.position, crate::renderer::ao_fields::model_range_units(self.bsp_model_lod_scale),
                // Water crossed between the eye and the model counts extra toward its LOD distance.
                (&self.water_boxes[..], self.world.as_ref().map_or(&crate::ocean::OceanMasks::default(), |w| &*w.ocean_masks), reef_water_extra),
                (render_width, render_height), flare_scene_format, self.msaa_samples,
            );
        }
        if let Some(frame) = capsule_frame.as_ref().filter(|frame| frame.has_draws()) {
            // cg_shadows 3: depth-only entity pipelines and one light camera
            // per atlas tile. A pipeline still compiling skips the tile draws.
            if frame.map_tiles() > 0 {
                // Same as entity_shadow_unclipped_depth(); a field read here
                // because scene_output still borrows self mutably.
                let unclipped = self.device.features().contains(wgpu::Features::DEPTH_CLIP_CONTROL);
                self.dynamic_model_renderer.ensure_character_map_pipelines(
                    &mut self.pipeline_jobs, &self.device, unclipped);
                if self.character_shadow_cameras.is_none() {
                    self.character_shadow_cameras = Some(crate::renderer::lighting::entity_shadows::EntityShadowState::with_count(
                        &self.device, &self.camera_layout, crate::renderer::lighting::capsule_shadows::MAX_MAP_DRAWS,
                        &self.weather.rain.gpu.wind_noise_view, &self.weather.rain.gpu.wind_noise_sampler));
                }
            }
            let map_cameras = self.character_shadow_cameras.as_ref().filter(|_| frame.map_tiles() > 0);
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::CapsuleShadows, false);
            self.capsule_shadows.draw(
                &self.device, &self.queue, &mut encoder, &mut self.gpu_profiler, scene_output,
                &self.targets.depth_view, flare_scene_format, self.msaa_samples,
                render_width, render_height, view_proj, camera.position, frame,
                &self.dynamic_model_renderer, &self.camera_bind_group, self.shader_input_mode,
                self.ray_traced_shadows.as_ref().and_then(|rt| rt.model_receivers.as_ref())
                    .filter(|_| rt_model_receivers),
                capsule_sun_map,
                capsule_current_csm.as_ref().filter(|_| !self.shadow_resources.parked()
                    && self.shadow_resources.static_cascades.iter().zip(self.shadow_resources.rendered_generations.iter())
                        .all(|(cached, rendered)| cached.is_some_and(|c| c.generation == *rendered))),
                self.sun_override, &self.shadow_resources._array_view,
                &self.shadow_resources.sky_array_view,
                map_cameras,
            );
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::CapsuleShadows, true);
        }

        if let Some(frame) = capsule_frame {
            self.capsule_shadows.recycle(frame);
        }

        // Tidewater's waterline on the lens, with the Godot submerged fog below it,
        // over the water and everything drawn after it, before any upscaler.
        if plan.use_post && render_ocean && self.ocean_settings.backend == 4 {
            if let Some(volumes) = optical_volumes.as_ref() {
                let floor = if self.camera_water_surface > crate::renderer::NO_WATER_SURFACE {
                    volumes.forward[3]
                } else {
                    // The pool under the eye (as `promoted_pool_over`, footprint only):
                    // the lens can be wet before the eye is.
                    let eye = camera.position;
                    self.world.as_ref().and_then(|world| world.ocean_surfaces.iter().enumerate()
                        .filter(|(_, s)| eye.x >= s.minimum[0] && eye.x <= s.maximum[0]
                            && eye.z >= s.minimum[1] && eye.z <= s.maximum[1])
                        .min_by(|a, b| (a.1.plane_height - eye.y).abs().total_cmp(&(b.1.plane_height - eye.y).abs()))
                        .and_then(|(slot, _)| world.ocean_bottoms.get(slot).copied()))
                        .unwrap_or(-1.0e9)
                };
                let fog = crate::ocean::TidewaterFog {
                    color: [volumes.fog[0], volumes.fog[1], volumes.fog[2]],
                    absorption: volumes.fog[3],
                    darkening: volumes.params[0],
                    floor,
                };
                if let Some(ocean) = self.ocean.as_mut() {
                    ocean.tidewater_underwater(
                        &self.device, &self.queue, &mut encoder, scene_output, flare_scene_format,
                        &self.targets.depth_view, (render_width, render_height), fog,
                        (tw_post_active && tw_haze_allowed && self.ocean_settings.tidewater.ab & 128 == 0).then_some(crate::ocean::HazeInput {
                            output_size: (self.config.width.max(1), self.config.height.max(1)),
                            shadow_depth: &self.shadow_resources._array_view,
                            shadow_uniform: &self.shadow_resources.receiver_buffer,
                            csm_enabled: shadow_matrices.is_some(),
                            history_reset: !self.history_valid && self.taa_enabled,
                        }),
                    );
                }
            }
        }

        // NVIDIA DLSS runs once the world color is final and before every
        // screen-space effect (SSAO, SSR, DOF, bloom, clouds, fog, tone
        // mapping), which then read the window-size `scene_view` it writes.
        // Its two command buffers (work so far, then NGX) are submitted
        // immediately before the encoder that continues from here.
        let mut dlss_command_buffers = None;
        if plan.use_post && dlss_active {
            let frame = super::super::dlss::DlssFrame {
                input: self.targets.world_color_view.as_ref().unwrap_or(&self.targets.scene_view),
                output: &self.targets.scene_view,
                depth: &self.targets.depth_view,
                motion_vectors: &self.targets.motion_vector_view,
                render_size: [render_width, render_height],
                output_size: [self.config.width.max(1), self.config.height.max(1)],
                scene_format: dlss_scene_format,
                mode: self.dlss_mode,
                model: self.dlss_model,
                jitter,
                reset: !self.camera_history_valid
                    || camera.position.distance(self.previous_camera_position) > 128.0,
            };
            match self.dlss.evaluate(&self.device, &self.queue, &self.adapter, &mut encoder, frame) {
                Ok(buffers) => dlss_command_buffers = Some(buffers),
                Err(error) => {
                    // Next frame renders at full size without jitter; the
                    // scene rebuild notices the render-size change.
                    eprintln!("[DLSS] {error}; disabled until r_dlss is toggled");
                    self.dlss_failed = true;
                    self.dlss.release();
                }
            }
        }
        let dlss_resolved_this_frame = dlss_command_buffers.is_some();
        if ninja_fog_active && plan.use_post {
            self.ninja_fog.encode_apply(
                &self.device,
                &mut encoder,
                &self.targets.scene_view,
                &self.targets.depth_view,
                &self.targets.linear_depth_view,
                self.world.as_ref().and_then(|world| world.froxel_bind_group.as_ref()),
            );
        }
        if ninja_snow_active && plan.use_post {
            self.ninja_snow_volume.encode_apply(
                &self.device,
                &mut encoder,
                &self.targets.scene_view,
                &self.targets.depth_view,
                &self.targets.linear_depth_view,
                &self.shadow_resources.weather_height_view,
                self.world.as_ref().and_then(|world| world.froxel_bind_group.as_ref()),
            );
        }
        if ninja_fire_volume_active {
            // Volume-presented Ninja flame fields require the HDR post target.
            self.ninja_fire.encode_volumes(
                &self.device,
                &mut encoder,
                &self.targets.scene_view,
                &self.targets.linear_depth_view,
                self.world.as_ref().and_then(|world| world.froxel_bind_group.as_ref()),
            );
        }
        if ninja_lava_active && ninja_lava_haze_active && plan.use_post {
            Self::encode_ninja_lava_haze(
                &mut self.ninja_fire, &self.ninja_lava, &self.device, &self.queue, &mut encoder,
                &self.targets.scene_view, &self.targets._scene_texture,
                &self.targets.linear_depth_view, [render_width, render_height],
                if dlss_resolved_this_frame { unjittered_view_proj } else { view_proj },
                camera.position, self.ninja_lava.time(),
            );
        }
        if ninja_lava_steam_active && plan.use_post {
            self.ninja_lava_steam.encode(
                &self.device, &self.queue, &mut encoder,
                self.world.as_ref().and_then(|world| world.froxel_bind_group.as_ref()),
                &self.targets._scene_texture, &self.targets.scene_view, &self.targets.linear_depth_view,
                unjittered_view_proj, camera.position,
            );
        }
        if ninja_fire_active {
            // Heat haze refracts the HDR background (fog and smoke included)
            // over the drawn flame quads only; the flame composites on top.
            Self::encode_ninja_fire_heat_haze(
                &mut self.ninja_fire, &self.device, &self.queue, &mut encoder,
                &self.targets.scene_view, &self.targets._scene_texture,
            );
        }

        self.gpu_profiler
            .write_encoder_timestamp(&mut encoder, GpuPass::Post, false);

        let needs_resolved_scene_depth = self.ssr_enabled || self.reflection_debug_enabled
            || native_eye_adaptation;
        if needs_resolved_scene_depth {
            // Resolve the final opaque device depth after players, vehicles and
            // promoted ocean have rendered. SSR compares its reconstructed
            // world-space distance with the linear-depth prepass.
            if let (Some(view), Some(pipeline), Some(bind_group)) = (
                self.targets.ssr_visibility_view.as_ref(),
                self.ssr_visibility_pipeline.as_ref(),
                self.ssr_visibility_bind_group.as_ref(),
            ) {
                self.gpu_profiler
                    .write_encoder_timestamp(&mut encoder, GpuPass::SsrVisibility, false);
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA resolved final scene depth"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                if self.world.is_some() {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, bind_group, &[]);
                    if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                    pass.draw(0..3, 0..1);
                }
                drop(pass);
                self.gpu_profiler
                    .write_encoder_timestamp(&mut encoder, GpuPass::SsrVisibility, true);
            }
        }

        if self.ssao_enabled {
            if let (Some(history), Some(bind_groups)) =
                (&self.targets.ssao_history, &self.ssao_temporal_bind_groups)
            {
                let history_write_index = 1 - self.ssao_history_read_index;
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA temporal SSAO"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &history.views[history_write_index],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 1.0,
                                g: 0.0,
                                b: 0.0,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, history._textures[history_write_index].width(), history._textures[history_write_index].height());
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(&self.ssao_temporal_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &bind_groups[self.ssao_history_read_index], &[]);
                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                pass.draw(0..3, 0..1);
                drop(pass);
                self.ssao_history_read_index = history_write_index;
            }
        }

        if self.ssr_enabled {
            if let (Some(history), Some(bind_groups)) =
                (&self.targets.ssr_history, &self.ssr_temporal_bind_groups)
            {
                let history_write_index = 1 - self.ssr_history_read_index;
                self.gpu_profiler
                    .write_encoder_timestamp(&mut encoder, GpuPass::SsrTrace, false);
                let color_attachments = [
                    Some(wgpu::RenderPassColorAttachment {
                        view: &history.radiance_views[history_write_index],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &history.depth_views[history_write_index],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ];
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA half-resolution temporal SSR"),
                    color_attachments: &color_attachments,
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, history._radiance_textures[history_write_index].width(), history._radiance_textures[history_write_index].height());
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(&self.ssr_temporal_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &bind_groups[self.ssr_history_read_index], &[]);
                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                pass.draw(0..3, 0..1);
                drop(pass);
                self.gpu_profiler
                    .write_encoder_timestamp(&mut encoder, GpuPass::SsrTrace, true);
                self.ssr_history_read_index = history_write_index;
            }
        }

        if auto_exposure_effective && !self.photo_capture_active {
            // Inlined rather than called via &self methods: a live borrow of
            // self.smaa_target (through smaa_frame) is in scope here, and a
            // method call would reborrow all of *self.
            let uniform = AutoExposureUniform {
                params: [1.0, frame_delta.clamp(0.0, 0.25), if native_eye_adaptation { -1.0 } else { -2.0 }, 2.0],
                // 18% middle gray, with slower opening into darkness than closing
                // down on a suddenly bright scene. These are intentionally fixed
                // policy constants for r_autoExposure rather than extra user knobs.
                adaptation: [0.18, 1.5, 3.0,
                    if self.ocean_enabled && self.camera_water_surface > crate::renderer::NO_WATER_SURFACE { 1.0 } else { 0.0 }],
            };
            self.queue.write_buffer(
                &self.auto_exposure_settings_buffer,
                0,
                bytemuck::bytes_of(&uniform),
            );
            let native_exposure = if native_eye_adaptation {
                if let Some(atmosphere) = self.blue_water_sky.as_mut() {
                    atmosphere.adapt_exposure(&self.device, &mut encoder, &self.targets.scene_view,
                        &self.auto_exposure_state_buffer, &self.auto_exposure_settings_buffer);
                    if capture_api_calls {
                        info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(2);
                        info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(2);
                        info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(4);
                    }
                    true
                } else { false }
            } else { false };
            if !native_exposure {
                if capture_api_calls { info.perf_encode_calls.compute_passes = info.perf_encode_calls.compute_passes.saturating_add(1); }
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("JKA auto-exposure luminance/adaptation"),
                    timestamp_writes: None,
                });
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(&self.auto_exposure_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.auto_exposure_bind_group, &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
        }

        if dof_frame_active {
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::PostDof, false);
            if let (Some(target), Some(bind_group), Some(pipeline)) = (&self.targets.dof, &self.dof_bind_group, &self.dof_pipeline) {
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA Gaussian DOF horizontal"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, target._texture.width(), target._texture.height());
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                if !river_dof_only {
                    pass.draw(0..3, 0..1);
                } else if let Some(water) = self.river_surface.as_ref().filter(|_| river_eyes_classified) {
                    water.draw_if_eye_submerged(&mut pass);
                }
            }
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::PostDof, true);
        }

        if self.glow_mode.enabled() || self.halation_enabled {
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::PostBloom, false);
            // Ponlai's physical bloom over its frame grade, in place of the modern bloom (post
            // reads its half level whole: `color.z` 2).
            if ponlai_bloom {
                let projection = camera.projection_for_viewport(render_width, render_height, 1.0, 1000.0);
                self.ponlai_bloom.encode(crate::renderer::environment::ponlai_bloom::EncodeInputs {
                    device: &self.device, queue: &self.queue, targets: &self.targets, glow_mode: self.glow_mode,
                    sky: self.ponlai_cached_sky.as_ref(), host: self.ponlai_host.as_ref(),
                }, &mut encoder, unjittered_view_proj, projection, (render_width, render_height));
            } else if let (Some(bloom), Some(bind_groups)) = (&self.targets.bloom, &self.bloom_bind_groups)
            {
                let labels = [
                    "JKA bloom half-resolution extract",
                    "JKA bloom quarter-resolution downsample",
                    "JKA bloom eighth-resolution downsample",
                ];
                let pipelines = self.bloom_extract_pipeline.as_ref()
                    .zip(self.bloom_downsample_pipeline.as_ref());
                for level in 0..bloom.views.len() {
                    if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(labels[level]),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &bloom.views[level],
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    tile_cost::scissor(&mut pass, bloom._textures[level].width(), bloom._textures[level].height());
                    // Clear every level until all required worker results are installed;
                    // a mode change must not display stale or partial glow.
                    let Some((extraction, downsample)) = pipelines else {
                        continue;
                    };
                    let pipeline = if level == 0 { extraction } else { downsample };
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &bind_groups[level], &[]);
                    if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                    pass.draw(0..3, 0..1);
                }
            }
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::PostBloom, true);
        }

        // Rain, snow and acid share the same low-resolution outdoor exposure
        // mask; a snow-only frame must not depend on rain being enabled.
        if precipitation_haze_mask_active {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RainHaze, false);
            self.weather.rain.dispatch_haze(
                &mut encoder,
                self.targets.rain_haze_mask_width,
                self.targets.rain_haze_mask_height,
            );
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RainHaze, true);
        }

        // Tidewater lens uses the finished output-resolution TAA/bloom image,
        // never the swapchain as a sampled texture. UI remains outside both lenses.
        let tw_lens_source = if plan.use_post && tw_post_active {
            self.ocean.as_mut().and_then(|ocean| ocean.tidewater_lens_source(&self.device, &self.queue,
                (self.config.width.max(1), self.config.height.max(1)), self.config.format))
        } else { None };
        let tw_lens_destination = tw_lens_source.as_ref().unwrap_or(final_output);
        let post_output = if rain_glass_active {
            self.weather
                .rain
                .lens_glass_source_view()
                .expect("active RainyGlass source view")
        } else {
            tw_lens_destination
        };
        let mut taa_resolved_this_frame = false;
        if plan.use_post {
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::PostFinal, false);
            let regional = rt_taa_active.then_some(self.rt_taa_resources.as_ref()).flatten()
                .filter(|r| r.input.is_some() && r.pipeline.is_some());
            let temporal_pipeline = if self.taa_enabled {
                if self.thermal_vision == 6 { self.nir_taa_pipeline.as_ref().or(self.taa_post_pipeline.as_ref()) }
                else if self.thermal_vision != 0 { self.thermal_taa_pipeline.as_ref().or(self.taa_post_pipeline.as_ref()) }
                else { self.taa_post_pipeline.as_ref() }
            }
                else { regional.and_then(|r| r.pipeline.as_ref()) };
            if let Some(taa_post_pipeline) = temporal_pipeline {
                // Persist the *resolved* temporal color, not the raw jittered
                // scene. Ping-pong history avoids sampling and writing the same
                // texture while keeping TAA inside the existing fullscreen pass.
                let history_write_index = 1 - self.history_read_index;
                let color_attachments = [
                    Some(wgpu::RenderPassColorAttachment {
                        view: post_output,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.history_views[history_write_index],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ];
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA TAA/post-process resolve"),
                    color_attachments: &color_attachments,
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(taa_post_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(
                    0,
                    &self.post_bind_groups[self.history_read_index][self.ssao_history_read_index]
                        [self.ssr_history_read_index][self.cloud_history_read_index],
                    &[],
                );
                if let Some(resources) = regional {
                    pass.set_bind_group(1, resources.input.as_ref().unwrap(), &[]);
                }
                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                pass.draw(0..3, 0..1);
                drop(pass);
                self.history_read_index = history_write_index;
                taa_resolved_this_frame = true;
            } else {
                let color_attachments = [Some(wgpu::RenderPassColorAttachment {
                    view: post_output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })];
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("JKA brightness/gamma post-process"),
                    color_attachments: &color_attachments,
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
                if self.thermal_vision == 6 && self.nir_post_pipeline.is_some() {
                    pass.set_pipeline(self.nir_post_pipeline.as_ref().unwrap());
                    pass.set_bind_group(0,
                        &self.post_bind_groups[self.history_read_index]
                            [self.ssao_history_read_index][self.ssr_history_read_index]
                            [self.cloud_history_read_index], &[]);
                } else if (1..=5).contains(&self.thermal_vision) && self.thermal_post_pipeline.is_some() {
                    pass.set_pipeline(self.thermal_post_pipeline.as_ref().unwrap());
                    pass.set_bind_group(0,
                        &self.post_bind_groups[self.history_read_index]
                            [self.ssao_history_read_index][self.ssr_history_read_index]
                            [self.cloud_history_read_index], &[]);
                } else if plan.rain_only_post {
                    if let Some(pipeline) = self.rain_post_pipeline.as_ref() {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(
                            0,
                            &self.post_bind_groups[self.history_read_index]
                                [self.ssao_history_read_index][self.ssr_history_read_index]
                                [self.cloud_history_read_index],
                            &[],
                        );
                    } else if let Some(pipeline) = self.post_pipeline.as_ref() {
                        // Keep visuals intact while the A/B PSO compiles.
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(
                            0,
                            &self.post_bind_groups[self.history_read_index]
                                [self.ssao_history_read_index][self.ssr_history_read_index]
                                [self.cloud_history_read_index],
                            &[],
                        );
                    } else {
                        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                        pass.set_pipeline(&self.gamma_post_pipeline);
                        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                        pass.set_bind_group(0, &self.gamma_post_bind_group, &[]);
                    }
                } else if plan.gamma_only_post || self.post_pipeline.is_none() {
                    // Full post may still be compiling on a worker. Never block a
                    // gameplay frame for it; the basic copy/gamma path is a safe
                    // temporary presentation fallback.
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(&self.gamma_post_pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &self.gamma_post_bind_group, &[]);
                } else {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    // Same image: the specialized PSO only lacks branches this
                    // frame's uniform turns off. General PSO while it compiles.
                    pass.set_pipeline(post_feature_mask
                        .and_then(|mask| self.post_specialized.get(&(self.config.format, mask)))
                        .unwrap_or_else(|| self.post_pipeline.as_ref().expect("checked above")));
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        0,
                        &self.post_bind_groups[self.history_read_index]
                            [self.ssao_history_read_index][self.ssr_history_read_index]
                            [self.cloud_history_read_index],
                        &[],
                    );
                }
                if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
                pass.draw(0..3, 0..1);
            }
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::PostFinal, true);
        }
        if rain_glass_active {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RainLens, false);
            self.weather.rain.render_lens_glass(&mut encoder, tw_lens_destination);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::RainLens, true);
        }
        if tw_lens_source.is_some() {
            if let Some(ocean) = self.ocean.as_ref() {
                ocean.draw_tidewater_lens(&self.device, &mut encoder, final_output);
            }
        }
        self.gpu_profiler
            .write_encoder_timestamp(&mut encoder, GpuPass::Post, true);

        if matches!(
            self.planar_reflection_debug_mode,
            PlanarReflectionDebugMode::ReflectionTexture | PlanarReflectionDebugMode::BindingTest
        ) && self.planar_reflection.active
            && planar_views.iter().any(|view| view.is_some())
        {
            let frame_width = self.config.width.max(1) as f32;
            let frame_height = self.config.height.max(1) as f32;
            let margin = 16.0_f32.min(frame_width * 0.02);
            let preview_width = (frame_width * 0.36)
                .clamp(160.0, 560.0)
                .min(frame_width - margin * 2.0);
            let aspect = frame_height / frame_width;
            let preview_height = (preview_width * aspect).min(frame_height * 0.42);
            let preview_x = (frame_width - preview_width - margin).max(0.0);
            let preview_y = margin.max(0.0);
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA planar reflection debug texture preview"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: final_output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
            pass.set_pipeline(&self.planar_debug_pipeline);
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(0, &self.planar_reflection.bind_group, &[]);
            pass.set_viewport(
                preview_x,
                preview_y,
                preview_width.max(1.0),
                preview_height.max(1.0),
                0.0,
                1.0,
            );
            if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
            pass.draw(0..3, 0..1);
        }

        if taa_resolved_this_frame {
            self.history_valid = true;
            self.taa_frame_index = self.taa_frame_index.wrapping_add(1);
        } else if dlss_resolved_this_frame {
            // DLAA has its own history; never reuse the app TAA history texture.
            self.history_valid = false;
            self.taa_frame_index = self.taa_frame_index.wrapping_add(1);
            self.history_read_index = 0;
        } else {
            self.history_valid = false;
            self.taa_frame_index = 0;
            self.history_read_index = 0;
        }
        if self.ssao_enabled {
            self.ssao_history_valid = true;
        } else {
            self.ssao_history_valid = false;
            self.ssao_history_read_index = 0;
        }
        if self.ssr_enabled {
            self.ssr_history_valid = true;
            self.ssr_frame_index = self.ssr_frame_index.wrapping_add(1);
        } else {
            self.ssr_history_valid = false;
            self.ssr_history_read_index = 0;
            self.ssr_frame_index = 0;
        }
        self.previous_view_proj = view_proj;
        self.previous_unjittered_view_proj = unjittered_view_proj;
        self.previous_cloud_view_proj = cloud_view_proj;
        self.previous_camera_position = camera.position;
        self.previous_frame_time = camera_pos_time[3];
        self.camera_history_valid = true;

        self.spectator_highlight.encode(
            &self.device,
            &mut encoder,
            final_output,
            &self.dynamic_model_renderer,
            &self.camera_bind_group,
            &self.targets.depth_view,
            spectator_highlights,
            // The mask tests scene depth, so it matches the render size; the
            // composite samples it by UV onto the window-size output.
            render_width,
            render_height,
            self.msaa_samples,
        );
        // Raw RC irradiance replaces the displayed scene only in the explicit
        // diagnostic. It has no BRDF, material tint, authored lightmap or fog.
        if let (Some(output), Some(preview)) = (rc_output.as_ref().filter(|_| !rc_shaded),
            self.rc_preview.as_ref().and_then(|cache| cache.preview.as_ref())) {
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RcDisplay, false);
            preview.display(&self.device, &mut encoder, final_output, output);
            self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::RcDisplay, true);
        }
        if let Some(lens) = projection {
            if let Some(gpu) = self.view_projection_gpu.as_ref() {
                gpu.encode(&self.queue, &mut encoder, unwarped_destination, lens);
                if capture_api_calls {
                    info.perf_encode_calls.render_passes += 1;
                    info.perf_encode_calls.set_pipeline += 1;
                    info.perf_encode_calls.set_bind_group += 1;
                    info.perf_encode_calls.draw += 1;
                }
            }
        }
        // The native overlay and capture paths always see the real destination.
        let final_output = unwarped_destination;
        // Inline Spout capture point: the scene is final and no local HUD,
        // console or egui has been drawn into it yet.
        if let Some(capture) = stream_capture.as_ref() {
            capture.encode_scene_copy(&mut encoder);
        }

        // Decide whether the native JKA overlay belongs before or after CRT.
        // Scene keeps it crisp. Scene + HUD always sends it through CRT.
        // Everything preserves the old egui layering by deferring the native
        // overlay when egui is active, but both still land in the CRT source.
        // A frontend-scene snapshot must be scene-only. With the console (or
        // any native overlay) open egui is inactive, so the native UI would
        // otherwise be drawn into the main target before the readback.
        let scene_snapshot_requested = screenshot_readback.as_ref().is_some_and(|readback| {
            matches!(readback.destination, crate::renderer::ScreenshotDestination::FrontendScene { .. })
                || (studio_composite.is_some() && !self.asset_preview_mode
                    && matches!(readback.destination, crate::renderer::ScreenshotDestination::VideoFrame { .. }))
        });
        let competitive_hide_hud = frame_probe.hide_hud
            && self.ui_state.loading.is_none()
            && !self.egui_active && self.ui_state.mode != ui::OverlayMode::Console;
        let native_ui_in_main = !competitive_hide_hud && !stream_deferred
            && !self.smaa_enabled
            && !menu_backdrop_active
            && !scene_snapshot_requested
            && match self.crt_scope {
                ui::CrtScope::Off => !self.egui_active,
                ui::CrtScope::Scene => false,
                ui::CrtScope::SceneHud => true,
                ui::CrtScope::Everything => !self.egui_active,
            };
        if let Some(overlay) = self.tile_cost_overlay.as_mut() {
            overlay.prepare(&self.device, &self.queue, self.config.width, self.config.height,
                self.ui_clean_font_metrics.as_deref());
        }
        let tile_cost_overlay_ready = !self.egui_active
            && self.tile_cost_overlay.as_ref().is_some_and(|overlay| overlay.draw_ready());
        let has_native_2d_batches = self.screen_fx_vertex_count != 0
            || self.ui_vertex_count != 0 || self.ui_dynamic_vertex_count != 0
            || self.ui_transient_vertex_count != 0;
        let native_ui_main_drawn = native_ui_in_main && (has_native_2d_batches
            || self.frame_time_graph.draw_ready(self.egui_active)
            || tile_cost_overlay_ready);
        let perf_native_ui_started = (perf_timing && native_ui_main_drawn).then(Instant::now);
        if native_ui_in_main
            && (self.screen_fx_vertex_count != 0
                || self.ui_vertex_count != 0
                || self.ui_dynamic_vertex_count != 0
                || self.ui_transient_vertex_count != 0
                || self.frame_time_graph.draw_ready(self.egui_active)
                || tile_cost_overlay_ready)
        {
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::Ui, false);
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            let encoded = native_ui_main_encoded_view.is_some();
            let ui_target = native_ui_main_encoded_view.unwrap_or(final_output);
            let ui_gamma = if native_ui_gamma_active { self.ui_gamma_native.as_ref() } else { None };
            let encoded_gamma = if encoded { ui_gamma } else { None };
            let encoded_gamma_group = encoded_gamma.map(|r| &r.encoded_group);
            let fx_pipelines = if let Some(gamma) = encoded_gamma { &gamma.encoded_fx_pipelines }
                else if encoded { &self.screen_fx_encoded_pipelines } else { &self.screen_fx_pipelines };
            let ui_group = if encoded { &self.ui_encoded_bind_group } else { &self.ui_bind_group };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: ui_target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if legacy_hdr_ui { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) }
                            else { wgpu::LoadOp::Load },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            Self::draw_screen_fx_batches(
                &mut pass,
                &self.screen_fx_vertex_buffer,
                self.screen_fx_vertex_count,
                &self.screen_fx_batches,
                fx_pipelines,
                &self.screen_fx_textures,
                &self.screen_fx_white_bind_group, encoded, encoded_gamma_group,
            );
            // No extra scene pass: only the native UI pixels are counter-adjusted.
            let ui_pipeline = if let Some(gamma) = encoded_gamma {
                gamma.encoded_pipeline.as_ref().expect("ready encoded gamma UI pipeline")
            } else if encoded {
                self.ui_encoded_pipeline.as_ref().expect("ready legacy 2D pipeline")
            } else {
                ui_gamma.map_or(&self.ui_pipeline, |r| &r.pipeline)
            };
            if let Some(group) = encoded_gamma_group.or_else(|| ui_gamma.map(|r| &r.group)) {
                pass.set_bind_group(1, group, &[]);
            }
            Self::draw_ui_batches_shadered(
                &mut pass,
                ui_pipeline,
                ui_group,
                encoded_gamma_group.or_else(|| ui_gamma.map(|r| &r.group)),
                &self.ui_dynamic_vertex_buffer,
                self.ui_dynamic_vertex_count,
                &self.ui_transient_vertex_buffer,
                self.ui_transient_vertex_count,
                &self.ui_vertex_buffer,
                self.ui_vertex_count,
                &self.ui_icon_shader_buffer,
                &self.ui_icon_shader_batches,
                fx_pipelines,
                &self.screen_fx_textures,
                &self.screen_fx_white_bind_group, encoded,
                if encoded {
                    self.ui_encoded_format.expect("encoded 2D UI pipeline initialized")
                } else {
                    self.config.format
                },
                self.hud_shader_gpu.as_ref(),
            );
            self.frame_time_graph.draw(&mut pass, ui_pipeline, ui_group, self.egui_active);
            if tile_cost_overlay_ready {
                if let Some(overlay) = self.tile_cost_overlay.as_ref() {
                    overlay.draw(&mut pass, ui_pipeline, ui_group);
                }
            }
            drop(pass);
            self.gpu_profiler
                .write_encoder_timestamp(&mut encoder, GpuPass::Ui, true);
        }

        if let Some(started) = perf_native_ui_started {
            info.perf_post_native_ui_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        // Avoid an extra queue submission when no external SMAA resolve sits
        // between the scene and CRT. This is the common low-latency path.
        let crt_encoded_in_main = crt_before_ui && !self.smaa_enabled;
        if crt_encoded_in_main {
            if let Some(resources) = self.crt_resources.as_ref() {
                // `smaa_frame` keeps a mutable borrow of `self.smaa_target` alive
                // until resolve. Borrow only the disjoint CRT fields here instead
                // of calling a method that would immutably borrow all of `self`.
                Self::encode_crt_resources(
                    resources,
                    self.crt_style,
                    self.crt_quality,
                    &mut encoder,
                    direct_presentation_output,
                );
            }
        }

        if present_copy {
            if let (Some(frame), Some(target)) = (frame.as_ref(), self.early_present_target.as_ref()) {
                let size = target.texture.size();
                if frame.texture.size() == size {
                    encoder.copy_texture_to_texture(
                        target.texture.as_image_copy(),
                        frame.texture.as_image_copy(),
                        size,
                    );
                }
            }
        }
        self.gpu_profiler
            .write_encoder_timestamp(&mut encoder, GpuPass::Frame, true);
        self.gpu_profiler.resolve(&mut encoder);
        if let Some(slot) = gi_timing_slot { self.world_gi_timing.end_frame(slot, &mut encoder); }
        // If the swapchain image is already the final target, fold the readback
        // copy into the frame command buffer instead of paying another submit.
        // SMAA and the menu backdrop both submit work after this encoder, so
        // those paths intentionally do a tiny late copy submit instead.
        if self.hdr_output.is_none() && !self.smaa_enabled && !menu_backdrop_active && !self.egui_active && !crt_active
            && !scene_snapshot_requested && !stream_deferred
        {
            if let Some(readback) = screenshot_readback.as_mut() {
                let staging_buffer = &self
                    .screenshot_readback_buffer
                    .as_ref()
                    .expect("screenshot staging buffer must exist after preparation")
                    .buffer;
                Self::encode_screenshot_copy(
                    &mut encoder,
                    match &frame {
                        Some(frame) => &frame.texture,
                        None => &self
                            .early_present_target
                            .as_ref()
                            .expect("early-submit frames render into the early present target")
                            .texture,
                    },
                    staging_buffer,
                    readback,
                );
                if readback.depth_requested {
                    let depth_staging_buffer = &self
                        .video_depth_readback_buffer
                        .as_ref()
                        .expect("video depth staging buffer must exist after preparation")
                        .buffer;
                    Self::encode_screenshot_copy(
                        &mut encoder,
                        &self.targets._linear_depth_texture,
                        depth_staging_buffer,
                        readback,
                    );
                }
                readback.inline_copy = true;
            }
        }
        // Resolve the ocean occlusion query once every render pass has ended.
        // `encode_resolve` is a no-op unless the ocean pass actually began a
        // query this frame, so an ocean-free frame costs nothing here.
        if ocean_query_encoded {
            self.ocean_visibility.encode_resolve(&mut encoder);
        }
        if let Some(started) = perf_post_ui_started {
            info.perf_encode_post_ui_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        let perf_finish_started = perf_timing.then(Instant::now);
        let command_buffer = encoder.finish();
        if let Some(started) = perf_finish_started {
            info.perf_encoder_tail_finish_ms = started.elapsed().as_secs_f64() * 1000.0;
            info.perf_encoder_finish_ms += info.perf_encoder_tail_finish_ms;
        }
        let perf_readback_started = perf_timing.then(Instant::now);
        let profiler_readback_copy = self.gpu_profiler.encode_readback_copy(&self.device);
        let stats_readback_copy = self.frame_time_graph.stats_copy(&self.device);
        let gi_timing_copy = gi_timing_slot.map(|slot| self.world_gi_timing.copy(slot, &self.device));
        if let Some(started) = perf_readback_started {
            info.perf_profiler_readback_encode_ms = started.elapsed().as_secs_f64() * 1000.0;
            info.perf_primary_command_buffers = 1 + u32::from(info.perf_encoder_split_active)
                + u32::from(profiler_readback_copy.is_some())
                + u32::from(stats_readback_copy.is_some())
                + u32::from(gi_timing_copy.is_some());
        }
        if prefix_finish_pending {
            let started = perf_timing.then(Instant::now);
            let result = self.encoder_finisher.as_mut().expect("pending encoder worker").wait();
            if let Some(started) = started {
                info.perf_encoder_join_wait_ms = started.elapsed().as_secs_f64() * 1000.0;
                info.perf_encoder_finish_ms += info.perf_encoder_join_wait_ms;
            }
            match result {
                Ok(finished) => {
                    info.perf_encoder_prefix_finish_ms = finished.milliseconds;
                    prefix_command_buffer = Some(finished.buffer);
                }
                Err(error) => {
                    eprintln!("Encoder finish worker failed: {error}");
                    return Err(RenderError::DeviceLost);
                }
            }
        }
        info.cpu_encode_ms = encode_started.elapsed().as_secs_f64() * 1000.0;
        let submit_started = Instant::now();
        info.submit_call_at = Some(submit_started);
        let perf_submit_api_started = perf_timing.then(Instant::now);
        // One same-frame submission, prefix first, then tail and profiler copy.
        // No extra in-flight frame and no presentation before either finish.
        // DLAA inserts [pre-NGX work, NGX] directly before the tail encoder.
        let frame_submission = self.queue.submit(prefix_command_buffer.into_iter()
            .chain(dlss_command_buffers.into_iter().flatten())
            .chain(super::finish::ordered_buffers(None, command_buffer, profiler_readback_copy))
            // Inline stream HUD/transport after the buffer holding its copy.
            .chain(stream_capture.as_mut().map(|capture| capture.take_command_buffers()).unwrap_or_default())
            .chain(stats_readback_copy)
            .chain(gi_timing_copy));
        if cached_gi_in_flight {
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            self.world_gi_background_in_flight.push_back(done.clone());
            self.queue.on_submitted_work_done(move || done.store(true, std::sync::atomic::Ordering::Release));
        }
        if let Some(capture) = stream_capture.take() {
            self.stream_output.finish(&self.queue, capture);
        }
        if let Some(started) = perf_submit_api_started {
            info.perf_primary_submit_api_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        let perf_followup_started = perf_timing.then(Instant::now);
        if let Some(scene_frame) = companion_scene_frame {
            self.companion_scene_ready.push(scene_frame);
        }
        if let Some(readback) = screenshot_readback
            .as_mut()
            .filter(|readback| readback.inline_copy)
        {
            if readback.submission_index.is_none() {
                readback.submission_index = Some(frame_submission.clone());
            }
        }
        // The SMAA crate records/submits its three reference passes here. Queue
        // ordering guarantees they consume the color target after the main JKA
        // command buffer and complete before presentation.
        if let Some(smaa_frame) = smaa_frame.take() {
            smaa_frame.resolve();
        }
        // Release the SMAA target borrow before re-borrowing `self` below.
        drop(smaa_frame);
        if crt_before_ui && !crt_encoded_in_main {
            // The SMAA third-party target resolves before CRT. Scene+HUD mode
            // draws the authored/implicit native HUD into the CRT source at
            // its original material blend space AFTER SMAA and BEFORE CRT.
            // This replaces the native HUD's main-encoder draw, not duplicates it.
            if self.crt_scope == ui::CrtScope::SceneHud && !competitive_hide_hud
                && !stream_deferred && !menu_backdrop_active
                && !scene_snapshot_requested
            {
                if let Some(crt_view) = crt_view.as_ref() {
                    let perf_ui_call_started = perf_timing.then(Instant::now);
                    self.submit_ui_overlay(crt_view, native_ui_crt_view.as_ref());
                    if let Some(started) = perf_ui_call_started {
                        info.perf_followup_native_ui_ms += started.elapsed().as_secs_f64() * 1000.0;
                    }
                }
            }
            self.submit_crt(direct_presentation_output);
        }

        let ui_composite_target = if crt_everything {
            crt_view.as_ref().expect("CRT resources must exist while enabled")
        } else {
            &frame_view
        };
        // The main submission is complete before we compose the world into
        // the window. Egui must then draw to the *real* swapchain image.
        if let (Some(viewport), Some(frame)) = (studio_composite, frame.as_ref()) {
            self.submit_studio_world_composite(frame, viewport);
        }
        let studio_editor_surface = studio_composite.and_then(|_| frame.as_ref())
            .map(|frame| self.surface_texture_view(frame));
        let ui_composite_target = studio_editor_surface.as_ref().unwrap_or(ui_composite_target);
        if menu_backdrop_active {
            // In Everything mode the backdrop itself is part of the CRT source;
            // otherwise it goes straight to the swapchain as before.
            self.submit_menu_backdrop(ui_composite_target, scene_snapshot_requested);
        }
        // Capture only the scene, BEFORE unfiltered local native UI or egui.
        // The stream draws its own privacy-filtered HUD over this shared scene.
        if stream_deferred {
            if self.hdr_output.is_some() {
                self.stream_output.pause_unsupported("HDR output has no isolated SDR stream resolve");
            } else if studio_composite.is_some() || self.studio_world_viewport.is_some() || self.studio_export_size.is_some() {
                // Never stream the editor compositor and accidentally include
                // its private chrome or unrelated sources.
                self.stream_output.pause_unsupported("Render Studio viewport is active");
            } else {
                // For CRT Everything, the normal CRT presentation is after
                // UI. Produce a scene-only CRT resolve for the Spout sender.
                if crt_everything {
                    self.submit_crt(&frame_view);
                }
                let mut stream = std::mem::take(&mut self.stream_output);
                if early_submit || present_copy {
                    if let Some(target) = &self.early_present_target {
                        // Cloning the handle releases the field borrow before
                        // stream submission prepares lazy encoded pipelines.
                        let source = target.texture.clone();
                        stream.submit_scene(self, &source, stream_now);
                    }
                } else if let Some(frame) = frame.as_ref() {
                    stream.submit_scene(self, &frame.texture, stream_now);
                }
                self.stream_output = stream;
            }
        }
        if scene_snapshot_requested {
            // When CRT includes UI, render a separate scene-only CRT image for
            // this one readback; the ordinary UI+CRT composite still follows.
            if crt_everything {
                self.submit_crt(&frame_view);
            }
            if let Some(readback) = screenshot_readback.as_mut() {
                // Cache the scene after its ordinary post/backdrop but before
                // egui or any late native UI overlays draw over it.
                if studio_composite.is_some() && !self.asset_preview_mode {
                    let source = &self.early_present_target.as_ref()
                        .expect("Studio worlds always render into their own color texture")
                        .texture;
                    self.submit_screenshot_copy(source, readback);
                } else if let Some(output) = &self.hdr_output {
                    // Independent SDR capture from HDR, while UI is absent.
                    output.submit(&self.device, &self.queue, &surface_view, true);
                    self.submit_screenshot_copy(&output.capture, readback);
                } else if early_submit || present_copy {
                    // Both options render to the early-present offscreen target,
                    // not the swapchain texture (which can be absent or stale).
                    let source = &self.early_present_target.as_ref()
                        .expect("early/present-copy target must exist")
                        .texture;
                    self.submit_screenshot_copy(source, readback);
                } else if let Some(frame) = frame.as_ref() {
                    self.submit_screenshot_copy(&frame.texture, readback);
                }
                // The dedicated pre-egui submission already performed the copy.
                // The regular after-UI screenshot stage must not copy again.
                readback.inline_copy = true;
            }
            if menu_backdrop_active && self.neon_menu_wanted() {
                // The capture took the plain scene; now draw the page over it.
                self.submit_menu_backdrop(ui_composite_target, false);
            }
        }
        // Unsupported Studio presentation modes must fail CLOSED. Never
        // expose a fullscreen recording under the menu if HDR/CRT/COPY_DST
        // prevents the isolated copy: show the neutral editor background.
        if self.studio_world_viewport.is_some()
            && !self.asset_preview_mode && studio_composite.is_none() {
            self.submit_studio_editor_clear(ui_composite_target);
        }
        // Streaming kept this HUD out of the first CRT resolve so the stream
        // could copy a clean scene. Restore local Scene+HUD layering before egui.
        let stream_scene_hud_crt = !competitive_hide_hud && stream_deferred
            && self.crt_scope == ui::CrtScope::SceneHud && !menu_backdrop_active
            && (self.studio_world_viewport.is_none() || self.ui_state.mode == ui::OverlayMode::Console);
        if stream_scene_hud_crt {
            let perf_ui_call_started = perf_timing.then(Instant::now);
            self.submit_ui_overlay(crt_view.as_ref().expect("CRT resources must exist while enabled"), native_ui_crt_view.as_ref());
            if let Some(started) = perf_ui_call_started {
                info.perf_followup_native_ui_ms += started.elapsed().as_secs_f64() * 1000.0;
            }
            self.submit_crt(&frame_view);
        }
        let egui_had_pixels = self.egui_active
            && (!self.egui_paint_jobs.is_empty() || self.neon_chrome_wanted());
        // Loading dialogs and the floating HL2 console are interactive egui
        // overlays. Draw the native UI first so its late HUD/scoreboard passes
        // cannot cover either of them. In particular, the HL2 console must be
        // above the gameplay HUD even when SMAA, HDR, streaming or CRT defers
        // the native UI. Keep the existing order for all other egui pages and
        // for the classic (native WGPU) console, except when its chat
        // context popup is open. That popup is also egui; otherwise the
        // native console paints over it and makes the menu appear missing.
        let egui_over_native_ui = self.egui_active && (self.ui_state.loading.is_some()
            || self.ui_state.mode == ui::OverlayMode::Console
                && (self.ui_state.console_hl2 || self.ui_state.classic_console_chat_menu_open));
        if !egui_over_native_ui {
            if legacy_hdr_ui {
                let perf_ui_call_started = perf_timing.then(Instant::now);
                self.submit_egui_deferred_hdr(ui_composite_target);
                if let Some(started) = perf_ui_call_started {
                    info.perf_followup_egui_ms += started.elapsed().as_secs_f64() * 1000.0;
                }
            } else {
                let perf_ui_call_started = perf_timing.then(Instant::now);
                self.submit_egui(ui_composite_target);
                if let Some(started) = perf_ui_call_started {
                    info.perf_followup_egui_ms += started.elapsed().as_secs_f64() * 1000.0;
                }
            }
        }
        let late_native_ui = !competitive_hide_hud && !native_ui_in_main && !stream_scene_hud_crt
            && (menu_backdrop_active
                || self.egui_active
                || self.smaa_enabled && self.crt_scope != ui::CrtScope::SceneHud
                || scene_snapshot_requested
                || stream_deferred
                || self.crt_scope == ui::CrtScope::Scene);
        // Editor chrome owns this window. A recorded demo's native HUD,
        // crosshair and scoreboard must not paint over the Studio panels.
        // The developer console and the native Studio graphics page (the
        // Setup card drawn over the workspace) remain usable while editing.
        let studio_native_ui = self.studio_world_viewport.is_none()
            || self.ui_state.mode == ui::OverlayMode::Console
            || self.ui_state.settings_page.is_some();
        let native_ui_late_drawn = late_native_ui && studio_native_ui && has_native_2d_batches;
        if late_native_ui && studio_native_ui {
            let perf_ui_call_started = perf_timing.then(Instant::now);
            self.submit_ui_overlay(ui_composite_target, native_ui_late_encoded_view);
            if let Some(started) = perf_ui_call_started {
                info.perf_followup_native_ui_ms += started.elapsed().as_secs_f64() * 1000.0;
            }
        }
        if egui_over_native_ui {
            if legacy_hdr_ui {
                if native_ui_main_drawn || native_ui_late_drawn {
                    let perf_ui_call_started = perf_timing.then(Instant::now);
                    self.submit_egui_deferred_hdr_over_native(ui_composite_target);
                    if let Some(started) = perf_ui_call_started {
                        info.perf_followup_egui_ms += started.elapsed().as_secs_f64() * 1000.0;
                    }
                } else {
                    let perf_ui_call_started = perf_timing.then(Instant::now);
                    self.submit_egui_deferred_hdr(ui_composite_target);
                    if let Some(started) = perf_ui_call_started {
                        info.perf_followup_egui_ms += started.elapsed().as_secs_f64() * 1000.0;
                    }
                }
            } else {
                let perf_ui_call_started = perf_timing.then(Instant::now);
                self.submit_egui(ui_composite_target);
                if let Some(started) = perf_ui_call_started {
                    info.perf_followup_egui_ms += started.elapsed().as_secs_f64() * 1000.0;
                }
            }
        }
        if crt_everything {
            self.submit_crt(&frame_view);
        }
        if let Some(output) = &self.hdr_output {
            // One HDR output submission, including the encoded UI layer when
            // needed. No extra queue submission or scene copy.
            output.submit_with_encoded_ui(
                &self.device, &self.queue, &surface_view,
                screenshot_readback.as_ref().is_some_and(|readback| {
                    !matches!(readback.destination, crate::renderer::ScreenshotDestination::FrontendScene { .. })
                }),
                legacy_hdr_ui && (native_ui_main_drawn || native_ui_late_drawn || egui_had_pixels),
            );
        }
        if let Some(readback) = screenshot_readback
            .as_mut()
            .filter(|readback| !readback.inline_copy)
        {
            let frame = frame.as_ref().expect("late screenshot copies only run on acquire-first frames");
            self.submit_screenshot_copy(self.hdr_output.as_ref().map_or(&frame.texture, |output| &output.capture), readback);
        }
        if let Some(started) = perf_followup_started {
            info.perf_followup_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
        info.cpu_submit_ms = submit_started.elapsed().as_secs_f64() * 1000.0;
        let frame = match frame {
            Some(frame) => frame,
            None => {
                // Early submit: the GPU already has this frame. Wait for the
                // image now and copy the offscreen result into it.
                match self.acquire_render_frame(&mut info) {
                    Ok(frame) => {
                        let perf_copy_started = perf_timing.then(Instant::now);
                        self.submit_early_present_copy(&frame);
                        if let Some(started) = perf_copy_started {
                            info.perf_early_present_copy_ms = started.elapsed().as_secs_f64() * 1000.0;
                        }
                        frame
                    }
                    Err(error) => {
                        // The frame's readback copies were already submitted.
                        self.gpu_profiler.submit();
                        self.frame_time_graph.submit_stats();
                        if self.cull_debug_mode != CullDebugMode::Off {
                            self.cull_diagnostics_readback.submit();
                        }
                        self.ocean_visibility.submit();
                        return Err(error);
                    }
                }
            }
        };
        let present_started = Instant::now();
        self.present_render_frame(frame);
        let present_completed_at = Instant::now();
        self.model_frame_log.presented(
            present_completed_at,
            view_proj,
            unjittered_view_proj,
            camera.position,
            [self.config.width, self.config.height],
        );
        info.cpu_present_ms = present_completed_at
            .saturating_duration_since(present_started)
            .as_secs_f64()
            * 1000.0;
        info.present_call_completed_at = Some(present_completed_at);
        if let Some(readback) = screenshot_readback {
            self.finish_screenshot_readback(readback);
        }
        // Start readback mapping only after the swapchain image has been
        // presented. This keeps diagnostic readback bookkeeping out of the
        // acquire/submit/present critical sequence.
        self.gpu_profiler.submit();
        self.frame_time_graph.submit_stats();
        if self.cull_debug_mode != CullDebugMode::Off {
            self.cull_diagnostics_readback.submit();
        }
        self.ocean_visibility.submit();

        if let Some(scope) = frame_validation_scope {
            // Validation is normally generated synchronously during command
            // recording/finish/submit. Poll once so any queued device-side
            // validation is also surfaced before the scope is popped.
            let _ = self.device.poll(wgpu::PollType::Poll);
            match block_on(scope.pop()) {
                Some(error) => {
                    eprintln!("[JKA FRAME DIAG] VALIDATION ERROR: {error}");
                    eprintln!("[JKA FRAME DIAG] debug: {error:?}");
                }
                None => {
                    eprintln!(
                        "[JKA FRAME DIAG] first diagnostic frame produced no validation error"
                    );
                }
            }
            self.frame_diag_pending = false;
        }

        info.frame_ms = frame_started.elapsed().as_secs_f64() * 1000.0;
        Ok(info)
    }
}
