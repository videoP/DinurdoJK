//! Environment weather.
use crate::renderer::{
    create_rt_receiver_bind_group, create_shadow_receiver_bind_group,
    create_world_froxel_bind_group, scene, weather, Camera, DynamicModelSurface,
    DynamicWireframeClass, EntityWeather, Renderer, Vec3, NO_WATER_SURFACE,
};

/// Steps of `weather_sun_cut`; the surface shader reads it in the same ones.
const WEATHER_CUT_STEPS: f32 = 64.0;

/// Linear hue of rain clouds, by eye.
const RAIN_CLOUD_HUE: [f32; 3] = [0.92, 0.96, 1.0];

/// The weather's fog thickens with the cube root of the particle amount (`set_snow_fog`); the sun
/// fades through the same thickness, half of it gone at the default amount.
fn weather_sun_cut(particles: f32) -> f32 {
    let left = 0.5f32.powf(particles.max(0.0).cbrt());
    ((1.0 - left) * WEATHER_CUT_STEPS).round() / WEATHER_CUT_STEPS
}

impl Renderer {
    pub(in crate::renderer) fn rebuild_weather_surface_receiver_bind_group(&mut self) {
        self.shadow_resources.receiver_bind_group = create_shadow_receiver_bind_group(
            &self.device,
            &self.shadow_receiver_layout,
            &self.shadow_resources._array_view,
            if self.cascaded_shadow_mode.is_csm() {
                &self.shadow_resources.bevy_sampler
            } else {
                &self.shadow_resources.legacy_sampler
            },
            &self.shadow_resources.sky_array_view,
            &self.shadow_resources.receiver_buffer,
            self.weather.fog.legacy_control_buffer(),
            &self.shadow_resources.weather_height_view,
            &self.shadow_resources.weather_sampler,
            &self.shadow_resources.weather_surface_buffer,
            &self.shadow_resources.forward_cloud,
            &self.shadow_resources.tidewater_receiver,
            &self.shadow_resources.water_caustics,
            &self.shadow_resources.snow_melt_view,
            self.shadow_resources.rain_beads.as_ref().unwrap_or(&self.shadow_resources.snow_melt_fallback),
            &self.shadow_resources.rain_surface,
            &self.shadow_resources.seabed,
        );
        if let Some(rt) = self.ray_traced_shadows.as_mut() {
            rt.receiver_bind_group = create_rt_receiver_bind_group(
                &self.device,
                &self.shadow_resources,
                self.weather.fog.legacy_control_buffer(),
                self.cascaded_shadow_mode,
                &rt.receiver_layout,
                rt.scene(),
                &rt.receiver,
            );
        }
    }

    pub(in crate::renderer) fn advance_surface_wetness(
        &mut self,
        frame_time: f32,
        camera_position: Vec3,
    ) -> bool {
        if self.weather.rain.surface_beads == 2 && self.shadow_resources.rain_beads.is_none() {
            self.shadow_resources.rain_beads = Some(weather::rain_beads::create_tile(&self.device, &self.queue));
            self.rebuild_weather_surface_receiver_bind_group();
        }
        self.weather
            .rain
            .advance_surface_wetness(frame_time, camera_position.to_array())
    }

    /// Wet weather on players, props and the view model (model_weather.wgsl).
    /// Unlike the world surfaces this is pushed every frame rather than only
    /// while the weather uniform is being advanced: the setter compares before it
    /// uploads, so a dry map pays one struct comparison, and a frame where the
    /// rain has just stopped still gets its last update instead of leaving models
    /// permanently wet.
    pub(in crate::renderer) fn update_entity_weather(&mut self) {
        let wetness = self.weather.rain.entity_wetness();
        let weather = if wetness <= weather::RAIN_WETNESS_EPSILON
            && self.dynamic_model_renderer.entity_water.is_empty() {
            EntityWeather::default()
        } else {
            let sun = self.rain_sun();
            EntityWeather {
                sun_direction: [
                    sun.direction[0],
                    sun.direction[1],
                    sun.direction[2],
                    (sun.intensity / 250.0).clamp(0.0, 4.0),
                ],
                sun_radiance: [
                    sun.color[0].max(0.0),
                    sun.color[1].max(0.0),
                    sun.color[2].max(0.0),
                    wetness,
                ],
            }
        };
        self.dynamic_model_renderer
            .set_entity_weather(&self.queue, weather);
    }

    pub(in crate::renderer) fn update_weather_surface_uniform(&self) {
        // The snow ground lights with the shared snow sun; rain takes the scene sun, dimmed by its weather light.
        let sun = if self.surface_deformation.weather_ground() { self.snow_sun() } else { self.rain_sun() };
        let wind = self
            .weather_wind
            .at(self.weather.rain.surface_wetness_last_time);
        self.weather.rain.write_surface_uniform(
            &self.queue,
            &self.shadow_resources.weather_surface_buffer,
            &weather::WeatherSurfaceEnvironment {
                forward_puddle_film: !self.ssr_enabled && !self.weather.rain.fast_post,
                sun_direction: sun.direction,
                sun_color: sun.color,
                sun_intensity: sun.intensity,
                wind,
                has_sky: self
                    .world
                    .as_ref()
                    .is_some_and(|world| world.primary_skybox.is_some()),
                wake: self.weather.rain.wake.events(),
                weather_light: match self.weather_light_value() {
                    weather_light if weather_light > 0.0 => {
                        let (lightmap, vertex) = self.weather_light_baked_in();
                        weather_light + 2.0 * f32::from(u8::from(lightmap) | (u8::from(vertex) << 1))
                    }
                    _ => 0.0,
                },
                // The relit sun arrives dimmed (`relight_direct_fraction`); only the map's own is dimmed here.
                snow_sky_sun_cut: self.snow_ground_sky_rgb8() | if self.sun_override { 0 }
                    else { ((self.weather_sun_cut() * WEATHER_CUT_STEPS).round() as u32) << 24 },
                snow_color_rgb8: {
                    let [r, g, b] = self.ninja_snow_volume.ground_color
                        .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u32);
                    (r | (g << 8) | (b << 16)).max(1)
                },
                snow_melt: if self.surface_deformation.weather_ground() && self.ninja_snow_volume.melt_mask.as_ref()
                    .is_some_and(|mask| mask.view().is_some()) { self.ninja_snow_volume.melt } else { 0 },
            },
        );
    }

    /// Sky color for `r_snowWeatherLight`, peak-normalized RGB8 (0 = none):
    /// the shared snow sky (the relighting sky color resolver, which needs no
    /// relighting, shifted by the snow weather light).
    pub(in crate::renderer) fn snow_ground_sky_rgb8(&self) -> u32 {
        let rain = self.rain_weather_light_wanted();
        let rgb = self.snow_sky_rgb().unwrap_or([0.0; 3]);
        let peak = rgb.into_iter().fold(0.0f32, f32::max);
        let hue = if peak > 1e-6 { rgb.map(|c| c.max(0.0) / peak) } else if rain { [1.0; 3] } else { return 0; };
        // Rain clouds hide most of the sky's own color.
        let hue = if rain { std::array::from_fn(|i| hue[i] + (RAIN_CLOUD_HUE[i] - hue[i]) * 0.7) } else { hue };
        let [r, g, b] = hue.map(|c| (c * 255.0).round() as u32);
        (r | (g << 8) | (b << 16)).max(1)
    }

    /// The part of the direct sun the falling snow or sand takes while Weather light is on, from its
    /// particle amount (`r_snowFlakeDensity`, `r_sandDensity`): none without particles, half at the
    /// default 1, about nine tenths in the heaviest weather. In steps, so a slider drag does not
    /// recompose the lightmap for changes nobody can see.
    pub(in crate::renderer) fn weather_sun_cut(&self) -> f32 {
        if self.weather_light_value() <= 0.0 { return 0.0; }
        weather_sun_cut(if self.surface_deformation.weather_ground() { self.weather.snow.flake_density } else {
            match self.weather.rain.intensity {
                crate::renderer::RainIntensity::Light => 0.3,
                crate::renderer::RainIntensity::Rain => 1.0,
                crate::renderer::RainIntensity::Heavy => 2.5,
            }
        })
    }

    /// `r_rainWeatherLight` while rain falls. Snow and sand ground have their own.
    pub(in crate::renderer) fn rain_weather_light_wanted(&self) -> bool {
        let rain = &self.weather.rain;
        rain.enabled && rain.weather_light && rain.density_scale > 0.001 && !self.weather_snow_ground_wanted()
    }

    /// Weather light as the shaders read it, of the weather on screen: 0 off, else 1 + the sky
    /// contribution. Rain leaves rooms the sky does not reach as the map lights them.
    pub(in crate::renderer) fn weather_light_value(&self) -> f32 {
        if self.surface_deformation.weather_ground() { return self.ninja_snow_volume.weather_light_value(); }
        if self.rain_weather_light_wanted() && !self.ninja_snow_volume.weather_light_waiting { 2.0 } else { 0.0 }
    }

    /// The sun on wet surfaces and drops. The relit sun arrives dimmed already.
    fn rain_sun(&self) -> scene::DirectionalSun {
        let mut sun = self.active_sun();
        if !self.sun_override { sun.intensity *= 1.0 - self.weather_sun_cut(); }
        sun
    }

    /// How far rain clouds cover the map's own sky box, 0..1.
    pub(in crate::renderer) fn rain_overcast(&self) -> f32 {
        if self.sky_backend != 0 || !self.rain_weather_light_wanted() { return 0.0; }
        (self.weather_sun_cut() * 2.0).min(1.0)
    }

    /// World shadows decide per pixel where rain dims the map's sun, so every lightmapped stage
    /// needs the surface shader's weather light.
    pub(in crate::renderer) fn rain_weather_light_in_shader(&self) -> bool {
        self.rain_weather_light_wanted() && self.cascaded_shadows_enabled && !self.sun_override
    }

    /// Uploads the rain's weather light when it changes, also when it ends with the rain.
    pub(in crate::renderer) fn sync_rain_weather_light(&mut self) {
        let state = (self.rain_weather_light_wanted() && self.weather_light_value() > 0.0)
            .then(|| (self.snow_ground_sky_rgb8(), self.weather_sun_cut().to_bits(), self.rain_overcast().to_bits()));
        if self.weather.rain.weather_light_shown == state { return; }
        self.weather.rain.weather_light_shown = state;
        self.update_weather_surface_uniform();
        self.update_lighting_settings();
    }

    /// `r_snowWeatherLight` for lightgrid-lit models: the sky hue the BSP
    /// `snow_light_sky_hue` decodes from `snow_ground_sky_rgb8` (luminance-
    /// normalized, neutral when no sky color) and the weather field that tells
    /// which models stand under the sky, or None when Weather light is off.
    pub(in crate::renderer) fn entity_weather_light(&self) -> Option<super::super::models::types::EntityWeatherLight> {
        let weather_light = self.weather_light_value();
        if weather_light <= 0.0 { return None; }
        let packed = self.snow_ground_sky_rgb8();
        let rgb = [packed & 255, (packed >> 8) & 255, (packed >> 16) & 255].map(|c| c as f32 / 255.0);
        let y = jka_render_core::light::light_luminance(rgb);
        Some(super::super::models::types::EntityWeatherLight {
            hue: if y > 1e-4 { rgb.map(|c| c / y) } else { [1.0; 3] },
            contribution: weather_light - 1.0,
            map_sun_cut: (!self.sun_override).then(|| self.weather_sun_cut()),
            field: self.weather.rain.shared_field().cloned(),
        })
    }

    /// Feeds everyone who may wade (the local player and any player models in the
    /// scene) to the puddle wake tracker. Runs only while puddles exist.
    pub(in crate::renderer) fn update_wake(
        &mut self,
        camera: &Camera,
        player_position: Option<Vec3>,
        dynamic_models: &[DynamicModelSurface],
    ) {
        if self.weather.rain.puddle_amount <= 10.0 * weather::RAIN_PUDDLE_EPSILON
            && self.weather.rain.wake.events().is_empty()
        {
            return;
        }
        let sole = |origin: Vec3| origin - Vec3::Y * weather::wake::FEET_BELOW_ORIGIN;
        let local = player_position.map(sole);
        let mut people: Vec<(u32, Vec3)> = Vec::new();
        if let Some(feet) = local {
            people.push((u32::MAX, feet));
        }
        for surface in dynamic_models {
            if surface.wireframe_class != DynamicWireframeClass::Player {
                continue;
            }
            let Some(origin) = surface.lighting_origin else {
                continue;
            };
            let id = u32::from(surface.entity_num);
            if people.iter().any(|(seen, _)| *seen == id) {
                continue;
            }
            let feet = sole(Vec3::from_array(scene::render_position(origin)));
            // The local player's own model is submitted in third person.
            if local.is_some_and(|local| local.distance_squared(feet) < 30.0 * 30.0) {
                continue;
            }
            people.push((id, feet));
        }
        self.weather.rain.update_wake(camera.position, people);
    }

    /// Idle Studio scenes release their cascaded shadow arrays; a drawn scene
    /// restores them. Everything that samples the arrays is rebound.
    pub(in crate::renderer) fn set_shadow_arrays_parked(&mut self, parked: bool) {
        if !self.shadow_resources.set_parked(&self.device, parked) {
            return;
        }
        self.rebuild_weather_surface_receiver_bind_group();
        self.rebuild_world_froxel_bind_group();
    }

    /// `r_shadowMapSize`: recreate the sun cascade arrays at the new edge and
    /// rebind like parking does. Cached cascades and the authored-sun map recapture.
    pub(in crate::renderer) fn set_shadow_map_size(&mut self, size: u32) {
        let size = size.clamp(512, 4096).next_power_of_two().min(self.device.limits().max_texture_dimension_2d);
        if !self.shadow_resources.set_size(&self.device, size) {
            return;
        }
        self.rebuild_weather_surface_receiver_bind_group();
        self.rebuild_world_froxel_bind_group();
        self.update_lighting_settings();
    }

    pub(in crate::renderer) fn ensure_weather_occlusion(&mut self) {
        let Some((weather_height_view, rain_surface)) = self
            .weather
            .rain
            .ensure_occlusion(&self.device, &self.queue)
        else {
            return;
        };
        self.shadow_resources.weather_height_view = weather_height_view;
        self.shadow_resources.rain_surface = rain_surface;
        {
            let weather = &mut self.weather;
            weather.snow.rebuild_collision_bind_group(
                &self.device,
                weather.rain.collision_view(),
                &weather.rain.gpu.air_gap_view,
                &weather.rain.gpu.wind_noise_view,
                &weather.rain.gpu.wind_noise_sampler,
            );
            weather.wind_visuals.rebuild_field_bind_group(
                &self.device,
                weather.rain.collision_view(),
                &weather.rain.gpu.wind_noise_view,
                &weather.rain.gpu.wind_noise_sampler,
            );
            weather.ground_debris.rebuild_field_bind_group(
                &self.device,
                weather.rain.collision_view(),
                &weather.rain.gpu.wind_noise_view,
                &weather.rain.gpu.wind_noise_sampler,
            );
        }
        self.rebuild_weather_surface_receiver_bind_group();
        self.rebuild_post_bind_group();
        self.rebuild_world_froxel_bind_group();
    }

    pub(in crate::renderer) fn world_froxel_bind_group_for(&self, world: &crate::renderer::WorldGpu) -> wgpu::BindGroup {
        create_world_froxel_bind_group(
            &self.device,
            &self.weather.fog.resources.layout,
            &self.weather.fog.resources.uniform_buffer,
            &self.weather.fog.resources.buffer,
            &self.shadow_resources._array_view,
            &self.shadow_resources.sky_array_view,
            &world.light_buffer,
            &world._cluster_buffer,
            &self.lighting_settings_buffer,
            &world.local_shadows.cube_view,
            &world.local_shadows.sampler,
            &self.weather.rain.gpu.wind_noise_view,
            &self.weather.rain.gpu.wind_noise_sampler,
            self.ninja_snow_volume.open_sky_view().unwrap_or(&self.weather.fog.resources.no_open_sky),
            &self.weather.fog.resources.open_sky_sampler,
        )
    }

    pub(in crate::renderer) fn rebuild_world_froxel_bind_group(&mut self) {
        if let Some(world) = self.world.as_ref() {
            let group = self.world_froxel_bind_group_for(world);
            if let Some(world) = self.world.as_mut() {
                world.froxel_bind_group = Some(group);
            }
        }
    }

    /// Hybrid decides "under water" and the underwater cull from the rasterized wave over the eye, not the flat BSP plane.
    pub(in crate::renderer) fn hybrid_wave_surface_active(&self) -> bool {
        // Tidewater classifies the eye by its camera water query readback.
        if self.ocean_enabled && self.ocean_settings.backend == 4 {
            return self.ocean.as_ref().is_some_and(|gpu| gpu.backend() == 4);
        }
        self.ocean_enabled
            && self.ocean_settings.backend == 2
            && self.ocean.as_ref().is_some_and(|gpu| gpu.backend() != 0)
            && (self.ocean_settings.ninja_requested() || self.ocean_settings.blue_water_adapter)
    }

    /// Promoted pool whose footprint (and outline) lies over `eye`; where several
    /// stack, the one whose plane is closest to the eye.
    pub(in crate::renderer) fn promoted_pool_over(&self, eye: Vec3) -> Option<usize> {
        let world = self.world.as_ref()?;
        world
            .ocean_surfaces
            .iter()
            .enumerate()
            .filter(|(slot, s)| {
                eye.x >= s.minimum[0] && eye.x <= s.maximum[0]
                    && eye.z >= s.minimum[1] && eye.z <= s.maximum[1]
                    && (!world.ocean_masks.is_masked(*slot) || world.ocean_masks.contains(*slot, [eye.x, eye.z]))
            })
            .min_by(|a, b| (a.1.plane_height - eye.y).abs().total_cmp(&(b.1.plane_height - eye.y).abs()))
            .map(|(slot, _)| slot)
    }

    /// `hybridwave` command: settings summary plus the last ~600 frames of
    /// classification, written next to the screenshot the command also queues.
    pub(in crate::renderer) fn write_hybrid_wave_dump(&self, path: &std::path::Path) {
        use std::fmt::Write as _;
        let s = &self.ocean_settings;
        let mut header = String::new();
        let _ = writeln!(header, "DinurdoJK hybridwave dump");
        let _ = writeln!(header, "exe: {:?}", std::env::current_exe().ok());
        let _ = writeln!(header, "backend={} underwater_mode={} adapter={} hybrid_active={}",
            s.backend, s.blue_water_underwater_mode, s.blue_water_adapter,
            self.hybrid_wave_surface_active());
        let _ = writeln!(header, "waves: {:?}", s.blue_water_waves);
        let _ = writeln!(header, "underwater_cull_distance={} absorption_distance={}",
            s.underwater_cull_distance(), s.optics.absorption_distance());
        let _ = writeln!(header, "sky_extend={} sky_infinite={} extension_mask={:#b}",
            self.ocean_sky_extend, self.ocean_sky_infinite, self.ocean_extension_mask);
        let _ = writeln!(header, "now: eye_wave_slot={:?} offset={} correction={:?} camera_water_surface={}",
            self.eye_wave_slot, self.eye_wave_offset, self.eye_wave_correction, self.camera_water_surface);
        let _ = writeln!(header, "water_boxes ({}):", self.water_boxes.len());
        for (i, volume) in self.water_boxes.iter().enumerate() {
            let _ = writeln!(header, "  [{i}] {volume:?}");
        }
        if let Some(world) = &self.world {
            let _ = writeln!(header, "promoted surfaces ({}):", world.ocean_surfaces.len());
            for (i, surface) in world.ocean_surfaces.iter().enumerate() {
                let _ = writeln!(header, "  [{i}] {surface:?} masked={}", world.ocean_masks.is_masked(i));
            }
        }
        match self.eye_wave_log.write(path, &header) {
            Ok(()) => println!("[HYBRIDWAVE] wrote {}", path.display()),
            Err(error) => eprintln!("[HYBRIDWAVE] could not write {}: {error}", path.display()),
        }
    }

    /// Refreshes `eye_wave_slot` / `eye_wave_offset` from the latest probe sample.
    /// Zero (the flat plane) whenever Hybrid is not classifying by waves.
    pub(in crate::renderer) fn refresh_eye_wave_offset(&mut self, eye: Vec3) {
        let lakes = self.ocean_enabled && self.ocean_settings.backend == 3;
        let slot = (lakes || self.hybrid_wave_surface_active()).then(|| self.promoted_pool_over(eye)).flatten();
        self.eye_wave_slot = slot;
        let sample = slot.and_then(|slot| self.ocean.as_ref()?.eye_wave_sample(slot));
        self.eye_wave_offset = sample.map_or(0.0, |s| s.offset());
        self.eye_wave_correction = sample.map(|s| s.correction());
    }

    /// One classification of the camera against the water for every consumer (`CameraWater`), from the same
    /// eye solve `refresh_water_boxes` reads. Run after it, with the frame's render size.
    pub(in crate::renderer) fn classify_camera_water(&mut self, camera: &Camera, width: u32, height: u32) {
        self.camera_water = if self.camera_water_surface > NO_WATER_SURFACE {
            crate::renderer::CameraWater::Submerged
        } else {
            self.camera_clear_of_water(camera, width, height)
                .map_or(crate::renderer::CameraWater::Unknown, |clear| match clear {
                    Some(slot) => crate::renderer::CameraWater::Air { slot },
                    None => crate::renderer::CameraWater::Near,
                })
        };
    }

    /// None without a fresh eye solve; else the pool when the near plane clears its surface by the sea's
    /// possible rise since the solve plus the camera's drift across slopes up to `eye_wave::MAX_SLOPE`.
    fn camera_clear_of_water(&self, camera: &Camera, width: u32, height: u32) -> Option<Option<usize>> {
        let slot = self.eye_wave_slot?;
        let ocean = self.ocean.as_ref()?;
        let sample = ocean.eye_wave_sample(slot)?;
        let rise_m = ocean.eye_wave_rise_m(&sample)?;
        let plane = self.world.as_ref()?.ocean_surfaces.get(slot)?.plane_height;
        let eye = camera.position;
        let drift = ((eye.x - sample.eye_xz[0]).powi(2) + (eye.z - sample.eye_xz[1]).powi(2)).sqrt();
        let margin = crate::ocean::near_plane_reach(camera, width, height)
            + rise_m * crate::ocean::OCEAN_UNITS_PER_METER
            + crate::ocean::eye_wave::MAX_SLOPE * drift;
        Some((eye.y - (plane + sample.offset()) > margin).then_some(slot))
    }

    /// Collects this frame's water volumes (authored oceans first, then promoted
    /// BSP water not already covered by one) and finds the surface above the camera.
    /// Shared by the ocean optics, the rain (which must stop at the surface) and the
    /// cloud composite (which must be seen through it).
    pub(in crate::renderer) fn refresh_water_boxes(&mut self, eye: Vec3) {
        let mut boxes = std::mem::take(&mut self.water_boxes);
        boxes.clear();
        for a in &self.authored_ocean_definitions {
            if boxes.len() == crate::ocean::optics::MAX_VOLUMES {
                break;
            }
            boxes.push(crate::ocean::WaterVolume {
                minimum: [a.mins[0], a.mins[2], -a.maxs[1]],
                maximum: [a.maxs[0], a.height, -a.mins[1]],
                mask_slot: None,
            });
        }
        if let Some(world) = &self.world {
            // `slot` is the index baked into the clipmap, which is what the
            // outline masks are keyed by (ocean_surfaces is pushed in slot order).
            for (slot, s) in world.ocean_surfaces.iter().enumerate() {
                if boxes.len() == crate::ocean::optics::MAX_VOLUMES {
                    break;
                }
                let centre = [
                    (s.minimum[0] + s.maximum[0]) * 0.5,
                    s.plane_height,
                    (s.minimum[1] + s.maximum[1]) * 0.5,
                ];
                if self
                    .authored_ocean_definitions
                    .iter()
                    .any(|a| a.contains_render_point(centre))
                {
                    continue;
                }
                boxes.push(crate::ocean::WaterVolume {
                    minimum: [s.minimum[0], world.ocean_bottoms[slot], s.minimum[1]],
                    maximum: [s.maximum[0], s.plane_height, s.maximum[1]],
                    mask_slot: world.ocean_masks.is_masked(slot).then_some(slot as u8),
                });
            }
        }
        // The camera is submerged only inside the real outline: standing in the
        // hollow of an island ring is inside the box but not in the water.
        let no_masks = crate::ocean::OceanMasks::default();
        let masks = self.world.as_ref().map_or(&no_masks, |world| &*world.ocean_masks);
        // Waves move the top to `plane + offset`; the brush bottom stays fixed.
        let wave_offset = self.eye_wave_offset;
        let eye_point = eye.to_array();
        let mut surface = boxes
            .iter()
            .filter(|volume| volume.contains_displaced(eye_point, masks, wave_offset))
            .map(|volume| volume.maximum[1])
            .fold(NO_WATER_SURFACE, f32::max);
        // A camera beyond a sky-connected water edge is still inside the
        // *rendered* ocean's underwater medium. Keep the original volume boxes
        // untouched; this is an independent rendering/optics classification.
        if self.ocean_sky_extend {
            if let Some(world) = self.world.as_ref() {
                for (slot, region) in world.ocean_sky_regions.iter().enumerate() {
                    let (Some(region), Some(ocean)) = (region.as_ref(), world.ocean_surfaces.get(slot)) else {
                        continue;
                    };
                    if self.ocean_extension_active(slot)
                        && eye.y >= world.ocean_bottoms[slot]
                        && eye.y - wave_offset <= ocean.plane_height && region.contains([eye.x, eye.z]) {
                        surface = surface.max(ocean.plane_height);
                    }
                }
            }
        }
        self.camera_water_surface = surface;
        self.water_boxes = boxes;
    }

    pub(in crate::renderer) fn prepare_wind_visuals_frame(&mut self, frame_time: f32) {
        if !self.weather.wind_visuals.active() {
            return;
        }
        self.weather
            .wind_visuals
            .ensure_render_pipelines(&mut self.pipeline_jobs, &self.device);
        // TaystJK/Raven weather particles are explicitly outside-only. Reuse the
        // existing heightfield rather than introducing another indoor/outdoor cache.
        self.ensure_weather_occlusion();
        let occlusion = match &self.weather.rain.occlusion {
            weather::WeatherOcclusionCache::Ready(info) => Some(*info),
            weather::WeatherOcclusionCache::Pending(_)
            | weather::WeatherOcclusionCache::Building(_)
            | weather::WeatherOcclusionCache::Unavailable => None,
        };
        self.weather.wind_visuals.prepare(
            &self.queue,
            frame_time,
            self.weather_wind,
            occlusion,
            self.ocean_enabled && self.camera_water_surface > NO_WATER_SURFACE,
        );
    }

    pub(in crate::renderer) fn prepare_ground_debris_frame(&mut self, camera: &Camera, frame_time: f32) {
        if !self.weather.ground_debris.active() { return; }
        self.ensure_weather_occlusion();
        let occlusion = match &self.weather.rain.occlusion {
            weather::WeatherOcclusionCache::Ready(info) => Some(*info),
            _ => None,
        };
        let frame = weather::GroundDebrisFrame {
            camera: camera.position,
            frame_time,
            viewport_height: self.targets.render_size.1,
            wind: self.weather_wind,
            occlusion,
            sun_intensity: self.rain_sun().intensity,
            encoded_light: self.jk2_legacy_color,
        };
        self.weather.ground_debris.prepare(&mut self.pipeline_jobs, &self.device, &self.queue, &frame);
    }

    pub(in crate::renderer) fn prepare_rain_frame(&mut self, camera: &Camera, frame_time: f32) {
        self.weather
            .rain
            .ensure_render_pipelines(&mut self.pipeline_jobs, &self.device);
        self.ensure_weather_occlusion();
        let sun = self.rain_sun();
        // The grid still holds the map's full sun: dim it by about its share of open-air light.
        // 24 bits fit a float exactly.
        let sky = if self.rain_weather_light_wanted() { (self.snow_ground_sky_rgb8() & 0xff_ffff) as f32 } else { 0.0 };
        self.weather.rain.light_grid_look = [0.9 * (1.0 - 0.6 * self.weather_sun_cut()), f32::from(self.jk2_legacy_color), sky];
        let world = self.world.as_ref();
        self.weather.rain.ripple_surface = world.is_some_and(|w| !w.vanilla_rain_planes.is_empty())
            || (self.ocean_enabled && matches!(self.ocean_settings.backend, 3 | 4));
        self.weather.rain.update_contacts(
            &self.queue,
            [camera.position.x, camera.position.z],
            world.is_some_and(|w| !w.inline_models.is_empty()),
            |min, cells| {
                let Some(world) = world else { return; };
                let span = weather::field::CONTACT_SIDE as f32 * weather::field::CONTACT_STEP;
                for model in &world.inline_models {
                    let Some(pose) = model.uploaded.unwrap_or_else(|| {
                        Some(crate::renderer::InlineModelInstance::compiled(model.model))
                    }) else { continue; };
                    if pose.is_portal_entity { continue; }
                    if model.coarse_batches.first().and_then(|&i| world.coarse_batches.get(i))
                        .is_some_and(|batch| batch.bounds_max[0] < min[0] || batch.bounds_min[0] > min[0] + span
                            || batch.bounds_max[2] < min[1] || batch.bounds_min[2] > min[1] + span) {
                        continue;
                    }
                    for range in &model.rain_ranges {
                        for tri in model.base[range.clone()].chunks_exact(3) {
                            let points = [0, 1, 2].map(|i| {
                                let [x, y, z] = pose.transform_point(tri[i].position);
                                [x, -z, y]
                            });
                            weather::field::rasterize_rain_contact(min, cells, points);
                        }
                    }
                }
            },
        );
        self.weather.rain.prepare_frame(
            &self.queue,
            camera,
            frame_time,
            self.previous_frame_time,
            self.targets.render_size,
            self.weather_wind,
            sun.direction,
            sun.color,
            sun.intensity,
            // Promoted ocean volumes supplement the authored water contact grid.
            if self.ocean_enabled {
                &self.water_boxes
            } else {
                &[]
            },
            &self
                .world
                .as_ref()
                .map_or_else(Default::default, |world| std::sync::Arc::clone(&world.ocean_masks)),
            self.ocean_enabled && self.camera_water_surface > NO_WATER_SURFACE,
        );
        // RainyGlass receives the same instantaneous weather gust/veer as the
        // rain particles. It transforms that wind into lens space and applies it
        // only to local droplet/rivulet flow; the authored mask itself stays put.
        self.weather.rain.prepare_lens_glass(
            &mut self.pipeline_jobs,
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            self.config.format,
            frame_time,
            camera,
            self.weather_wind,
            self.weather_assets.as_mut(),
        );
    }

    pub(in crate::renderer) fn prepare_snow_frame(&mut self, camera: &Camera, frame_time: f32) {
        self.weather
            .snow
            .ensure_render_pipeline(&mut self.pipeline_jobs, &self.device);
        self.ensure_weather_occlusion();
        let occlusion = match &self.weather.rain.occlusion {
            weather::WeatherOcclusionCache::Ready(info) => Some(*info),
            weather::WeatherOcclusionCache::Pending(_)
            | weather::WeatherOcclusionCache::Building(_)
            | weather::WeatherOcclusionCache::Unavailable => None,
        };
        let sun = self.snow_sun();
        self.weather.snow.prepare_frame(
            &self.queue,
            camera,
            frame_time,
            self.previous_frame_time,
            self.targets.render_size.1,
            self.weather_wind,
            occlusion,
            sun.color,
            sun.intensity,
            // The picked hue at full brightness; the ground keeps the exact colour.
            weather::full_brightness(self.ninja_snow_volume.ground_color),
        );
    }
}
