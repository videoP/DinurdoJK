//! Self-contained stages of the world pass that do not share its draw state.
use super::pass_view::PassView;
use crate::grass::GrassPreparedDraw;
use crate::ocean::optics::WaterCull;
use crate::renderer::diagnostics::tile_cost;
use crate::renderer::environment::surface_sprites::PreparedSurfaceSpriteEffects;
use crate::renderer::ninja_lava::{draw_fluid_patches, draw_ninja_lava};
use crate::renderer::*;

/// What every stage of the world pass draws with.
pub(super) struct WorldStage<'a> {
    pub view: PassView<'a>,
    pub world: &'a WorldGpu,
    pub active: &'a ActiveBatchSelection<'a>,
    pub effective_area_mask: Option<&'a [u8; 32]>,
    pub lighting: &'a wgpu::BindGroup,
    pub shadow_receiver: &'a wgpu::BindGroup,
}

impl Renderer {
    /// `r_showtris`, over the finished scene. Leaves the BSP buffers bound.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_world_wireframe<'a>(
        &'a self,
        stage: &WorldStage<'a>,
        pass: &mut wgpu::RenderPass<'a>,
        info: &mut FrameInfo,
        run_cull: &RunCull,
        water_cull: Option<&WaterCull>,
        face_cull_cpu: bool,
        render_ocean: bool,
        prepared_grass: Option<&'a GrassPreparedDraw>,
        prepared_sprites: Option<&'a PreparedSurfaceSpriteEffects>,
    ) {
        let &WorldStage { ref view, world, active, effective_area_mask, lighting, shadow_receiver } = stage;
        let PassView { area_mask, view_proj, force_sight_on, ocean_owners, capture_api_calls, .. } = *view;
        let main_view_aabb_visible = |min, max| view.aabb_visible(min, max);
        let snow_deform_center = self.surface_deformation.field_center();
        let ninja_snow = self.surface_deformation.mode().ninja_profile() == Some(jka_ninja::SnowProfile::Minimal);
        let mask = self.wireframe_mask;
        if mask & (ui::wireframe::MAP | ui::wireframe::ENTITIES | ui::wireframe::RELIEF) != 0 {
            if self.wireframe_pipeline.iter().all(Option::is_some) {
                let mut bound_cull = None;
                // Mesh relief alone: only the displaced triangles of a draw, once
                // for all the shader stages that share them.
                let relief = world.hmm.as_ref()
                    .filter(|_| mask & ui::wireframe::RELIEF != 0 && mask & ui::wireframe::MAP == 0);
                let mut relief_copies = relief.map(|hmm| hmm.drawn_copies()).unwrap_or_default();
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                for &batch_index in active.indices {
                    let batch = &active.batches[batch_index];
                    let category_enabled = if batch.is_inline_entity {
                        mask & ui::wireframe::ENTITIES != 0
                    } else {
                        mask & ui::wireframe::MAP != 0
                            || batch.hmm_redirected && relief_copies.contains_key(&batch.indexed_range.start)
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
                        if water_cull.is_some_and(|water| water.culls(batch.bounds_min, batch.bounds_max))
                        {
                            continue;
                        }
                        if let Some(hmm) = relief.filter(|_| !batch.is_inline_entity) {
                            let Some(copy) = relief_copies.remove(&batch.indexed_range.start) else { continue };
                            for run in hmm.relief_runs(copy) {
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                pass.draw_indexed(run, 0, 0..1);
                            }
                            continue;
                        }
                        if face_cull_cpu && run_cull.water.is_some() && face_plane_selection(batch, run_cull) == FacePlaneSelection::Partial {
                            let (draws, _) = draw_partial_face_batch(pass, batch, run_cull);
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(draws); }
                            continue;
                        }
                        if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                        draw_world_batch(pass, batch, 0..1);
                    }
                }
            }
        }

        let variant_key = world.active_pipeline_variant;
        if let Some((snow, pipeline)) = self.deep_snow.as_ref().filter(|_| mask & ui::wireframe::SNOW != 0)
            .zip(self.world_wireframe_pipelines.get(&variant_key))
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_bind_group(2, lighting, &[]);
            pass.set_bind_group(3, shadow_receiver, &[]);
            pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
            snow.draw_grid(pass, world, view_proj, |_, _| true);
        }
        {
            if let Some(pipeline) = self.world_wireframe_pipelines.get(&variant_key)
                .filter(|_| mask & ui::wireframe::DEFORMATION != 0 && world.snow_shell.ready())
            {
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(2, lighting, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(3, shadow_receiver, &[]);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(
                    1,
                    world.snow_shell.legacy_dlight_surface_id_buffer.slice(..),
                );
                for chunk in world.snow_shell.chunks.values() {
                    if !chunk.bind(pass, snow_deform_center) { continue; }
                    if capture_api_calls && world.snow_shell.drawing_walls() {
                        info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1);
                    }
                    if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                    for draw in &chunk.draws {
                        let (bounds_min, bounds_max) = draw.clip_bounds(ninja_snow);
                        if (!world.snow_shell.drawing_walls() && !snow_shell_draw_near_center(draw, snow_deform_center))
                            || !world.wall_snow_visible(draw.coarse_batch_index, self.pvs_mode, area_mask)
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
                        if capture_api_calls {
                            if world.snow_shell.drawing_walls() {
                                info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1);
                            } else {
                                info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1);
                            }
                        }
                        chunk.draw(pass, draw);
                    }
                }
                if world.snow_shell.drawing_walls() {
                    if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                }
            }
        }

            if mask & ui::wireframe::OCEAN != 0 && render_ocean
                && self.ocean_settings.surface_pixels {
                if let Some(ocean) = self.ocean.as_ref() {
                    // Same PVS / area admission as the shaded water draw.
                    // Preserve the underlying world pipeline bindings after.
                    let mut ocean_drawn = 0;
                    for &batch_index in active.indices {
                        let batch = &active.batches[batch_index];
                        if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                            || batch.ocean_pool.is_none()
                            || !batch_area_visible(batch, effective_area_mask)
                            || !main_view_aabb_visible(batch.bounds_min, batch.bounds_max)
                        {
                            continue;
                        }
                        claim_ocean_clipmap(&mut ocean_drawn, batch);
                    }
                    ocean.draw_native_wireframe(pass, ocean_drawn);
                    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                }
            }
        if mask & ui::wireframe::GRASS != 0 {
            if let (Some(grass), Some(prepared)) = (&world.grass, prepared_grass) {
                self.grass_renderer.draw_wireframe(
                    pass,
                    &self.camera_bind_group,
                    &self.shadow_resources.receiver_bind_group,
                    grass,
                    prepared,
                );
            }
        }

        if mask & ui::wireframe::EFFECTS != 0 {
            if let Some(prepared) = prepared_sprites {
                self.surface_sprite_effect_renderer.draw_wireframe(
                    pass,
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
                pass,
                &self.camera_bind_group,
                mask,
            );
        }
        // Promoted lava: the chunks the colour pass drew (own bit, like ocean).
        if mask & ui::wireframe::LAVA != 0 {
            crate::renderer::ninja_lava::draw_ninja_lava_wire(
                pass, &self.ninja_lava, &self.camera_bind_group, world, lighting, view_proj);
            crate::renderer::ninja_lava::draw_ninja_lava_wire(
                pass, &self.ninja_slime, &self.camera_bind_group, world, lighting, view_proj);
        }

        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
        if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
        if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    }

    /// Glow-only copy of the authored `glow` stages. `fluid_sheets`: promoted
    /// lava or slime replaced its authored stages. `reef_over_water` is set when
    /// the reef is drawn.
    pub(super) fn encode_authored_glow(
        &self,
        stage: &WorldStage,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        inline_draws: &mut InlineDrawScratch,
        fluid_sheets: bool,
        saber_melt: bool,
        reef_over_water: Option<bool>,
    ) {
        let &WorldStage { ref view, world, active, effective_area_mask, lighting, shadow_receiver } = stage;
        let PassView { view_proj, force_sight_on, ocean_owners, capture_api_calls, .. } = *view;
        let main_view_aabb_visible = |min, max| view.aabb_visible(min, max);
        let active_pipeline_variant = &world.pipeline_variants[&world.active_pipeline_variant];
        // The replays draw base-format PSOs, which a variant has only while they
        // are on. After a switch the stages wait for the new variant.
        let replayed = |source: &crate::scene::DrawBatch| {
            let variant = &world.active_pipeline_variant;
            (variant.glow_replay && source.authored_glow)
                || (variant.thermal_replay && (1..=5).contains(&self.thermal_vision) && source.thermal_source_stage)
        };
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
                lighting,
                &[],
            );
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            glow_pass.set_bind_group(3, shadow_receiver, &[]);
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            glow_pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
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
            let bind_glow_batch = |glow_pass: &mut wgpu::RenderPass<'_>,
                                   batch: &WorldBatch,
                                   current_pipeline: &mut Option<WorldPipelineBinding>,
                                   info: &mut FrameInfo| -> bool {
                // Same program as the visible stage: with material
                // specialization on, `pipelines` has no entry for it.
                let Some((binding, pipeline)) = active_pipeline_variant.pipeline(batch, false)
                    else { return false; };
                if *current_pipeline != Some(binding) {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    glow_pass.set_pipeline(pipeline);
                    *current_pipeline = Some(binding);
                }
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                glow_pass.set_bind_group(1, batch.authored_glow_bind_group.as_ref().unwrap_or(&batch.bind_group), &[]);
                true
            };
            let mut current_glow_pipeline = None;
            for &batch_index in active.indices {
                let batch = &active.batches[batch_index];
                if (batch.source.force_sight_only && !force_sight_on || hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug))
                    || !replayed(&batch.source)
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
                if !bind_glow_batch(&mut glow_pass, batch, &mut current_glow_pipeline, info) { continue; }
                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                draw_world_batch(&mut glow_pass, batch, 0..1);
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
                .filter(|&index| replayed(&active.batches[index].source))
                .collect::<Vec<_>>();
            if !glow_inline_visible.is_empty() {
                // Own region: the main pass's arguments are read by this
                // same submission.
                let glow_region_base =
                    world.inline_indirect_capacity * (PLANAR_REFLECTION_SLOTS as u32 + 1);
                let packed = pack_inline_draws(
                    &self.queue,
                    active.batches,
                    &glow_inline_visible,
                    inline_draws,
                    world.inline_group_count,
                    &world.inline_indirect_buffer,
                    glow_region_base,
                    world.inline_indirect_capacity,
                    false,
                );
                let scratch = &*inline_draws;
                if packed {
                    for &(first, count) in &scratch.runs {
                        let batch = &active.batches[glow_inline_visible
                            [scratch.order[first as usize] as usize]];
                        if !bind_glow_batch(&mut glow_pass, batch, &mut current_glow_pipeline, info) { continue; }
                        if count == 1 {
                            if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                            glow_pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                        } else {
                            if capture_api_calls { info.perf_encode_calls.multi_draw_indexed_indirect = info.perf_encode_calls.multi_draw_indexed_indirect.saturating_add(1); }
                            glow_pass.multi_draw_indexed_indirect(
                                &world.inline_indirect_buffer,
                                u64::from(glow_region_base + first)
                                    * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64,
                                count,
                            );
                        }
                    }
                } else {
                    for &batch_index in &glow_inline_visible {
                        let batch = &active.batches[batch_index];
                        if !bind_glow_batch(&mut glow_pass, batch, &mut current_glow_pipeline, info) { continue; }
                        if capture_api_calls { info.perf_encode_calls.draw_indexed = info.perf_encode_calls.draw_indexed.saturating_add(1); }
                        glow_pass.draw_indexed(batch.indexed_range.clone(), 0, 0..1);
                    }
                }
            }

            // Promoted lava replaces the authored glow stages it skipped above. With its own
            // bloom it is drawn after this pass instead.
            let lava_layer = self.ninja_lava.bloom_layer();
            if fluid_sheets {
                {
                    if lava_layer.is_none() {
                        draw_ninja_lava(&mut glow_pass, &self.ninja_lava, &self.camera_bind_group, world, lighting, view_proj, true);
                    }
                    draw_ninja_lava(&mut glow_pass, &self.ninja_slime, &self.camera_bind_group, world, lighting, view_proj, true);
                }
            }
            self.dynamic_model_renderer
                .draw_authored_glow(&mut glow_pass, &self.camera_bind_group);
            // spawnlava / spawnslime emissive, last: it rebinds group 2.
            if self.ninja_lava.patches_wanted() || self.ninja_slime.patches_wanted() {
                {
                    let water = self.river_surface.as_ref();
                    if lava_layer.is_none() {
                        draw_fluid_patches(&mut glow_pass, &self.ninja_lava, &self.live_rivers, water, &self.camera_bind_group, world, true);
                    }
                    draw_fluid_patches(&mut glow_pass, &self.ninja_slime, &self.live_rivers, water, &self.camera_bind_group, world, true);
                }
            }
            // Saber cuts and their sparks. They rebind groups 0 and 1, as the corals do.
            if saber_melt {
                self.saber_melt.draw(&mut glow_pass, true);
            }
            // Authored corals' emissive maps. Last: it rebinds groups 0 and 1.
            if let Some(over_water) = reef_over_water {
                if let Some(reef) = self.world.as_ref().and_then(|w| w.reef.as_ref()) {
                    reef.draw_glow(&mut glow_pass, over_water);
                }
            }
            drop(glow_pass);
            if let Some(layer) = lava_layer {
                if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
                // The glow source's multisampled colour is free again once it is resolved.
                let (color, resolve) = match glow_target.msaa_view.as_ref() {
                    Some(msaa_view) => (msaa_view, Some(layer)),
                    None => (layer, None),
                };
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Ninja lava bloom source"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: color, depth_slice: None, resolve_target: resolve,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: if resolve.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets.depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                });
                tile_cost::scissor(&mut pass, glow_target._texture.width(), glow_target._texture.height());
                draw_ninja_lava(&mut pass, &self.ninja_lava, &self.camera_bind_group, world, lighting, view_proj, true);
                draw_fluid_patches(&mut pass, &self.ninja_lava, &self.live_rivers, self.river_surface.as_ref(), &self.camera_bind_group, world, true);
                drop(pass);
                self.ninja_lava.encode_bloom(encoder);
            }
        }
    }

    /// BSP shader complexity: real per-pixel accumulation of estimated stage cost.
    /// Unlike v1, additive transparent layers increase the final cost.
    pub(super) fn encode_shader_complexity(
        &self,
        stage: &WorldStage,
        encoder: &mut wgpu::CommandEncoder,
        scene_output: &wgpu::TextureView,
    ) {
        let &WorldStage { ref view, world, active, effective_area_mask, lighting, shadow_receiver } = stage;
        let PassView { force_sight_on, ocean_owners, .. } = *view;
        let main_view_aabb_visible = |min, max| view.aabb_visible(min, max);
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
                cost_pass.set_bind_group(2, lighting, &[]);
                cost_pass.set_bind_group(3, shadow_receiver, &[]);
                cost_pass.set_bind_group(4, &self.planar_reflection.bind_group, &[]);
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
                        || batch.ocean_pool.is_some()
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
                    draw_world_batch(&mut cost_pass, batch, 0..1);
                }
            }
            target.composite(encoder, self.targets.msaa_view.as_ref(), scene_output);
        }
    }
}
