//! What the camera sees under water (r_underwaterEffects): the stock screen tint, or Tidewater's medium.
//! The Tidewater ocean composites its own; `ocean::water_medium` covers the Ninja ocean, lakes and
//! stock water, and river_underwater.slang the rivers. `ocean::water_medium` also draws the dive
//! lamp (r_tidewaterDiveLamp) wherever the water does not light itself with it, over the vanilla tint too.
//! The waterline on the lens and the droplets after surfacing (r_tidewaterAB 8 and 256) belong to the Tidewater view
//! in every water.
use crate::ocean::water_medium::{self, CameraMedium, Light, Medium, WaterMedium};
use crate::renderer::{Renderer, NO_WATER_SURFACE};
use glam::Vec3;

const JOB: &str = "water-medium";
const CONTENTS_LAVA: i32 = 0x2;
const CONTENTS_WATER: i32 = 0x4;
const CONTENTS_FOG: i32 = 0x8;
const CONTENTS_SLIME: i32 = 0x0002_0000;
/// The waterline's band of bent light still shows a little past the lens (map units).
const LENS_MARGIN: f32 = 0.5;

/// Which renderer owns the water around the eye.
#[derive(Clone, Copy, PartialEq)]
enum Water { Stock, Ocean, River }

impl Renderer {
    pub(in crate::renderer) fn tidewater_underwater_effects(&self) -> bool {
        self.ocean_settings.underwater_effects != water_medium::VANILLA
    }

    /// The Tidewater view with its waterline across the lens.
    pub(in crate::renderer) fn waterline_wanted(&self) -> bool {
        self.tidewater_underwater_effects() && self.ocean_settings.tidewater.ab & crate::ocean::AB_NO_WATERLINE == 0
    }

    /// The Tidewater view with droplets on the lens after surfacing.
    pub(in crate::renderer) fn lens_droplets_wanted(&self) -> bool {
        self.tidewater_underwater_effects() && self.ocean_settings.tidewater.ab & crate::ocean::AB_NO_LENS == 0
    }

    /// Render height of the nearest water surface below the eye, promoted or stock.
    pub(in crate::renderer) fn water_below(&self, eye: Vec3) -> Option<f32> {
        self.world.as_ref()?;
        let away = |v: &crate::ocean::WaterVolume| {
            let x = (v.minimum[0] - eye.x).max(eye.x - v.maximum[0]).max(0.0);
            let z = (v.minimum[2] - eye.z).max(eye.z - v.maximum[2]).max(0.0);
            x.hypot(z).hypot(v.maximum[1] - eye.y)
        };
        self.map_water.iter().filter(|v| v.maximum[1] < eye.y).min_by(|a, b| away(a).total_cmp(&away(b))).map(|v| v.maximum[1])
    }

    /// Compiles the medium on a worker as soon as a map is up, so the first dive finds it ready.
    pub(in crate::renderer) fn ensure_water_medium(&mut self) {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        if self.world.is_none() || !self.tidewater_underwater_effects() && self.ocean_settings.tidewater.dive_lamp <= 0.0 {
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
    /// Call after `refresh_water_boxes` whenever the ocean renders. `lens_reach`: how far from the eye the near
    /// plane reaches (map units); `dt`: seconds since the last frame.
    pub(in crate::renderer) fn refresh_camera_medium(
        &mut self, eye: Vec3, forward: Vec3, lens_reach: f32, ocean_owners: crate::ocean::OceanSlotMask, render_ocean: bool, dt: f32,
    ) {
        self.ensure_water_medium();
        // The Tidewater ocean draws its own medium; every other promoted water has the shared one.
        let tidewater_ocean = self.tidewater_at_eye();
        // Waves and a lake's relief lift the surface over the eye off its plane.
        let promoted = (render_ocean && self.camera_water_surface > NO_WATER_SURFACE)
            .then_some(self.camera_water_surface + self.eye_wave_offset);
        let (contents, stock_surface) = self.camera_contents(eye);
        let water = if promoted.is_some() || contents & CONTENTS_WATER != 0 && self.eye_in_promoted_pool(eye, ocean_owners) {
            Some(Water::Ocean)
        } else if contents & CONTENTS_WATER == 0 {
            None
        } else if self.river_level_over(eye).is_some() {
            Some(Water::River)
        } else {
            Some(Water::Stock)
        };
        let tidewater = self.tidewater_underwater_effects();
        let surface = match water {
            Some(Water::Ocean) if !tidewater_ocean => promoted,
            Some(Water::Stock) => stock_surface,
            _ => None,
        };
        self.wet_lens(eye, water, promoted.or(stock_surface), dt);
        self.camera_medium = None;
        let waterline = self.waterline_wanted();
        // Out of the water, but part of the lens may be in it.
        let dipped = water.zip(surface).or_else(|| (water.is_none() && waterline && self.water_medium.is_some())
            .then(|| self.water_under_lens(eye, lens_reach, ocean_owners, render_ocean)).flatten());
        if let Some((kind, surface)) = dipped.filter(|_| tidewater && self.water_medium.is_some()) {
            let light = self.water_light(eye);
            let promoted = kind == Water::Ocean;
            let pool = self.ocean.as_ref().filter(|_| promoted).and_then(|ocean| ocean.lake_at(eye, surface));
            let medium = match pool {
                Some(pool) => Medium::of(crate::ocean::tidewater::pool_medium(&self.ocean_settings, pool, true), &light),
                // A Source river (r_rivers 1) has the water of its shader.
                None => {
                    let river = self.source_rivers.water_at(eye, lens_reach);
                    let medium = crate::ocean::tidewater::source_medium(&self.ocean_settings,
                        river.filter(|_| crate::river_runtime::source_hints()), true);
                    Medium::of(if river.is_some() { crate::ocean::tidewater::fresh_medium(&self.ocean_settings, medium) } else { medium }, &light)
                }
            };
            self.camera_medium = Some(CameraMedium { medium, to_sun: light.to_sun, surface, promoted,
                waterline: (waterline && (surface - eye.y).abs() < lens_reach + LENS_MARGIN).then_some(light),
                lamps: bytemuck::Zeroable::zeroed(), lamp_extinction: medium.extinction() });
        }
        // The tint: chosen, or standing in for a medium that is compiling or failed.
        let tinted = match water {
            None => false,
            Some(Water::Stock) => self.camera_medium.is_none(),
            Some(Water::Ocean) if !tidewater_ocean => !tidewater || surface.is_some() && self.camera_medium.is_none(),
            Some(_) => !tidewater,
        };
        let tint = self.screen_tint(contents, tinted);
        self.set_vanilla_water_tint(tint);
        // The dive lamp, where no receiver and no composite of the water's own has it (dive_lamp.rs).
        let overlaid = match water {
            None => false,
            Some(Water::Ocean) => !tidewater_ocean || !tidewater && !self.runtime_transient_lights_enabled(),
            Some(_) => true,
        };
        if !overlaid || self.water_medium.is_none() { return; }
        let lamps = self.overlay_lamps(eye, forward);
        if lamps.is_dark() { return; }
        // Over the vanilla tint the water is clear. A river draws its own Tidewater medium.
        let lamp_extinction = if tidewater && water == Some(Water::River) {
            let (absorption, scattering) = self.river_medium(eye);
            Vec3::from_array(absorption) + Vec3::from_array(scattering)
        } else { Vec3::ZERO };
        self.camera_medium.get_or_insert(CameraMedium {
            medium: Medium::CLEAR, to_sun: Vec3::Y, surface: eye.y, waterline: None, promoted: false, lamps, lamp_extinction,
        }).lamps = lamps;
    }

    /// The surface less than `reach` under an eye in the air: a promoted pool's, or stock water's.
    fn water_under_lens(&mut self, eye: Vec3, reach: f32, owners: crate::ocean::OceanSlotMask, render_ocean: bool) -> Option<(Water, f32)> {
        let reach = reach + LENS_MARGIN;
        if render_ocean && !self.tidewater_at_eye() {
            let slot = self.eye_wave_slot.filter(|slot| owners & (1 << slot) != 0);
            let plane = slot.and_then(|slot| self.world.as_ref()?.ocean_surfaces.get(slot)).map(|s| s.plane_height);
            if let Some(surface) = plane.map(|plane| plane + self.eye_wave_offset) {
                if eye.y >= surface && eye.y - surface < reach { return Some((Water::Ocean, surface)); }
            }
        }
        let low = eye - Vec3::Y * reach;
        let wet = |contents: i32| contents & (CONTENTS_WATER | CONTENTS_LAVA | CONTENTS_SLIME) == CONTENTS_WATER;
        let (mut below, mut above) = (low.y, eye.y);
        {
            let mut probe = self.contents_probe(eye)?;
            if !wet(probe(low.y)) { return None; }
            while above - below > 0.05 {
                let middle = (below + above) * 0.5;
                if wet(probe(middle)) { below = middle } else { above = middle }
            }
        }
        // Water with a renderer of its own draws its own line.
        (!self.eye_in_promoted_pool(low, owners) && self.river_level_over(low).is_none()).then_some((Water::Stock, below))
    }

    /// Feeds the droplets on the lens (`ocean::lens_drain`) the surface over the eye. `surface`: of stock water or a
    /// promoted pool.
    fn wet_lens(&mut self, eye: Vec3, water: Option<Water>, surface: Option<f32>, dt: f32) {
        // Tidewater measures the eye against its own waves, a few frames old, also from just above them.
        let sea = self.ocean.as_ref().filter(|_| self.ocean_enabled && self.tidewater_at_eye())
            .and_then(crate::ocean::OceanGpu::tidewater_eye_depth);
        let surface = match (sea, water) {
            (Some(depth), Some(Water::Ocean) | None) => Some(eye.y + depth * crate::ocean::OCEAN_UNITS_PER_METER),
            (_, Some(Water::River)) => self.river_level_over(eye),
            (_, Some(_)) => surface,
            _ => None,
        };
        self.lens_drain.update(dt, eye, surface, !self.free_spectator);
    }

    /// Whether `at` is in the map's water, stock or promoted.
    pub(in crate::renderer) fn point_in_water(&mut self, at: Vec3) -> bool {
        self.contents_probe(at).is_some_and(|mut contents| contents(at.y) & CONTENTS_WATER != 0)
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
        let wanted = self.tidewater_underwater_effects();
        let Some(mut probe) = self.contents_probe(eye) else { return (0, None) };
        let contents = probe(eye.y);
        let surface = (wanted && contents & (CONTENTS_WATER | CONTENTS_LAVA | CONTENTS_SLIME) == CONTENTS_WATER)
            .then(|| water_medium::surface_above(eye.y, probe));
        (contents, surface)
    }

    /// The map's contents at any height over or under `at`. None without a BSP.
    fn contents_probe(&mut self, at: Vec3) -> Option<impl FnMut(f32) -> i32 + '_> {
        use jka_movement::TraceWorld;
        let collision = self.world.as_mut().filter(|world| !world.source_map)?.view_contents_collision.as_mut()?;
        // JKA's up axis is the renderer's, so the height needs no conversion.
        let [x, y, _] = crate::scene::jka_position(at.to_array());
        Some(move |z: f32| {
            let contents = collision.point_contents([x, y, z], jka_movement::ENTITY_NONE);
            // CONTENTS_SLIME is 0x20000; CONTENTS_FOG (0x8) is not slime.
            if contents & CONTENTS_FOG != 0 { contents & !CONTENTS_WATER } else { contents }
        })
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

    /// Height of the promoted river `eye` is in.
    fn river_level_over(&self, eye: Vec3) -> Option<f32> {
        self.river_at(eye, 0.0).map(|(_, level)| level)
    }

    /// Absorption and scattering per metre of the river at the eye, or of the player's settings. The eye
    /// may be over the water: part of the lens can be in it.
    pub(in crate::renderer) fn river_medium(&self, eye: Vec3) -> ([f32; 3], [f32; 3]) {
        const OVER: f32 = 64.0;
        let water = crate::river_runtime::source_hints()
            .then(|| self.river_at(eye, OVER)).flatten().and_then(|(plan, _)| plan.source_water);
        crate::ocean::tidewater::source_medium(&self.ocean_settings, water, true)
    }

    /// The promoted river whose bed is under `eye` and whose surface is at most `over` below it, with its height.
    fn river_at(&self, eye: Vec3, over: f32) -> Option<(&jka_river::river_promotion::Plan, f32)> {
        let at = crate::scene::jka_position(eye.to_array());
        self.world.as_ref()?.river_tint_plans.iter().find_map(|plan| {
            if !plan.replace || !self.live_rivers.iter().any(|r| r.id == plan.id && r.promotion_active)
                || plan.dx <= 0.0 { return None; }
            let x = ((at[0] - plan.corner[0]) / plan.dx).floor();
            let y = ((at[1] - plan.corner[1]) / plan.dx).floor();
            if x < 0.0 || y < 0.0 || x >= plan.dims[0] as f32 || y >= plan.dims[1] as f32 {
                return None;
            }
            plan.cells.get(y as usize * plan.dims[0] as usize + x as usize)
                .filter(|cell| cell.wet && at[2] >= cell.bed && at[2] <= cell.level + over)
                // JKA's up axis is the renderer's.
                .map(|cell| (plan, cell.level))
        })
    }

    /// Sun and sky light at the eye. The map's light grid says how much of its sun reaches here and what else
    /// does, as the rivers read it. Under a relit sky dimmer than the map's sun the grid is dimmed with it.
    pub(in crate::renderer) fn water_light(&self, eye: Vec3) -> Light {
        use jka_render_core::light::light_luminance;
        let sun = self.river_scene_sun();
        let to_sun = sun.map_or(Vec3::Y, |sun| Vec3::from_array(crate::scene::render_position(sun.toward_light)));
        let sun_color = sun.filter(|_| to_sun.y > 0.0).map_or(Vec3::ZERO, |sun| Vec3::from_array(sun.color));
        let relit = self.sun_override || self.sky_backend != 0;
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

    /// Towards the sun, for fish and coral shadows outside Tidewater. None when no sun shines.
    pub(in crate::renderer) fn life_shadow_sun(&self) -> Option<Vec3> {
        let to_sun = Vec3::from_array(crate::scene::render_position(self.river_scene_sun()?.toward_light));
        crate::ocean::sun_slope(to_sun.to_array()).map(|_| to_sun)
    }

    /// The sun's part of the light on level ground at `at`: how dark a shadow there is at most.
    pub(in crate::renderer) fn life_shadow_strength(&self, at: Vec3) -> f32 {
        use jka_render_core::light::light_luminance;
        let light = self.water_light(at);
        let sun = light_luminance(light.sun.to_array()) / std::f32::consts::PI * light.to_sun.y.max(0.0);
        // As much as Tidewater's own fish shadows take (tw_receiver_host.slang `lifeShade`).
        (sun / (sun + light_luminance(light.sky.to_array())).max(1e-4)).min(0.75)
    }
}
