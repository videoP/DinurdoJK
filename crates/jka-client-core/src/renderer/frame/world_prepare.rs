//! CPU preparation of the world before its passes: visibility, level of detail,
//! light lists, grass and sprites.
use super::pass_view::PassView;
use crate::grass::GrassPreparedDraw;
use crate::renderer::competitive_probe as probe;
use crate::renderer::environment::surface_sprites::PreparedSurfaceSpriteEffects;
use crate::renderer::*;

impl Renderer {
    /// Returns the draws of grass and surface sprites, when there are any.
    pub(super) fn prepare_world(
        &mut self,
        view: &PassView,
        player_position: Option<Vec3>,
        frame_time: f32,
        info: &mut FrameInfo,
    ) -> (Option<GrassPreparedDraw>, Option<PreparedSurfaceSpriteEffects>) {
        let PassView {
            camera, area_mask, view_proj, size: [render_width, render_height], force_sight_on, ocean_owners,
            probe_mask, skip_legacy_world_effects, collision_world_only, no_world: competitive_no_world, ..
        } = *view;
        let main_view_aabb_visible = |min, max| view.aabb_visible(min, max);
        let clump_wind_seconds = self.snow_wind_seconds();
        let wall_snow = self.surface_deformation.weather_ground()
            && self.surface_deformation.ninja_composite_output().is_some()
            && !collision_world_only && !competitive_no_world;
        let snow_deform_center = self.surface_deformation.field_center();
        let mut active_selection_changed = false;
        let mut prepared_grass = None;
        let mut prepared_surface_sprite_effects = None;
        if let Some(world) = &mut self.world {
            let field = if wall_snow && world.active_pipeline_variant.snow_ground {
                self.weather.rain.shared_field()
            } else { None };
            // Base direction is stable across the map. Gusts only move falling snow.
            world.prepare_wall_snow(field, [self.weather_wind.direction, self.weather_wind.speed],
                self.ninja_snow_volume.melt != 0);
            if self.surface_deformation.shell_enabled() || world.snow_shell.drawing_walls() {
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
            if probe_mask & probe::PVS == 0 { update_visibility(world, camera); }
            let auto4_area_mask = effective_area_mask(world, self.pvs_mode, area_mask).copied();
            if probe_mask & probe::AUTO4 == 0 { refresh_auto4_lazy_collapse(
                &self.queue,
                world,
                self.pvs_mode,
                auto4_area_mask,
                self.cull_debug_mode != CullDebugMode::Off,
            ); }
            if probe_mask & probe::INLINE_PVS == 0 {
                crate::renderer::visibility::pvs::refresh_inline_pvs(world, self.pvs_mode, area_mask);
            }
            if probe_mask & probe::PATCH_LOD == 0 {
            info.patch_lod = crate::renderer::world::patch_lod::update(
                &self.queue, world, camera, self.pvs_mode, area_mask, camera.view_projection(render_width,render_height),
                self.patch_curve_error, self.patch_no_curves, self.dynamic_lights_mode == DynamicLightsMode::Legacy,
            );
            }
            // Compiled model LOD only changes primary raster index selections;
            // static original indices remain available to every other consumer.
            if probe_mask & probe::BSP_MODEL_LOD == 0 { crate::renderer::world::bsp_model_lod::update(
                &self.queue, world, camera, render_width, render_height,
                self.bsp_model_lod_scale, self.bsp_model_lod_bias, self.bsp_model_lod_debug,
                self.bsp_model_lod_enabled,
            ); }
            // Streamed HMM relief (r_relief 2): after AUTO 4 picked its plan,
            // before dlight lists and culling read the draw ranges.
            crate::renderer::world::hmm::update(&self.queue, world, camera.position, self.hmm_relief);
            if world.active_pipeline_variant.legacy_dlights
                && probe_mask & probe::LEGACY_DLIGHT_LISTS == 0 {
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
                && probe_mask & probe::ACTIVE_CULL_UPLOAD == 0 {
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
                let mut order = std::mem::take(&mut self.shitter_order_scratch);
                {
                    let active = active_batch_selection(world, self.pvs_mode);
                    let mask = effective_area_mask;
                    // AUTO merges the visible pieces of a grid into one range, in
                    // map order. This pass is limited by shaded pixels and has only
                    // a few thousand vertices, so draw a merged range as its pieces
                    // (the ones AUTO draws until the range is built), nearest first.
                    // It stays one multi-draw per grid.
                    let sort = crate::renderer::shitter_sort_enabled();
                    let merged = sort && std::ptr::eq(active.batches.as_ptr(), world.auto4_batches.as_ptr());
                    let eye = camera.position.to_array();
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
                            || batch.river_replaced || ocean_suppresses_batch(ocean_owners, batch)
                        {
                            continue;
                        }
                        if !main_view_aabb_visible(batch.bounds_min, batch.bounds_max) {
                            info.world_frustum_rejected += 1;
                            continue;
                        }
                        let pieces = batch_index.checked_sub(world.auto4_variant_base)
                            .filter(|_| merged && world.shitter_prepared)
                            .and_then(|variant| world.auto4_variant_members.get(variant));
                        if let Some(pieces) = pieces {
                            let order = &mut order[usize::from(batch.source.shitter_grid == 2)];
                            for &piece in pieces {
                                let piece = &active.batches[piece];
                                let range = &piece.indexed_range;
                                if range.is_empty() || piece.patch_suppressed || piece.river_replaced
                                    || !batch_area_visible(piece, mask)
                                    || ocean_suppresses_batch(ocean_owners, piece)
                                    || !main_view_aabb_visible(piece.bounds_min, piece.bounds_max) { continue; }
                                info.world_triangles += u64::from((range.end - range.start) / 3);
                                order.push((crate::renderer::collision_world::box_distance_squared(
                                    eye, piece.bounds_min, piece.bounds_max), range.start, range.end - range.start));
                            }
                            continue;
                        }
                        info.world_triangles += u64::from((batch.indexed_range.end - batch.indexed_range.start) / 3);
                        if world.shitter_prepared {
                            // Map prep already grouped every face under the gray
                            // or orange stand-in: one range per AUTO recipe.
                            let first = batch.indexed_range.start;
                            let count = batch.indexed_range.end - first;
                            let gray = batch.source.shitter_grid == 2;
                            if precomputed && batch.is_inline_entity {
                                crate::renderer::collision_world::push_shitter_draw(
                                    &mut inline_draws[gray as usize], first, count);
                            } else {
                                // Unsorted: the index alone keeps map order.
                                let distance = if sort { crate::renderer::collision_world::box_distance_squared(
                                    eye, batch.bounds_min, batch.bounds_max) } else { 0.0 };
                                order[gray as usize].push((distance, first, count));
                            }
                        } else {
                            world.shitter_slope_cache.as_ref().expect("ShitteR classification built")
                                .append_draws(batch.indexed_range.start,
                                    batch.indexed_range.end - batch.indexed_range.start,
                                    &mut draws, &mut gray_draws);
                        }
                    }
                }
                crate::renderer::collision_world::push_nearest_first(&mut order[0], &mut draws);
                crate::renderer::collision_world::push_nearest_first(&mut order[1], &mut gray_draws);
                self.shitter_order_scratch = order;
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
            if self.grass_enabled && !skip_legacy_world_effects
                && probe_mask & probe::GRASS == 0 {
                let pvs_cluster = world.last_cluster.flatten();
                if let Some(grass) = world.grass.as_ref() {
                    self.grass_renderer.ensure_ninja_clumps(
                        &self.device, &self.queue,
                        &self.camera_layout,
                        &self.shadow_receiver_layout,
                        &self.shadow_caster_layout,
                        |assets| crate::renderer::textures::load_ninja_clump_media(
                            &self.device, &self.queue, &self.base, self.detail_texture_game.as_deref(), assets,
                        ),
                    );
                    self.grass_renderer.ensure_fire(
                        &mut self.pipeline_jobs, &self.device, &self.camera_layout, &self.shadow_receiver_layout, {
                            let (device, queue) = (self.device.clone(), self.queue.clone());
                            let (base, game) = (self.base.clone(), self.detail_texture_game.clone());
                            move || crate::renderer::textures::load_grass_fire_media(&device, &queue, &base, game.as_deref())
                        },
                    );
                    self.grass_renderer.set_clump_wind(self.weather_wind.ue_heading(clump_wind_seconds));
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
                        self.river_ninja_entities.as_deref().map(Vec::as_slice).unwrap_or(&[]),
                    ));
                }
            }
            if !skip_legacy_world_effects
                && probe_mask & probe::SURFACE_SPRITES == 0 && !world.surface_sprite_effects.is_empty() {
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
        if active_selection_changed {
            self.update_gpu_cull_settings();
        }
        (prepared_grass, prepared_surface_sprite_effects)
    }
}
