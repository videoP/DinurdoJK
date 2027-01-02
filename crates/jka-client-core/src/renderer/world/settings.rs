//! World settings.
use super::fallback::LoadProgress;
use crate::renderer::{
    auto_detail_fallback_index, create_wireframe_pipeline,
    create_world_pipeline_variant_from_plan, create_world_wireframe_pipeline, pipeline_hash,
    required_auto_detail_indices, try_load_texture_asset_from_search_path, ui, upload_texture,
    wireframe_cull_slot, AssetSearchPath, CullDebugMode, CullMode, DrawClass, DynamicLightsMode, FootprintMode,
    GrassPreparedDraw, HashMap, Instant, JumpShadeState, Path, PipelineJobKey,
    PlanarReflectionDebugMode, PreparedSurfaceSpriteEffects, PvsMode, Renderer,
    WorldPipelineCompilePlan, WorldPipelineReuseCatalog, WorldPipelineVariant,
    WorldShaderVariantKey, AUTO_DETAIL_TEXTURE_FILES, PBR_PROFILE_COMPANION_SAMPLER_TRILINEAR,
    PBR_PROFILE_MATERIALS, PBR_PROFILE_PARALLAX_OCCLUSION, PBR_PROFILE_POM_ADAPTIVE_STEPS,
    PBR_PROFILE_POM_MIP_AWARE, PBR_PROFILE_SHARED_MATERIAL_EVAL, PBR_PROFILE_SHARED_TANGENT_FRAME,
    PBR_PROFILE_VERTEX_LIGHTGRID,
};

impl Renderer {
    /// Rewrites only the indexed static-world vertex prefix on a debug toggle.
    /// The original CPU vertex data (and its alpha values) is never changed,
    /// so disabling the mode restores the exact authored result. No fragment
    /// branches, shader variants, or per-frame copies are introduced.
    pub(in crate::renderer) fn set_debug_world_vertex_alpha_one(&mut self, enabled: bool) {
        if self.debug_world_vertex_alpha_one == enabled {
            return;
        }
        self.debug_world_vertex_alpha_one = enabled;
        self.upload_debug_world_vertex_alpha();
    }

    pub(in crate::renderer) fn upload_debug_world_vertex_alpha(&self) {
        let Some(world) = &self.world else { return; };
        if self.debug_world_vertex_alpha_one {
            let mut vertices = world.static_ao_gpu_vertices.clone();
            for vertex in &mut vertices {
                vertex.color[3] = 1.0;
            }
            self.queue.write_buffer(&world.vertex_buffer, 0, bytemuck::cast_slice(&vertices));
        } else {
            self.queue.write_buffer(&world.vertex_buffer, 0, bytemuck::cast_slice(&world.static_ao_gpu_vertices));
        }
        self.reapply_baked_vertex_sky();
    }

    pub(in crate::renderer) fn set_picmip(&mut self, picmip: u32) {
        self.picmip = picmip.min(16);
    }

    pub(in crate::renderer) fn ensure_auto_detail_textures_for_plan(&mut self, plan: &[u8]) {
        if !self.detail_texture_auto {
            return;
        }
        let mut needed = required_auto_detail_indices(plan);
        if needed.is_empty() {
            return;
        }
        needed.insert(auto_detail_fallback_index());
        needed.retain(|index| {
            AUTO_DETAIL_TEXTURE_FILES
                .get(usize::from(*index))
                .is_some_and(|name| !self.detail_auto_textures.contains_key(*name))
        });
        if needed.is_empty() {
            return;
        }

        let started = Instant::now();
        let mut assets =
            match AssetSearchPath::open_game(&self.base, self.detail_texture_game.as_deref()) {
                Ok(assets) => assets,
                Err(error) => {
                    eprintln!("AUTO BSP detail texture asset search: {error}");
                    return;
                }
            };
        const PREFIX: &str = "textures/japro/detail/";
        let available = assets
            .names()
            .filter(|name| name.to_ascii_lowercase().starts_with(PREFIX))
            .filter_map(|name| {
                name.rsplit('/')
                    .next()
                    .map(|leaf| (leaf.to_ascii_lowercase(), name.to_owned()))
            })
            .collect::<HashMap<_, _>>();

        let mut loaded = 0usize;
        for index in needed {
            let Some(wanted) = AUTO_DETAIL_TEXTURE_FILES.get(usize::from(index)).copied() else {
                continue;
            };
            let Some(path) = available.get(wanted) else {
                eprintln!("AUTO BSP detail texture: missing {PREFIX}{wanted}");
                continue;
            };
            let Some(data) = try_load_texture_asset_from_search_path(
                &mut assets,
                path,
                false,
                true,
                true,
                "AUTO BSP detail texture",
            ) else {
                continue;
            };
            let image = upload_texture(&self.device, &self.queue, &data);
            self.baked_brightness.register(&image._texture);
            self.detail_auto_textures.insert(wanted.to_owned(), image);
            loaded += 1;
        }
        rverbose!(
            1,
            "AUTO BSP detail cache: loaded {} texture(s) lazily in {:.1} ms ({} cached)",
            loaded,
            started.elapsed().as_secs_f64() * 1000.0,
            self.detail_auto_textures.len(),
        );
    }

    pub(in crate::renderer) fn set_detail_textures(&mut self, enabled: bool) {
        if self.detail_textures_enabled == enabled {
            return;
        }
        self.detail_textures_enabled = enabled;

        // If a map was loaded while details were disabled, populate only the
        // textures selected by that world's MATERIAL_* plan when details are
        // enabled. The world keeps the plan specifically so this stays lazy.
        if enabled {
            let plan = self
                .world
                .as_ref()
                .map(|world| world.detail_texture_by_base.clone());
            if let Some(plan) = plan {
                self.ensure_auto_detail_textures_for_plan(&plan);
                if let Some(mut world) = self.world.take() {
                    self.rebuild_world_surface_bind_groups(&mut world);
                    self.world = Some(world);
                    self.sync_baked_brightness_assets();
                }
            }
        }

        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
        rverbose!(
            1,
            "Detail textures: {} (textures/japro/detail; eligible opaque BSP stages only)",
            if enabled { "ON (NEUTRAL 2X)" } else { "OFF" }
        );
    }

    pub(in crate::renderer) fn set_jump_shade(&mut self, state: JumpShadeState) {
        let engaged_changed = self.jump_shade.engaged() != state.engaged();
        self.jump_shade = state;
        if engaged_changed {
            // Compiles (once, then cached) the world variant that carries the tint,
            // and routes into the Unified shader, which supports it.
            self.rebuild_frame_plan();
            self.activate_world_pipeline_variant();
        }
    }

    pub(in crate::renderer) fn set_detail_texture(&mut self, _path: &str, game: Option<&Path>) {
        // The image choice is permanently AUTO. A game/mod change invalidates
        // only the cached DT_* images; do not repopulate them until a loaded
        // world actually needs them.
        self.detail_texture_auto = true;
        let next_game = game.map(Path::to_path_buf);
        if self.detail_texture_game == next_game {
            return;
        }
        self.reset_ninja_blood_media();
        self.detail_texture_game = next_game;
        self.grass_renderer.clear_ninja_material(&mut self.pipeline_jobs);
        // The HUD image worker holds a filesystem snapshot and parsed shaders
        // for the previous mod. Drop it before requesting new mod artwork.
        self.ui_ext_image_loader = None;
        self.ui_ext_image_key.clear();
        self.ui_ext_image_overrides.clear();
        self.ui_state.extension_images.clear();
        self.ui_state.extension_shader_flags.clear();
        self.ui_state.extension_image_dimensions.clear();
        self.ui_state.extension_image_uvs.clear();
        self.ui_icon_shader_resolver = None;
        self.ui_icon_shader_materials.clear();
        self._ui_ext_images = crate::renderer::upload_texture(
            &self.device, &self.queue,
            &crate::renderer::overlay::blank_ui_extension_atlas(),
        );
        // Release any geometry addressing the previous mount's atlas before
        // the next asynchronous image request is committed.
        self.rebuild_dynamic_ui();
        // Switching mods also invalidates the pending scoreboard avatar job
        // and its decoded cells. One bind-group rebuild covers both textures.
        self.invalidate_ui_avatars();
        // The enemy-info shader resolver owns its own VFS/material cache.
        // A mod switch must never retain the previous mod's icon shaders.
        self.enemy_icon_key = None;
        self.enemy_icon_materials.clear();
        self.enemy_icon_edges = None;
        self.enemy_icon_resolver = None;
        self.detail_auto_textures.clear();

        let plan = self
            .world
            .as_ref()
            .map(|world| world.detail_texture_by_base.clone());
        if self.detail_textures_enabled {
            if let Some(plan) = plan {
                self.ensure_auto_detail_textures_for_plan(&plan);
                if let Some(mut world) = self.world.take() {
                    self.rebuild_world_surface_bind_groups(&mut world);
                    self.world = Some(world);
                    self.sync_baked_brightness_assets();
                }
            }
        }
        rverbose!(1, "Detail texture image: AUTO (lazy MATERIAL_* selection)");
    }

    pub(in crate::renderer) fn set_detail_texture_fade(&mut self, enabled: bool, distance: f32) {
        let distance = distance.clamp(64.0, 8192.0);
        if self.detail_texture_fade == enabled
            && (self.detail_texture_fade_distance - distance).abs() < 0.01
        {
            return;
        }
        self.detail_texture_fade = enabled;
        self.detail_texture_fade_distance = distance;
        self.write_material_enhancement_settings();
        rverbose!(
            1,
            "Detail texture distance fade: {} (distance {:.0})",
            if enabled { "ON" } else { "OFF" },
            distance,
        );
    }

    pub(in crate::renderer) fn ensure_shader_complexity_target(&mut self) {
        if !self.shader_complexity_enabled || self.world.is_none() { return; }
        let width = self.config.width;
        let height = self.config.height;
        let samples = self.msaa_samples;
        let scene_format = self.scene_format();
        if self.shader_complexity_target.as_ref().is_some_and(|target| {
            target.width == width && target.height == height
                && target.samples == samples && target.scene_format == scene_format
        }) { return; }
        self.shader_complexity_target = Some(
            crate::renderer::diagnostics::shader_complexity::ShaderComplexityTarget::new(
                &self.device, width, height, samples, scene_format,
            ),
        );
    }

    pub(in crate::renderer) fn ensure_shader_complexity_pipelines(&mut self) {
        if !self.shader_complexity_enabled { return; }
        let Some(world) = self.world.as_ref() else { return; };
        let format = self.scene_format();
        let samples = self.msaa_samples;
        // Do not compile debug PSOs for sky or promoted ocean surfaces: the
        // diagnostic draw pass intentionally excludes them anyway.
        let keys = world.coarse_batches.iter()
            .filter(|b| b.source.pipeline.class != DrawClass::Sky && b.ocean_pool.is_none())
            .map(|b| b.source.pipeline)
            .collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let variant = world.active_pipeline_variant;
        if world.complexity_pipelines.contains_key(&variant) || keys.is_empty() { return; }
        let job = PipelineJobKey::new("shader-complexity", pipeline_hash(&variant) as u32,
            pipeline_hash(&(format, samples, variant, &keys)));
        if let Some(pipelines) = self.pipeline_jobs.take_ready(job) {
            if let Some(world) = self.world.as_mut() { world.complexity_pipelines.insert(variant, pipelines); }
        } else {
            let device = self.device.clone();
            let selected = if variant.ray_traced_shadows {
                self.ray_traced_shadows.as_ref().map(|rt| rt.world_pipeline_layout_lean.clone())
            } else { Some(self.world_pipeline_layout_lean.clone()) };
            if let Some(layout) = selected {
                self.pipeline_jobs.request(job, "BSP shader heatmap", move || {
                    crate::renderer::create_shader_complexity_pipelines(&device, &layout,
                        format, samples, &keys, variant)
                });
            }
        }

    }

    pub(in crate::renderer) fn set_wireframe_mask(&mut self, mask: u32) {
        self.wireframe_mask = if self.wireframe_supported {
            mask & ui::wireframe::ALL
        } else {
            0
        };
    }

    #[inline]
    pub(in crate::renderer) fn wireframe_requires_dynamic_class_split(&self) -> bool {
        if self.wireframe_mask == 0 {
            return false;
        }
        let dynamic_mask =
            ui::wireframe::PLAYERS | ui::wireframe::ENTITIES | ui::wireframe::EFFECTS;
        let selected = self.wireframe_mask & dynamic_mask;
        selected != 0 && selected != dynamic_mask
    }

    pub(in crate::renderer) fn ensure_prepared_wireframe_pipelines(
        &mut self,
        prepared_grass: Option<&GrassPreparedDraw>,
        prepared_surface_sprite_effects: Option<&PreparedSurfaceSpriteEffects>,
    ) {
        if self.wireframe_mask == 0 {
            return;
        }
        let scene_format = self.scene_format();
        let samples = self.msaa_samples;
        if self.wireframe_mask & ui::wireframe::GRASS != 0 {
            if let Some(prepared) = prepared_grass {
                self.grass_renderer.ensure_wireframe_pipeline_for_draw(
                    &mut self.pipeline_jobs,
                    &self.device,
                    scene_format,
                    samples,
                    prepared,
                );
            }
        }
        if self.wireframe_mask & ui::wireframe::EFFECTS != 0
            && prepared_surface_sprite_effects.is_some()
        {
            self.surface_sprite_effect_renderer
                .ensure_wireframe_pipeline(&mut self.pipeline_jobs, &self.device);
        }
        let dynamic_mask =
            ui::wireframe::PLAYERS | ui::wireframe::ENTITIES | ui::wireframe::EFFECTS;
        if self.wireframe_mask & dynamic_mask != 0 {
            self.dynamic_model_renderer.ensure_wireframe_pipelines(
                &mut self.pipeline_jobs,
                &self.device,
                scene_format,
                samples,
            );
        }
    }

    pub(in crate::renderer) fn ensure_wireframe_pipelines(&mut self) {
        let scene_format = self.scene_format();
        self.debug_volumes.ensure(
            &mut self.pipeline_jobs,
            &self.device,
            &self.wireframe_pipeline_layout,
            &self.debug_volume_shader,
            scene_format,
            self.msaa_samples,
        );
        if self.wireframe_mask == 0 {
            return;
        }

        let samples = self.msaa_samples;
        if self.world.is_some()
            && self.wireframe_mask & (ui::wireframe::MAP | ui::wireframe::ENTITIES | ui::wireframe::RELIEF) != 0
        {
            for cull in [CullMode::None, CullMode::Front, CullMode::Back] {
                let slot = wireframe_cull_slot(cull);
                if self.wireframe_pipeline[slot].is_some() {
                    continue;
                }
                let key = PipelineJobKey::new(
                    "world-wireframe",
                    slot as u32,
                    pipeline_hash(&(scene_format, samples)),
                );
                if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                    self.wireframe_pipeline[slot] = Some(pipeline);
                } else {
                    let device = self.device.clone();
                    let layout = self.wireframe_pipeline_layout.clone();
                    let shader = self.wireframe_shader.clone();
                    self.pipeline_jobs.request(key, "world wireframe", move || {
                        create_wireframe_pipeline(&device, &layout, &shader, scene_format, samples, cull)
                    });
                }
            }
        }

        let has_deformation = self
            .world
            .as_ref()
            .map_or(false, |world| world.snow_shell.has_snow());
        let active_key = self
            .world
            .as_ref()
            .map(|world| world.active_pipeline_variant);
        let deformation_wireframe = (self.wireframe_mask & ui::wireframe::DEFORMATION != 0 && has_deformation
            || self.wireframe_mask & ui::wireframe::SNOW != 0 && self.deep_snow.is_some())
            .then_some(active_key)
            .flatten();
        for variant in deformation_wireframe {
            {
                if !self.world_wireframe_pipelines.contains_key(&variant) {
                    let key = PipelineJobKey::new(
                        "world-wireframe-variant",
                        pipeline_hash(&variant) as u32,
                        pipeline_hash(&(scene_format, samples, variant)),
                    );
                    if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                        self.world_wireframe_pipelines.insert(variant, pipeline);
                    } else {
                        let chosen = if variant.ray_traced_shadows {
                            self.ray_traced_shadows
                                .as_ref()
                                .map(|rt| rt.world_pipeline_layout_lean.clone())
                        } else {
                            Some(self.world_pipeline_layout_lean.clone())
                        };
                        if let Some(layout) = chosen {
                            let device = self.device.clone();
                            self.pipeline_jobs.request(
                                key,
                                "deformed world wireframe",
                                move || {
                                    create_world_wireframe_pipeline(
                                        &device,
                                        &layout,
                                        scene_format,
                                        samples,
                                        variant,
                                    )
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    pub(in crate::renderer) fn set_pvs_mode(&mut self, mode: PvsMode) {
        self.pvs_mode = mode;
    }

    pub(in crate::renderer) fn set_face_plane_cull(&mut self, enabled: bool) {
        if self.face_plane_cull != enabled {
            self.face_plane_cull = enabled;
            self.update_gpu_cull_settings();
        }
    }

    pub(in crate::renderer) fn set_gamma(&mut self, gamma: f32) {
        if !gamma.is_finite() {
            return;
        }
        let gamma = gamma.clamp(0.5, 3.0);
        if (self.gamma - gamma).abs() < f32::EPSILON {
            return;
        }
        self.gamma = gamma;
        let output_gamma = self.output_gamma();
        if self.baked_brightness.enabled || self.baked_brightness.busy {
            self.baked_brightness
                .set_target(self.baked_brightness.enabled, gamma);
        }
        if (!self.gamma_method.is_hardware() && !self.baked_brightness.enabled)
            || self.output_gamma() != output_gamma {
            self.refresh_output_gamma();
        }
    }

    pub(in crate::renderer) fn map_light_simulation_active_for(&self, source_map: bool) -> bool {
        self.map_light_simulation_enabled && source_map
    }

    pub(in crate::renderer) fn map_light_simulation_active(&self) -> bool {
        self.map_light_simulation_active_for(
            self.world.as_ref().is_some_and(|world| world.source_map),
        )
    }

    pub(in crate::renderer) fn point_lighting_enabled_for(&self, source_map: bool) -> bool {
        self.clustered_lighting_enabled || self.map_light_simulation_active_for(source_map)
    }

    pub(in crate::renderer) fn point_lighting_enabled(&self) -> bool {
        self.clustered_lighting_enabled || self.map_light_simulation_active()
    }

    pub(in crate::renderer) fn static_point_lighting_enabled_for(&self, source_map: bool) -> bool {
        if source_map {
            self.map_light_simulation_active_for(true)
        } else {
            self.clustered_lighting_enabled
        }
    }

    pub(in crate::renderer) fn static_point_lighting_enabled(&self) -> bool {
        let source_map = self.world.as_ref().is_some_and(|world| world.source_map);
        self.static_point_lighting_enabled_for(source_map)
    }

    pub(in crate::renderer) fn world_shader_variant_key(&self) -> WorldShaderVariantKey {
        let source_map = self.world.as_ref().is_some_and(|world| world.source_map);
        self.world_shader_variant_key_for_map(source_map, self.cascaded_shadows_enabled, self.map_has_lamps(),
            self.world.as_ref().is_none_or(|world| world.has_height_maps))
    }

    /// Lamp shadows have no source on a map without lights.
    fn map_has_lamps(&self) -> bool {
        self.world.as_ref().is_none_or(|world| world.light_count != 0)
    }

    /// The map's own properties are arguments: a map being loaded is not in `self.world` yet.
    pub(in crate::renderer) fn world_shader_variant_key_for_map(
        &self,
        source_map: bool,
        sun_shadows: bool,
        has_lamps: bool,
        has_height_maps: bool,
    ) -> WorldShaderVariantKey {
        // Without PBR, a map that has no height map keeps its classic shaders.
        let parallax = self.pom_enabled && (self.pbr_enabled || has_height_maps) && PBR_PROFILE_PARALLAX_OCCLUSION;
        let lamp_shadows = self.baked_local_shadows && has_lamps;
        let legacy_dlights = self.dynamic_lights_mode == DynamicLightsMode::Legacy;
        let vertex_dlights = self.dynamic_lights_mode == DynamicLightsMode::Vertex;
        let point_lights = self.point_lighting_enabled_for(source_map);
        let map_light_simulation = self.map_light_simulation_active_for(source_map);
        let shadowable_local_lights = point_lights || self.any_area_lights_enabled() || lamp_shadows;
        let material_map_debug = self.material_map_debug;
        let debug_maps = material_map_debug != 0;
        // RC receivers share the existing GI descriptor slots but have an
        // independent recipe feature bit.
        let cached_world_gi = !debug_maps && self.ray_tracing_supported
            && crate::renderer::cached_world_gi_requested(self.sun_override, self.relighting_mode);
        let rc_world = !debug_maps && self.ray_tracing_supported
            && (crate::renderer::effective_gi_sources(self.relighting_mode)
                & (crate::renderer::GI_DYNAMIC | if cached_world_gi { 0 } else { crate::renderer::GI_WORLD })) != 0;
        WorldShaderVariantKey {
            material_map_debug,
            jk2_legacy_color: self.jk2_legacy_color,
            pbr: self.pbr_enabled && PBR_PROFILE_MATERIALS,
            pom: parallax,
            pbr_shared_material_eval: self.pbr_enabled && PBR_PROFILE_SHARED_MATERIAL_EVAL,
            pbr_shared_tangent_frame: self.pbr_enabled && PBR_PROFILE_SHARED_TANGENT_FRAME,
            pom_mip_aware: parallax && PBR_PROFILE_POM_MIP_AWARE,
            pom_adaptive_steps: parallax && PBR_PROFILE_POM_ADAPTIVE_STEPS,
            pbr_companion_sampler: self.pbr_enabled && PBR_PROFILE_COMPANION_SAMPLER_TRILINEAR,
            pbr_vertex_lightgrid: self.pbr_enabled && PBR_PROFILE_VERTEX_LIGHTGRID,
            point_lights,
            // Lean already has the cluster buffers and raster lighting loop.
            // PBR, RT and source maps keep the full stage programs.
            lean_point_lights: point_lights
                && self.dynamic_lights_mode == DynamicLightsMode::PerPixelForwardPlus
                && !self.pbr_enabled && !source_map && !self.hardware_rt_requested(),
            map_light_simulation,
            source_map_world: source_map,
            legacy_dlights,
            vertex_dlights,
            area_lights: if source_map { self.any_area_lights_enabled() } else { self.runtime_area_lights_needed() },
            irradiance_volume: self.irradiance_volume_enabled,
            live_gi: rc_world,
            cached_world_gi,
            // Inferred lamps also need cube comparisons while leaving direct
            // illumination disabled.
            local_shadows: (self.local_light_shadows_enabled
                || lamp_shadows
                || self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware)
                && shadowable_local_lights,
            cascaded_shadows: sun_shadows,
            ray_traced_shadows: !debug_maps && self.hardware_rt_requested() && self.ray_tracing_supported,
            rt_receiver_glass: !debug_maps && self.hardware_rt_requested() && self.ray_tracing_supported
                && crate::renderer::lighting::rt_diagnostics::config().receiver.glass,
            planar_reflections: self.planar_reflection.active,
            // MAP/DEFAULT is a no-op on maps with no authored fog. FogSystem owns
            // the current map's authored-fog state and decides whether the legacy
            // JKA fragment path is actually required.
            legacy_fog: self.weather.fog.legacy_effective(),
            // Only while SP physics with the helper is engaged; the tint itself is
            // further gated by the camera uniform so jumps never respecialize.
            jump_shade: self.jump_shade.engaged(),
            weather_surface: self.weather_surface_needed(),
            compact_rain: self.compact_rain_needed(),
            weather_debug: self.weather.rain.puddle_debug_mode != 0,
            classic_render_flags: self.classic_world_render_flags() != 0,
            static_bsp_ao: self.static_bsp_ao_enabled,
            static_bsp_ao_atlas: self.static_bsp_ao_enabled,
            baked_sun_relight: self.baked_lighting_shader_needed_for(has_lamps),
            // Same predicate as `runtime_sun_radiance.w`: with no celestial key
            // light the night-only relight paths are compiled out.
            runtime_celestial: self.runtime_celestial_enabled() && !source_map,
            water_caustics: !debug_maps && self.water_caustics_active(),
            seabed: !debug_maps && self.seabed_active(),
            deep_snow: !debug_maps && self.deep_snow.is_some(),
            deep_snow_material: !debug_maps && self.surface_deformation.deep_snow(),
            ground_crust: self.surface_deformation.weather_crust(),
            tidewater_lighting: self.ocean_enabled && !debug_maps && self.ocean.as_ref().and_then(crate::ocean::OceanGpu::tidewater_lighting).is_some(),
            planar_debug: self.planar_reflection_debug_mode != PlanarReflectionDebugMode::Off,
            deluxe: self.deluxe_shader_enabled(),
            deluxe_specular: self.deluxe_shader_enabled() && self.effective_deluxe_specular() > 0.0,
            detail_textures_enabled: self.detail_textures_enabled,
            surface_deformation: self.surface_deformation_shader_needed(),
            snow_ground: self.surface_deformation.weather_ground(),
            sand_ground: self.surface_deformation.weather_sand(),
            rain_weather_light: self.rain_weather_light_in_shader(),
            dynamic_light_debug: self.dynamic_light_debug,
            material_specialization: !debug_maps && super::programs::specializes(self.fragment_shader_mode),
            // Ray tracing has its own templates and layout, and keeps the general program.
            ubershader: !debug_maps && self.fragment_shader_mode == super::programs::MODE_UBERSHADER
                && !(self.hardware_rt_requested() && self.ray_tracing_supported),
            sky_debug: self.sky_debug_shader_needed(),
            glow_replay: self.glow_mode.authored(),
            thermal_replay: self.thermal_replay_active(),
        }
    }

    pub(in crate::renderer) fn thermal_replay_active(&self) -> bool {
        self.glow_mode.authored() && (1..=5).contains(&self.thermal_vision)
    }

    pub(in crate::renderer) fn sky_debug_shader_needed(&self) -> bool {
        self.sky_perf_probe != 0 || self.sky_fractal_override
    }

    /// Shared by frame routing and shader specialization: the fast renderer
    /// cannot apply these controls, even when every other effect is disabled.
    pub(in crate::renderer) fn baked_lighting_shader_needed(&self) -> bool {
        self.baked_lighting_shader_needed_for(self.map_has_lamps())
    }

    fn baked_lighting_shader_needed_for(&self, has_lamps: bool) -> bool {
        // Worker readiness is a uniform/binding change, never a shader variant.
        (self.baked_sun_cache && self.cascaded_shadow_mode.is_csm())
            || self.added_map_light_sources() != 0 || (self.baked_local_shadows && has_lamps) ||
        (self.baked_indirect_scale - 1.0).abs() > 0.0001
            || (self.baked_indirect_saturation - 1.0).abs() > 0.0001
            || (self.baked_indirect_power - 1.0).abs() > 0.0001
            || self.baked_sun_debug_mode != 0
            || self.sun_lighting
            // Moonlight shares this existing Relighting shader path.
            // Select the variant when Relighting is enabled, not every sunset.
            || self.sun_override
            || ((self.baked_sun_removal > 0.0 || self.baked_sun_removal_auto || self.baked_sun_removal_contour)
                && self.world.as_ref().is_some_and(|world| !world.source_map && world.sun_bake.baked_direction().is_some()))
    }

    /// Snow shell, Snowflow and footprint shading only ever touch authored snow
    /// surfaces, so a map without any keeps all of it compiled out.
    pub(in crate::renderer) fn surface_deformation_shader_needed(&self) -> bool {
        (self.map_has_snow_surfaces && self.surface_deformation.mode() != FootprintMode::Off)
            || self.surface_deformation.weather_ground() || self.surface_deformation.deep_snow()
    }

    /// r_footprints. The persistent Snowflow field is only allocated while
    /// the shader can sample it; growing/shrinking it replaces the views the
    /// world bind groups hold, so rebind once on that change only.
    pub(in crate::renderer) fn set_footprint_mode(&mut self, mode: FootprintMode) {
        self.surface_deformation.set_mode(&self.queue, mode);
        if self.sync_surface_deformation_resources() {
            if let Some(mut world) = self.world.take() {
                self.rebuild_world_surface_bind_groups(&mut world);
                self.world = Some(world);
            }
        }
    }

    /// JKA snow weather paints exposed ground with the composite receiver; the
    /// world variant follows through `surface_deformation_shader_needed`.
    pub(in crate::renderer) fn set_weather_snow_ground(&mut self, enabled: bool) {
        if self.surface_deformation.set_weather_ground(&self.queue, enabled) { self.rebind_snow_ground(); }
    }

    /// The weather's snow is wobble-fx's (`r_snowGround 2`).
    pub(in crate::renderer) fn set_weather_snow_crust(&mut self, crust: bool) {
        if self.surface_deformation.set_weather_crust(&self.queue, crust) { self.rebind_snow_ground(); }
    }

    /// `r_deepSnowMaterial` on a map with deep snow.
    pub(in crate::renderer) fn sync_deep_snow_material(&mut self) {
        let wanted = self.deep_snow.is_some() && self.ninja_snow_volume.deep_material;
        if self.surface_deformation.set_deep_snow(&self.queue, wanted) { self.rebind_snow_ground(); }
    }

    fn rebind_snow_ground(&mut self) {
        // The surface bind groups switch between Snowflow and Ninja views
        // with the effective mode even when the sim already ran for drift.
        self.sync_surface_deformation_resources();
        if let Some(mut world) = self.world.take() {
            self.rebuild_world_surface_bind_groups(&mut world);
            self.world = Some(world);
        }
    }

    /// Which Fluid Ninja level (Snow or Sand) the weather sim and ground use.
    pub(in crate::renderer) fn set_weather_snow_level(&mut self, level: jka_ninja::SnowLevel) {
        if self.surface_deformation.set_weather_level(&self.queue, level) && self.sync_surface_deformation_resources() {
            if let Some(mut world) = self.world.take() {
                self.rebuild_world_surface_bind_groups(&mut world);
                self.world = Some(world);
            }
        }
    }

    pub(in crate::renderer) fn sync_surface_deformation_resources(&mut self) -> bool {
        let snow = self.surface_deformation_shader_needed();
        let ninja = self.surface_deformation.mode().ninja_profile();
        let changed = self.surface_deformation.set_field_enabled(&self.device, snow && ninja.is_none());
        let profile = ninja.filter(|_| snow && !self.surface_deformation.without_ninja());
        let profile = profile.map(|profile| self.surface_deformation.level_profile(profile));
        let ninja_changed = self.surface_deformation.set_ninja_enabled(
            &self.device,
            &self.queue,
            profile,
            |profile| {
                let shader = jka_ninja::snow_material_images(profile)
                    .ok_or("Fluid Ninja snow is unavailable in this build")?;
                let mut assets = AssetSearchPath::open_game(&self.base, self.detail_texture_game.as_deref())
                    .map_err(|error| error.to_string())?;
                let mut views: Vec<(&str, wgpu::TextureView)> = Vec::with_capacity(6);
                for image in shader.surface_images.into_iter().chain(shader.painter_images) {
                    if let Some((_, view)) = views.iter().find(|(qpath, _)| *qpath == image.qpath) {
                        views.push((image.qpath, view.clone()));
                        continue;
                    }
                    let asset = assets.read(image.qpath, 16 * 1024 * 1024)
                        .map_err(|error| error.to_string())?
                        .ok_or_else(|| format!("required local texture missing: {}", image.qpath))?;
                    let data = crate::materials::decode_texture_data_with_color_space(
                        image.qpath, &asset.bytes, false, true, image.srgb,
                    )?;
                    if [data.width, data.height] != image.size {
                        return Err(format!("{} requires {}×{}", image.qpath, image.size[0], image.size[1]));
                    }
                    let view = super::super::textures::upload_texture(&self.device, &self.queue, &data).view.clone();
                    views.push((image.qpath, view));
                }
                let views: [(_, _); 6] = views.try_into().map_err(|_| "invalid Ninja snow texture set")?;
                Ok(views.map(|(_, view)| view))
            },
        );
        changed || ninja_changed
    }

    /// Directional baked PBR (`ENABLE_DELUXE`). JKSunny rd-vulkan keeps it with
    /// r_deluxeMapping 0: the light direction then comes from the lightgrid
    /// instead of compiled deluxemaps. `pbr_settings.deluxe.x` selects the
    /// deluxemap at runtime, so toggling r_deluxeMapping does not re-key PSOs.
    pub(in crate::renderer) fn deluxe_shader_enabled(&self) -> bool {
        self.pbr_enabled && PBR_PROFILE_MATERIALS
    }

    /// JKSunny vk_pipelines.cpp `deluxe_specular_scale`: r_deluxeSpecular while
    /// r_deluxeMapping is on, 1.0 while it is off.
    pub(in crate::renderer) fn effective_deluxe_specular(&self) -> f32 {
        if self.deluxe_mapping_enabled { self.deluxe_specular } else { 1.0 }
    }

    /// True while anything could shade wetness or puddles. Thresholds match the
    /// shader's own early-out (0.001); rain being enabled counts so the variant is
    /// compiled when the setting changes rather than mid-downpour.
    pub(in crate::renderer) fn weather_surface_needed(&self) -> bool {
        let rain = &self.weather.rain;
        rain.enabled
            || rain.surface_wetness > 0.001
            || rain.puddle_amount > 0.001
            || rain.puddle_debug_mode != 0
    }

    fn compact_rain_needed(&self) -> bool {
        let rain = &self.weather.rain;
        self.weather_surface_needed()
            && !rain.reference_surface && rain.puddle_debug_mode == 0 && rain.surface_beads == 0
            && self.reflection_quality == crate::renderer::ReflectionQuality::Off
    }

    /// Keeps the active world variant in step with the flags whose source can change
    /// without a pipeline-aware setter: wetness accumulating or drying out, classic
    /// lighting toggles, cached-AO availability and planar debug views. One compare
    /// of a few bools per frame; the pipeline is only touched when one flips.
    /// ENABLE_MODEL_WET: rain or wetness, a map with water, or any entity in
    /// water. Latched per map (see `model_wet_latched`).
    fn sync_model_wet(&mut self) {
        if self.weather_surface_needed()
            || self.map_has_water
            || !self.dynamic_model_renderer.entity_water.is_empty()
        {
            self.model_wet_latched = true;
        }
        let wet = self.model_wet_latched;
        if wet != self.dynamic_model_renderer.model_wet_compiled {
            let scene_format = self.scene_format();
            let samples = self.msaa_samples;
            self.dynamic_model_renderer.set_model_wet(
                &mut self.pipeline_jobs, &self.device, scene_format, samples, wet,
            );
        }
    }

    pub(in crate::renderer) fn sync_runtime_variant_flags(&mut self) {
        self.sync_model_wet();
        self.sync_tidewater_receiver_binding();
        let needed = self.weather_surface_needed();
        let classic = self.classic_world_render_flags() != 0;
        let static_ao = self.static_bsp_ao_enabled;
        let static_ao_atlas = static_ao;
        let source_map = self.world.as_ref().is_some_and(|world| world.source_map);
        let baked_sun_relight = self.baked_lighting_shader_needed();
        let area_lights = if source_map { self.any_area_lights_enabled() } else { self.runtime_area_lights_needed() };
        let planar_debug = self.planar_reflection_debug_mode != PlanarReflectionDebugMode::Off;
        let surface_deformation = self.surface_deformation_shader_needed();
        let dynamic_light_debug = self.dynamic_light_debug;
        let sky_debug = self.sky_debug_shader_needed();
        let water_caustics = self.water_caustics_active();
        let seabed = self.material_map_debug == 0 && self.seabed_active();
        let deep_snow = self.material_map_debug == 0 && self.deep_snow.is_some();
        let cached_world_gi = self.material_map_debug == 0 && self.ray_tracing_supported
            && crate::renderer::cached_world_gi_requested(self.sun_override, self.relighting_mode);
        let live_gi = self.material_map_debug == 0 && self.ray_tracing_supported
            && (crate::renderer::effective_gi_sources(self.relighting_mode)
                & (crate::renderer::GI_DYNAMIC | if cached_world_gi { 0 } else { crate::renderer::GI_WORLD })) != 0;
        if self.world_variant_pending.is_some()
            || self.world.as_ref().is_some_and(|world| {
                let key = &world.active_pipeline_variant;
                key.weather_surface != needed
                    || key.compact_rain != self.compact_rain_needed()
                    || key.weather_debug != (self.weather.rain.puddle_debug_mode != 0)
                    || key.jk2_legacy_color != self.jk2_legacy_color
                    || key.classic_render_flags != classic
                    || key.static_bsp_ao != static_ao
                    || key.static_bsp_ao_atlas != static_ao_atlas
                    || key.baked_sun_relight != baked_sun_relight
                    || key.area_lights != area_lights
                    || key.planar_debug != planar_debug
                    || key.surface_deformation != surface_deformation
                    || key.snow_ground != self.surface_deformation.weather_ground()
                    || key.sand_ground != self.surface_deformation.weather_sand()
                    || key.rain_weather_light != self.rain_weather_light_in_shader()
                    || key.dynamic_light_debug != dynamic_light_debug
                    || key.material_map_debug != self.material_map_debug
                    || key.sky_debug != sky_debug
                    || (key.water_caustics != water_caustics && key.material_map_debug == 0)
                    || key.seabed != seabed
                    || key.deep_snow != deep_snow
                    || key.deep_snow_material != (deep_snow && self.surface_deformation.deep_snow())
                    || key.ground_crust != self.surface_deformation.weather_crust()
                    || key.tidewater_lighting != (self.material_map_debug == 0 && self.ocean.as_ref().and_then(crate::ocean::OceanGpu::tidewater_lighting).is_some())
                    || key.cached_world_gi != cached_world_gi
                    || key.live_gi != live_gi
                    || key.glow_replay != self.glow_mode.authored()
                    || key.thermal_replay != self.thermal_replay_active()
            })
        {
            self.activate_world_pipeline_variant();
        }
    }

    pub(in crate::renderer) fn set_material_map_debug(&mut self, mode: u8) {
        if self.material_map_debug != mode {
            self.material_map_debug = mode;
            self.history_valid = false;
            self.activate_world_pipeline_variant();
        }
    }

    /// r_fragmentShaderMode. The specialized programs are compiled in the
    /// background like any other variant; the switch happens once they are ready.
    pub(in crate::renderer) fn set_fragment_shader_mode(&mut self, mode: u8) {
        if self.fragment_shader_mode == mode {
            return;
        }
        self.fragment_shader_mode = mode;
        if self.world.is_some() {
            self.activate_world_pipeline_variant();
        }
    }

    pub(in crate::renderer) fn begin_settings_batch(&mut self) {
        self.settings_batch_open = true;
    }

    pub(in crate::renderer) fn end_settings_batch(&mut self) {
        self.settings_batch_open = false;
        if std::mem::take(&mut self.variant_activation_pending) {
            self.activate_world_pipeline_variant();
        }
    }

    /// `world_shader_variant_key`, limited to what this map can draw with.
    pub(in crate::renderer) fn drawable_world_variant_key(&mut self) -> WorldShaderVariantKey {
        let mut key = self.world_shader_variant_key();
        if key.ray_traced_shadows && !self.ensure_ray_traced_shadow_resources() {
            // Preserve a valid raster pipeline if the adapter exposes the feature
            // but this particular map exceeds an acceleration-structure limit.
            key.ray_traced_shadows = false;
            key.rt_receiver_glass = false;
        }
        key
    }

    pub(in crate::renderer) fn activate_world_pipeline_variant(&mut self) {
        if self.settings_batch_open {
            self.variant_activation_pending = true;
            return;
        }
        // The new target needs its own set, which will follow the latest settings.
        // One for the old target would only delay it.
        if self.scene_switch_pending() { return; }
        let key = self.drawable_world_variant_key();
        let Some(current_key) = self
            .world
            .as_ref()
            .map(|world| world.active_pipeline_variant)
        else {
            self.world_variant_pending = None;
            return;
        };
        // A variant from a map load can still lack its reflected-view passes.
        let complete = self.world.as_ref()
            .and_then(|world| world.pipeline_variants.get(&key))
            .is_some_and(|variant| variant.complete());
        if current_key == key && complete {
            // The user may have returned to the active variant while a costly
            // earlier request is still compiling. Cancel its remaining PSOs.
            if self.world_variant_pending.is_some() {
                self.pipeline_jobs.cancel_slot("world-variant", 0);
            }
            self.world_variant_pending = None;
            return;
        }

        if current_key != key && self
            .world
            .as_ref()
            .is_some_and(|world| world.pipeline_variants.contains_key(&key))
        {
            self.pipeline_jobs.cancel_slot("world-variant", 0);
            if let Some(world) = &mut self.world {
                world.active_pipeline_variant = key;
                if current_key.material_map_debug != key.material_map_debug {
                    self.history_valid = false;
                }
                self.world_variant_pending = None;
                rverbose!(1, "World lighting shaders active (cached): {}", key.short_label());
                rverbose!(
                    3,
                    "Renderer pipeline cache: hit {} ({} cached variant(s))",
                    key.short_label(),
                    world.pipeline_variants.len()
                );
            }
            self.log_rt_dynamic_lighting_status();
            if complete { return; }
        }

        let (scene_format, samples) = self.scene_target();
        // A map load that started with the ubershader finishes its own compile.
        let loading = self.world.as_ref().and_then(|world| world.pipeline_variants.get(&key))
            .and_then(|set| set.fallback.clone());
        let finished = match loading.map_or(LoadProgress::None, |loading| loading.poll()) {
            LoadProgress::Compiling(stages) => {
                self.adopt_ready_stages(key, stages);
                self.world_variant_pending = Some((key, scene_format, samples,
                    PipelineJobKey::new("world-variant-load", 0, 0)));
                return;
            }
            LoadProgress::Done(variant) => { self.world_variant_pending = None; Some(variant) }
            LoadProgress::None => self.poll_world_variant(key, (scene_format, samples)),
        };
        if finished.is_none() {
            self.fall_back_to_ubershader(key, (scene_format, samples));
        }
        if let Some(variant) = finished {
            let install_started = std::time::Instant::now();
            if let Some(world) = &mut self.world {
                world.pipeline_variants.insert(key, variant);
                world.active_pipeline_variant = key;
                if current_key.material_map_debug != key.material_map_debug {
                    self.history_valid = false;
                }
                world.refresh_pso_slots();
                self.world_pipeline_catalog.extend_from_variants(
                    &world.pipeline_variants, scene_format, samples,
                );
                crate::pipeline_jobs::trace_readiness(format_args!(
                    "phase=variant-installed install_ms={:.3}",
                    install_started.elapsed().as_secs_f64() * 1000.0,
                ));
                rverbose!(1, "World lighting shaders active (compiled): {}", key.short_label());
                rverbose!(
                    3,
                    "Renderer pipeline cache: ready {} ({} cached variant(s))",
                    key.short_label(),
                    world.pipeline_variants.len(),
                );
            }
            self.log_rt_dynamic_lighting_status();
            // A map load's set still lacks its reflected-view passes.
            if self.world.as_ref().and_then(|world| world.pipeline_variants.get(&key))
                .is_some_and(|set| !set.complete()) {
                self.activate_world_pipeline_variant();
            }
        }
    }

    /// While `key` compiles, draw it with the ubershader and with those of its programs
    /// that are ready.
    fn fall_back_to_ubershader(&mut self, key: WorldShaderVariantKey, target: super::scene_target::SceneTarget) {
        if self.fragment_shader_mode != super::programs::MODE_SPECIALIZED_FALLBACK
            || !key.material_specialization || key.ray_traced_shadows { return; }
        let Some(drawn) = self.world.as_ref().map(|world| world.pipeline_variants.get(&key)
            .map(|set| set.fallback.is_some())) else { return };
        if drawn.is_none() {
            let Some(set) = self.poll_ubershader_set(key, target) else { return };
            let Some(world) = &mut self.world else { return };
            if world.active_pipeline_variant.material_map_debug != key.material_map_debug {
                self.history_valid = false;
            }
            world.pipeline_variants.insert(key, set);
            world.active_pipeline_variant = key;
            world.refresh_pso_slots();
            self.world_pipeline_catalog.extend_from_variants(&world.pipeline_variants, target.0, target.1);
            rverbose!(1, "World lighting shaders active (ubershader until compiled): {}", key.short_label());
        }
        if drawn != Some(false) {
            let ready = self.world_variant_ready.as_ref()
                .filter(|(wanted, _)| *wanted == (key, target.0, target.1))
                .map(|(_, ready)| ready.take()).unwrap_or_default();
            self.adopt_ready_stages(key, ready);
        }
    }

    /// The finished pipelines of `key` for a scene target. Until they are there this
    /// keeps their one job running and `world_variant_pending` set.
    pub(super) fn poll_world_variant(
        &mut self, key: WorldShaderVariantKey, (scene_format, samples): super::scene_target::SceneTarget,
    ) -> Option<WorldPipelineVariant> {
        // This function is polled on every frame until compilation finishes.
        // The plan below walks the whole map, so do not rebuild it only to find
        // the same job still running. A plan that changed meanwhile is noticed
        // when this job ends.
        if let Some((pending, format, count, job)) = self.world_variant_pending {
            if (pending, format, count) == (key, scene_format, samples)
                && (self.pipeline_jobs.is_compiling(job) || self.pipeline_jobs.is_failed(job))
            {
                return None;
            }
        }
        let layout = if key.ray_traced_shadows {
            self.ray_traced_shadows.as_ref()?.world_pipeline_layout_lean.clone()
        } else {
            self.world_pipeline_layout_lean.clone()
        };
        let Some(plan) = self
            .world
            .as_ref()
            .map(|world| WorldPipelineCompilePlan::from_world(world, key, self.world_pipeline_catalog.encoded_specialization))
        else {
            return None;
        };
        let job_key = PipelineJobKey::new(
            "world-variant",
            0,
            pipeline_hash(&(key, scene_format, samples, &plan)),
        );
        if let Some(Some(variant)) = self
            .pipeline_jobs
            .take_ready::<Option<WorldPipelineVariant>>(job_key)
        {
            self.world_variant_pending = None;
            return Some(variant);
        }

        if self.pipeline_jobs.is_compiling(job_key) {
            self.world_variant_pending = Some((key, scene_format, samples, job_key));
            return None;
        }
        // Different settings can share native PSOs for individual passes.
        // The catalog keys each pass by its *effective* shader specialization,
        // pipeline state, render-target format and MSAA configuration.
        // Compile-only catalog: complete, exact pass/PSO identities captured
        // once from prior variants. Nothing is cloned during steady-state frames.
        let mut reusable_pipelines = WorldPipelineReuseCatalog::default();
        // Keep the resident catalog bounded: merge the current world's PSOs
        // last so they have priority over older map entries on eviction.
        // The global catalog is only read on a cold pipeline request.
        reusable_pipelines.extend_from_catalog(&self.world_pipeline_catalog);
        if let Some(world) = self.world.as_ref() {
            // These were built for the scene's current target, not always for this one.
            reusable_pipelines.extend_from_variants(
                &world.pipeline_variants, world.remap_scene_format, world.remap_msaa_samples,
            );
        }
        let device = self.device.clone();
        let ready = (self.fragment_shader_mode == super::programs::MODE_SPECIALIZED_FALLBACK)
            .then(std::sync::Arc::<super::fallback::ReadyStages>::default);
        self.world_variant_ready = ready.clone().map(|ready| ((key, scene_format, samples), ready));
        let request_started = std::time::Instant::now();
        let queued =
            self.pipeline_jobs
                .request_with_cancel(job_key, "specialized BSP world variant", move |cancel| {
                    let worker_started = std::time::Instant::now();
                    crate::pipeline_jobs::trace_readiness(format_args!(
                        "phase=variant-worker-start job={:016x} queue_ms={:.3}",
                        job_key.config,
                        worker_started.duration_since(request_started).as_secs_f64() * 1000.0,
                    ));
                    let variant = create_world_pipeline_variant_from_plan(
                        &device,
                        &layout,
                        scene_format,
                        samples,
                        key,
                        &plan,
                        &reusable_pipelines,
                        cancel, false, ready.as_deref(),
                    );
                    crate::pipeline_jobs::trace_readiness(format_args!(
                        "phase=variant-worker-end job={:016x} complete={} worker_ms={:.3}",
                        job_key.config, variant.is_some(), worker_started.elapsed().as_secs_f64() * 1000.0,
                    ));
                    variant
                });
        if queued {
            rverbose!(
                3,
                "Renderer pipeline cache: miss {} -> queued background compile",
                key.short_label()
            );
        }
        // Keep the previous fully valid variant live until the requested one is
        // complete. sync_runtime_variant_flags polls this pending target each frame.
        self.world_variant_pending = Some((key, scene_format, samples, job_key));
        None
    }

    pub(in crate::renderer) fn set_planar_reflection_debug(
        &mut self,
        mode: PlanarReflectionDebugMode,
    ) {
        if self.planar_reflection_debug_mode == mode {
            return;
        }
        self.planar_reflection_debug_mode = mode;
        self.rebuild_frame_plan();
        self.last_planar_debug_selection = None;
        println!("Planar reflection debug: {}", mode.label());
    }

    pub(in crate::renderer) fn set_rain_optimizations(
        &mut self,
        fast_post: bool,
        water_field: bool,
        fast_vertex: bool,
        lean_depth: bool,
        static_depth: bool,
        opaque_depth: bool,
        lean_models: bool,
        lean_post: bool,
    ) {
        let plan_changed = self.weather.rain.fast_post != fast_post
            || self.weather.rain.lean_post != lean_post;
        self.weather.rain.fast_post = fast_post;
        if self.weather.rain.water_field_enabled != water_field {
            self.weather.rain.water_field_dirty = true;
        }
        self.weather.rain.water_field_enabled = water_field;
        self.weather.rain.fast_vertex = fast_vertex;
        self.weather.rain.lean_depth = lean_depth;
        self.weather.rain.static_depth = static_depth;
        self.weather.rain.opaque_depth = opaque_depth;
        self.weather.rain.lean_models = lean_models;
        self.weather.rain.lean_post = lean_post;
        if plan_changed {
            self.history_valid = false;
            self.rebuild_frame_plan();
        }
    }

    /// One authority for froxel uniforms, dispatch and final compositing.
    pub(in crate::renderer) fn weather_froxels_needed(&self) -> bool {
        self.weather.fog.volumetric_effective()
    }

    pub(in crate::renderer) fn set_puddle_debug(&mut self, mode: u32) {
        if self.weather.rain.puddle_debug_mode == mode {
            return;
        }
        self.weather.rain.puddle_debug_mode = mode;
        self.update_weather_surface_uniform();
        self.history_valid = false;
        self.ssr_history_valid = false;
        self.rebuild_frame_plan();
    }

    /// Live tuning for the puddle coat's probe-to-skybox handover. Uniform-only:
    /// no pipeline or history depends on it.
    pub(in crate::renderer) fn set_puddle_sky_blend(&mut self, window: f32, ceiling: f32) {
        self.weather.rain.sky_blend_window = window;
        self.weather.rain.sky_blend_ceiling = ceiling;
        self.update_weather_surface_uniform();
    }

    pub(in crate::renderer) fn set_entity_markers(
        &mut self,
        mesh: Option<jka_assets::bsp::DebugVolumeMesh>,
    ) {
        self.debug_volumes
            .set_entity_markers(&self.device, mesh.as_ref());
    }

    pub(in crate::renderer) fn set_coastal_debug_mesh(
        &mut self,
        mesh: Option<jka_assets::bsp::DebugVolumeMesh>,
    ) {
        self.debug_volumes
            .set_coastal_debug_mesh(&self.device, mesh.as_ref());
    }

    pub(in crate::renderer) fn set_cull_debug(&mut self, mode: CullDebugMode) {
        if self.cull_debug_mode == mode {
            return;
        }
        self.cull_debug_mode = mode;
        // Filtered and all-reason overlays use different fragment entry points.
        self.cull_debug_pipeline = None;
        if let Some(world) = &mut self.world {
            // Force the CPU PVS classification to be republished into the
            // debug-reason buffer when diagnostics are switched on.
            world.active_selection_key = None;
        }
        if mode == CullDebugMode::Off {
            self.cull_diagnostics_readback.latest = [0; 4];
            self.cull_diagnostics_readback.current = None;
            self.cull_diagnostics_readback.encoded = false;
        }
        self.rebuild_frame_plan();
        self.update_gpu_cull_settings();
    }
}
