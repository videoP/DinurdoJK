//! Lighting settings.
use crate::renderer::{
    project_blob_shadow_mark, DynamicLightsMode, DynamicModelSurface, EntityAmbientLightingMode,
    Ghoul2BatchMode, PbrSettings, Renderer, Vec3, PBR_PROFILE_MATERIALS,
    PBR_PROFILE_PARALLAX_OCCLUSION,
};

impl Renderer {
    pub(in crate::renderer) fn set_gpu_timings(&mut self, enabled: bool) {
        self.gpu_profiler.set_enabled(enabled);
        rverbose!(
            1,
            "GPU timestamps: {}",
            if enabled {
                if self.gpu_profiler.available() {
                    "enabled"
                } else {
                    "unavailable on this adapter"
                }
            } else {
                "disabled"
            }
        );
    }

    pub(in crate::renderer) fn set_ghoul2_batch_draws(&mut self, mode: Ghoul2BatchMode) {
        self.dynamic_model_renderer.set_ghoul2_batch_draws(mode);
    }

    pub(in crate::renderer) fn set_dynamic_light_falloff(&mut self, mode: u32) {
        let mode = mode.min(1);
        if self.dynamic_light_falloff == mode {
            return;
        }
        self.dynamic_light_falloff = mode;
        self.update_lighting_settings();
    }

    pub(in crate::renderer) fn set_dynamic_light_debug(&mut self, enabled: bool) {
        if self.dynamic_light_debug == enabled {
            return;
        }
        self.dynamic_light_debug = enabled;
        // The baseline BSP path has no local-light bindings. Debug always uses
        // the advanced receiver shader so the view can be toggled without a
        // map reload or pipeline mutation.
        self.rebuild_frame_plan();
        self.update_lighting_settings();
        self.history_valid = false;
    }

    pub(in crate::renderer) fn set_rt_samples(&mut self, samples: u32) {
        let samples = if matches!(samples, 1 | 2 | 4) {
            samples
        } else {
            1
        };
        if self.rt_samples == samples {
            return;
        }
        self.rt_samples = samples;
        if self.hardware_rt_requested() {
            self.update_lighting_settings();
            self.history_valid = false;
        }
    }



    pub(in crate::renderer) fn set_rt_trace_rate(&mut self, rate: u32) {
        let rate = if matches!(rate, 1 | 2 | 4) { rate } else { 1 };
        if self.rt_trace_rate == rate {
            return;
        }
        self.rt_trace_rate = rate;
        self.history_valid = false;
        self.rebuild_frame_plan();
    }

    pub(in crate::renderer) fn set_dynamic_lighting(&mut self, mode: DynamicLightsMode) {
        self.dynamic_lights_mode = mode;
        // Direct RT lighting shares Forward+ light selection and radiometry;
        // only transient visibility changes. Static map lights retain raster
        // shadows. Legacy/Vertex stay separate.
        self.clustered_lighting_enabled = matches!(
            mode,
            DynamicLightsMode::PerPixelForwardPlus | DynamicLightsMode::RayTracedHardware
        );
        if let Some(world) = &mut self.world {
            world.local_shadows.selection_position = None;
        }
        self.upload_light_buffer();
        self.rebuild_frame_plan();
        self.update_lighting_settings();
        self.activate_world_pipeline_variant();
        rverbose!(1, "Dynamic lighting requested={mode:?}; world shaders {}; enable r_verbose 1 to see activation", if self.world_variant_pending.is_some() { "compiling" } else { "active" });
        if mode == DynamicLightsMode::RayTracedHardware {
            self.log_rt_dynamic_lighting_status();
        }
    }

    /// Report the *installed* lighting state, not just the requested cvar.  A
    /// background world-variant compile can leave the previous raster shader
    /// active for several frames after switching to RayTracedHardware.
    pub(in crate::renderer) fn log_rt_dynamic_lighting_status(&self) {
        if self.dynamic_lights_mode != DynamicLightsMode::RayTracedHardware {
            return;
        }
        if self.world_variant_pending.is_some() {
            rverbose!(
                1,
                "Hardware RT Lighting: pending shader activation (previous compatible world variant remains active)"
            );
        } else if self.hardware_rt_active() && self.ray_traced_shadows.is_some() {
            rverbose!(
                1,
                "Hardware RT Lighting: ACTIVE; static_raster={} transient_rt={} total={} brightness={:.2} vertex_light={} (sun shadow mode independent)",
                self.active_static_light_count(),
                self.active_transient_light_count(),
                self.active_light_count(),
                self.dynamic_light_brightness,
                self.classic_vertex_light,
            );
        } else if !self.ray_tracing_supported {
            rverbose!(1, "Hardware RT Lighting: unavailable - GPU/backend lacks hardware ray-query support; using Forward+");
        } else if self.ray_traced_shadows.is_none() {
            rverbose!(1, "Hardware RT Lighting: unavailable - no RT acceleration structures for this map; using Forward+");
        } else {
            rverbose!(1, "Hardware RT Lighting: not active - renderer is using a non-RT shader variant");
        }
    }

    pub(in crate::renderer) fn classic_world_render_flags(&self) -> u32 {
        u32::from(self.classic_fullbright)
            | (u32::from(self.classic_vertex_light) << 1)
            | (u32::from(self.classic_lightmap_only) << 2)
    }

    pub(in crate::renderer) fn set_classic_world_lighting(
        &mut self,
        fullbright: bool,
        vertex_light: bool,
        lightmap_only: bool,
    ) {
        let vertex_light_changed = self.classic_vertex_light != vertex_light;
        self.classic_fullbright = fullbright;
        self.classic_vertex_light = vertex_light;
        self.classic_lightmap_only = lightmap_only;
        if vertex_light_changed {
            // OpenJK clears RE_AddLightToScene dlights while r_vertexLight is on.
            // Keep that classic interaction for runtime/transient lights without
            // conflating it with the separate Dynamic Lights > Vertex mode.
            self.upload_light_buffer();
            self.update_lighting_settings();
        }
    }

    pub(in crate::renderer) fn set_map_light_simulation(&mut self, enabled: bool) {
        if self.map_light_simulation_enabled == enabled {
            return;
        }
        self.map_light_simulation_enabled = enabled;
        if let Some(world) = &mut self.world {
            world.local_shadows.selection_position = None;
        }
        self.upload_light_buffer();
        self.rebuild_frame_plan();
        self.update_lighting_settings();
        self.activate_world_pipeline_variant();
        rverbose!(
            1,
            ".map light simulation: {}{}",
            if enabled { "enabled" } else { "disabled" },
            if self.world.as_ref().is_some_and(|world| !world.source_map) {
                " (current world is a compiled BSP; setting is dormant)"
            } else {
                ""
            }
        );
    }

    /// One authoritative mask; neither shadow sources nor legacy masters may
    /// activate illumination. Skip expensive GPU/PSO work for unchanged state.
    pub(in crate::renderer) fn set_added_map_light_sources(&mut self, sources: u32, strengths: [u8; 4], estimate: u8) {
        let sources = sources & crate::materials::ADDED_MAP_LIGHT_ALL;
        let strengths = strengths.map(|v| v.min(crate::ui::MAP_LIGHT_GAINS.len() as u8 - 1));
        let estimate = estimate.min(super::glow_estimate::MODE_LIGHTMAP_FIT);
        let mask_changed = self.added_map_light_sources_mask != sources;
        if !mask_changed && self.added_map_light_strengths == strengths && self.glow_light_estimate == estimate { return; }
        self.added_map_light_sources_mask = sources;
        self.added_map_light_strengths = strengths;
        // Mode 3 starts its per-map fit job from poll_glow_fit.
        self.glow_light_estimate = estimate;
        if let Some(world) = &mut self.world {
            world.local_shadows.selection_position = None;
        }
        self.upload_light_buffer();
        // A nonzero-to-nonzero gain change does not alter shader features.
        if mask_changed {
            self.rebuild_frame_plan();
            self.update_lighting_settings();
            self.activate_world_pipeline_variant();
        }
        self.history_valid = false;
    }

    pub(in crate::renderer) fn set_model_brightness(&mut self, brightness: f32) {
        self.dynamic_model_renderer
            .set_model_brightness(&self.queue, brightness);
    }

    /// Feeds the entity depth prepass the sun direction used by the projected
    /// cloud shadow, so models give post a smooth sun-facing value instead of a
    /// per-triangle depth-derived one. Off (w = 0) unless clouds and cloud
    /// shadows are both on; the GPU write is skipped while nothing changed.
    /// Blue Water cloud shadows sampled by the world and model shaders
    /// (forward_cloud_shadows.slang) instead of the screen-space scene-light
    /// pass, which needs the depth/mask prepass. Settings-derived only, so the
    /// world variant changes only when these settings do.
    pub(in crate::renderer) fn forward_cloud_shadows_active(&self) -> bool {
        self.clouds_enabled && self.cloud_shadows_enabled
            && !self.hardware_rt_requested()
    }

    /// Bind the Blue Water cloud shadow map to the world receiver (group 3)
    /// and the model lighting group, or the fallback when forward cloud
    /// shadows are off. Rebinds only when the map identity changes.
    pub(in crate::renderer) fn sync_tidewater_receiver_binding(&mut self) {
        let source = self.ocean.as_ref().filter(|_| self.ocean_enabled).and_then(crate::ocean::OceanGpu::tidewater_lighting);
        crate::renderer::world::draw::replace_sea_fades(
            source.is_some() && self.ocean_settings.tidewater.depth_darkening > 0.0);
        self.dynamic_model_renderer.install_tidewater_lighting(&self.device, &mut self.pipeline_jobs,
            self.ocean.as_ref().filter(|_| self.ocean_enabled).and_then(crate::ocean::OceanGpu::tidewater_lighting));
        if self.shadow_resources.tidewater_receiver.sync(source) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
    }

    pub(in crate::renderer) fn sync_forward_cloud_binding(&mut self) {
        let source = self.blue_water_sky.as_ref()
            .filter(|_| self.forward_cloud_shadows_active())
            .map(|sky| sky.clouds.shadow());
        let forward = &self.shadow_resources.forward_cloud;
        let (view, sampler) = source.map_or(
            (&forward.fallback_view, &forward.fallback_sampler), |s| (&s.view, &s.sampler));
        let changed = (&forward.view != view || &forward.sampler != sampler)
            .then(|| (view.clone(), sampler.clone()));
        let disable = source.is_none() && forward.active;
        if let Some((view, sampler)) = changed {
            self.shadow_resources.forward_cloud.view = view;
            self.shadow_resources.forward_cloud.sampler = sampler;
            self.rebuild_weather_surface_receiver_bind_group();
        }
        if disable {
            self.queue.write_buffer(&self.shadow_resources.forward_cloud.uniform,
                crate::renderer::lighting::shadow_resources::FORWARD_CLOUD_SOURCE_SIZE, &[0u8; 16]);
            self.shadow_resources.forward_cloud.active = false;
        }
        let forward = &self.shadow_resources.forward_cloud;
        self.dynamic_model_renderer.install_cloud_shadows(&self.device,
            &forward.view, &forward.sampler, &forward.uniform);
    }

    /// r_waterCaustics for the beds of stock water, lakes and rivers. Tidewater's receivers have it in their own
    /// caustics, Hybrid has Blue Water's.
    pub(in crate::renderer) fn shared_bed_caustics(&self) -> f32 {
        if self.ocean_enabled && matches!(self.ocean_settings.backend, 2 | 4) { 0.0 } else { self.ocean_settings.caustics }
    }

    /// The map water's light compiled into the world shaders (water_caustics.slang):
    /// r_waterReflectedLight or r_waterCaustics on, the Slang route without
    /// hardware RT (the RT receivers use the stub), and a map with water.
    /// Settings- and map-derived only; sunset is a uniform gate, not a variant.
    pub(in crate::renderer) fn water_caustics_active(&self) -> bool {
        (self.ocean_settings.reflected_light > 0.0 || self.shared_bed_caustics() > 0.0)
            && !self.hardware_rt_requested() && self.shadow_resources.water_caustics.has_field()
    }

    /// Per frame: shares the binding with the models and writes the uniform from
    /// the relit celestial light (sun or moon), or the map's authored sun with
    /// Relighting off. Without a sun the water has the light above it (water_caustics.rs).
    pub(in crate::renderer) fn sync_water_caustics(&mut self) {
        let world_active = self.world.as_ref().is_some_and(|w| w.active_pipeline_variant.water_caustics);
        let wanted = world_active || self.water_caustics_active();
        if wanted {
            // Tidewater's own caustic maps while it runs, else the generator's.
            let tidewater = self.ocean.as_ref().filter(|_| self.ocean_enabled)
                .and_then(crate::ocean::OceanGpu::tidewater_lighting)
                .map(|lighting| (lighting.caustics_fine.clone(), lighting.caustics_broad.clone(), lighting.generation()));
            let tidewater = tidewater.as_ref().map(|(fine, broad, generation)| (fine, broad, *generation));
            if self.shadow_resources.water_caustics.select_source(&self.device, tidewater, self.ocean_settings.caustics_noise) {
                self.rebuild_weather_surface_receiver_bind_group();
            }
        }
        let sunless = !self.sun_override && self.world.as_ref().is_none_or(|w| w.sun.is_none());
        let light = (wanted && !sunless)
            .then(|| self.relit_celestial())
            .filter(|light| light.intensity > 0.0)
            .map(|light| {
                let scale = light.intensity / 255.0;
                (light.direction, light.color.map(|c| c.max(0.0) * scale))
            });
        let (strength, reach) = (self.ocean_settings.reflected_light, self.ocean_settings.reflected_light_reach);
        let bed = self.shared_bed_caustics();
        self.shadow_resources.water_caustics.write(&self.queue, light, sunless, strength, reach, bed);
        let binding = &self.shadow_resources.water_caustics;
        self.dynamic_model_renderer.install_water_caustics(&self.device, binding);
    }

    pub(in crate::renderer) fn sync_entity_cloud_shadow_sun(&mut self) {
        // Forward cloud shadows shade models in their own shader; the facing
        // code is only for the screen-space scene-light pass.
        let sun = if self.clouds_enabled && self.cloud_shadows_enabled
            && !self.forward_cloud_shadows_active() {
            let toward_sun = -Vec3::from_array(self.active_sun().direction);
            toward_sun
                .try_normalize()
                .map_or([0.0; 4], |d| [d.x, d.y, d.z, 1.0])
        } else {
            [0.0; 4]
        };
        self.dynamic_model_renderer
            .set_cloud_shadow_sun(&self.queue, sun);
    }

    pub(in crate::renderer) fn set_dynamic_light_brightness(&mut self, brightness: f32) {
        let brightness = if brightness.is_finite() {
            brightness.max(0.0)
        } else {
            1.0
        };
        if (self.dynamic_light_brightness - brightness).abs() < f32::EPSILON {
            return;
        }
        self.dynamic_light_brightness = brightness;
        self.upload_light_buffer();
    }

    pub(in crate::renderer) fn set_entity_ambient_lighting(
        &mut self,
        mode: EntityAmbientLightingMode,
    ) {
        self.irradiance_volume_enabled =
            matches!(mode, EntityAmbientLightingMode::BevyIrradianceVolume);
        self.dynamic_model_renderer
            .set_entity_ambient_lighting(&self.queue, mode);
        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
    }

    pub(in crate::renderer) fn set_tinted_glass(&mut self, enabled: bool) {
        let enabled = enabled && crate::renderer::lighting::rt_diagnostics::config().receiver.glass;
        if self.tinted_glass_enabled != enabled {
            self.tinted_glass_enabled = enabled;
            // Opaque-classified lightfilter panes must be removed/reinstated
            // in the raster depth cubemap on either toggle.
            if let Some(world) = self.world.as_mut() {
                for slot in 0..world.local_shadows.cache_entries.len() {
                    if world.local_shadows.cache_entries[slot].light_index.is_some()
                        && !world.local_shadows.pending_slots.contains(&slot)
                    {
                        world.local_shadows.pending_slots.push(slot);
                    }
                }
            }
            self.update_lighting_settings();
            // Local RT light queries are traced every frame, so no
            // visibility-history flush is needed for this RGB signal.
        }
    }

    pub(in crate::renderer) fn set_tinted_glass_debug(&mut self, mode: u32) {
        self.tinted_glass_debug = mode.min(2);
        self.update_lighting_settings();
    }

    pub(in crate::renderer) fn set_local_light_shadows(&mut self, enabled: bool) {
        self.local_light_shadows_enabled = enabled;
        self.rebuild_frame_plan();
        self.update_lighting_settings();
        self.activate_world_pipeline_variant();
    }

    pub(in crate::renderer) fn write_material_enhancement_settings(&self) {
        let settings = PbrSettings {
            values: [
                u32::from(self.pbr_enabled && PBR_PROFILE_MATERIALS),
                (self.micro_shadows * 1000.0).round() as u32,
                40,
                self.world.as_ref().map_or(0, |world| world.pbr_baked_color_flags),
            ],
            deluxe: [
                // x: read compiled deluxemaps (else lightgrid direction);
                // y: Sunny's effective deluxe_specular_scale.
                f32::from(self.pbr_enabled && self.deluxe_mapping_enabled),
                self.effective_deluxe_specular(),
                f32::from(self.detail_texture_fade),
                self.detail_texture_fade_distance,
            ],
        };
        self.queue
            .write_buffer(&self.pbr_settings_buffer, 0, bytemuck::bytes_of(&settings));
    }

    /// `r_microShadows`: strength on PBR world surfaces and models. A uniform only, no pipeline change.
    pub(in crate::renderer) fn set_micro_shadows(&mut self, strength: f32) {
        self.micro_shadows = strength.clamp(0.0, 1.0);
        self.write_material_enhancement_settings();
        self.dynamic_model_renderer.set_micro_shadows(&self.queue, self.micro_shadows);
    }

    pub(in crate::renderer) fn set_pom_enabled(&mut self, enabled: bool) {
        if self.pom_enabled == enabled {
            return;
        }
        self.pom_enabled = enabled;
        self.write_material_enhancement_settings();
        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
        rverbose!(1, "POM: {}", if enabled { "ON" } else { "OFF" });
    }

    pub(in crate::renderer) fn set_pbr_settings(
        &mut self,
        enabled: bool,
        cubemaps: bool,
        deluxe_mapping: bool,
        deluxe_specular: f32,
    ) {
        self.pbr_enabled = enabled;
        self.pbr_cubemaps = cubemaps;
        self.update_lighting_settings();
        self.deluxe_mapping_enabled = deluxe_mapping;
        self.deluxe_specular = deluxe_specular.clamp(0.0, 1.0);
        self.write_material_enhancement_settings();
        self.update_grass_environment();
        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
        rverbose!(
            1,
            "PBR profile: {} (companions={} POM={} deluxe={} deluxe_spec={:.2})",
            if enabled { "ON" } else { "OFF" },
            u8::from(enabled && PBR_PROFILE_MATERIALS),
            u8::from(enabled && self.pom_enabled && PBR_PROFILE_PARALLAX_OCCLUSION),
            u8::from(enabled && deluxe_mapping),
            self.deluxe_specular,
        );
    }

    /// OpenJK marks blob shadows onto the *rendered* surfaces (CG_ImpactMark ->
    /// R_MarkFragments): the shadow polygon is clipped against every nearby facing
    /// markable triangle, so it follows slopes, steps and floor detail that sits
    /// off the collision floor, and skips nomarks/noimpact/fog shaders. Compiled
    /// model triangles are admitted for blobs. This is the same clipper saber marks use; only the
    /// quad set-up and the dynamic-mesh output are blob specific. One small
    /// query per blob, batched into one mesh. Costs nothing without blobs.
    pub(in crate::renderer) fn build_blob_shadow_marks(
        &mut self,
        dynamic_models: &[DynamicModelSurface],
        capsule_frame: Option<&super::capsule_shadows::CapsuleFrame>,
    ) {
        let mut vertices = std::mem::take(&mut self.dynamic_model_renderer.blob_mesh_vertices);
        let mut indices = std::mem::take(&mut self.dynamic_model_renderer.blob_mesh_indices);
        vertices.clear();
        indices.clear();
        let mut marker_vertices = std::mem::take(&mut self.dynamic_model_renderer.ground_marker_mesh_vertices);
        let mut marker_indices = std::mem::take(&mut self.dynamic_model_renderer.ground_marker_mesh_indices);
        marker_vertices.clear();
        marker_indices.clear();
        let surfaces = self
            .world
            .as_ref()
            .and_then(|world| world.mark_surfaces.clone());
        if let Some(surfaces) = surfaces {
            for surface in dynamic_models {
                let Some(sprites) = surface
                    .fx_gpu_sprites
                    .as_ref()
                    .filter(|sprites| sprites.blob_shadow)
                else {
                    continue;
                };
                let (batch_vertices, batch_indices) = if sprites.ground_marker {
                    (&mut marker_vertices, &mut marker_indices)
                } else {
                    (&mut vertices, &mut indices)
                };
                for request in sprites.instances.iter() {
                    let center = Vec3::new(request.origin[0], request.origin[1], request.origin[2]);
                    let left = Vec3::new(request.left[0], request.left[1], request.left[2]);
                    let up = Vec3::new(request.up[0], request.up[1], request.up[2]);
                    let mut shade = request.origin[3];
                    if !sprites.ground_marker && request.up[3] <= 0.5 {
                        if self.thermal_vision != 0 { continue; }
                        if let Some(world) = self.world.as_mut() {
                            shade *= self.capsule_shadows.contact_scale(capsule_frame, world, request.left[3] as u16, center, left, up);
                        }
                    }
                    project_blob_shadow_mark(
                        &surfaces,
                        &mut self.blob_mark_buffer,
                        center, left, up,
                        request.color,
                        shade,
                        request.up[3] > 0.5,
                        batch_vertices,
                        batch_indices,
                    );
                }
            }
        }
        self.dynamic_model_renderer.blob_mesh_vertices = vertices;
        self.dynamic_model_renderer.blob_mesh_indices = indices;
        self.dynamic_model_renderer.ground_marker_mesh_vertices = marker_vertices;
        self.dynamic_model_renderer.ground_marker_mesh_indices = marker_indices;
    }
}
