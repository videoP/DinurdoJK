//! What the camera sees under water (r_underwaterEffects): the stock screen tint, or Tidewater's medium.
//! The Tidewater ocean composites its own; `ocean::water_medium` covers lakes and stock water, and
//! river_underwater.slang the rivers. Hybrid keeps Blue Water's view.
use crate::ocean::water_medium::{self, CameraMedium, Light, Medium, WaterMedium};
use crate::renderer::{Renderer, NO_WATER_SURFACE};
use glam::Vec3;

const JOB: &str = "water-medium";
const CONTENTS_LAVA: i32 = 0x2;
const CONTENTS_WATER: i32 = 0x4;
const CONTENTS_FOG: i32 = 0x8;
const CONTENTS_SLIME: i32 = 0x0002_0000;

/// Which renderer owns the water around the eye.
#[derive(Clone, Copy, PartialEq)]
enum Water { Stock, Ocean, River }

impl Renderer {
    pub(in crate::renderer) fn tidewater_underwater_effects(&self) -> bool {
        self.ocean_settings.underwater_effects != water_medium::VANILLA
    }

    /// Compiles the medium on a worker as soon as a map is up, so the first dive finds it ready.
    pub(in crate::renderer) fn ensure_water_medium(&mut self) {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        if self.world.is_none() || !self.tidewater_underwater_effects() {
            if self.water_medium.take().is_none() { self.pipeline_jobs.cancel_slot(JOB, 0); }
            return;
        }
        let config = (self.msaa_samples, self.scene_format());
        if self.water_medium.as_ref().is_some_and(|medium| medium.config() == config)
            || self.water_medium_failed == Some(config) { return; }
        self.water_medium = None;
        let key = PipelineJobKey::new(JOB, 0, hash_config(&config));
        match self.pipeline_jobs.take_ready::<Result<WaterMedium, String>>(key) {
            Some(Ok(medium)) => self.water_medium = Some(medium),
            Some(Err(error)) => {
                eprintln!("[WATER] Tidewater underwater view unavailable, using the vanilla tint: {error}");
                self.water_medium_failed = Some(config);
            }
            None if self.pipeline_jobs.is_compiling(key) => {}
            None if self.pipeline_jobs.is_failed(key) => self.water_medium_failed = Some(config),
            None => {
                let device = self.device.clone();
                self.pipeline_jobs.request(key, "underwater view", move || WaterMedium::new(&device, config.1, config.0));
            }
        }
    }

    /// Classifies the water at the camera, then sets the vanilla tint or this frame's medium.
    /// Call after `refresh_water_boxes` whenever the ocean renders.
    pub(in crate::renderer) fn refresh_camera_medium(
        &mut self, eye: Vec3, ocean_owners: crate::ocean::OceanSlotMask, render_ocean: bool,
    ) {
        self.ensure_water_medium();
        let promoted = (render_ocean && self.camera_water_surface > NO_WATER_SURFACE)
            .then_some(self.camera_water_surface);
        let (contents, stock_surface) = self.camera_contents(eye);
        let water = if promoted.is_some() || contents & CONTENTS_WATER != 0 && self.eye_in_promoted_pool(eye, ocean_owners) {
            Some(Water::Ocean)
        } else if contents & CONTENTS_WATER == 0 {
            None
        } else if self.eye_in_promoted_river(eye) {
            Some(Water::River)
        } else {
            Some(Water::Stock)
        };
        let tidewater = self.tidewater_underwater_effects();
        let backend = self.ocean_settings.backend;
        let surface = match water {
            Some(Water::Ocean) if backend == 3 => promoted,
            Some(Water::Stock) => stock_surface,
            _ => None,
        };
        self.camera_medium = None;
        if let Some(surface) = surface.filter(|_| self.water_medium.is_some()) {
            let light = self.water_light(eye);
            let lake = water == Some(Water::Ocean);
            let medium = match self.ocean.as_ref().filter(|_| lake) {
                Some(ocean) => Medium::lake(&self.ocean_settings, &ocean.lake_at(eye, surface), self.lake_body_light(&light), &light),
                None => Medium::tidewater(&self.ocean_settings, &light),
            };
            self.camera_medium = Some(CameraMedium { medium, to_sun: light.to_sun, surface, lake });
        }
        // The tint: chosen, or standing in for a medium that is compiling or failed.
        let tinted = match water {
            None => false,
            Some(Water::Ocean) if backend == 2 => false,
            Some(Water::Stock) => self.camera_medium.is_none(),
            Some(Water::Ocean) if backend == 3 => !tidewater || surface.is_some() && self.camera_medium.is_none(),
            Some(_) => !tidewater,
        };
        let tint = self.screen_tint(contents, tinted);
        self.set_vanilla_water_tint(tint);
    }

    /// TaystJK CG_Draw2DScreenTints: lava, then slime, then water.
    fn screen_tint(&self, contents: i32, water: bool) -> Option<[f32; 4]> {
        let video = &self.ui_state.video;
        let time = self.vanilla_water_tint_time_ms
            .filter(|_| video.draw_2d && video.draw_screen_tints && !video.skip_ui)?;
        // WAVE_FREQUENCY = 0.4 Hz.
        let phase = time as f32 * 0.001 * 0.4 * std::f32::consts::TAU;
        if contents & CONTENTS_LAVA != 0 {
            return Some([0.7, 0.0, 0.0, 0.5 + 0.15 * phase.sin()]);
        }
        if contents & CONTENTS_SLIME != 0 {
            let color = crate::renderer::slime_color();
            return Some([color[0], color[1], color[2], 0.4 + 0.1 * phase.sin()]);
        }
        water.then(|| [0.0, 0.2, 0.4, 0.1 + 0.025 * phase.sin()])
    }

    /// Contents at refdef.vieworg, not at the player origin or waterlevel, and the height of the water's
    /// surface when that is water. Fog counts as neither lava, slime nor water.
    fn camera_contents(&mut self, eye: Vec3) -> (i32, Option<f32>) {
        use jka_movement::TraceWorld;
        let wanted = self.water_medium.is_some();
        let Some(world) = self.world.as_mut().filter(|world| !world.source_map) else { return (0, None) };
        let Some(collision) = world.view_contents_collision.as_mut() else { return (0, None) };
        let at = crate::scene::jka_position(eye.to_array());
        let mut probe = |z: f32| collision.point_contents([at[0], at[1], z], jka_movement::ENTITY_NONE);
        let mut contents = probe(at[2]);
        // CONTENTS_SLIME is 0x20000; CONTENTS_FOG (0x8) is not slime.
        if contents & CONTENTS_FOG != 0 { contents &= !CONTENTS_WATER; }
        // JKA's up axis is the renderer's, so the height needs no conversion.
        let surface = (wanted && contents & (CONTENTS_WATER | CONTENTS_LAVA | CONTENTS_SLIME) == CONTENTS_WATER)
            .then(|| water_medium::surface_above(at[2], probe));
        (contents, surface)
    }

    fn eye_in_promoted_pool(&self, eye: Vec3, owners: crate::ocean::OceanSlotMask) -> bool {
        self.world.as_ref().is_some_and(|world| world.ocean_surfaces.iter().enumerate().any(|(slot, surface)| {
            slot < crate::ocean::OCEAN_MAX_SURFACES && owners & (1 << slot) != 0
                && eye.y <= surface.plane_height
                && world.ocean_bottoms.get(slot).is_some_and(|bottom| eye.y >= *bottom)
                && eye.x >= surface.minimum[0] && eye.x <= surface.maximum[0]
                && eye.z >= surface.minimum[1] && eye.z <= surface.maximum[1]
                && world.ocean_masks.contains(slot, [eye.x, eye.z])
        }))
    }

    fn eye_in_promoted_river(&self, eye: Vec3) -> bool {
        let at = crate::scene::jka_position(eye.to_array());
        self.world.as_ref().is_some_and(|world| world.river_tint_plans.iter().any(|plan| {
            if !plan.replace || !self.live_rivers.iter().any(|r| r.id == plan.id && r.promotion_active)
                || plan.dx <= 0.0 { return false; }
            let x = ((at[0] - plan.corner[0]) / plan.dx).floor();
            let y = ((at[1] - plan.corner[1]) / plan.dx).floor();
            if x < 0.0 || y < 0.0 || x >= plan.dims[0] as f32 || y >= plan.dims[1] as f32 {
                return false;
            }
            plan.cells.get(y as usize * plan.dims[0] as usize + x as usize)
                .is_some_and(|cell| cell.wet && at[2] >= cell.bed && at[2] <= cell.level)
        }))
    }

    /// Sun and sky light at the eye. The map's light grid says how much of its sun reaches here and what else
    /// does, as the rivers read it. Under a relit sky dimmer than the map's sun the grid is dimmed with it.
    fn water_light(&self, eye: Vec3) -> Light {
        use jka_render_core::light::light_luminance;
        let sun = self.river_scene_sun();
        let to_sun = sun.map_or(Vec3::Y, |sun| Vec3::from_array(crate::scene::render_position(sun.toward_light)));
        let sun_color = sun.filter(|_| to_sun.y > 0.0).map_or(Vec3::ZERO, |sun| Vec3::from_array(sun.color));
        let relit = self.sun_override || matches!(self.sky_backend, 1 | 2);
        let world = self.world.as_ref();
        let map_sun = world.and_then(|world| world.sun).map_or(0.0, |sun| light_luminance(sun.color) * sun.intensity);
        let grid = world.and_then(|world| world.entity_light_grid.as_ref());
        let sample = grid.and_then(|grid| grid.sample_classic_entity_light(crate::scene::jka_position(eye.to_array())));
        let baked = grid.and_then(|grid| grid.map_toward_sun());
        let (mut sky, mut share) = (Vec3::splat(0.3), if map_sun > 0.0 || relit { 1.0 } else { 0.0 });
        if let Some(mut light) = sample {
            if let Some(toward) = baked.filter(|_| map_sun > 0.0) {
                share = (light_luminance(light.baked_sun) / map_sun).clamp(0.0, 1.0);
                // Gain zero: strip the baked sun, `sun` is the live one.
                light.relight_sun(toward, toward, [0.0; 3]);
            }
            sky = (Vec3::from_array(light.ambient)
                + Vec3::from_array(light.directed) * light.direction[1].max(0.0)) / 255.0;
        }
        if relit && map_sun > 0.0 {
            sky *= (light_luminance(sun_color.to_array()) * 255.0 / map_sun).clamp(0.05, 1.0);
        }
        Light { to_sun, sun: sun_color * std::f32::consts::PI * share, sky, sun_share: if sun_color == Vec3::ZERO { 0.0 } else { share } }
    }

    /// Towards the sun, for fish shadows outside Tidewater. None when no sun shines.
    pub(in crate::renderer) fn fish_shadow_sun(&self) -> Option<Vec3> {
        let to_sun = Vec3::from_array(crate::scene::render_position(self.river_scene_sun()?.toward_light));
        crate::ocean::sun_slope(to_sun.to_array()).map(|_| to_sun)
    }

    /// The sun's part of the light on level ground at `at`: how dark a shadow there is at most.
    pub(in crate::renderer) fn fish_shadow_strength(&self, at: Vec3) -> f32 {
        use jka_render_core::light::light_luminance;
        let light = self.water_light(at);
        let sun = light_luminance(light.sun.to_array()) / std::f32::consts::PI * light.to_sun.y.max(0.0);
        // As much as Tidewater's own fish shadows take (tw_receiver_host.slang `lifeShade`).
        (sun / (sun + light_luminance(light.sky.to_array())).max(1e-4)).min(0.75)
    }

    /// Light on the lake's own color: under a native sky its surface dims that color with the daylight
    /// (lake.slang `water_body_light`); otherwise the color is as set.
    fn lake_body_light(&self, light: &Light) -> Vec3 {
        let native_sky = (self.sun_override || self.sky_backend == 1) && self.blue_water_sky.is_some() || self.sky_backend == 2;
        if !native_sky { return Vec3::ONE; }
        (light.sky + light.sun / std::f32::consts::PI * light.to_sun.y.max(0.0)).min(Vec3::ONE)
    }
}
