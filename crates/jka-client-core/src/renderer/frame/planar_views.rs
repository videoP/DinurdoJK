//! Planar reflections: slot uniforms and the reflected world views.
use super::pass_view::PassView;
use crate::renderer::competitive_probe as probe;
use crate::renderer::reflections::planar::{
    append_planar_mask_triangles, planar_mask_scissor, refresh_lake_reflection_pvs,
};
use crate::renderer::world::types::PlanarReflectionView;
use crate::renderer::*;

type PlanarViews = [Option<PlanarReflectionView>; PLANAR_REFLECTION_SLOTS];

impl Renderer {
    /// `r_planardebug`: print the chosen reflectors whenever they change.
    pub(super) fn log_planar_selection(&mut self, planar_views: &PlanarViews) {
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
    }

    /// Slot planes for the receivers, and the camera of each reflected view.
    pub(super) fn upload_planar_uniforms(
        &self,
        view: &PassView,
        planar_views: &PlanarViews,
        shader_time: f32,
        foliage_wind: [f32; 4],
    ) {
        let [render_width, render_height] = view.size;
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
            let world_features = self.world.as_ref()
                .map_or([0; 4], |world| world.active_pipeline_variant.world_features());
            for (slot, view) in planar_views.iter().enumerate() {
                let Some(view) = view else { continue };
                let reflected_camera = CameraUniform {
                    view_proj: view.view_proj.to_cols_array_2d(),
                    camera_pos_time: [
                        view.camera_position.x,
                        view.camera_position.y,
                        view.camera_position.z,
                        shader_time,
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
                    foliage_wind: foliage_wind,
                    world_features,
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
    }

    /// Render up to four distinct visible planar views at half resolution.
    /// Coplanar surfaces share one texture-array layer. Each reflection pass
    /// still receives the recursion-disabled bind group, so mirrors do not
    /// recursively explode when several reflective planes face each other.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_planar_views(
        &mut self,
        view: &PassView,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        planar_views: &PlanarViews,
        sky_box_allowed: bool,
        render_ocean: bool,
        legacy_ocean: bool,
    ) {
        let PassView {
            area_mask, view_proj, force_sight_on, ocean_owners, probe_mask, skip_legacy_world_effects,
            capture_api_calls, ..
        } = *view;
        let lake_capture = matches!(self.ocean_settings.backend, 3 | 4);
        if lake_capture && self.pvs_mode != PvsMode::Off {
            // At most one lake view: the selection gives the lake a single slot.
            if let (Some(world), Some(lake)) = (
                self.world.as_mut(),
                planar_views.iter().flatten().find(|view| view.kind == PlanarReflectorKind::Ocean),
            ) {
                refresh_lake_reflection_pvs(world, lake.plane);
            }
        }
        if let Some(world) = self.world.as_ref() {
            let active_pipeline_variant = &world.pipeline_variants[&world.active_pipeline_variant];
            let planar_binding_test =
                self.planar_reflection_debug_mode == PlanarReflectionDebugMode::BindingTest;
            // Same conditions as the main pass's CPU compaction: single-surface,
            // single-state opaque/masked batches in a compact group share one
            // representative bind group, so they can be drawn as one multi-draw.
            // Lakes too: `reflection_visible` filters every member, so replaced
            // water stages never enter a group.
            let use_reflection_compaction = !planar_binding_test
                && (!render_ocean || lake_capture)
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
                .filter(|_| sky_box_allowed && !planar_binding_test && lake_capture)
                .and_then(|_| {
                    let active = active_batch_selection(world, self.pvs_mode);
                    active.indices.iter().map(|&index| &active.batches[index]).find(|batch| {
                        batch.source.pipeline.class == DrawClass::Sky && batch.source.pipeline.sky_outer
                            && batch.source.pipeline.blend == BlendMode::Opaque
                    })
                });
            let mut reflection_packed = 0_u32;
            // The slots share one depth target. The water reads its own capture's (seen from below), so that comes last.
            let is_water = |slot: &usize| planar_views[*slot].is_some_and(|view| view.kind == PlanarReflectorKind::Ocean);
            let slots = 0..planar_views.len();
            for slot in slots.clone().filter(|slot| !is_water(slot)).chain(slots.filter(is_water)) {
                let reflection_view = &planar_views[slot];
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
                let lake_view = reflection_view.kind == PlanarReflectorKind::Ocean && lake_capture;
                let lake_pvs = world.lake_reflection_pvs.as_ref()
                    .filter(|pvs| lake_view && self.pvs_mode != PvsMode::Off
                        && pvs.plane == reflection_view.plane);
                let full_lake_indices = lake_pvs.map(|pvs| &pvs.full_batches).or_else(|| cluster
                    .filter(|_| lake_view)
                    .and_then(|cluster| world.full_visible_batches_by_cluster.get(cluster)));
                let (reflection_batches, indices) = if let Some(indices) = full_lake_indices {
                    (&world.full_batches, indices.as_slice())
                } else {
                    let indices = cluster
                        .and_then(|cluster| world.coarse_visible_batches_by_cluster.get(cluster))
                        .unwrap_or(&world.coarse_all_batches);
                    (&world.coarse_batches, indices.as_slice())
                };
                let reflection_area_mask =
                    if self.pvs_mode == PvsMode::Off
                        || (reflection_view.cluster.is_none() && lake_pvs.is_none())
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
                // Nor is there a sky to reflect from under the water.
                let submerged = lake_view && reflection_view.plane[1] < 0.0;
                let lake_sky = submerged || reflection_view.kind == PlanarReflectorKind::Ocean
                    && lake_capture && self.fast_sky == 0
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
                let separate_fog_pass = |batch: &WorldBatch| {
                    batch.source.pipeline.class != DrawClass::Sky
                        // Promoted water fogs itself in its own surface pass.
                        && !(legacy_ocean && batch.ocean_pool.is_some())
                        && batch.source.legacy_fog_pass
                        && self.weather.fog.legacy_uses_separate_pass(
                            batch.source.fog_is_global,
                            batch.source.blend_local_fog_in_stage,
                            batch.source.global_fog_post_eligible,
                            batch.source.legacy_additive_only,
                        )
                        && (batch.source.fog[3] > 0.001
                            || self.weather.fog.legacy_drawfog_value() == 1)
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
                        // A group draws its material stage only.
                        && !batch.source.fog_only
                        && !separate_fog_pass(batch)
                        && !same_surface_neighbour)
                        .then_some(group)
                };
                // Test each batch once; packing and drawing walk the survivors.
                let mut visible = std::mem::take(&mut self.reflection_visible_scratch);
                visible.clear();
                visible.extend(indices.iter().enumerate().filter_map(|(position, &batch_index)| {
                    let batch = &reflection_batches[batch_index];
                    reflection_visible(batch).then(|| {
                        let group = if use_reflection_compaction {
                            compact_group_of(position, batch).map_or(u32::MAX, |group| group as u32)
                        } else {
                            u32::MAX
                        };
                        (position as u32, group)
                    })
                }));
                self.reflection_compact_groups.clear();
                if use_reflection_compaction {
                    self.reflection_compact_groups
                        .resize(world.compact_groups.len(), (0, 0));
                    // Two passes keep each group's members contiguous: count,
                    // assign packed offsets, then fill.
                    let mut members = 0_u32;
                    for &(_, group) in visible.iter().filter(|entry| entry.1 != u32::MAX) {
                        self.reflection_compact_groups[group as usize].1 += 1;
                        members += 1;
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
                        for &(position, group) in visible.iter().filter(|entry| entry.1 != u32::MAX) {
                            let batch = &reflection_batches[indices[position as usize]];
                            let entry = &mut self.reflection_compact_groups[group as usize];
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
                                && lake_capture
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
                    &world.lighting_bind_group,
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
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_vertex_buffer = info.perf_encode_calls.set_vertex_buffer.saturating_add(1); }
                pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                if capture_api_calls { info.perf_encode_calls.set_index_buffer = info.perf_encode_calls.set_index_buffer.saturating_add(1); }
                pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                if let (Some(sky), Some(faces)) = (
                    planar_sky_box_batch.filter(|_| reflection_view.kind == PlanarReflectorKind::Ocean && !submerged),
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
                    for &(reflection_pos, compact_group) in &visible {
                        let reflection_pos = reflection_pos as usize;
                        let batch_index = indices[reflection_pos];
                        let batch = &reflection_batches[batch_index];
                        if inline_grouping
                            && batch.is_inline_entity
                            && batch.inline_group != u32::MAX
                        {
                            inline_visible.push(batch_index);
                            continue;
                        }
                        if compact_group != u32::MAX && !self.reflection_compact_groups.is_empty() {
                            let group = compact_group as usize;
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
                        if !batch.source.fog_only {
                            if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                            draw_world_batch_secondary(&mut pass, batch, 0..1);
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
                        let needs_fog_pass = !next_is_same_surface && separate_fog_pass(batch);
                        if needs_fog_pass {
                            if let Some(fog_pipeline) = reflection_fog_pipelines
                                .get(&(batch.source.pipeline, surface_writes_depth))
                            {
                                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                                pass.set_pipeline(fog_pipeline);
                                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                if capture_api_calls { info.perf_encode_calls.world_helper_draw_indexed = info.perf_encode_calls.world_helper_draw_indexed.saturating_add(1); }
                                draw_world_batch_secondary(&mut pass, batch, 0..1);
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
                self.reflection_visible_scratch = visible;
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
                if self.world_flares_mode != 0 && !skip_legacy_world_effects
                    && probe_mask & probe::WORLD_FLARES == 0 {
                    let flare_format = crate::renderer::reflections::planar::PLANAR_COLOR_FORMAT;
                    self.world_flares_planar[slot].draw_planar(
                        &mut self.pipeline_jobs,
                        slot as u32,
                        &self.device,
                        &self.queue,
                        encoder,
                        &self.planar_reflection.color_views[slot],
                        &self.planar_reflection.depth_view,
                        flare_format,
                        reflection_view,
                        lake_pvs.map(|pvs| pvs.clusters.as_slice()),
                        self.planar_reflection._width,
                        self.planar_reflection._height,
                        world.visibility.as_ref(),
                        self.pvs_mode != PvsMode::Off,
                        self.weather.fog.legacy_drawfog_value(),
                    );
                }
            }
        }
    }
}
