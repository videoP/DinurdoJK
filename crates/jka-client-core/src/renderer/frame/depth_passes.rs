//! Depth before the colour passes: the linear-depth prepass, Hi-Z and the GPU
//! culling that reads it.
use super::pass_view::PassView;
use super::plan::FramePlan;
use crate::renderer::lighting::surfel_gi::live::RcLamp;
use crate::renderer::*;
use crate::scene::DirectionalSun;

/// Live GI input. It is traced inside the prepass, between world and models.
pub(super) struct RcPrepass<'a> {
    pub scene_ready: bool,
    pub shaded: bool,
    pub mode: u8,
    pub live_strength: f32,
    pub lamps: &'a [RcLamp],
    pub celestial: Option<DirectionalSun>,
    pub night: bool,
    pub relight_key: Option<u64>,
    pub shared_slot: bool,
    pub entity_probes: bool,
    pub camera_pos_time: [f32; 4],
}

impl Renderer {
    /// Returns the live GI output and the lighting group that samples it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_depth_prepass(
        &mut self,
        view: &PassView,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        plan: &FramePlan,
        radial_only_depth: bool,
        sky_normals_active: bool,
        rc: &RcPrepass,
    ) -> (Option<wgpu::Buffer>, Option<wgpu::BindGroup>) {
        let PassView { camera, area_mask, view_proj, force_sight_on, ocean_owners, capture_api_calls, .. } = *view;
        let main_view_aabb_visible = |min, max| view.aabb_visible(min, max);
        let mut rc_output = None;
        let mut rc_forward_group = None;
        self.gpu_profiler
            .write_encoder_timestamp(encoder, GpuPass::Depth, false);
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
                // Same mover visibility as the color pass. A mover missing from
                // the snapshot (START_OFF func_usable, broken func_breakable)
                // would leave its invisible depth here, and global fog would
                // fog the wall behind it by that nearer distance.
                if (batch.is_inline_entity && !self.draw_inline_models)
                    || hidden_inline_batch(batch, &world.inline_models) {
                    continue;
                }
                // The shared depth-only vertex shader does not run
                // `deformVertexes`. Never render a phantom static occluder
                // for a surface that moves away; one that only ripples
                // around its authored place keeps its rest shape here.
                if batch.source.deforms.translates() {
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
                        draw_world_batch(&mut pass, batch, 0..1);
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
                        draw_world_batch(&mut pass, batch, 0..1);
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
            if rc.scene_ready {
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
                    let rc_sky = if self.sun_override { rc.relight_key.and_then(|key| {
                        let map = if rc.shared_slot { self.relight_sky.environment() }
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
                    self.gpu_profiler.write_encoder_timestamp(encoder, GpuPass::RcTrace, false);
                    let profiler = &mut self.gpu_profiler;
                    let mut rc_timer = |encoder: &mut wgpu::CommandEncoder, stage: u8, end: bool| {
                        let pass = [
                            GpuPass::RcSplitCache, GpuPass::RcSplitRays, GpuPass::RcSplitResolve,
                            GpuPass::RcSplitSecondary, GpuPass::SurfelGather, GpuPass::SurfelDenoise,
                            GpuPass::SurfelResolve, GpuPass::SurfelPlacement,
                        ][usize::from(stage)];
                        profiler.write_encoder_timestamp(encoder, pass, end);
                    };
                    let rc_sky_scale = rc.live_strength * if self.sun_override { self.sky_world_lighting_strength * 0.5 } else { 1.0 };
                    let rc_celestial = rc.celestial.map(|mut sun| { sun.intensity *= rc.live_strength; sun });
                    rc_output = preview.record(&self.device, &self.queue, encoder,
                        Some((&self.targets.ao_depth_view, &normals.view)), view_proj.inverse().to_cols_array_2d(),
                        scene, rt, None, rc.mode, rc.camera_pos_time,
                        rc_celestial, rc.night, &self.transient_lights, rc.lamps,
                        // r_dynamicGI strength: brightness only scales the transient GI lights.
                        self.dynamic_light_brightness * if rc.shaded { crate::renderer::dynamic_gi_strength() } else { 1.0 }, rc_sky, rc_sky_scale, rc.entity_probes, None, None, &mut rc_timer);
                    if rc.shaded && rc_output.is_some() {
                        if let Some(world) = self.world.as_ref() {
                            rc_forward_group = preview.forward_group(&self.device, &self.lighting_layout, world, &self.lighting_settings_buffer, &self.pbr_settings_buffer);
                        }
                    }
                    self.gpu_profiler.write_encoder_timestamp(encoder, GpuPass::RcTrace, true);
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
            .write_encoder_timestamp(encoder, GpuPass::Depth, true);
        (rc_output, rc_forward_group)
    }

    /// Early depth from last frame's visible batches, then the depth pyramid.
    pub(super) fn encode_hiz(
        &mut self,
        view: &PassView,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        plan: &FramePlan,
    ) {
        let PassView { camera, area_mask, force_sight_on, ocean_owners, capture_api_calls, .. } = *view;
        let main_view_aabb_visible = |min, max| view.aabb_visible(min, max);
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
                        .write_encoder_timestamp(encoder, GpuPass::Depth, false);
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
                        .write_encoder_timestamp(encoder, GpuPass::Depth, true);
                }
            }
        }

        if plan.use_hiz && hiz_world_active {
            self.gpu_profiler
                .write_encoder_timestamp(encoder, GpuPass::HiZ, false);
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
                .write_encoder_timestamp(encoder, GpuPass::HiZ, true);
        }
    }

    pub(super) fn encode_gpu_world_culling(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        capture_api_calls: bool,
    ) {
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
                        encoder,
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
                        encoder,
                        GpuPass::Cull,
                        true,
                    );
                }
            }
            if debug_culling {
                self.cull_diagnostics_readback
                    .encode_copy(encoder, &world.cull_debug_count_buffer);
            }
        }
    }
}
