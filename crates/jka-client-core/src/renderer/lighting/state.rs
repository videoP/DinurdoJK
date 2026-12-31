//! Lighting state.
use crate::renderer::{
    legacy_dlight_surface_mask, scene, transient_light_gpu, transient_light_samples,
    DirectionalSun, DynamicLightsMode, EntityDlight, GpuPointLight, LegacyDlightPerfStats,
    LightingSettings,
    Mat4, Renderer, TransientLight, Vec3, LOCAL_SHADOW_MAP_SIZE, MAX_DYNAMIC_LIGHTS,
    MAX_ENTITY_DLIGHTS,
};
use bytemuck::Zeroable;

impl Renderer {
    pub(in crate::renderer) fn shader_promoted_area_light_enabled(
        &self,
        light: &scene::DynamicLight,
    ) -> bool {
        let sources = self.added_map_light_sources();
        light.shader_promotion_mask != 0
            && (light.shader_promotion_mask & sources & crate::materials::SHADER_LIGHT_ALL) != 0
            // Authored emitter wins if it overlaps a shader-promotion candidate.
            && !(sources & super::lightmap_local::AUTHORED != 0
                && light.shader_promotion_mask
                    & crate::materials::SHADER_LIGHT_AUTHORED_OVERLAP != 0)
    }

    pub(in crate::renderer) fn static_area_light_enabled(
        &self,
        light: &scene::DynamicLight,
    ) -> bool {
        if light.shader_promotion_mask != 0 {
            self.shader_promoted_area_light_enabled(light)
        } else {
            self.added_map_light_sources() & super::lightmap_local::AUTHORED != 0
        }
    }

    pub(in crate::renderer) fn any_area_lights_enabled(&self) -> bool {
        self.added_map_light_sources() != 0
    }

    /// Requested map lamps are not necessarily realtime area lights. Once
    /// composed, only selected baked lamps with GPU metadata can still feed
    /// the cluster path (unbaked receivers / wet specular / light debug).
    /// Keep the realtime fallback when no lamp bake is configured or it failed.
    pub(in crate::renderer) fn runtime_area_lights_needed(&self) -> bool {
        if !self.any_area_lights_enabled() { return false; }
        // Realtime lamps are a fallback only when no lamp bake is coming.
        // Until an expected bake composes, the lamps are briefly unlit
        // instead of switching the world shader variant twice.
        if !self.baked_local_lightmap_active() && !self.baked_local_lightmap_expected() { return true; }
        self.baked_local_shadows && self.world.as_ref().is_some_and(|world| {
            world.local_shadows.active_light_indices.iter().any(|index| {
                world.static_sun.local_lights.iter().any(|(source, _)| source == index)
                    && self.inferred_shadow_source_enabled(world, *index)
            })
        })
    }

    pub(in crate::renderer) fn runtime_world_clusters_needed(&self) -> bool {
        self.point_lighting_enabled()
            || self.runtime_area_lights_needed()
    }

    pub(in crate::renderer) fn runtime_transient_lights_enabled(&self) -> bool {
        !self.classic_vertex_light
            && matches!(
                self.dynamic_lights_mode,
                DynamicLightsMode::Legacy
                    | DynamicLightsMode::Vertex
                    | DynamicLightsMode::PerPixelForwardPlus
                    | DynamicLightsMode::RayTracedHardware
            )
    }

    /// Reserve the shared GPU-light budget for gameplay transients first.
    /// Previously 256 static map/emissive lights could fill the array before
    /// a flag carrier, missile or saber was uploaded at all. Legacy/Vertex
    /// dlights use another receiver path, so only Forward+/RT lost the light.
    pub(in crate::renderer) fn active_static_light_count(&self) -> usize {
        let Some(world) = self.world.as_ref() else {
            return 0;
        };
        let priority_transients = if self.runtime_transient_lights_enabled() {
            let rt = self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware;
            self.transient_lights.iter()
                .filter(|light| light.kind != crate::fx::system::FxLightKind::PromotedEffect)
                .map(|light| if rt { light.blade_segments.as_ref().map_or(1, |v| v.len().max(1)) } else { 1 })
                .sum::<usize>().min(MAX_DYNAMIC_LIGHTS)
        } else { 0 };
        // Each enabled source takes one slot in index order; the extra pieces
        // of merged area fixtures follow every primary (upload_light_buffer),
        // so primaries keep the GPU indices baked_local_shader_inputs packs.
        let budget = MAX_DYNAMIC_LIGHTS - priority_transients;
        let (primaries, extras) = self.static_gpu_lights(world)
            .take(budget)
            .fold((0, 0), |(primaries, extras), (index, light)| (primaries + 1,
                extras + self.runtime_lamp_pieces(world, index, light).map_or(0, |p| p.len().saturating_sub(1))));
        (primaries + extras).min(budget)
    }

    pub(in crate::renderer) fn active_transient_light_count(&self) -> usize {
        if !self.runtime_transient_lights_enabled() {
            return 0;
        }
        self.transient_lights
            .iter()
            .map(|light| {
                if self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware {
                    light
                        .blade_segments
                        .as_ref()
                        .map_or(1, |blades| blades.len().max(1))
                } else {
                    1
                }
            })
            .sum::<usize>()
            .min(MAX_DYNAMIC_LIGHTS.saturating_sub(self.active_static_light_count()))
    }

    pub(in crate::renderer) fn active_light_count(&self) -> u32 {
        u32::try_from(self.active_static_light_count() + self.active_transient_light_count())
            .unwrap_or(0)
    }

    /// Perf-trace mirror of the exact Legacy BSP surface masks uploaded to the GPU.
    /// This intentionally does no new culling and changes no rendering behavior; it
    /// only tells us how broad the current OpenJK-style coarse masks actually are.
    pub(in crate::renderer) fn legacy_dlight_perf_stats(&self) -> LegacyDlightPerfStats {
        let mut stats = LegacyDlightPerfStats::default();
        if self.dynamic_lights_mode != DynamicLightsMode::Legacy {
            return stats;
        }
        let Some(world) = self.world.as_ref() else {
            return stats;
        };
        let transient_count = self
            .active_transient_light_count()
            .min(32)
            .min(self.transient_lights.len());
        stats.transient_count = transient_count;
        stats.surfaces_total = world.legacy_dlight_surfaces.len();
        if transient_count == 0 {
            return stats;
        }

        let lights=&self.transient_lights[..transient_count];
        let mut surfaces_per_light = vec![0u32; transient_count];
        for light in lights {
            stats.radius_sum += f64::from(light.radius.max(0.0));
            stats.radius_max = stats.radius_max.max(light.radius.max(0.0));
            match light.kind {
                crate::fx::system::FxLightKind::Saber => stats.saber_sources += 1,
                crate::fx::system::FxLightKind::SaberMark => stats.saber_mark_sources += 1,
                crate::fx::system::FxLightKind::AuthoredEffect
                | crate::fx::system::FxLightKind::PlayerPowerup
                | crate::fx::system::FxLightKind::Missile
                | crate::fx::system::FxLightKind::EntityConstant => stats.authored_fx_sources += 1,
                crate::fx::system::FxLightKind::PromotedEffect => stats.promoted_fx_sources += 1,
            }
        }

        for surface in &world.legacy_dlight_surfaces {
            if surface.cull_kind == 0 {
                stats.surface_buckets[0] += 1;
                continue;
            }
            stats.surfaces_eligible += 1;
            let mask = legacy_dlight_surface_mask(surface, lights, transient_count);
            let count = mask.count_ones();
            stats.candidate_pairs += u64::from(count);
            stats.max_candidates_per_surface = stats.max_candidates_per_surface.max(count);
            if count == 0 {
                stats.surface_buckets[0] += 1;
            } else {
                stats.surfaces_touched += 1;
                let bucket = match count {
                    1 => 1,
                    2..=4 => 2,
                    5..=8 => 3,
                    9..=16 => 4,
                    _ => 5,
                };
                stats.surface_buckets[bucket] += 1;
            }

            let mut bits = mask;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if let Some(per_light) = surfaces_per_light.get_mut(bit) {
                    *per_light += 1;
                }
                match lights[bit].kind {
                    crate::fx::system::FxLightKind::Saber => stats.saber_pairs += 1,
                    crate::fx::system::FxLightKind::SaberMark => stats.saber_mark_pairs += 1,
                    crate::fx::system::FxLightKind::AuthoredEffect
                        | crate::fx::system::FxLightKind::PlayerPowerup
                    | crate::fx::system::FxLightKind::Missile
                    | crate::fx::system::FxLightKind::EntityConstant => stats.authored_fx_pairs += 1,
                    crate::fx::system::FxLightKind::PromotedEffect => stats.promoted_fx_pairs += 1,
                }
            }
        }

        stats.max_surfaces_per_light = surfaces_per_light.iter().copied().max().unwrap_or(0);
        stats.total_surfaces_per_light = surfaces_per_light.iter().map(|&v| u64::from(v)).sum();
        stats
    }

    pub(in crate::renderer) fn set_transient_lights(&mut self, lights: &[TransientLight]) {
        if self.transient_lights == lights || self.update_last_radial_light_intensity(lights) {
            return;
        }
        self.transient_lights.clear();
        self.transient_lights.extend_from_slice(lights);
        self.upload_light_buffer();
        self.update_lighting_settings();
    }

    /// Ninja Fire appends one radial point light after the other transients.
    /// A stationary light's flicker leaves its GPU slot and receiver masks valid.
    fn update_last_radial_light_intensity(&mut self, lights: &[TransientLight]) -> bool {
        use crate::fx::system::FxLightKind::PromotedEffect;

        let Some((next, prefix)) = lights.split_last() else { return false; };
        if next.radial_exponent.is_none() || next.blade_segments.is_some()
            || next.kind == PromotedEffect || !self.runtime_transient_lights_enabled()
        {
            return false;
        }
        let Some((previous, old_prefix)) = self.transient_lights.split_last() else { return false; };
        let mut expected = previous.clone();
        expected.intensity = next.intensity;
        if &expected != next || old_prefix != prefix {
            return false;
        }

        if let Some(world) = &self.world {
            let rt = self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware;
            // The full upload packs static lights first, then nonpromoted
            // transients with any RT blade expansion, then promoted effects.
            let before = prefix.iter().filter(|light| light.kind != PromotedEffect)
                .map(|light| transient_light_samples(light, rt).len()).sum::<usize>();
            let slot = self.active_static_light_count().saturating_add(before);
            if slot < MAX_DYNAMIC_LIGHTS {
                let offset = slot * std::mem::size_of::<GpuPointLight>()
                    + std::mem::offset_of!(GpuPointLight, color_intensity)
                    + 3 * std::mem::size_of::<f32>();
                let intensity = next.intensity.max(0.0) * self.dynamic_light_brightness;
                self.queue.write_buffer(&world.light_buffer, offset as u64, bytemuck::bytes_of(&intensity));
            }
        }
        self.transient_lights[prefix.len()].intensity = next.intensity;
        true
    }

    /// Hands this frame's runtime lights (the same list the BSP light buffer is
    /// built from) to classic entity lighting, as R_SetupEntityLighting reads
    /// refdef->dlights. Call after `set_transient_lights` and before the dynamic
    /// model prepare. `rt_per_pixel` is true when the RT model receivers will
    /// light this frame's models per pixel, which already includes these lights.
    /// Forward+ only: this frame's runtime lights for the models' per-pixel loop
    /// (`studio_light_color`, up to 32). Their intensity carries the world's Forward+ scale (mode gain 2.43 and surface scale 0.35,
    /// 1/pi for exponent lights) so a model and the ground beside it take the same light.
    /// The models' falloff is (1 - d/r)^2, the world's default. Empty in every other mode,
    /// where `sync_entity_dlights` folds the lights instead.
    pub(in crate::renderer) fn model_forward_lights(&self) -> Vec<TransientLight> {
        if !self.runtime_transient_lights_enabled()
            || self.dynamic_lights_mode != DynamicLightsMode::PerPixelForwardPlus {
            return Vec::new();
        }
        let brightness = self.dynamic_light_brightness;
        self.transient_lights.iter()
            .take(32)
            .map(|light| TransientLight {
                intensity: light.intensity.max(0.0) * brightness
                    * if light.radial_exponent.is_some() { 0.318_309_9 } else { 2.43 * 0.35 },
                blade_segments: None,
                ..light.clone()
            })
            .collect()
    }

    /// r_tidewaterSaberLightRange for this light: 1 unless it is a saber's with the blade under Tidewater
    /// or lake water. Call after this frame's `refresh_water_boxes`.
    fn underwater_saber_range(&self, light: &TransientLight) -> f32 {
        let range = self.ocean_settings.tidewater.saber_light_range;
        if range <= 1.0 || light.kind != crate::fx::system::FxLightKind::Saber
            || !self.ocean_enabled || !matches!(self.ocean_settings.backend, 3 | 4) { return 1.0; }
        let Some(world) = self.world.as_ref() else { return 1.0; };
        if self.water_boxes.iter().any(|volume| volume.contains(light.position, &world.ocean_masks)) { range } else { 1.0 }
    }

    /// The frame's lights with the submerged sabers' reach extended; None when nothing changes.
    pub(in crate::renderer) fn underwater_saber_lights(&self, lights: &[TransientLight]) -> Option<Vec<TransientLight>> {
        if !lights.iter().any(|light| self.underwater_saber_range(light) > 1.0) { return None; }
        Some(lights.iter().map(|light| TransientLight {
            radius: light.radius * self.underwater_saber_range(light), ..light.clone()
        }).collect())
    }

    /// The runtime lights nearest the camera for the corals and the fish, on the same intensity scale as
    /// `model_forward_lights` in every mode (Legacy is calibrated to match it). Projected lights have
    /// no cone there and are left out. Call after `set_transient_lights`.
    pub(in crate::renderer) fn reef_lights(&self, camera: Vec3) -> crate::ocean::ReefLightParams {
        /// The receivers end this far above the water, map units (REACH, ocean/tidewater/lighting.rs).
        const ABOVE: f32 = 3.0 * crate::ocean::OCEAN_UNITS_PER_METER;
        let mut out: crate::ocean::ReefLightParams = bytemuck::Zeroable::zeroed();
        if !self.runtime_transient_lights_enabled() || !self.ocean_enabled || self.ocean_settings.backend != 4
            || self.transient_lights.is_empty() { return out; }
        let Some(world) = self.world.as_ref() else { return out; };
        let top = world.ocean_surfaces.iter().map(|s| s.plane_height).fold(f32::NEG_INFINITY, f32::max) + ABOVE;
        let mut near: Vec<_> = self.transient_lights.iter()
            .filter(|light| light.spot.is_none() && light.radius > 0.0 && light.intensity > 0.0
                && light.position[1] - light.radius < top)
            .map(|light| (Vec3::from_array(light.position).distance(camera) - light.radius, light))
            .collect();
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (i, (_, light)) in near.into_iter().take(crate::ocean::ReefLightParams::MAX).enumerate() {
            let scale = light.intensity * self.dynamic_light_brightness
                * if light.radial_exponent.is_some() { 0.318_309_9 } else { 2.43 * 0.35 };
            let ([x, y, z], [r, g, b]) = (light.position, light.color.map(|c| c * scale));
            out.position[i] = [x, y, z, light.radius];
            out.color[i] = [r, g, b, light.radial_exponent.unwrap_or(0.0)];
        }
        out
    }

    pub(in crate::renderer) fn sync_entity_dlights(&mut self, rt_per_pixel: bool) {
        let enabled=self.runtime_transient_lights_enabled();
        // Forward+: models take the runtime lights per pixel (`model_forward_lights`).
        let per_pixel=enabled && !rt_per_pixel && self.dynamic_lights_mode==DynamicLightsMode::PerPixelForwardPlus;
        let baked=self.baked_local_lightmap_active();
        let brightness=self.dynamic_light_brightness;
        // This fold has no cutoff and grows with the radius squared: r_tidewaterSaberLightRange would
        // wash out the player holding the saber, so it keeps the stock radius.
        let radii:Vec<f32>=self.transient_lights.iter().take(MAX_ENTITY_DLIGHTS)
            .map(|light| light.radius.max(0.0)/self.underwater_saber_range(light)).collect();
        let models=&mut self.dynamic_model_renderer;
        models.entity_dlights_rt_per_pixel=rt_per_pixel;models.entity_dlights.clear();
        if enabled {
            models.entity_dlights.extend(self.transient_lights.iter().take(MAX_ENTITY_DLIGHTS).zip(radii).map(|(light,radius)| EntityDlight {
                position:Vec3::from_array(light.position),color:Vec3::from_array(light.color)*(light.intensity.max(0.0)*brightness),radius,
                radial_exponent: light.radial_exponent, spot: light.spot,
            }));
        }
        models.entity_dlights_fold_start=if per_pixel {models.entity_dlights.len()} else {0};
        if baked && !rt_per_pixel {
            // The relit light grid holds the traced lamps already (`ModelRelight`).
            if let Some(world)=self.world.as_ref().filter(|world| !world.entity_light_grid.as_ref().is_some_and(|grid| grid.model_relight.is_some())) {
                // Existing classic entity lighting remains live; static world
                // receivers alone consume the baked lightmap.
                let remaining=MAX_ENTITY_DLIGHTS.saturating_sub(models.entity_dlights.len());
                models.entity_dlights.extend(world.static_sun.local_lights.iter()
                    .take(remaining).map(|(_,light)| if light.falloff == scene::DynamicLightFalloff::InverseSquare {
                        // add_entity_dlights adds 16 r^2 / d^2 grid units; this
                        // radius makes that exactly photons / d^2 (q3map units).
                        EntityDlight {position:Vec3::from_array(light.position),color:Vec3::from_array(light.color),
                            radius:(light.intensity.max(0.0)*255.0/16.0).sqrt(), radial_exponent: None, spot: None}
                    } else {
                        EntityDlight {position:Vec3::from_array(light.position),color:Vec3::from_array(light.color)*light.intensity.max(0.0)*0.35,radius:light.radius.max(0.0), radial_exponent: None, spot: None}
                    }));
            }
        }
    }

    pub(in crate::renderer) fn update_legacy_dlight_surface_masks(&self) {
        if self.dynamic_lights_mode != DynamicLightsMode::Legacy {
            return;
        }
        let Some(world) = self.world.as_ref() else {
            return;
        };
        if world.legacy_dlight_surfaces.is_empty() {
            return;
        }

        let transient_count = self
            .active_transient_light_count()
            .min(32)
            .min(self.transient_lights.len());
        super::legacy_dlight_lists::update_legacy_dlight_masks(
            &self.queue, world, &self.transient_lights[..transient_count],
        );
    }

    pub(in crate::renderer) fn upload_light_buffer(&self) {
        /// Runtime cutoff of a q3map area light: envelope sqrt(photons / 4)
        /// instead of the bake's sqrt(photons / 1).
        fn area_runtime_radius(envelope: f32) -> f32 {
            (envelope * 0.5).max(32.0)
        }
        let Some(world) = self.world.as_ref() else {
            return;
        };

        // Keep only the static source classes required by the selected mode.
        // Legacy/Vertex intentionally exclude map point lights; they are
        // for runtime-authored RE_AddLightToScene/FX sources. Area lights remain independently gated.
        let mut gpu_lights = Vec::with_capacity(MAX_DYNAMIC_LIGHTS);
        let mut extra_pieces = Vec::new();
        let static_budget = self.active_static_light_count();
        // PVS cull: keep every slot (shader indices and the transient range
        // must not move) but flag lights whose influence box touches no
        // cluster the camera can see, so the cluster builder skips them.
        let view_cluster = world.last_cluster.flatten();
        world.light_pvs_cluster.set(world.last_cluster);
        let pvs_hidden = |index: usize| world.visibility.as_ref()
            .zip(world.light_clusters.get(index).and_then(Option::as_ref))
            .is_some_and(|(vis, clusters)| !clusters.is_empty() && !vis.visible(view_cluster, clusters));
        let baked = self.baked_local_lightmap_active();
        for (index, light) in self.static_gpu_lights(world).take(static_budget) {
            let baked_layer = if baked { world.static_sun.local_lights.iter()
                .take(super::lightmap_local::MAX_LAYERS).position(|(source,_)|*source==index) } else { None };
            // The shadow cache has eight slots. Resolve only uploaded lights
            // instead of allocating and clearing a map-sized reverse table.
            let shadows = &world.local_shadows;
            let slot = shadows.cache_entries.iter().position(|entry| entry.light_index == Some(index));
            let active_slot = slot.filter(|_| (self.local_light_shadows_enabled || self.baked_local_shadows)
                && shadows.active_light_indices.contains(&index));
            // Every non-runtime light in this iterator already passed the
            // selected shadow-source test.
            let shadow_only = baked_layer.is_none()
                && (!self.static_runtime_light_enabled(world, index, light) || pvs_hidden(index));
            // Merged area fixtures are lit as their pieces: the first takes
            // the fixture's slot, the rest follow all primaries.
            let pieces = self.runtime_lamp_pieces(world, index, light).unwrap_or(&[]);
            let scaled = super::lightmap_local::scaled_source(*light, self.added_map_light_sources(), self.added_map_light_strengths,
                self.glow_estimate_gain(world, index, light));
            let light = &scaled;
            let piece_lights: Vec<_> = pieces.iter().map(|piece| super::lightmap_local::piece_light(light, piece)).collect();
            let first_piece = piece_lights.first();
            let light = first_piece.unwrap_or(light);
            // Baked q3map area lamps reach the GPU only as shadow/wet-specular
            // sources; their diffuse light is in the lamp lightmap. The smooth
            // runtime formula must not see photons/255, so upload an equivalent
            // smooth intensity matching inverse-square at a quarter radius.
            let q3map_area = light.falloff == crate::renderer::scene::DynamicLightFalloff::InverseSquare
                && light.emitter_normal.iter().any(|v| v.abs() > 1e-6);
            // q3map2's envelope (light.radius) is where the bake stops adding
            // 1/255. Per pixel, that tail put dozens of fixtures in every
            // cluster; the runtime radius stops at 4/255 (half the envelope),
            // where the smooth falloff already reaches zero.
            let quad = if q3map_area && baked_layer.is_none() { self.runtime_lamp_quad(world, index, light) } else { None };
            // A rectangle reaches as far from its corners as a point does
            // from its centre.
            let quad_reach = quad.map_or(0.0, |q| glam::Vec3::from_array(q.axis_x).length().hypot(q.half_y));
            let gpu_radius = if q3map_area && baked_layer.is_none() { area_runtime_radius(light.radius) + quad_reach } else { light.radius };
            let (gpu_intensity, gpu_falloff) = if q3map_area {
                let quarter = (gpu_radius * 0.25).max(16.0);
                (light.intensity / (quarter * quarter) / (0.75 * 0.75 * 0.35), 0.0)
            } else {
                (light.intensity, light.falloff.shader_value())
            };
            let primary = GpuPointLight {
                position_radius: [
                    light.position[0],
                    light.position[1],
                    light.position[2],
                    gpu_radius,
                ],
                color_intensity: [
                    light.color[0],
                    light.color[1],
                    light.color[2],
                    gpu_intensity,
                ],
                emitter: super::local_shadows::gpu_light_emitter(light),
                shape: [
                    -1.0 - slot.map_or(0, |slot| shadows.moving_face_masks[slot]
                        | (shadows.moving_octant_masks[slot] << 6)) as f32,
                    if light.shadow_power > 0.0 { light.shadow_power } else { light.intensity * light.radius.powi(2) * 0.35 },
                    (light.shader_promotion_mask & crate::materials::SHADER_LIGHT_ALL) as f32,
                    baked_layer.map_or(if shadow_only { -1.0 } else { 0.0 },|i| (i+1) as f32),
                ],
                shadow: [
                    active_slot.map_or(0, |slot| slot + 1) as f32,
                    gpu_falloff,
                    light.extra_distance,
                    0.0,
                ],
            };
            let mut primary = primary;
            if let Some(quad) = quad {
                // light_interface.wgsl quad_light packing.
                let n = glam::Vec3::from_array(light.emitter_normal).normalize_or_zero();
                let axis = glam::Vec3::from_array(quad.axis_x);
                let half_x = axis.length().max(1.0);
                let (b1, b2) = crate::scene::quad_basis(n);
                let t = axis / half_x;
                let angle = t.dot(b2).atan2(t.dot(b1)).rem_euclid(std::f32::consts::TAU);
                let centre = glam::Vec3::from_array(quad.center) + n * 8.0;
                primary.position_radius = [centre.x, centre.y, centre.z, gpu_radius];
                let kind = if primary.emitter[3] > 1.5 { 2.0 } else { 1.0 };
                let e = n * quad.half_y.max(1.0);
                primary.emitter = [e.x, e.y, e.z, kind + 0.25 + 0.2 * (angle / std::f32::consts::TAU).min(0.999_99)];
                primary.shadow[3] = -half_x;
            }
            for piece in piece_lights.iter().skip(1) {
                let radius = area_runtime_radius(piece.radius);
                let quarter = (radius * 0.25).max(16.0);
                let mut gpu = primary;
                gpu.position_radius = [piece.position[0], piece.position[1], piece.position[2], radius];
                gpu.color_intensity[3] = piece.intensity / (quarter * quarter) / (0.75 * 0.75 * 0.35);
                gpu.shadow[2] = piece.extra_distance;
                extra_pieces.push(gpu);
            }
            gpu_lights.push(primary);
            if gpu_lights.len() == static_budget {
                break;
            }
        }
        let piece_room = static_budget.saturating_sub(gpu_lights.len());
        gpu_lights.extend(extra_pieces.into_iter().take(piece_room));

        let remaining = MAX_DYNAMIC_LIGHTS.saturating_sub(gpu_lights.len());
        if self.runtime_transient_lights_enabled() {
            // RenderSnapshot::transient_lights contains authored FX lights,
            // optional promoted emissive FX, sabers, and saber-mark heat lights.
            // Full Forward+/RT give runtime FX lights a mode gain so the saber lights a wall as strongly
            // as Legacy does (calibrated by screenshot at brightness 1.0, using
            // Legacy as the reference); static map and emissive-area lights above
            // keep their authored intensity. Brightness scales intensity only, in
            // every mode, so total added light stays proportional to it and the
            // modes stay equal at any brightness.
            let transient_intensity_scale = self.dynamic_light_brightness
                * if matches!(
                    self.dynamic_lights_mode,
                    DynamicLightsMode::PerPixelForwardPlus | DynamicLightsMode::RayTracedHardware
                ) {
                    2.43
                } else {
                    1.0
                };
            let rt = self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware;
            let upload = |light: TransientLight| {
                let scale = if light.radial_exponent.is_some() {
                    self.dynamic_light_brightness
                } else {
                    transient_intensity_scale
                };
                transient_light_gpu(&light, scale, rt)
            };
            // The cluster builder visits this nonpromoted range before static
            // lamps, then promoted EFX last. Retain the original single-pass
            // fast path when promotion is absent.
            if self.transient_lights.iter().any(|light|
                light.kind == crate::fx::system::FxLightKind::PromotedEffect)
            {
                let source_count = gpu_lights.len();
                for promoted in [false, true] {
                    let available = remaining.saturating_sub(gpu_lights.len() - source_count);
                    gpu_lights.extend(self.transient_lights.iter()
                        .filter(|light| (light.kind == crate::fx::system::FxLightKind::PromotedEffect) == promoted)
                        .flat_map(|light| transient_light_samples(light, rt))
                        .take(available)
                        .map(upload));
                }
            } else {
                gpu_lights.extend(self.transient_lights.iter()
                    .flat_map(|light| transient_light_samples(light, rt))
                    .take(remaining)
                    .map(upload));
            }
        }
        if gpu_lights.is_empty() {
            gpu_lights.push(GpuPointLight::zeroed());
        }
        self.queue
            .write_buffer(&world.light_buffer, 0, bytemuck::cast_slice(&gpu_lights));
    }

    /// Shared ambient target for Baked and Live relighting.
    /// Cached composition separately credits ambient retained in the authored lightmap.
    /// The map's own ambient fades with the hour and the weather; a manual one is kept as set.
    pub(in crate::renderer) fn relight_ambient_target(&self) -> [f32; 3] {
        if self.relight_ambient_auto {
            let fill = self.relight_fill();
            self.world.as_ref().map_or([0.0; 3], |world| {
                std::array::from_fn(|i| world.source_map_lighting.ambient[i].max(0.0) * fill[i])
            })
        } else {
            [self.relight_ambient; 3]
        }
    }

    /// The map's `_minlight` floor for Baked and Live relighting.
    /// Manual ambient replaces it, so ambient 0 can reach black.
    pub(in crate::renderer) fn relight_minlight_target(&self) -> [f32; 3] {
        if !self.relight_ambient_auto { return [0.0; 3]; }
        let fill = self.relight_fill();
        self.world.as_ref().map_or([0.0; 3], |world|
            std::array::from_fn(|i| world.source_map_lighting.minlight[i].max(0.0) * fill[i]))
    }

    pub(in crate::renderer) fn update_grass_environment(&self) {
        // Grass shader contract: relight.x 0 authored, 1 Baked, 3 Live
        // (shaders test > 2.5). r_relightMap Live is 2.
        let mode = if !self.sun_override { 0 } else if self.relighting_mode >= 2 { 3 } else { 1 };
        let (sun, direct) = if mode == 0 {
            (self.ground_sun(), self.pbr_enabled)
        } else {
            // Baked replacement light is already part of the sampled root RGB.
            let explicit = self.sun_lighting || self.blue_water_night();
            let baked_direct = mode == 1
                && self.world.as_ref()
                    .and_then(|world| world.baked_sun_cache.as_ref())
                    .is_some_and(|cache| cache.grass_has_static_sun());
            (self.relit_celestial(), explicit && !baked_direct)
        };
        self.grass_renderer.update_environment(
            &self.queue,
            sun,
            self.weather_wind,
            direct,
            mode,
            if mode == 3 { self.relight_ambient_target() } else { [0.0; 3] },
        );
    }

    pub(in crate::renderer) fn update_lighting_settings(&self) {
        let light_count = self.active_light_count();
        let static_light_count = self.active_static_light_count();
        let transient_start = u32::try_from(static_light_count).unwrap_or(0);
        // Packed into feature_flags.z upper 16 bits (low bits retain every
        // existing debug/lighting flag). Inferred FX are at the end of the
        // GPU transient list; they must never crowd out map or authored FX.
        let rt = self.dynamic_lights_mode == DynamicLightsMode::RayTracedHardware;
        let priority_transient_count = self.transient_lights.iter()
            .filter(|light| light.kind != crate::fx::system::FxLightKind::PromotedEffect)
            .map(|light| if rt { light.blade_segments.as_ref().map_or(1, |v| v.len().max(1)) } else { 1 })
            .sum::<usize>();
        let promoted_start = static_light_count.saturating_add(priority_transient_count)
            .min(MAX_DYNAMIC_LIGHTS) as u32;
        let shadowed_count = self
            .world
            .as_ref()
            .map_or(0, |world| world.local_shadows.shadowed_light_count);
        let direct_local_lighting_enabled = self.point_lighting_enabled()
            || matches!(
                self.dynamic_lights_mode,
                DynamicLightsMode::Legacy
                    | DynamicLightsMode::Vertex
            )
            || self.any_area_lights_enabled();
        let source_map_lighting = self
            .world
            .as_ref()
            .filter(|world| world.source_map)
            .map_or(scene::SourceMapLighting::default(), |world| {
                world.source_map_lighting
            });
        // Reuse existing RGB uniform slots; .w remains the RT sample count.
        // Non-realtime paths retain the original source-map preview semantics.
        let map_ambient = if let Some(live) = self.live_map_grade {
            live.ambient
        } else if self.fully_realtime_world() {
            self.relight_ambient_target()
        } else {
            source_map_lighting.ambient
        };
        // Live floors a compiled map's light at its _minlight, as Baked does.
        let map_minlight = if let Some(live) = self.live_map_grade {
            live.minlight
        } else if self.fully_realtime_world() {
            self.relight_minlight_target()
        } else {
            source_map_lighting.minlight
        };
        // A BSP lightmap is one combined image, not a per-light decomposition.
        // Use a conservative estimate only for maps whose authored sun is known;
        // this path only subtracts its estimated direct contribution.
        let authored_sun = self.world.as_ref()
            .filter(|world| !world.source_map)
            .and_then(|world| world.sun_bake.baked_direction());
        let has_authored_sun = authored_sun.is_some();
        let old = authored_sun.unwrap_or_else(|| self.authored_sun());
        // Pending/unsupported reconstruction must preserve the authored image.
        let sun_bake_ready = self.world.as_ref().is_some_and(|world|
            world.sun_bake.ready && world.baked_sun_radiance.is_some());
        let strength = if has_authored_sun && sun_bake_ready { self.effective_baked_sun_removal() } else { 0.0 };
        let old_toward = -Vec3::from_array(old.direction).normalize_or_zero();
        let radiance = |sun: DirectionalSun| {
            let rgb = Vec3::from_array(sun.color) * (sun.intensity.max(0.0) / 255.0);
            [rgb.x, rgb.y, rgb.z, 0.0]
        };
        let runtime_light = self.relit_celestial();
        // Treat a moonless Blue Water night as an explicit zero direct light,
        // not legacy baked-sun darkening from the hidden solar shadow map.
        let runtime_celestial_enabled = self.runtime_celestial_enabled();
        // A map built only for capsule shadows stays invisible to the world
        // shader, which would otherwise sample it per pixel for no effect.
        let old_map = self.shadow_resources.original_sun_cache.filter(|cache| {
            self.baked_sun_shadow_map && self.original_sun_map_for_world() && self.world.as_ref().is_some_and(|world| {
                !world.source_map && world.remap_asset_hash == cache.map_identity
                    && world.sun_bake.baked_direction().is_some_and(|sun| sun.direction == cache.direction)
            })
        });
        let (baked_shadow_ids,all_local_baked)=self.baked_local_shader_inputs();
        let settings = LightingSettings {
            values: [
                u32::from(direct_local_lighting_enabled && light_count != 0),
                light_count,
                self.targets.render_size.0,
                self.targets.render_size.1,
            ],
            local_shadows: [
                u32::from(
                    (direct_local_lighting_enabled || self.baked_local_shadows)
                        && (self.local_light_shadows_enabled || self.baked_local_shadows)
                        && shadowed_count != 0,
                ),
                shadowed_count,
                LOCAL_SHADOW_MAP_SIZE,
                transient_start,
            ],
            feature_flags: [
                u32::from(self.any_area_lights_enabled()),
                // Retired CPU voxel GI volume flag; slot kept for layout.
                0,
                // Low byte enables point lights for cluster/froxel consumers.
                // Legacy uses OpenJK-style BSP surface dlight masks instead.
                u32::from(self.point_lighting_enabled()) | (if self.ninja_fire.hvol_cluster_lights { 0x1000 } else { 0 })
                    // Runtime FX were uploaded with the Forward+/RT 2.43 gain;
                    // HVOL undoes it (point mode 1 alone also covers map-light sim).
                    | (if self.runtime_transient_lights_enabled() && matches!(
                        self.dynamic_lights_mode,
                        DynamicLightsMode::PerPixelForwardPlus | DynamicLightsMode::RayTracedHardware
                    ) { 0x2000 } else { 0 })
                    | (if self.dynamic_light_debug { 0x100 } else { 0 })
                    | (if self.tinted_glass_enabled { 0x200 } else { 0 })
                    | (if self.tinted_glass_debug == 1 { 0x400 } else { 0 })
                    | (if self.tinted_glass_debug == 2 { 0x800 } else { 0 })
                    | (promoted_start << 16),
                self.reflection_quality.shader_value()
                    | (u32::from(self.pbr_enabled && self.pbr_cubemaps
                        && self.reflection_quality.pbr_probes_enabled()) << 8),
            ],
            map_ambient: [
                map_ambient[0],
                map_ambient[1],
                map_ambient[2],
                self.rt_samples as f32,
            ],
            baked_sun_direction_strength: [old_toward.x, old_toward.y, old_toward.z, strength],
            baked_sun_radiance: self.world.as_ref()
                .and_then(|world| world.baked_sun_radiance)
                .map_or_else(|| radiance(old), |rgb| [rgb[0], rgb[1], rgb[2], 1.0]),
            original_sun_shadow_view_proj: old_map.map_or(
                Mat4::IDENTITY.to_cols_array_2d(),
                |cache| cache.view_proj.to_cols_array_2d(),
            ),
            original_sun_shadow_params: [
                if self.baked_sun_shadow_map { 1.0 } else { 0.0 },
                old_map.map_or(0.0, |cache| cache.texel_size),
                if old_map.is_some() { 1.0 } else { 0.0 },
                crate::renderer::world_gi_strength(),
            ],
            baked_indirect_adjust: [
                // Residual authored lightmap grading only; realtime ambient
                // is supplied independently via map_ambient.rgb.
                self.baked_indirect_scale,
                self.baked_indirect_saturation,
                self.baked_sun_edge_softness,
                self.baked_sun_direct_limit,
            ],
            baked_indirect_curve: [
                self.baked_indirect_power,
                self.baked_indirect_highlight_preserve,
                baked_shadow_ids[0], baked_shadow_ids[1],
            ],
            baked_sun_debug_mode: [if sun_bake_ready && self.lightmap_signal == 15 && self.sun_override && self.relighting_mode==1 { 3 } else if sun_bake_ready { self.baked_sun_debug_mode } else { 0 }, u32::from(self.baked_sun_cache_active()), u32::from(self.static_sun_lightmap_active()) | (u32::from(self.baked_local_lightmap_active()) << 1) | (u32::from(self.baked_local_shadows && !self.baked_local_lightmap_active()) << 2) | (u32::from(self.static_world_csm_composed()) << 3) | (u32::from(self.baked_sun_removal_contour && self.world.as_ref().is_some_and(|world| world.sun_bake.contour_masks.is_some())) << 4)
                | (u32::from(self.world.as_ref().and_then(|w| w.baked_sun_cache.as_ref())
                    .is_some_and(|c| c.physical_composition_active())) << 5), u32::from(self.has_active_moving_lamp_faces()) | (u32::from(all_local_baked)<<1)
                | (u32::from(self.world.as_ref().and_then(|w| w.baked_sun_cache.as_ref())
                    .is_some_and(|cache| cache.sky_overlay_active()))<<8)
                // Bit 3: the map grade's slope for the fine lamp tiles is in the composed pages.
                | (u32::from(self.world.as_ref().and_then(|w| w.baked_sun_cache.as_ref())
                    .is_some_and(|cache| cache.graded_lamp_detail_active()))<<3)
                // Bit 7: relit environmental stages, independent of sky-cache readiness.
                | (u32::from(self.sun_override && matches!(self.relighting_mode, 1 | 2)) << 7)
                // Bit 6: resident Realtime diffuse sky auxiliary pages.
                | (u32::from(self.fully_realtime_world() && self.sky_world_lighting_strength > 0.0
                    && self.world.as_ref().and_then(|w| w.baked_sun_cache.as_ref())
                        .is_some_and(|cache| cache.realtime_sky_diffuse_active())) << 6)
                // Bit 9: Fully Realtime. The shader never reads authored lightmaps.
                | (u32::from(self.fully_realtime_world()) << 9)
                | (u32::from(self.world.as_ref().and_then(|w|w.baked_sun_cache.as_ref())
                    .is_some_and(|c|c.adaptive_sun_active()))<<10)
                | (u32::from(sun_bake_ready && self.lightmap_signal==15 && self.sun_override && self.relighting_mode==1)<<11)
                | (u32::from(self.world.as_ref().and_then(|w|w.baked_sun_cache.as_ref()).is_some_and(|c|c.adaptive_local_active()))<<15)
                | self.world.as_ref().and_then(|w| w.baked_sun_cache.as_ref()).map_or(0, |c| c.vertex_relight_flags(self.fully_realtime_world()) & if self.fully_realtime_world() && self.sky_world_lighting_strength <= 0.0 && !self.baked_local_lightmap_active() { 0 } else { u32::MAX })
                | (crate::renderer::world_gi_debug() << 16)],
            runtime_sun_direction: {
                let toward = -Vec3::from_array(runtime_light.direction);
                // w: the authored vanilla-sky night blend, plus 2 per 1/64 of rain overcast.
                // Reuse the already-uploaded light settings; no new bind group,
                // per-frame CPU sky texture rewrite, or world pipeline variant.
                [toward.x, toward.y, toward.z,
                    self.vanilla_sky_night_strength() + 2.0 * (self.rain_overcast() * 64.0).round()]
            },
            runtime_sun_radiance: {
                let rgb = radiance(runtime_light);
                let grade = self.map_grade_sun();
                [rgb[0] * grade[0], rgb[1] * grade[1], rgb[2] * grade[2], if runtime_celestial_enabled && self.world.as_ref().is_some_and(|w| !w.source_map) { 1.0 } else { 0.0 }]
            },
            map_minlight: [
                map_minlight[0],
                map_minlight[1],
                map_minlight[2],
                self.dynamic_light_falloff as f32,
            ],
        };
        let settings_bytes = bytemuck::bytes_of(&settings);
        // RT reads its sample count and every consumer the dlight falloff mode from
        // existing padding. The appended live-sun fields share this upload. Always
        // upload the whole struct so changes back to 0 cannot leave stale values.
        let upload_bytes = settings_bytes;
        self.queue
            .write_buffer(&self.lighting_settings_buffer, 0, upload_bytes);
        self.update_legacy_dlight_surface_masks();
    }
}
