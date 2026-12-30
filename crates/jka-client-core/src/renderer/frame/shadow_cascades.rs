//! Cascaded sun shadows: cached static layers and the live layers over them.
use super::pass_view::PassView;
use crate::grass::GrassPreparedDraw;
use crate::renderer::lighting::shadow_coverage::{add_caster, region_in_layer, union_region, LiveBspCasters, LiveLayerView};
use crate::renderer::*;

impl Renderer {
    /// `map_entities` are the movers that cast through the shadow map; the rest
    /// have capsule shadows.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_shadow_cascades(
        &mut self,
        view: &PassView,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        shadow_matrices: &[Mat4; SHADOW_CASCADES],
        dynamic_models: &[DynamicModelSurface],
        map_entities: &std::collections::HashSet<u16>,
        prepared_grass: Option<&GrassPreparedDraw>,
    ) {
        let PassView { force_sight_on, capture_api_calls, .. } = *view;
        let moving_csm = self.cascaded_shadow_mode == DynamicShadowsMode::CascadedShadowMapsEntities;
        let csm_entity_casters = !map_entities.is_empty() && self.prepare_entity_cascade_casters(shadow_matrices);
        let mut live_csm_coverage = [[0;4]; SHADOW_CASCADES];
        if !moving_csm { self.shadow_resources.ensure_sky_snapshot(&self.device); }
        if let Some(world) = &self.world {
            // BSP casters of the live layers: movers, and cutouts that animate.
            let live_bsp_caster = |batch: &WorldBatch| {
                if batch.is_inline_entity {
                    if !self.draw_inline_models { return false; }
                } else if moving_csm || !crate::renderer::lighting::lightmap_sun::moving_static_material(&batch.source, self.sun_visibility) {
                    return false;
                }
                let source = &batch.source;
                let drawn = match source.pipeline.class {
                    DrawClass::Opaque => source.alpha_cutoff == 0.0,
                    DrawClass::Mask => source.alpha_cutoff != 0.0,
                    DrawClass::Transparent => self.sun_visibility == SunVisibilityMode::Filtered
                        && crate::renderer::lighting::lightmap_sun::translucent_sun_caster(source),
                    _ => false,
                };
                drawn && !(source.force_sight_only && !force_sight_on)
                    && !hidden_bsp_model_surface(self.draw_bsp_model_surfaces, batch, &world.material_debug)
                    && !hidden_inline_batch(batch, &world.inline_models)
                    && !source.pipeline.depth_equal
                    && (source.pipeline.blend == BlendMode::Opaque || self.sun_visibility == SunVisibilityMode::Filtered)
                    && !(self.tinted_glass_enabled
                        && crate::renderer::lighting::glass_transmission::classify_glass(
                            source,
                            source.texture.and_then(|index| world.glass_texture_names.get(index)).map(String::as_str),
                            None, true).is_some())
            };
            for cascade in 0..SHADOW_CASCADES {
                let cache_generation = self.shadow_resources.static_cascades[cascade]
                    .map_or(0, |cached| cached.generation);
                let rebuild_static = !moving_csm && self.shadow_resources.rendered_generations[cascade] != cache_generation;
                self.shadow_resources.cache_debug_captures += u32::from(rebuild_static);
                let live_view = LiveLayerView {
                    map: world.remap_asset_hash,
                    matrix: shadow_matrices[cascade],
                    visibility: self.sun_visibility,
                    switches: [self.draw_inline_models, self.draw_bsp_model_surfaces, self.tinted_glass_enabled, force_sight_on, moving_csm],
                };
                let bsp_casters = match self.shadow_resources.live_bsp_casters[cascade] {
                    Some(scan) if scan.view == live_view && scan.poses == world.inline_pose_revision => scan,
                    _ => {
                        let mut scan = LiveBspCasters { view: live_view, poses: world.inline_pose_revision,
                            signature: 0, animated: false, region: [1.0, 1.0, -1.0, -1.0] };
                        for (index, batch) in world.coarse_batches.iter().enumerate() {
                            if !live_bsp_caster(batch) || !aabb_intersects_shadow_frustum(
                                batch.bounds_min, batch.bounds_max, live_view.matrix, true) { continue; }
                            let pose = world.inline_models.get(batch.inline_model_slot as usize).map_or(0, |model| model.pose_revision);
                            scan.signature = add_caster(scan.signature, index, pose);
                            scan.animated |= crate::renderer::lighting::lightmap_sun::moving_static_material(&batch.source, self.sun_visibility);
                            scan.region = union_region(scan.region, crate::renderer::lighting::entity_shadows::live_csm_box(
                                live_view.matrix, batch.bounds_min, batch.bounds_max));
                        }
                        self.shadow_resources.live_bsp_casters[cascade] = Some(scan);
                        scan
                    }
                };
                let inline_casters = bsp_casters.signature != 0;
                let inline_sky_casters = !moving_csm && self.draw_inline_models && self.sun_visibility != SunVisibilityMode::Legacy
                    && world.coarse_batches.iter().any(|b| b.is_inline_entity
                        && b.source.pipeline.class == DrawClass::Sky
                        && !matches!(b.source.tc_gen, TcGen::SkyCloud(_))
                        && !hidden_inline_batch(b, &world.inline_models));
                let model_region = if csm_entity_casters && cascade < ENTITY_SHADOW_CAMERAS {
                    crate::renderer::lighting::entity_shadows::live_csm_model_region(
                        &self.dynamic_model_renderer, shadow_matrices[cascade], dynamic_models, Some(map_entities))
                } else { [1.0, 1.0, -1.0, -1.0] };
                let models_in_cascade = region_in_layer(model_region);
                let grass_in_cascade = !moving_csm && cascade == 0 && self.grass_enabled
                    && world.grass.is_some() && prepared_grass.is_some();
                let dynamic_overlay = inline_casters || models_in_cascade || grass_in_cascade;
                live_csm_coverage[cascade] = if grass_in_cascade { [-1.0, -1.0, 1.0, 1.0] }
                    else if models_in_cascade { union_region(bsp_casters.region, model_region) }
                    else { bsp_casters.region }.map(f32::to_bits);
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
                        draw_world_batch_secondary(&mut sky_pass, batch, 0..1);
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
                        { draw_world_batch_secondary(&mut sky_pass, batch, 0..1); }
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
                            draw_world_batch_secondary(&mut pass, batch, 0..1);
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
                            draw_world_batch_secondary(&mut pass, batch, 0..1);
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
                            draw_world_batch_secondary(&mut pass, batch, 0..1);
                        }
                        _ => {}
                    }
                }
                self.shadow_resources.rendered_generations[cascade] = cache_generation;
            }

                // Models, grass and animated cutouts are drawn every frame. Movers at
                // rest are not: the layer still holds them from the last draw.
                let at_rest = (!models_in_cascade && !grass_in_cascade && !bsp_casters.animated)
                    .then_some((live_view, bsp_casters.signature));
                let kept = at_rest.is_some() && self.shadow_resources.live_layer_contents[cascade] == at_rest;
                self.shadow_resources.live_layer_contents[cascade] = at_rest;
                if !kept && crate::renderer::lighting::shadow_coverage::update_live_layer(
                    &mut self.shadow_resources.live_layers_initialized,
                    &mut self.shadow_resources.live_layers_occupied, cascade, dynamic_overlay) {
                    self.shadow_resources.cache_debug_live_passes += 1;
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
                    if inline_casters {
                        let mut mask_pipeline_active = false;
                        for batch in &world.coarse_batches {
                            if !live_bsp_caster(batch) || !aabb_intersects_shadow_frustum(
                                batch.bounds_min, batch.bounds_max, shadow_matrices[cascade], true)
                            { continue; }
                            match batch.source.pipeline.class {
                                DrawClass::Opaque if batch.source.alpha_cutoff == 0.0 => {
                                    if mask_pipeline_active {
                                        pass.set_pipeline(&self.shadow_resources.bevy_pipeline);
                                        mask_pipeline_active = false;
                                    }
                                    draw_world_batch_secondary(&mut pass, batch, 0..1);
                                }
                                DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => {
                                    if !mask_pipeline_active {
                                        pass.set_pipeline(&self.shadow_resources.bevy_mask_pipeline);
                                        mask_pipeline_active = true;
                                    }
                                    pass.set_bind_group(1, &batch.bind_group, &[]);
                                    draw_world_batch_secondary(&mut pass, batch, 0..1);
                                }
                                DrawClass::Transparent
                                    if self.sun_visibility == SunVisibilityMode::Filtered
                                        && crate::renderer::lighting::lightmap_sun::translucent_sun_caster(&batch.source) => {
                                        pass.set_pipeline(&self.shadow_resources.bevy_translucent_pipeline);
                                        mask_pipeline_active = true;
                                        pass.set_bind_group(1, &batch.bind_group, &[]);
                                        draw_world_batch_secondary(&mut pass, batch, 0..1);
                                }
                                _ => {}
                            }
                        }
                    }
                    if grass_in_cascade {
                        if let (Some(grass), Some(prepared)) =
                            (world.grass.as_ref(), prepared_grass)
                        {
                            self.grass_renderer.draw_shadow(&mut pass,
                                &self.shadow_resources.caster_bind_groups[cascade], grass,
                                prepared, true);
                        }
                    }
                    if models_in_cascade {
                        self.dynamic_model_renderer.draw_entity_shadow(&mut pass,
                            &self.entity_shadow.cameras[cascade].1, true, Some(map_entities));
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
            println!("[CSM STATIC CACHE] mode={:?} frames={} static_passes_skipped={} static_recaptures={} live_passes={} sky_copies={} sky_snapshot={}",
                self.cascaded_shadow_mode,
                self.shadow_resources.cache_debug_frames,
                self.shadow_resources.cache_debug_frames.saturating_mul(SHADOW_CASCADES as u32)
                    .saturating_sub(self.shadow_resources.cache_debug_captures),
                self.shadow_resources.cache_debug_captures,
                self.shadow_resources.cache_debug_live_passes,
                self.shadow_resources.cache_debug_sky_copies,
                self.shadow_resources.sky_snapshot.is_some());
            self.shadow_resources.cache_debug_epoch = std::time::Instant::now();
            self.shadow_resources.cache_debug_frames = 0;
            self.shadow_resources.cache_debug_captures = 0;
            self.shadow_resources.cache_debug_sky_copies = 0;
            self.shadow_resources.cache_debug_live_passes = 0;
        }
    }
}
