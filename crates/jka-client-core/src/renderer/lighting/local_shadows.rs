//! Lighting local shadows.
use crate::renderer::{
    hidden_inline_batch, scene, BlendMode, Camera, DrawClass, DynamicLightsMode,
    GpuPointLight, LocalShadowCacheEntry, LocalShadowResources, Mat4, Renderer,
    ShadowCasterUniform, Vec3, WorldGpu, GpuPass, depth_format, LOCAL_SHADOW_CACHE_SLOTS,
    LOCAL_SHADOW_HYSTERESIS, LOCAL_SHADOW_MAP_SIZE, LOCAL_SHADOW_NEAR,
    LOCAL_SHADOW_RESELECT_DISTANCE, MAX_LOCAL_SHADOW_LIGHTS,
};
use bytemuck::Zeroable;
use crate::renderer::lighting::glass_transmission::{
    RasterGlassSlot, RASTER_GLASS_PER_LIGHT,
};
use wgpu::util::DeviceExt;

/// Maximum distance for two authored/shader/EFX/flare sources to represent a
/// single physical fixture. This is a shadow-cubemap grouping rule only;
/// nothing is deleted or merged in the illumination / lightmap bake catalog.
pub(in crate::renderer) const LAMP_COMBINE_DISTANCE: f32 = 32.0;

fn compatible_lamp_origins(a: scene::DynamicLight, b: scene::DynamicLight) -> bool {
    let pa = Vec3::from_array(a.position);
    let pb = Vec3::from_array(b.position);
    if !pa.is_finite() || !pb.is_finite()
        || pa.distance_squared(pb) > LAMP_COMBINE_DISTANCE * LAMP_COMBINE_DISTANCE
    { return false; }
    let na = Vec3::from_array(a.emitter_normal).normalize_or_zero();
    let nb = Vec3::from_array(b.emitter_normal).normalize_or_zero();
    // Never join opposing wall fixtures, even if their centroids are close.
    if na.length_squared() > 0.0 && nb.length_squared() > 0.0 {
        return na.dot(nb) > 0.25;
    }
    // A point light behind a one-sided area emitter should not steal its
    // cubemap. Allow the regular 8-unit surface bias and small inaccuracies.
    if na.length_squared() > 0.0 && na.dot(pb-pa) < -12.0 { return false; }
    if nb.length_squared() > 0.0 && nb.dot(pa-pb) < -12.0 { return false; }
    true
}

/// Group immutable static source indices once at map upload. Each source
/// remains individually selectable and independently A/B-toggleable; only the
/// *shadow cubemap* has a unique physical-fixture identity. Comparing each
/// member to the entire group prevents transitive chaining across fixtures.
pub(in crate::renderer) fn static_lamp_shadow_groups(
    lights: &[scene::DynamicLight],
) -> Vec<usize> {
    use std::collections::HashMap;
    type Cell = (i32,i32,i32);
    fn cell(p: [f32;3]) -> Cell {
        let inv=1.0/LAMP_COMBINE_DISTANCE;
        ((p[0]*inv).floor() as i32, (p[1]*inv).floor() as i32,
         (p[2]*inv).floor() as i32)
    }
    let mut groups = Vec::<Vec<usize>>::new();
    let mut lookup = HashMap::<Cell,Vec<usize>>::new();
    let mut ids = Vec::with_capacity(lights.len());
    for (i, light) in lights.iter().copied().enumerate() {
        let point = cell(light.position);
        let mut compatible = None;
        if light.surface_lighting && light.position.iter().all(|v|v.is_finite()) {
            'neighbors: for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if let Some(candidates) = lookup.get(&(point.0+dx,point.1+dy,point.2+dz)) {
                            for &id in candidates {
                                if groups[id].iter().all(|&j|compatible_lamp_origins(light,lights[j])) {
                                    compatible=Some(id);
                                    break 'neighbors;
                                }
                            }
                        }
                    }
                }
            }
        }
        let group = if let Some(id) = compatible {
            groups[id].push(i); id
        } else {
            let id=groups.len(); groups.push(vec![i]); id
        };
        ids.push(group);
        // A new group's anchor is sufficient for grid lookup; a candidate
        // must agree with *all* members before it can join that group.
        if compatible.is_none() && light.surface_lighting && light.position.iter().all(|v|v.is_finite()) {
            lookup.entry(point).or_default().push(group);
        }
    }
    ids
}

fn lamp_shadow_debug_kind(light: scene::DynamicLight) -> &'static str {
    let mask=light.shader_promotion_mask;
    if mask & super::lightmap_local::FLARES != 0 { "flare" }
    else if mask & super::lightmap_local::FX != 0 { "fx" }
    else if mask & crate::materials::SHADER_LIGHT_GLOW != 0 { "glow" }
    else if mask & crate::materials::SHADER_LIGHT_EMISSIVE_COMPANION != 0 { "emissive" }
    else if mask & crate::materials::SHADER_LIGHT_ADDITIVE != 0 { "additive" }
    else if light.emitter_normal.iter().any(|v|v.abs()>1e-6) { "authored" }
    else { "point" }
}

impl Renderer {
    /// Request a CPU-only probe at the player's current location. The debug
    /// cvar itself is not archived; even mode 2 only logs on the existing
    /// 32-unit/PVS reselect boundary, never every frame.
    pub(in crate::renderer) fn request_lamp_shadow_debug(&mut self, mode: u8) {
        self.lamp_shadow_debug_pending = mode != 0;
        self.lamp_shadow_debug_post_encode_pending = false;
        if mode != 0 {
            if let Some(world) = self.world.as_mut() {
                world.local_shadows.selection_position = None;
            }
        }
    }

    fn dump_lamp_shadow_debug(&mut self, focus: Vec3, gate: &str) {
        let Some(world)=self.world.as_ref() else {
            println!("[LAMP DEBUG] No world loaded. Reload the map and retry near the flare.");
            return;
        };
        let mode=crate::renderer::lamp_shadow_debug_mode();
        if mode==0 {return;}
        let mut counts=[0usize;7];
        let mut enabled_bake=vec![false;world.dynamic_lights.len()];
        let mut has_bake_source=vec![false;world.dynamic_lights.len()];
        let enabled_mask=if self.baked_local_shadows {self.baked_local_sources} else {0};
        for (index, light) in &world.static_bake_sources {
            if light.shader_promotion_mask & super::lightmap_local::FLARES != 0 {counts[0]+=1;}
            else if light.shader_promotion_mask & super::lightmap_local::FX != 0 {counts[1]+=1;}
            else if light.shader_promotion_mask & crate::materials::SHADER_LIGHT_GLOW != 0 {counts[2]+=1;}
            else if light.shader_promotion_mask & crate::materials::SHADER_LIGHT_ADDITIVE != 0 {counts[3]+=1;}
            else if light.shader_promotion_mask & crate::materials::SHADER_LIGHT_EMISSIVE_COMPANION != 0 {counts[4]+=1;}
            else if light.emitter_normal.iter().any(|v|v.abs()>1e-6) {counts[5]+=1;}
            else {counts[6]+=1;}
            if let Some(is_baked)=has_bake_source.get_mut(*index) { *is_baked=true; }
            if let Some(enabled)=enabled_bake.get_mut(*index) {
                *enabled |= super::lightmap_local::shadow_source_enabled(light,enabled_mask);
            }
        }
        let active=&world.local_shadows.active_light_indices;
        let gpu_count=self.active_static_light_count();
        let shader_ids=self.baked_local_shader_inputs().0;
        println!("[LAMP DEBUG] gate={gate} CSM={:?} baked_shadow={} source_mask=0x{:02x} compiled_flare_surfaces={} flare_candidates={} fx={} glow={} additive={} emissive={} authored={} other={} runtime_prefix={} all_lights={} selected={} gpu_static={} gpu_shader_ids={:?} moving_casters={} lightmap_active={}",
            self.cascaded_shadow_mode, self.baked_local_shadows, self.baked_local_sources,
            world.compiled_world_flare_count, counts[0],counts[1],counts[2],counts[3],counts[4],counts[5],counts[6],
            world.runtime_light_count, world.dynamic_lights.len(),active.len(),gpu_count,shader_ids,
            self.has_active_moving_lamp_faces(),self.baked_local_lightmap_active());
        println!("[LAMP DEBUG] player render=({:.1},{:.1},{:.1}) JKA={:?}; group_radius={:.0}; cache={} slots active={:?}",
            focus.x,focus.y,focus.z,scene::jka_position(focus.to_array()),LAMP_COMBINE_DISTANCE,
            LOCAL_SHADOW_CACHE_SLOTS,active);
        let mut nearest:Vec<_>=world.dynamic_lights.iter().enumerate()
            .filter(|(i,_)| *i>=world.runtime_light_count || has_bake_source[*i])
            .map(|(i,l)|(i,Vec3::from_array(l.position).distance(focus)))
            .filter(|(_,distance)|distance.is_finite())
            .collect();
        nearest.sort_by(|a,b|a.1.total_cmp(&b.1));
        let max_rows=if mode==2 {24} else {10};
        let relevant=nearest.iter().filter(|(_,d)|*d<=768.0).count();
        println!("[LAMP DEBUG] candidates within 768 units={relevant}; nearest {} below (including disabled sources):",max_rows.min(nearest.len()));
        for (index,distance) in nearest.into_iter().take(max_rows) {
            let light=world.lamp_shadow_light(index);
            let baked=enabled_bake[index];
            let is_area=light.emitter_normal.iter().any(|v|v.abs()>1e-6);
            let promote=self.added_map_light_sources();
            let area_enabled=if light.shader_promotion_mask!=0 {
                promote & crate::materials::SHADER_LIGHT_ALL != 0
                    && light.shader_promotion_mask & promote & crate::materials::SHADER_LIGHT_ALL != 0
                    && !(promote & super::lightmap_local::AUTHORED!=0 &&
                         light.shader_promotion_mask & crate::materials::SHADER_LIGHT_AUTHORED_OVERLAP!=0)
            } else {promote & super::lightmap_local::AUTHORED!=0};
            let point_enabled=self.static_point_lighting_enabled();
            let pvs=inferred_lamp_in_player_pvs(world.visibility.as_ref(),light,focus);
            let geo_pvs=local_light_is_pvs_relevant(world,light);
            let score=local_shadow_importance(light,focus,active.contains(&index));
            let reason=if !light.surface_lighting {"surface_lighting_off"}
                else if baked && !pvs {"player_PVS_reject"}
                else if index>=world.runtime_light_count && !baked {"source_disabled_or_rejected"}
                else if is_area && !area_enabled && !baked {"area_promotion_off"}
                else if !is_area && !point_enabled && !baked {"point_lights_off"}
                else if !geo_pvs {"geometry_PVS_reject"}
                else if score<=0.0 {"score_zero_often_backface_or_out_of_range"}
                else if active.contains(&index) {"SELECTED"}
                else if active.iter().any(|&chosen|world.lamp_shadow_group_by_light[chosen]==world.lamp_shadow_group_by_light[index]) {"COMBINED_into_other_source"}
                else {"OUTSIDE_top_four"};
            let slot=world.local_shadows.cache_entries.iter().position(|entry|entry.light_index==Some(index))
                .map_or(0,|slot|slot+1);
            // Receiver strength exactly as uploaded to GPU `shape.y`.
            let power=if light.shadow_power>0.0 {light.shadow_power} else {light.intensity*light.radius.powi(2)*0.35};
            println!("[LAMP DEBUG] #{index} type={} group={} dist={distance:.0} xyz=({:.0},{:.0},{:.0}) r={:.0} power={power:.0} normal={:?} mask=0x{:x} baked={} pvs={}/{} score={score:.4} slot={} {}",
                lamp_shadow_debug_kind(light),world.lamp_shadow_group_by_light[index],light.position[0],light.position[1],light.position[2],
                light.radius,light.emitter_normal,light.shader_promotion_mask,baked,pvs,geo_pvs,slot,reason);
        }
        if counts[0]==0 {
            println!("[LAMP DEBUG] No compiled flare SHADOW CANDIDATES. If a visible red flare exists, check compiled_flare_surfaces: zero means it is probably EFX/sprite/shader, not BSP MST_FLARE; nonzero means source promotion rejected the BSP flare data.");
        }
        // The selection dump happens before the moving-caster cubemap pass;
        // sample its actual CPU encoding results exactly once after that pass.
        self.lamp_shadow_debug_post_encode_pending = true;
    }

    /// CPU-only diagnostics. No GPU readback, pipeline change, or extra draws.
    /// "moving_casters=true" means at least one selected lamp has occupied
    /// moving-shadow faces (the selection dump reports the last encoded masks).
    fn dump_lamp_shadow_caster_debug(&mut self, pass_gate: &str) {
        if !self.lamp_shadow_debug_post_encode_pending { return; }
        self.lamp_shadow_debug_post_encode_pending = false;
        let Some(world) = self.world.as_ref() else { return; };
        let shadows = &world.local_shadows;
        println!("[LAMP DEBUG] moving_pass={pass_gate} pipeline_local_shadows={} pipeline_baked_relight={} variant_pending={} cache_parked={} active={} rendered_faces={} entity_face_pairs={} moving_bsp_face_pairs={} static_rebuilds={} cpu_encode_ms={:.3} (CPU only; no GPU depth readback)",
            world.active_pipeline_variant.local_shadows,
            world.active_pipeline_variant.baked_sun_relight,
            self.world_variant_pending.is_some(), shadows.parked(),
            shadows.active_light_indices.len(), shadows.ab_last_dynamic_faces,
            shadows.ab_last_entity_face_pairs, shadows.ab_last_bsp_face_pairs,
            shadows.ab_last_static_rebuilds, shadows.ab_last_cpu_ms);
        for &index in &shadows.active_light_indices {
            let Some(slot)=shadows.cache_entries.iter().position(|entry|entry.light_index==Some(index)) else {
                println!("[LAMP DEBUG] moving_lamp #{index} MISSING_CACHE_SLOT");
                continue;
            };
            let mask=shadows.moving_face_masks[slot];
            let octants=shadows.moving_octant_masks[slot];
            println!("[LAMP DEBUG] moving_lamp #{index} type={} slot={} moving_faces=0x{:02x} face_count={} octants=0x{:02x} status={}",
                lamp_shadow_debug_kind(world.dynamic_lights[index]),slot+1,mask,mask.count_ones(),octants,
                if mask==0 { "NO_MOVING_CASTER_IN_LIGHT_FRUSTUM" } else { "MOVING_CASTER_FACE_PRESENT_CHECK_RECEIVER" });
        }
    }

    pub(in crate::renderer) fn ray_traced_local_shadows_active(&self) -> bool {
        self.world.as_ref().is_some_and(|world| {
            world.active_pipeline_variant.ray_traced_shadows
                && world.active_pipeline_variant.local_shadows
        })
    }

    pub(in crate::renderer) fn hardware_rt_requested(&self) -> bool {
        self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware
    }

    pub(in crate::renderer) fn hardware_rt_active(&self) -> bool {
        self.world
            .as_ref()
            .is_some_and(|world| world.active_pipeline_variant.ray_traced_shadows)
    }

    pub(in crate::renderer) fn update_local_shadow_selection(&mut self, camera: &Camera, player_position: Option<Vec3>) {
        // Static map lights keep their raster cache even when transient lights
        // use RT; transient lights never consume cubemap slots.
        let focus=player_position.unwrap_or(camera.position);
        let direct_local_lighting_enabled =
            self.static_point_lighting_enabled() || self.any_area_lights_enabled() || self.baked_local_shadows;
        if !direct_local_lighting_enabled || !(self.local_light_shadows_enabled || self.baked_local_shadows) {
            if self.lamp_shadow_debug_pending {
                self.lamp_shadow_debug_pending=false;
                self.dump_lamp_shadow_debug(focus,"no_shadow_mode_active");
            }
            return;
        }

        let reselect_distance=if self.baked_local_shadows {32.0} else {LOCAL_SHADOW_RESELECT_DISTANCE};
        let should_reselect = self.world.as_ref().is_some_and(|world| {
            if world.light_count == 0 {
                return false;
            }
            let shadows = &world.local_shadows;
            let cluster_changed = shadows.selection_cluster != world.last_cluster;
            let moved = shadows.selection_position.is_none_or(|position| {
                position.distance_squared(focus)
                    >= reselect_distance * reselect_distance
            });
            cluster_changed || moved
        });
        if !should_reselect {
            if self.lamp_shadow_debug_pending {
                self.lamp_shadow_debug_pending=false;
                self.dump_lamp_shadow_debug(focus,"selection_unchanged");
            }
            return;
        }

        let point = self.static_point_lighting_enabled();
        let sources = self.added_map_light_sources();
        let promoted = sources & crate::materials::SHADER_LIGHT_ALL;
        let baked = if self.baked_local_shadows { self.baked_local_sources } else { 0 };
        let selected = {
            let Some(world) = self.world.as_mut() else { return; };
            // Retain camera visibility across the 32-unit player reselections.
            // The character selector has a different source mask and its own memo.
            let mut memo = std::mem::take(&mut world.local_shadows.selection_memo);
            let selected = select_relevant_shadow_lights_memo(
                world, focus, point, sources & super::lightmap_local::AUTHORED != 0,
                promoted != 0, promoted, baked, &mut memo,
            );
            world.local_shadows.selection_memo = memo;
            selected
        };

        let old_area_lights = self.runtime_area_lights_needed();
        let mut changed = false;
        if let Some(world) = &mut self.world {
            let previous_active = world.local_shadows.active_light_indices.clone();
            let shadows = &mut world.local_shadows;
            shadows.selection_serial = shadows.selection_serial.wrapping_add(1).max(1);
            let serial = shadows.selection_serial;

            for &light_index in &selected {
                let slot = if let Some(slot) = shadows
                    .cache_entries
                    .iter()
                    .position(|entry| entry.light_index == Some(light_index))
                {
                    slot
                } else {
                    let slot = shadows
                        .cache_entries
                        .iter()
                        .position(|entry| entry.light_index.is_none())
                        .or_else(|| {
                            shadows
                                .cache_entries
                                .iter()
                                .enumerate()
                                .filter(|(_, entry)| {
                                    entry
                                        .light_index
                                        .is_none_or(|cached| !selected.contains(&cached))
                                })
                                .min_by_key(|(_, entry)| entry.last_used)
                                .map(|(slot, _)| slot)
                        })
                        .unwrap_or(0);

                    shadows.cache_entries[slot] = LocalShadowCacheEntry {
                        light_index: Some(light_index),
                        last_used: serial,
                    };
                    if !shadows.pending_slots.contains(&slot) {
                        shadows.pending_slots.push(slot);
                    }

                    let light = world.dynamic_lights[light_index];
                    let matrices =
                        local_shadow_face_matrices(Vec3::from_array(light.position), light.radius);
                    for (face, matrix) in matrices.into_iter().enumerate() {
                        let face_index = slot * 6 + face;
                        self.queue.write_buffer(
                            &shadows.caster_buffers[face_index],
                            0,
                            bytemuck::bytes_of(&ShadowCasterUniform {
                                view_proj: matrix.to_cols_array_2d(),
                                camera_pos_time: [
                                    camera.position.x,
                                    camera.position.y,
                                    camera.position.z,
                                    self.scene_time.unwrap_or_else(||self.started.elapsed().as_secs_f32()),
                                ],
                            }),
                        );
                    }
                    slot
                };
                shadows.cache_entries[slot].last_used = serial;
            }

            shadows.active_light_indices = selected.clone();
            shadows.shadowed_light_count = u32::try_from(selected.len()).unwrap_or(0);
            shadows.selection_cluster = world.last_cluster;
            shadows.selection_position = Some(focus);

            // Upload after this mutable world borrow ends so the transient,
            // explicitly-unshadowed tail is preserved as well.
            changed = previous_active != selected;
        }

        self.upload_light_buffer();
        if self.lamp_shadow_debug_pending || crate::renderer::lamp_shadow_debug_mode()==2 {
            self.lamp_shadow_debug_pending=false;
            self.dump_lamp_shadow_debug(focus,"selection_updated");
        }

        if changed {
            if let Some(world) = &self.world {
                rverbose!(
                    1,
                    "Local light shadows: {} active nearby/PVS-relevant light(s), {} cached cubemap slot(s)",
                    world.local_shadows.shadowed_light_count,
                    LOCAL_SHADOW_CACHE_SLOTS
                );
            }
        }
        self.update_lighting_settings();
        if old_area_lights != self.runtime_area_lights_needed() {
            // The active pipeline is snapped earlier in this frame. Normal
            // variant sync picks up the new flag next frame; do not replace
            // its PSOs/layout halfway through frame preparation.
            self.rebuild_frame_plan();
        }
    }

    /// Idle Studio scenes release the local-light shadow cache (~96 MiB); a
    /// drawn scene restores it. Rebinds every group that samples the cache.
    pub(in crate::renderer) fn set_local_shadow_cache_parked(&mut self, parked: bool) {
        let Some(world) = self.world.as_mut() else { return; };
        if !world.local_shadows.set_parked(&self.device, parked) {
            return;
        }
        world.lighting_bind_group = crate::renderer::world::upload::create_world_lighting_bind_group(
            &self.device, &self.lighting_layout,
            &world.light_buffer, &world._cluster_buffer,
            &self.lighting_settings_buffer, &self.pbr_settings_buffer, &world.local_shadows,
            &world._static_light_grid, &world.voxel_probe_gi, &world.legacy_dlight_surface_mask_buffer,
            &world.static_ao_atlas, &world.cached_gi,
        );
        if let Some(receivers) = self.ray_traced_shadows.as_mut().and_then(|rt| rt.model_receivers.as_mut()) {
            receivers.lights = crate::renderer::rt_models::model_lights_bind_group(
                &self.device, &receivers.lights_layout, world, &self.lighting_settings_buffer,
            );
        }
        self.rebuild_world_froxel_bind_group();
    }

    pub(in crate::renderer) fn ensure_local_shadow_cache(&mut self) {
        let direct_local_lighting_enabled =
            self.static_point_lighting_enabled() || self.any_area_lights_enabled() || self.baked_local_shadows;
        if !direct_local_lighting_enabled || !(self.local_light_shadows_enabled || self.baked_local_shadows) {
            return;
        }
        let pending_slots = self
            .world
            .as_ref()
            .map(|world| world.local_shadows.pending_slots.clone())
            .unwrap_or_default();
        if let Some(world) = &mut self.world {
            world.local_shadows.ab_last_static_rebuilds = pending_slots.len() as u32;
        }
        if pending_slots.is_empty() {
            return;
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("JKA local-light shadow cache encoder"),
            });
        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::LocalShadowStatic, false);
        if let Some(world) = &self.world {
            for &slot in &pending_slots {
                let Some(light_index) = world.local_shadows.cache_entries[slot].light_index else {
                    continue;
                };
                let light = world.dynamic_lights[light_index];
                // Pack only triangles inside the light volume, once per invalidated
                // slot. Store count in the slot header, not in global light color.
                let glass = if self.tinted_glass_enabled {
                    let pack_started = std::time::Instant::now();
                    let (glass, total) = crate::renderer::lighting::glass_transmission::pack_raster_glass_slot(
                        light.position, light.radius,
                        &world.raster_glass_static, &world.raster_glass_dynamic);
                    if total > RASTER_GLASS_PER_LIGHT {
                        rverbose!(1, "Raster tinted glass: light {} has {} candidate triangles (cap {}), tint disabled for this light",
                            light_index, total, RASTER_GLASS_PER_LIGHT);
                    }
                    rverbose!(2, "Raster tinted glass: light {}, slot {}, candidates {}, packed {}, cpu {:.3}ms",
                        light_index, slot, total, glass.header[0],
                        pack_started.elapsed().as_secs_f64() * 1000.0);
                    glass
                } else { RasterGlassSlot::default() };
                self.queue.write_buffer(&world.local_shadows.glass_buffer,
                    (slot * std::mem::size_of::<RasterGlassSlot>()) as u64,
                    bytemuck::bytes_of(&glass));
                let light_sphere = [
                    light.position[0],
                    light.position[1],
                    light.position[2],
                    light.radius,
                ];
                let face_matrices =
                    local_shadow_face_matrices(Vec3::from_array(light.position), light.radius);
                for face in 0..6 {
                    let face_index = slot * 6 + face;
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("JKA cached static local-light cubemap shadow"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &world.local_shadows.layer_views[face_index],
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_pipeline(&self.shadow_resources.pipeline);
                    pass.set_bind_group(
                        0,
                        &world.local_shadows.caster_bind_groups[face_index],
                        &[],
                    );
                    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
                    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    let mut mask_pipeline_active = false;
                    for batch in &world.coarse_batches {
                        if (self.baked_local_shadows && (batch.is_inline_entity || super::lightmap_sun::moving_static_material(&batch.source,crate::renderer::SunVisibilityMode::Filtered)))
                            || (batch.is_inline_entity && !self.draw_inline_models)
                            || hidden_inline_batch(batch, &world.inline_models) {
                            continue;
                        }
                        if self.tinted_glass_enabled
                            && crate::renderer::lighting::glass_transmission::classify_glass(
                                &batch.source,
                                batch.source.texture.and_then(|index| world.glass_texture_names.get(index)).map(String::as_str),
                                None,
                                true,
                            ).is_some()
                        { continue; }
                        if batch.source.pipeline.blend != BlendMode::Opaque
                            || !aabb_intersects_sphere(
                                batch.bounds_min,
                                batch.bounds_max,
                                [light_sphere[0], light_sphere[1], light_sphere[2]],
                                light_sphere[3],
                            )
                            || !aabb_intersects_clip_frustum(
                                batch.bounds_min,
                                batch.bounds_max,
                                face_matrices[face],
                            )
                        {
                            continue;
                        }
                        match batch.source.pipeline.class {
                            DrawClass::Opaque if batch.source.alpha_cutoff == 0.0 => {
                                if mask_pipeline_active {
                                    pass.set_pipeline(&self.shadow_resources.pipeline);
                                    mask_pipeline_active = false;
                                }
                                crate::renderer::draw_world_batch_secondary(&mut pass, batch, 0..1);
                            }
                            DrawClass::Mask if batch.source.alpha_cutoff != 0.0 => {
                                if !mask_pipeline_active {
                                    pass.set_pipeline(&self.shadow_resources.mask_pipeline);
                                    mask_pipeline_active = true;
                                }
                                pass.set_bind_group(1, &batch.bind_group, &[]);
                                crate::renderer::draw_world_batch_secondary(&mut pass, batch, 0..1);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        self.gpu_profiler.write_encoder_timestamp(&mut encoder, GpuPass::LocalShadowStatic, true);
        self.queue.submit(Some(encoder.finish()));
        if let Some(world) = &mut self.world {
            world.local_shadows.pending_slots.clear();
        }
    }
}

// Negative emitter.w carries source-map q3map point metadata; positive
// values encode one-/two-sided area emitters. Keep this identical for the
// shadow caster catalog and the runtime light upload.
#[inline]
pub(super) fn gpu_light_emitter(light: &scene::DynamicLight) -> [f32; 4] {
    [
        light.emitter_normal[0],
        light.emitter_normal[1],
        light.emitter_normal[2],
        if light.emitter_normal.iter().any(|value| value.abs() > 1e-6) {
            if light.emitter_two_sided {
                2.0
            } else {
                1.0
            }
        } else if light.falloff.shader_value() > 0.5 {
            if !light.angle_attenuation {
                -1.0
            } else if light.angle_scale != 0.0 {
                -(2.0 + light.angle_scale.abs())
            } else {
                -2.0
            }
        } else {
            0.0
        },
    ]
}

pub(in crate::renderer) fn gpu_point_lights(
    lights: &[scene::DynamicLight],
    shadow_slot_by_light: &[u32],
) -> Vec<GpuPointLight> {
    let mut gpu_lights = lights
        .iter()
        .enumerate()
        .map(|(index, light)| GpuPointLight {
            position_radius: [
                light.position[0],
                light.position[1],
                light.position[2],
                light.radius,
            ],
            color_intensity: [
                light.color[0],
                light.color[1],
                light.color[2],
                light.intensity,
            ],
            emitter: gpu_light_emitter(light),
            shape: [
                    0.0,
                    0.0,
                    (light.shader_promotion_mask & crate::materials::SHADER_LIGHT_ALL) as f32,
                    0.0,
                ],
            shadow: [
                shadow_slot_by_light.get(index).copied().unwrap_or(0) as f32,
                light.falloff.shader_value(),
                light.extra_distance,
                0.0,
            ],
        })
        .collect::<Vec<_>>();
    if gpu_lights.is_empty() {
        gpu_lights.push(GpuPointLight::zeroed());
    }
    gpu_lights
}

pub(in crate::renderer) fn local_light_is_pvs_relevant(
    world: &WorldGpu,
    light: scene::DynamicLight,
) -> bool {
    let Some(cluster) = world.last_cluster.flatten() else {
        return true;
    };

    if let Some(indices) = world.full_visible_batches_by_cluster.get(cluster) {
        if !indices.is_empty() {
            return indices.iter().any(|&batch_index| {
                let batch = &world.full_batches[batch_index];
                aabb_intersects_sphere(
                    batch.bounds_min,
                    batch.bounds_max,
                    light.position,
                    light.radius,
                )
            });
        }
    }

    world
        .coarse_visible_batches_by_cluster
        .get(cluster)
        .is_none_or(|indices| {
            indices.iter().any(|&batch_index| {
                let batch = &world.coarse_batches[batch_index];
                aabb_intersects_sphere(
                    batch.bounds_min,
                    batch.bounds_max,
                    light.position,
                    light.radius,
                )
            })
        })
}

pub(in crate::renderer) fn local_shadow_importance(
    light: scene::DynamicLight,
    camera_position: Vec3,
    already_active: bool,
) -> f32 {
    if !light.intensity.is_finite()
        || !light.radius.is_finite()
        || light.intensity <= 0.0
        || light.radius <= LOCAL_SHADOW_NEAR * 2.0
    {
        return 0.0;
    }

    if light.shadow_power > 0.0 {
        let delta = camera_position - Vec3::from_array(light.position);
        let distance_sq = delta.length_squared();
        let reach = light.radius + 128.0;
        // The window below is zero outside the lamp's influence. A large
        // outdoor PVS can admit thousands of these lamps per character.
        if distance_sq >= reach * reach { return 0.0; }
        let normal=Vec3::from_array(light.emitter_normal);
        // Best emitter cosine over the player's height (TaystJK bg_public.h
        // DEFAULT_MINS_2 -24 / DEFAULT_MAXS_2 40; renderer Y is up), not its
        // origin alone: beside a floor or wall-base fixture the origin sits
        // level with the lamp point, so a single-point cosine fell to zero
        // and dropped the shadow while the upper body was still lit.
        let emission=if normal.length_squared()>1e-6 {
            let normal=normal.normalize();
            [-24.0_f32, 0.0, 40.0].into_iter().map(|height| {
                let cosine=normal.dot((delta + Vec3::Y * height).normalize_or_zero());
                if light.emitter_two_sided {cosine.abs()} else {cosine.max(0.0)}
            }).fold(0.0_f32, f32::max)
        } else {1.0};
        let window=(1.0-distance_sq/(reach*reach)).max(0.0);
        return emission*light.shadow_power/(distance_sq+4096.0)*window*window
            * if already_active {LOCAL_SHADOW_HYSTERESIS} else {1.0};
    }

    let distance = Vec3::from_array(light.position)
        .distance(camera_position)
        .max(LOCAL_SHADOW_NEAR);
    let radius = light.radius.max(LOCAL_SHADOW_NEAR);
    let outside_distance = (distance - radius).max(0.0);
    let projected_influence = (radius / distance.max(radius * 0.25)).clamp(0.0, 4.0);
    let proximity = 1.0 / (1.0 + outside_distance / radius);
    let energy = light.intensity.max(0.0).sqrt();
    let hysteresis = if already_active {
        LOCAL_SHADOW_HYSTERESIS
    } else {
        1.0
    };
    // Eye position is not a receiver: a third-person camera behind the lamp
    // plane must not remove the light casting a shadow from the player.
    energy * projected_influence * projected_influence * proximity * hysteresis
}

pub(in crate::renderer) fn inferred_lamp_in_player_pvs(
    visibility: Option<&jka_assets::bsp::Visibility>,
    light: scene::DynamicLight,
    focus: Vec3,
) -> bool {
    let Some(vis)=visibility else {return true;};
    let Some(lamp_cluster)=vis.cluster_at(scene::jka_position(light.position)) else {return true;};
    vis.visible(vis.cluster_at(scene::jka_position(focus.to_array())), &[lamp_cluster])
}

/// Choose a single eligible shadow-map representative for every physical
/// fixture. The illumination catalogs are *not* rewritten: enabling/disabling
/// a provenance source simply changes which original lamp supplies shadow
/// position/radius/power; authored surfaces win when enabled.
fn combine_lamp_shadow_candidates(
    lights: &[scene::DynamicLight],
    group_by_light: &[usize],
    baked_indices: &[bool],
    sources: u32,
    candidates: &[(usize,f32)],
) -> Vec<usize> {
    // (representative index, representative score, priority, strongest score
    // among every enabled contributor). The latter controls fixture ranking.
    // Keyed by group: sized by the candidates, not the whole light catalog
    // (called per character per frame). The final sort is a total order.
    let mut combined: std::collections::HashMap<usize, Option<(usize, f32, u8, f32)>> =
        std::collections::HashMap::with_capacity(candidates.len());
    for &(index, score) in candidates {
        let group = group_by_light[index];
        let light = lights[index];
        let authored = sources & super::lightmap_local::AUTHORED != 0
            && baked_indices[index]
            && super::lightmap_local::source_enabled(&light, super::lightmap_local::AUTHORED);
        let flare_only = light.shader_promotion_mask == super::lightmap_local::FLARES;
        let preference = if authored { 3 } else if flare_only { 1 } else { 2 };
        let previous = combined.entry(group).or_insert(None);
        match previous {
            Some((old_index, old_score, old_pref, group_score)) => {
                *group_score = (*group_score).max(score);
                if preference > *old_pref
                    || (preference == *old_pref &&
                        (score > *old_score || (score == *old_score && index < *old_index)))
                {
                    *old_index=index; *old_score=score; *old_pref=preference;
                }
            }
            None => { *previous=Some((index,score,preference,score)); }
        }
    }
    let mut representatives: Vec<_> = combined.into_values().flatten()
        .map(|(index,_,_,group_score)|(index,group_score)).collect();
    representatives.sort_by(|(a_index, a_score), (b_index, b_score)| {
        b_score.total_cmp(a_score).then_with(|| a_index.cmp(b_index))
    });
    representatives.truncate(MAX_LOCAL_SHADOW_LIGHTS);
    representatives.into_iter().map(|(index, _)| index).collect()
}

/// Per-world eligibility is independent of the camera and the player.
/// Only the visible-batch test depends on the camera cluster. Keep one
/// result per eligible light, evaluated lazily for lamps that can contribute.
#[derive(Default)]
pub(in crate::renderer) struct LampSelectMemo {
    key: Option<(usize, u64, u32, u32, u8, usize)>,
    baked: Vec<bool>,
    eligible: Vec<usize>,
    lamp_cluster: Vec<Option<usize>>,
    camera_key: (Option<Option<usize>>, u64),
    camera_visible: Vec<Option<bool>>,
}

pub(in crate::renderer) fn select_relevant_shadow_lights_memo(
    world: &WorldGpu,
    focus: Vec3,
    include_point_lights: bool,
    include_authored_area_lights: bool,
    shader_promotion_enabled: bool,
    shader_promotion_mask: u32,
    baked_sources: u32,
    memo: &mut LampSelectMemo,
) -> Vec<usize> {
    let count = world.dynamic_lights.len();
    let flags = u8::from(include_point_lights)
        | u8::from(include_authored_area_lights) << 1
        | u8::from(shader_promotion_enabled) << 2;
    let key = (world as *const WorldGpu as usize, world.remap_asset_hash,
        baked_sources, shader_promotion_mask, flags, count);
    let camera_key = (world.last_cluster, world.local_shadows.batch_bounds_revision);
    if memo.key != Some(key) {
        let mut baked = vec![false; count];
        let visibility = world.visibility.as_ref();
        let mut eligible = Vec::new();
        let mut lamp_cluster = Vec::new();
        for (index, light) in world.dynamic_lights.iter().copied().enumerate() {
            let is_baked = world.shadow_source_active(index, baked_sources);
            baked[index] = is_baked;
            if index >= world.runtime_light_count && !is_baked { continue; }
            if !light.surface_lighting {
                continue;
            }
            let is_area = light.emitter_normal.iter().any(|value| value.abs() > 1e-6);
            if is_area {
                let enabled = if light.shader_promotion_mask != 0 {
                    shader_promotion_enabled
                        && (light.shader_promotion_mask & shader_promotion_mask) != 0
                        && !(include_authored_area_lights
                            && (light.shader_promotion_mask
                                & crate::materials::SHADER_LIGHT_AUTHORED_OVERLAP)
                                != 0)
                } else {
                    include_authored_area_lights
                };
                if !enabled && !is_baked {
                    continue;
                }
            }
            if !is_area && !include_point_lights && !is_baked {
                continue;
            }
            eligible.push(index);
            lamp_cluster.push(if is_baked {
                visibility.and_then(|vis| vis.cluster_at(scene::jka_position(light.position)))
            } else { None });
        }
        *memo = LampSelectMemo {
            key: Some(key), baked, camera_key,
            camera_visible: vec![None; eligible.len()], eligible, lamp_cluster,
        };
    } else if memo.camera_key != camera_key {
        memo.camera_key = camera_key;
        memo.camera_visible.fill(None);
    }
    // inferred_lamp_in_player_pvs, with the lamp cluster memoized and the
    // focus cluster looked up at most once per call.
    let visibility = world.visibility.as_ref();
    let mut focus_cluster: Option<Option<usize>> = None;
    let mut candidates = Vec::new();
    for (slot, &index) in memo.eligible.iter().enumerate() {
        let light = world.lamp_shadow_light(index);
        let score = local_shadow_importance(
            light,
            focus,
            world.local_shadows.active_light_indices.contains(&index),
        );
        if !(score > 0.0) { continue; }
        if memo.baked[index] {
            if let (Some(vis), Some(lamp)) = (visibility, memo.lamp_cluster[slot]) {
                let from = *focus_cluster
                    .get_or_insert_with(|| vis.cluster_at(scene::jka_position(focus.to_array())));
                if !vis.visible(from, &[lamp]) { continue; }
            }
        }
        // This exact sphere test can walk every visible BSP batch on a
        // miss. Score and player PVS are cheaper and must both pass anyway.
        if !*memo.camera_visible[slot].get_or_insert_with(|| local_light_is_pvs_relevant(world, light)) {
            continue;
        }
        candidates.push((index, score));
    }
    combine_lamp_shadow_candidates(
        &world.dynamic_lights,
        &world.lamp_shadow_group_by_light,
        &memo.baked,
        baked_sources,
        &candidates,
    )
}

/// Octants intersected by an AABB as seen from a fixed world-space lamp.
/// This is a conservative ray-direction test, not a depth or screen-space test.
/// A blocker in another octant cannot shadow this receiver. Widen around axis
/// planes to retain PCF samples that cross a sign boundary.
pub(in crate::renderer) fn moving_caster_octants(
    minimum: [f32; 3], maximum: [f32; 3], lamp: [f32; 3], radius: f32,
) -> u32 {
    let pad = (radius * 0.02).max(2.0);
    let mut result = 0u32;
    for octant in 0..8u32 {
        if (0..3).all(|axis| {
            if octant & (1u32 << axis) == 0 {
                minimum[axis] <= lamp[axis] + pad
            } else {
                maximum[axis] >= lamp[axis] - pad
            }
        }) { result |= 1u32 << octant; }
    }
    result
}

pub(in crate::renderer) fn local_shadow_face_matrices(position: Vec3, radius: f32) -> [Mat4; 6] {
    let far_plane = radius.max(LOCAL_SHADOW_NEAR + 1.0);
    let mut projection = glam::camera::rh::proj::directx::perspective(
        std::f32::consts::FRAC_PI_2,
        1.0,
        LOCAL_SHADOW_NEAR,
        far_plane,
    );
    // Cube sampling defines its face V axis independently of render-target
    // coordinates. Wgpu raster targets have Y down, unlike the GL cubemap
    // camera convention below. Flip projection Y so captured casters and
    // textureSampleCompareLevel address the same direction off the face centre.
    projection.y_axis.y = -projection.y_axis.y;
    let faces = [
        (Vec3::X, -Vec3::Y),
        (-Vec3::X, -Vec3::Y),
        (Vec3::Y, Vec3::Z),
        (-Vec3::Y, -Vec3::Z),
        (Vec3::Z, -Vec3::Y),
        (-Vec3::Z, -Vec3::Y),
    ];
    faces.map(|(direction, up)| projection * glam::camera::rh::view::look_to_mat4(position, direction, up))
}

#[cfg(test)]
#[path = "local_shadow_tests.rs"]
pub mod tests;

/// Cube-array depth cache and its per-face render views. A parked Studio
/// scene keeps a 1x1 cache (same layers/format, bindings stay valid).
fn create_local_shadow_cache(device: &wgpu::Device, size: u32)
    -> (wgpu::Texture, wgpu::TextureView, Vec<wgpu::TextureView>) {
    let layer_count = u32::try_from(LOCAL_SHADOW_CACHE_SLOTS * 12).unwrap_or(6);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA local-light shadow cubemap cache"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layer_count,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: depth_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let cube_view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("JKA local-light shadow cache cube-array view"),
        format: Some(depth_format()),
        dimension: Some(wgpu::TextureViewDimension::CubeArray),
        base_mip_level: 0,
        mip_level_count: Some(1),
        base_array_layer: 0,
        array_layer_count: Some(layer_count),
        aspect: wgpu::TextureAspect::DepthOnly,
        usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
    });
    let layer_views = (0..layer_count)
        .map(|layer| texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("JKA local-light cached shadow face"),
            format: Some(depth_format()),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: 0,
            mip_level_count: Some(1),
            base_array_layer: layer,
            array_layer_count: Some(1),
            aspect: wgpu::TextureAspect::DepthOnly,
            usage: Some(wgpu::TextureUsages::RENDER_ATTACHMENT),
        }))
        .collect();
    (texture, cube_view, layer_views)
}

impl LocalShadowResources {
    pub(in crate::renderer) fn moving_faces_for_light(&self, index: usize) -> u32 {
        self.cache_entries.iter().position(|entry| entry.light_index == Some(index))
            .map_or(0, |slot| self.moving_face_masks[slot])
    }

    pub(in crate::renderer) fn parked(&self) -> bool {
        self._texture.width() < LOCAL_SHADOW_MAP_SIZE
    }

    /// Swap between the full and a 1x1 cache. Returns true when the views
    /// changed (the caller rebinds them). Every cached face is forgotten, so
    /// the next drawn frame reselects lights and re-renders their faces.
    pub(in crate::renderer) fn set_parked(&mut self, device: &wgpu::Device, parked: bool) -> bool {
        if self.parked() == parked {
            return false;
        }
        let (texture, cube_view, layer_views) =
            create_local_shadow_cache(device, if parked { 1 } else { LOCAL_SHADOW_MAP_SIZE });
        self._texture = texture;
        self.cube_view = cube_view;
        self.layer_views = layer_views;
        self.cache_entries.fill(LocalShadowCacheEntry::default());
        self.active_light_indices.clear();
        self.pending_slots.clear();
        self.shadowed_light_count = 0;
        self.selection_cluster = None;
        self.selection_position = None;
        self.moving_face_masks.fill(0);
        self.moving_octant_masks.fill(0);
        self.moving_cameras = None;
        true
    }
}

pub(in crate::renderer) fn create_local_shadow_resources(
    device: &wgpu::Device,
    caster_layout: &wgpu::BindGroupLayout,
) -> LocalShadowResources {
    let (texture, cube_view, layer_views) = create_local_shadow_cache(device, LOCAL_SHADOW_MAP_SIZE);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA local-light shadow comparison sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });

    let identity = ShadowCasterUniform {
        view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        camera_pos_time: [0.0; 4],
    };
    let mut caster_buffers = Vec::with_capacity(LOCAL_SHADOW_CACHE_SLOTS * 6);
    let mut caster_bind_groups = Vec::with_capacity(LOCAL_SHADOW_CACHE_SLOTS * 6);
    for _ in 0..LOCAL_SHADOW_CACHE_SLOTS * 12 {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA local-light cached shadow caster uniform"),
            contents: bytemuck::bytes_of(&identity),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        caster_bind_groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA local-light cached shadow caster bind group"),
            layout: caster_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        }));
        caster_buffers.push(buffer);
    }

    LocalShadowResources {
        moving_face_masks: vec![0; LOCAL_SHADOW_CACHE_SLOTS],
        moving_octant_masks: vec![0; LOCAL_SHADOW_CACHE_SLOTS],
        ab_last_cpu_ms: 0.0,
        ab_last_dynamic_faces: 0,
        ab_last_entity_face_pairs: 0,
        ab_last_bsp_face_pairs: 0,
        ab_last_static_rebuilds: 0,
        moving_cameras: None,
        _texture: texture,
        cube_view,
        sampler,
        layer_views,
        caster_buffers,
        caster_bind_groups,
        cache_entries: vec![LocalShadowCacheEntry::default(); LOCAL_SHADOW_CACHE_SLOTS],
        active_light_indices: Vec::new(),
        pending_slots: Vec::new(),
        shadowed_light_count: 0,
        selection_cluster: None,
        selection_position: None,
        selection_memo: LampSelectMemo::default(),
        batch_bounds_revision: 0,
        selection_serial: 0,
        glass_buffer: device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA raster RGB glass caster slots"),
            size: ((LOCAL_SHADOW_CACHE_SLOTS + crate::renderer::lighting::glass_transmission::RASTER_SUN_GLASS_SLOTS)
                * std::mem::size_of::<RasterGlassSlot>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
    }
}

pub(in crate::renderer) fn aabb_intersects_sphere(
    minimum: [f32; 3],
    maximum: [f32; 3],
    center: [f32; 3],
    radius: f32,
) -> bool {
    let mut squared_distance = 0.0_f32;
    for axis in 0..3 {
        let value = center[axis];
        let nearest = value.clamp(minimum[axis], maximum[axis]);
        let delta = value - nearest;
        squared_distance += delta * delta;
    }
    squared_distance <= radius * radius
}

/// True when every point of the box is more than one unit on the negative
/// side of `plane` (nÂ·p + d < 0), i.e. fully discarded by a clip plane.
pub(in crate::renderer) fn aabb_behind_plane(
    minimum: [f32; 3],
    maximum: [f32; 3],
    plane: [f32; 4],
) -> bool {
    // The box corner furthest along the plane normal.
    let farthest: f32 = (0..3)
        .map(|axis| {
            plane[axis]
                * if plane[axis] >= 0.0 {
                    maximum[axis]
                } else {
                    minimum[axis]
                }
        })
        .sum();
    farthest + plane[3] < -1.0
}

/// The six homogeneous clip half-spaces for one view-projection matrix.
///
/// Reusing these planes for BSP AABBs avoids transforming eight corners with a
/// Mat4 for every culling candidate. This uses wgpu's z=[0,w] clip convention.
/// The main view always uses it. Boxes on a clip edge count as visible, so it
/// never rejects one that `aabb_intersects_clip_frustum` keeps.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct ClipFrustum {
    planes: [[f32; 4]; 6],
    /// r_frameAB 32: use the eight-corner test on this matrix instead.
    corner_test: Option<Mat4>,
}

impl ClipFrustum {
    pub(in crate::renderer) fn for_main_view(matrix: Mat4, corner_test: bool) -> Self {
        Self { corner_test: corner_test.then_some(matrix), ..Self::from_view_proj(matrix) }
    }

    pub(in crate::renderer) fn from_view_proj(matrix: Mat4) -> Self {
        // Mat4::to_cols_array_2d is column-major; derive its clip-space rows.
        let columns = matrix.to_cols_array_2d();
        let rows: [[f32; 4]; 4] = std::array::from_fn(|row| {
            std::array::from_fn(|col| columns[col][row])
        });
        let combine = |a: usize, b: usize, subtract: bool| -> [f32; 4] {
            std::array::from_fn(|col| {
                if subtract { rows[a][col] - rows[b][col] }
                else { rows[a][col] + rows[b][col] }
            })
        };
        Self {
            planes: [
                combine(3, 0, false), // x >= -w
                combine(3, 0, true),  // x <=  w
                combine(3, 1, false), // y >= -w
                combine(3, 1, true),  // y <=  w
                rows[2],             // z >=  0
                combine(3, 2, true),  // z <=  w
            ],
            corner_test: None,
        }
    }

    #[inline]
    pub(in crate::renderer) fn intersects_aabb(
        &self,
        minimum: [f32; 3],
        maximum: [f32; 3],
    ) -> bool {
        if let Some(matrix) = self.corner_test {
            return aabb_intersects_clip_frustum(minimum, maximum, matrix);
        }
        for plane in &self.planes {
            // The extremal corner maximizes this plane's signed distance.
            // If even that corner lies behind the plane, all eight are outside.
            let x = if plane[0] >= 0.0 { maximum[0] } else { minimum[0] };
            let y = if plane[1] >= 0.0 { maximum[1] } else { minimum[1] };
            let z = if plane[2] >= 0.0 { maximum[2] } else { minimum[2] };
            let distance = plane[0] * x + plane[1] * y + plane[2] * z + plane[3];
            // Preserve borderline geometry. A strict edge cull with differently
            // associated floating-point operations can otherwise hide a face.
            let tolerance = f32::EPSILON * 16.0 * (
                (plane[0] * x).abs() + (plane[1] * y).abs()
                + (plane[2] * z).abs() + plane[3].abs()
            );
            if distance < -tolerance {
                return false;
            }
        }
        true
    }
}

#[inline]
fn aabb_corners(minimum: [f32; 3], maximum: [f32; 3]) -> [Vec3; 8] {
    [
        Vec3::new(minimum[0], minimum[1], minimum[2]),
        Vec3::new(maximum[0], minimum[1], minimum[2]),
        Vec3::new(minimum[0], maximum[1], minimum[2]),
        Vec3::new(maximum[0], maximum[1], minimum[2]),
        Vec3::new(minimum[0], minimum[1], maximum[2]),
        Vec3::new(maximum[0], minimum[1], maximum[2]),
        Vec3::new(minimum[0], maximum[1], maximum[2]),
        Vec3::new(maximum[0], maximum[1], maximum[2]),
    ]
}

pub(in crate::renderer) fn aabb_intersects_clip_frustum(
    minimum: [f32; 3],
    maximum: [f32; 3],
    view_proj: Mat4,
) -> bool {
    let corners = aabb_corners(minimum, maximum);
    let clip = corners.map(|corner| view_proj * corner.extend(1.0));

    let outside_left = clip.iter().all(|point| point.x < -point.w);
    let outside_right = clip.iter().all(|point| point.x > point.w);
    let outside_bottom = clip.iter().all(|point| point.y < -point.w);
    let outside_top = clip.iter().all(|point| point.y > point.w);
    // glam's *_rh projection helpers use wgpu/D3D depth convention: z in [0, w].
    let outside_near = clip.iter().all(|point| point.z < 0.0);
    let outside_far = clip.iter().all(|point| point.z > point.w);

    !(outside_left || outside_right || outside_bottom || outside_top || outside_near || outside_far)
}

/// Pixel-space bounding rectangle of a world AABB, as `(x, y, width, height)`.
///
/// `None` means "cannot be bounded, use the whole target": any corner at or
/// behind the near plane makes the perspective divide meaningless, and a box
/// straddling the eye projects to the entire screen anyway. Callers use this to
/// restrict full-screen work to the part of the framebuffer an object can
/// affect, so an unbounded answer has to be the conservative one.
pub(in crate::renderer) fn aabb_screen_rect(
    minimum: [f32; 3],
    maximum: [f32; 3],
    view_proj: Mat4,
    width: u32,
    height: u32,
) -> Option<(f32, f32, f32, f32)> {
    let corners = aabb_corners(minimum, maximum);
    let (width, height) = (width as f32, height as f32);
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for corner in corners {
        let clip = view_proj * corner.extend(1.0);
        if clip.w <= 1.0e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        // wgpu NDC has +y up; the framebuffer has +y down.
        let x = (ndc.x * 0.5 + 0.5) * width;
        let y = (0.5 - ndc.y * 0.5) * height;
        lo[0] = lo[0].min(x);
        lo[1] = lo[1].min(y);
        hi[0] = hi[0].max(x);
        hi[1] = hi[1].max(y);
    }
    (lo[0].is_finite() && lo[1].is_finite()).then_some((lo[0], lo[1], hi[0], hi[1]))
}

/// Culls a caster against a directional cascade. Only the sides of the box are
/// tested against the sun-facing depth range: anything between the sun and the
/// cascade can still shadow it (the caster pipelines run with unclipped depth),
/// so rejecting on the sunward plane deleted roofs whenever the view frustum's
/// light-space extent happened to end below them. Only the plane beyond the
/// cascade, away from the sun, may cull. `reverse_z` selects which clip-z end
/// that is (Bevy cascades are reverse-Z, the legacy ones are not).
pub(in crate::renderer) fn aabb_intersects_shadow_frustum(
    minimum: [f32; 3],
    maximum: [f32; 3],
    view_proj: Mat4,
    reverse_z: bool,
) -> bool {
    let corners = aabb_corners(minimum, maximum);
    let clip = corners.map(|corner| view_proj * corner.extend(1.0));

    let outside_left = clip.iter().all(|point| point.x < -point.w);
    let outside_right = clip.iter().all(|point| point.x > point.w);
    let outside_bottom = clip.iter().all(|point| point.y < -point.w);
    let outside_top = clip.iter().all(|point| point.y > point.w);
    let beyond_cascade = if reverse_z {
        clip.iter().all(|point| point.z < 0.0)
    } else {
        clip.iter().all(|point| point.z > point.w)
    };

    !(outside_left || outside_right || outside_bottom || outside_top || beyond_cascade)
}

impl Renderer {
    /// Derived from the actual per-lamp results, not a scan of the map.
    /// Keep this aggregate bit as a cheap uniform bypass for all receivers.
    pub(in crate::renderer) fn has_active_moving_lamp_faces(&self) -> bool {
        self.baked_local_shadows && self.world.as_ref().is_some_and(|w| {
            w.local_shadows.active_light_indices.iter().any(|&index| {
                w.local_shadows.moving_faces_for_light(index) != 0
            })
        })
    }
    pub(in crate::renderer) fn encode_baked_local_moving_shadows(&mut self, encoder: &mut wgpu::CommandEncoder, models: &[crate::renderer::DynamicModelSurface], entities: Option<&std::collections::HashSet<u16>>) {
        // Feature / selected-lamp gates only. A map-wide "has caster" scan
        // disagrees with the actual filtered entity list and lamp frustums.
        if !self.baked_local_shadows || self.world.as_ref().is_none_or(|w|
            w.local_shadows.active_light_indices.is_empty()) {
            if let Some(world) = &mut self.world {
                world.local_shadows.ab_last_dynamic_faces = 0;
                world.local_shadows.ab_last_entity_face_pairs = 0;
                world.local_shadows.ab_last_bsp_face_pairs = 0;
                world.local_shadows.ab_last_cpu_ms = 0.0;
            }
            self.dump_lamp_shadow_caster_debug("no_enabled_moving_lamps");
            return;
        }
        let cpu_started = std::time::Instant::now();
        self.gpu_profiler.write_encoder_timestamp(encoder, GpuPass::LocalShadowMoving, false);
        let unclipped=self.entity_shadow_unclipped_depth();
        self.dynamic_model_renderer.ensure_entity_shadow_pipelines(&mut self.pipeline_jobs,&self.device,false,unclipped);
        let mut bounds = std::collections::HashMap::<u16,(Vec3,Vec3)>::new();
        for model in models.iter().filter(|m| m.raster_visible && entities.is_none_or(|e| e.contains(&m.entity_num)) && matches!(m.alpha_mode,
            crate::renderer::DynamicModelAlphaMode::Opaque | crate::renderer::DynamicModelAlphaMode::Mask)) {
            let (min,max) = if let Some(skin) = model.ghoul2_gpu.as_ref() {
                self.dynamic_model_renderer.shadow_skin_sphere(skin).map_or(
                    (Vec3::splat(-1e20),Vec3::splat(1e20)),
                    |(p,r)| (p-Vec3::splat(r),p+Vec3::splat(r)))
            } else {
                model.vertices.iter().fold((Vec3::splat(f32::INFINITY),Vec3::splat(f32::NEG_INFINITY)),
                    |(min,max),v| { let p=Vec3::from_array(v.position);(min.min(p),max.max(p)) })
            };
            let entry = bounds.entry(model.entity_num).or_insert((min,max));
            entry.0 = entry.0.min(min); entry.1 = entry.1.max(max);
        }
        for prop in self.dynamic_model_renderer.static_prop_frame.iter().flat_map(|props| props.visible_surfaces())
            .filter(|prop| entities.is_none_or(|e| e.contains(&prop.surface.entity_num))) {
            let (min,max) = (Vec3::from_array(prop.bounds.0),Vec3::from_array(prop.bounds.1));
            let entry = bounds.entry(prop.surface.entity_num).or_insert((min,max));
            entry.0 = entry.0.min(min); entry.1 = entry.1.max(max);
        }
        let Some(world)=self.world.as_mut() else {return;};
        let mut masks_changed=false;
        let mut rendered_faces=0u32;
        let mut entity_face_pairs=0u32;
        let mut bsp_face_pairs=0u32;
        let moving_batches: Vec<_> = world.coarse_batches.iter().filter(|batch|
            (batch.is_inline_entity && self.draw_inline_models || super::lightmap_sun::moving_static_material(&batch.source,crate::renderer::SunVisibilityMode::Filtered))
                && !hidden_inline_batch(batch,&world.inline_models)
                && (batch.source.pipeline.class==DrawClass::Opaque || batch.source.alpha_cutoff!=0.0)).collect();
        let cameras=world.local_shadows.moving_cameras.get_or_insert_with(||
            crate::renderer::lighting::entity_shadows::EntityShadowState::with_count(&self.device,&self.camera_layout,LOCAL_SHADOW_CACHE_SLOTS*6,
                &self.weather.rain.gpu.wind_noise_view,&self.weather.rain.gpu.wind_noise_sampler));
        for &light_index in &world.local_shadows.active_light_indices {
            let Some(slot)=world.local_shadows.cache_entries.iter().position(|e|e.light_index==Some(light_index)) else {continue;};
            let light=world.dynamic_lights[light_index];
            let previous_mask=world.local_shadows.moving_face_masks[slot];
            let previous_octants=world.local_shadows.moving_octant_masks[slot];
            let caster_prefilter = true;
            // C variant: evaluate each model / mover's lamp sphere intersection
            // once instead of six times. No temporal caching or reduced Hz.
            let near_entities = caster_prefilter.then(|| bounds.iter().filter(|(_, (min, max))|
                min.is_finite() && aabb_intersects_sphere(min.to_array(), max.to_array(), light.position, light.radius)
            ).map(|(&id, &(min,max))| (id,min,max)).collect::<Vec<_>>());
            let near_batches = caster_prefilter.then(|| moving_batches.iter().copied().filter(|batch|
                aabb_intersects_sphere(batch.bounds_min,batch.bounds_max,light.position,light.radius)
            ).collect::<Vec<_>>());
            // No candidates in this lamp's envelope and no stale occupied
            // faces to clear: no matrices, six frustum walks or GPU passes.
            // Keep old occupied faces on the normal clearing path (including
            // slot reuse) so entity fixture sampling never sees stale depth.
            if previous_mask == 0 && near_entities.as_ref().is_some_and(Vec::is_empty)
                && near_batches.as_ref().is_some_and(Vec::is_empty) {
                masks_changed |= previous_octants != 0;
                world.local_shadows.moving_octant_masks[slot] = 0;
                continue;
            }
            let matrices=local_shadow_face_matrices(Vec3::from_array(light.position),light.radius);
            let mut octants=0u32;
            {
                if let Some(ref entities) = near_entities {
                    for &(_,min,max) in entities {octants |= moving_caster_octants(min.to_array(),max.to_array(),light.position,light.radius);}
                } else {
                    for (_, (min,max)) in &bounds {
                        if min.is_finite() && aabb_intersects_sphere(min.to_array(),max.to_array(),light.position,light.radius) {
                            octants |= moving_caster_octants(min.to_array(),max.to_array(),light.position,light.radius);
                        }
                    }
                }
                if let Some(ref batches) = near_batches {
                    for batch in batches {octants |= moving_caster_octants(batch.bounds_min,batch.bounds_max,light.position,light.radius);}
                } else {
                    for batch in &moving_batches {
                        if aabb_intersects_sphere(batch.bounds_min,batch.bounds_max,light.position,light.radius) {
                            octants |= moving_caster_octants(batch.bounds_min,batch.bounds_max,light.position,light.radius);
                        }
                    }
                }
            }
            // If every octant is occupied, the receiver mask cannot reject
            // anything: encode zero to retain the legacy fast sampling path.
            if octants == 0xff { octants = 0; }
            let mut face_mask=0;
            for (face,matrix) in matrices.into_iter().enumerate() {
                let entities: std::collections::HashSet<_> = if let Some(ref near) = near_entities {
                    near.iter().filter_map(|&(id,min,max)|
                        aabb_intersects_clip_frustum(min.to_array(),max.to_array(),matrix).then_some(id)).collect()
                } else {
                    bounds.iter().filter_map(|(&id,(min,max))|
                        (min.is_finite() && aabb_intersects_sphere(min.to_array(),max.to_array(),light.position,light.radius)
                            && aabb_intersects_clip_frustum(min.to_array(),max.to_array(),matrix)).then_some(id)).collect()
                };
                let batches: Vec<_> = if let Some(ref near) = near_batches {
                    near.iter().copied().filter(|batch|
                        aabb_intersects_clip_frustum(batch.bounds_min,batch.bounds_max,matrix)).collect()
                } else {
                    moving_batches.iter().copied().filter(|batch|
                        aabb_intersects_sphere(batch.bounds_min,batch.bounds_max,light.position,light.radius)
                            && aabb_intersects_clip_frustum(batch.bounds_min,batch.bounds_max,matrix)).collect()
                };
                let has_casters = !entities.is_empty() || !batches.is_empty();
                if has_casters { face_mask |= 1 << face; }
                // Empty faces need clearing only when a previous caster leaves.
                if !has_casters && previous_mask & (1 << face) == 0 {continue;}
                rendered_faces += 1;
                entity_face_pairs += entities.len() as u32;
                bsp_face_pairs += batches.len() as u32;
                let face_index=slot*6+face;
                cameras.write_camera(&self.queue,face_index,matrix);
                self.queue.write_buffer(&world.local_shadows.caster_buffers[face_index+LOCAL_SHADOW_CACHE_SLOTS*6],0,
                    bytemuck::bytes_of(&ShadowCasterUniform { view_proj:matrix.to_cols_array_2d(),camera_pos_time:[0.0;4] }));
                let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label:Some("baked local light moving casters"),color_attachments:&[],
                    depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {
                        view:&world.local_shadows.layer_views[face_index+LOCAL_SHADOW_CACHE_SLOTS*6],
                        depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Clear(1.0),store:wgpu::StoreOp::Store}),stencil_ops:None,
                    }),timestamp_writes:None,occlusion_query_set:None,multiview_mask:None,
                });
                if !batches.is_empty() {
                    pass.set_pipeline(&self.shadow_resources.pipeline);
                    pass.set_bind_group(0,&world.local_shadows.caster_bind_groups[face_index+LOCAL_SHADOW_CACHE_SLOTS*6],&[]);
                    pass.set_vertex_buffer(0,world.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1,world.legacy_dlight_surface_id_buffer.slice(..));
                    pass.set_index_buffer(world.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
                    for batch in batches {
                        if batch.source.pipeline.class==DrawClass::Opaque && batch.source.alpha_cutoff==0.0 {
                            pass.set_pipeline(&self.shadow_resources.pipeline);
                        } else if batch.source.alpha_cutoff!=0.0 {
                            pass.set_pipeline(&self.shadow_resources.mask_pipeline);pass.set_bind_group(1,&batch.bind_group,&[]);
                        } else {continue;}
                        crate::renderer::draw_world_batch_secondary(&mut pass,batch,0..1);
                    }
                }
                if !entities.is_empty() { self.dynamic_model_renderer.draw_local_entity_shadow(&mut pass,&cameras.cameras[face_index].1,&entities); }
            }
            masks_changed |= previous_mask != face_mask || previous_octants != octants;
            world.local_shadows.moving_face_masks[slot]=face_mask;
            world.local_shadows.moving_octant_masks[slot]=octants;
        }
        world.local_shadows.ab_last_dynamic_faces = rendered_faces;
        world.local_shadows.ab_last_entity_face_pairs = entity_face_pairs;
        world.local_shadows.ab_last_bsp_face_pairs = bsp_face_pairs;
        if masks_changed {
            // The same frame must see the new face/octant masks AND compact
            // receiver IDs, including a transition from/to zero casters.
            self.upload_light_buffer();
            self.update_lighting_settings();
        }
        self.gpu_profiler.write_encoder_timestamp(encoder, GpuPass::LocalShadowMoving, true);
        // Times only the CPU encoding, not GPU execution. GPU timestamps are
        // exported separately as local_shadow_moving in perfcapture.
        let elapsed_ms = cpu_started.elapsed().as_secs_f64() * 1000.0;
        if let Some(world) = &mut self.world {
            world.local_shadows.ab_last_cpu_ms = elapsed_ms;
        }
        self.dump_lamp_shadow_caster_debug("encoded");
    }
}

#[cfg(test)]
mod clip_frustum_fast_tests {
    use super::*;

    #[test]
    fn cached_planes_agree_with_corners_for_clear_inside_and_outside_boxes() {
        let eye = Vec3::new(67.0, 12.0, -39.0);
        let view = Mat4::look_at_rh(eye, Vec3::new(67.0, 12.0, -40.0), Vec3::Y);
        let proj = Mat4::perspective_rh(1.1, 1.6, 0.1, 500.0);
        let vp = proj * view;
        let planes = ClipFrustum::from_view_proj(vp);
        for x in -32..32 {
            for y in -16..16 {
                for z in -24..24 {
                    let min = [67.0 + x as f32 * 7.0, 12.0 + y as f32 * 7.0, -40.0 + z as f32 * 7.0];
                    let max = [min[0] + 2.0, min[1] + 2.0, min[2] + 2.0];
                    let original = aabb_intersects_clip_frustum(min, max, vp);
                    let optimized = planes.intersects_aabb(min, max);
                    // Near an exact clip boundary, the optimized version can
                    // conservatively include a surface, but never exclude one.
                    assert!(!original || optimized, "culled visible AABB: {min:?}");
                }
            }
        }
    }

    #[test]
    fn behind_camera_is_rejected() {
        let vp = Mat4::perspective_rh(1.0, 1.0, 0.1, 1000.0);
        let frustum = ClipFrustum::from_view_proj(vp);
        assert!(frustum.intersects_aabb([-1.0, -1.0, -5.0], [1.0, 1.0, -3.0]));
        assert!(!frustum.intersects_aabb([-1.0, -1.0, 3.0], [1.0, 1.0, 5.0]));
    }
}
