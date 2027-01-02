//! JKA snow and sand weather: the clouds (TaystJK's blowing smoke sprites and the
//! ground fog, `snow_clouds`), the snow weather light, melt, slopes, the snow
//! ground and the open-sky volume of the snow fog. JKA sand weather runs all of
//! this as the Sand level (`SnowLevel::Sand`).
use super::environment::snow::{SnowSource, spawn_snow_shell_job};
use super::{AssetSearchPath, Mat4, Renderer, Vec3};
use crate::scene::DirectionalSun;
use crate::weather::open_sky::OpenSkyVolume;
use crate::weather::slope::SlopeField;
use jka_ninja::SnowLevel;
use std::sync::{Arc, mpsc};

/// The rain colour (as picked, display space) as linear vapour, slightly greyed so
/// it reads as mist rather than paint.
pub(super) fn acid_vapour(tint: [f32; 3]) -> Vec3 {
    let linear = Vec3::from_array(tint.map(|c| c.clamp(0.0, 1.0).powf(2.2)));
    Vec3::splat(linear.dot(Vec3::new(0.2126, 0.7152, 0.0722))).lerp(linear, 0.75)
}

/// Stage 2 DirectVelocity magnitude, sim UV units: Snow (0, .4), Sand (0, .2).
pub(in crate::renderer) fn stage2_direct_speed(level: SnowLevel) -> f32 {
    match level { SnowLevel::Snow => 0.4, SnowLevel::Sand => 0.2 }
}
/// `r_snowDrift`: where the clouds lie.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SnowDriftPlacement {
    #[default]
    Off,
    /// BSP snow surfaces, whatever the weather.
    SnowSurfaces,
    /// Any ground open to the sky while JKA snow weather is on.
    Outside,
}

impl SnowDriftPlacement {
    pub fn from_cvar(value: u8) -> Self {
        match value {
            1 => Self::SnowSurfaces,
            2 => Self::Outside,
            _ => Self::Off,
        }
    }
}

/// Snow weather light (`r_snowLightStrength`, `r_snowSunColor`, `r_snowSunScale`,
/// `r_snowSkyColor`): while JKA snow weather is on, the sun and sky blend
/// toward these. Every snow part (ground, flakes, clouds) reads the
/// shifted light; with relighting on, the relit map does as well.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::renderer) struct SnowLightShift {
    pub(in crate::renderer) strength: f32,
    pub(in crate::renderer) sun_color: [f32; 3],
    pub(in crate::renderer) sun_scale: f32,
    pub(in crate::renderer) sky_color: [f32; 3],
}

fn peak_rgb(rgb: [f32; 3]) -> f32 {
    rgb.into_iter().fold(0.0f32, |a, c| a.max(c.max(0.0)))
}

/// Blends the hue of `rgb` toward `target` by `weight` and keeps its peak.
fn shift_hue(rgb: [f32; 3], target: [f32; 3], weight: f32) -> [f32; 3] {
    let (peak, target_peak) = (peak_rgb(rgb), peak_rgb(target));
    if !(target_peak > 1e-6) { return rgb; }
    let from = if peak > 1e-6 { rgb.map(|c| c.max(0.0) / peak) } else { [1.0; 3] };
    let mixed: [f32; 3] = std::array::from_fn(|i| from[i] + (target[i].max(0.0) / target_peak - from[i]) * weight);
    let mixed_peak = peak_rgb(mixed).max(1e-6);
    let scale = if peak > 1e-6 { peak } else { 1.0 };
    mixed.map(|c| c / mixed_peak * scale)
}

/// Sky light of the clouds, a little under sunlit snow in ffa3's yard, by eye.
const CHEAP_AMBIENT: f32 = 0.7;

/// What exposed ground turns into while it snows: `r_snowGround`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::renderer) enum SnowSurface {
    #[default]
    Map,
    Ninja,
    /// wobble-fx's snow (`deep_snow.slang`).
    Wobble,
}
impl SnowSurface {
    pub(in crate::renderer) fn from_cvar(value: u8) -> Self { match value { 0 => Self::Map, 1 => Self::Ninja, _ => Self::Wobble } }
}

#[derive(Default)]
pub(in crate::renderer) struct NinjaSnowVolumeState {
    /// Snow, or Sand while JKA sand weather is on. The fields below hold that
    /// weather's settings (`r_snow*` or `r_sand*`).
    pub(in crate::renderer) level: SnowLevel,
    pub(in crate::renderer) placement: SnowDriftPlacement,
    /// `r_groundFogDensity`, 0 no ground fog.
    pub(in crate::renderer) ground_fog_density: f32,
    /// `r_dustDensity`, for the smoke sprites.
    pub(in crate::renderer) smoke_dust_look: crate::ui::SmokeDustLook,
    /// `r_snowGround`: what exposed ground turns into while it snows.
    pub(in crate::renderer) ground: SnowSurface,
    /// `r_deepSnowMaterial`: snow with real depth is Fluid Ninja's, not the map's own picture.
    pub(in crate::renderer) deep_material: bool,
    /// `r_snowWeatherLight`: 0 map light, 1 weather light.
    pub(in crate::renderer) weather_light: u8,
    /// `r_snowSkyContribution` 0..1: how far weather light follows the sky light a surface gets.
    pub(in crate::renderer) sky_contribution: f32,
    /// The map's sky share is still being traced (`sync_weather_light_sky`).
    pub(in crate::renderer) weather_light_waiting: bool,
    /// `r_snowGroundColor`, linear RGB.
    pub(in crate::renderer) ground_color: [f32; 3],
    /// `r_snowSlopeDrift`: how far slopes push the Stage 2 sim's snow downhill.
    pub(in crate::renderer) slope_drift: f32,
    slopes: Option<Slopes>,
    /// `r_snowMelt` 0..2 (0 in sand weather).
    pub(in crate::renderer) melt: u8,
    /// Where the snow has melted, while `melt` is on and snow covers the ground.
    pub(in crate::renderer) melt_mask: Option<crate::weather::melt::MeltMask>,
    /// `r_snowCloudColor`, linear RGB: the smoke and ground fog colour.
    pub(in crate::renderer) cloud_color: [f32; 3],
    /// `r_snowLight*`: the weather light shift while it snows.
    pub(in crate::renderer) light: SnowLightShift,
    /// Inputs last written to the weather surface uniform for the snow ground
    /// (occlusion ready, light mode, sun, sky); 0 = nothing written.
    ground_uniform: u64,
    map: Option<Arc<SnowSource>>,
    /// This map's blurred open-sky volume, for the snow fog.
    open_sky: Option<OpenSky>,
    /// The clouds, kept only while selected; `*_active`: drawn this frame.
    smoke: Option<super::snow_clouds::Smoke>,
    smoke_failed: bool,
    smoke_active: bool,
    ground_fog: Option<super::snow_clouds::GroundFog>,
    ground_fog_active: bool,
}

/// This map's slopes, from the weather field they were asked for.
struct Slopes {
    source: Arc<crate::weather::CpuField>,
    job: Option<mpsc::Receiver<SlopeField>>,
    built: Option<Arc<SlopeField>>,
}

impl NinjaSnowVolumeState {
    /// Whether Weather light is chosen; its bakes need the traced sky share and normals.
    pub(in crate::renderer) fn weather_light_selected(&self) -> bool { self.weather_light != 0 }

    /// Weather light as the shaders read it: 0 off, else 1 + the sky contribution.
    /// Off while the sky share is traced: the coarse weather cover would show hard edges.
    pub(in crate::renderer) fn weather_light_value(&self) -> f32 {
        if self.weather_light == 0 || self.weather_light_waiting { 0.0 } else { 1.0 + self.sky_contribution.clamp(0.0, 1.0) }
    }
}

impl Renderer {
    /// Weight of the snow weather light: `r_snowLightStrength` while JKA snow
    /// weather is on. A step rather than a fade, so Baked relighting
    /// recomposes once when snow starts or stops.
    pub(in crate::renderer) fn snow_light_weight(&self) -> f32 {
        let snowing = self.weather.snow.enabled && self.weather.snow.density_scale > 0.001;
        if snowing { self.ninja_snow_volume.light.strength.clamp(0.0, 1.0) } else { 0.0 }
    }

    /// JKA snow weather paints exposed ground (`r_snowGround`). Also read by the
    /// map install, so the first world variant already has the receiver.
    pub(in crate::renderer) fn weather_snow_ground_wanted(&self) -> bool {
        jka_ninja::INCLUDED && self.ninja_snow_volume.ground != SnowSurface::Map
            && self.weather.snow.enabled && self.weather.snow.density_scale > 0.001
    }

    /// Clock for the snow wind's gusts and shifts (the frame clock).
    pub(in crate::renderer) fn snow_wind_seconds(&self) -> f32 {
        self.scene_time.unwrap_or_else(|| self.started.elapsed().as_secs_f32())
    }

    /// Hash input for caches keyed on the snow light (0 = no shift).
    pub(in crate::renderer) fn snow_light_key(&self) -> u64 {
        let weight = self.snow_light_weight();
        if weight <= 0.0 { return 0; }
        let light = self.ninja_snow_volume.light;
        crate::pipeline_jobs::hash_config(&(weight.to_bits(), light.sun_color.map(f32::to_bits),
            light.sun_scale.to_bits(), light.sky_color.map(f32::to_bits))).max(1)
    }

    pub(in crate::renderer) fn snow_shift_sun(&self, mut sun: DirectionalSun) -> DirectionalSun {
        let weight = self.snow_light_weight();
        if weight <= 0.0 { return sun; }
        let light = self.ninja_snow_volume.light;
        sun.color = shift_hue(sun.color, light.sun_color, weight);
        sun.intensity *= 1.0 + (light.sun_scale.max(0.0) - 1.0) * weight;
        sun
    }

    pub(in crate::renderer) fn snow_shift_sky(&self, rgb: [f32; 3]) -> [f32; 3] {
        let weight = self.snow_light_weight();
        if weight <= 0.0 { return rgb; }
        shift_hue(rgb, self.ninja_snow_volume.light.sky_color, weight)
    }

    /// The sun every snow part is lit by: the relit sun (already shifted)
    /// with relighting on, else the scene sun shifted by the snow light.
    pub(in crate::renderer) fn snow_sun(&self) -> DirectionalSun {
        if self.sun_override { self.relit_sun() } else { self.snow_shift_sun(self.ground_sun()) }
    }

    /// The sky every snow part is lit by: the relighting sky resolver
    /// (`vanilla_sky_rgb`), shifted by the snow light.
    pub(in crate::renderer) fn snow_sky_rgb(&self) -> Option<[f32; 3]> {
        self.vanilla_sky_rgb().map(|rgb| self.snow_shift_sky(rgb))
    }

    /// Keeps the melt mask (`r_snowMelt`) for this map's snow, lets the lit saber
    /// blades and weapon impacts melt more of it, and binds it. Dropping it brings the snow back.
    fn update_snow_melt(&mut self, ground: bool, camera: Vec3) {
        const MAX_BLADES: usize = 16;
        const MAX_CAMERA_DISTANCE: f32 = 4096.0;
        let field = self.weather.rain.shared_field().filter(|_| ground && self.ninja_snow_volume.melt != 0).cloned();
        if let Some(field) = field {
            let mut blades: Vec<(f32, (Vec3, Vec3))> = self.cloud_foreground.iter().filter_map(|blade| {
                let (a, b) = (Vec3::from(blade.start), Vec3::from(blade.end));
                let distance = a.distance(camera);
                (a.is_finite() && b.is_finite() && distance <= MAX_CAMERA_DISTANCE).then_some((distance, (a, b)))
            }).collect();
            blades.sort_by(|a, b| a.0.total_cmp(&b.0));
            let blades: Vec<(Vec3, Vec3)> = blades.into_iter().take(MAX_BLADES).map(|(_, blade)| blade).collect();
            let seconds = self.snow_wind_seconds();
            let mask = &mut self.ninja_snow_volume.melt_mask;
            if mask.as_ref().is_none_or(|mask| !mask.is_for(&field)) {
                *mask = Some(crate::weather::melt::MeltMask::new(field));
            }
            if let Some(mask) = mask { mask.update(&self.device, &self.queue, &blades, &self.snow_impacts, seconds); }
        } else {
            self.ninja_snow_volume.melt_mask = None;
        }
        let view = self.ninja_snow_volume.melt_mask.as_ref().and_then(|mask| mask.view())
            .unwrap_or(&self.shadow_resources.snow_melt_fallback).clone();
        if self.shadow_resources.snow_melt_view != view {
            self.shadow_resources.snow_melt_view = view;
            self.rebuild_weather_surface_receiver_bind_group();
        }
    }

    /// Snow and sand weather for this frame. True when clouds are drawn.
    pub(in crate::renderer) fn prepare_snow_weather(
        &mut self, draw_world: bool, camera_position: Vec3, player_position: Option<Vec3>,
        under_ocean: bool,
    ) -> bool {
        self.sync_snow_weather(draw_world, camera_position);
        self.prepare_snow_clouds(draw_world, camera_position, player_position, under_ocean)
    }

    /// The world's lightmap pages show the present light: the map's own, or a relit one
    /// with its sun in it (grass draws the same distinction).
    fn lightmaps_hold_the_light(&self) -> bool {
        !self.sun_override || (!self.fully_realtime_world() && self.world.as_ref()
            .and_then(|world| world.baked_sun_cache.as_ref()).is_some_and(|cache| cache.grass_has_static_sun()))
    }

    /// The smoke sprites (snow, sand and acid rain) and the ground fog (snow and sand).
    fn prepare_snow_clouds(&mut self, draw_world: bool, camera: Vec3, player: Option<Vec3>, under_ocean: bool) -> bool {
        use super::snow_clouds::{CloudLight, FogFloor, GroundFog, MapLightSource, Smoke};
        let snowing = self.weather.snow.enabled && self.weather.snow.density_scale > 0.001;
        let acid = (self.weather.rain.enabled && self.weather.rain.acid() && self.weather.rain.acid_fumes)
            .then(|| acid_vapour(self.weather.rain.tint));
        let state = &mut self.ninja_snow_volume;
        (state.smoke_active, state.ground_fog_active) = (false, false);
        let here = draw_world && self.world.is_some() && match state.placement {
            SnowDriftPlacement::Off => false,
            SnowDriftPlacement::SnowSurfaces => self.world.as_ref().is_some_and(|world| world.snow_shell.has_snow()),
            SnowDriftPlacement::Outside => snowing,
        };
        // Acid rain's blowing fumes are these sprites (`r_acidRainFumes`).
        let acid_here = acid.is_some() && draw_world && self.world.is_some();
        let (smoke, fog) = (acid_here || (here && state.smoke_dust_look.density > 0.0), here && state.ground_fog_density > 0.0);
        if !smoke { state.smoke = None; }
        if !fog { state.ground_fog = None; }
        // Retain the sim across a dive, but don't draw it through the water.
        let fog = fog && !under_ocean && !self.point_in_water(camera);
        // The client only tracks limbs while something uses them.
        jka_river::river_ninja::set_ground_fog_requested(fog);
        if !smoke && !fog { return false; }
        self.ensure_weather_occlusion();
        let Some(field) = self.weather.rain.shared_field().cloned() else { return false };

        let key = (self.scene_format(), self.msaa_samples);
        let sun = self.snow_sun();
        let sky = self.snow_sky_rgb().map_or(Vec3::ONE, |rgb| {
            let peak = peak_rgb(rgb);
            if peak > 1e-6 { Vec3::from_array(rgb).max(Vec3::ZERO) / peak } else { Vec3::ONE }
        });
        let light = CloudLight {
            ambient: sky * CHEAP_AMBIENT,
            sun: cloud_sun(&sun),
            color: Vec3::from_array(self.ninja_snow_volume.cloud_color),
        };
        let seconds = self.snow_wind_seconds();
        let smoke_light = match acid {
            Some(color) => CloudLight { ambient: Vec3::splat(CHEAP_AMBIENT), color, ..light },
            None => light,
        };
        // Ground in weather light is lit by the weather, and so are the clouds over it. Relit, that is the map's
        // light in the weather's hue, which follows the time of day.
        let weather_light = self.ninja_snow_volume.ground != SnowSurface::Map && self.ninja_snow_volume.weather_light != 0;
        let weather = self.entity_weather_light().filter(|_| weather_light);
        let linear = self.dynamic_model_renderer.classic_light_linear;
        let look = self.ninja_snow_volume.smoke_dust_look;
        let relight = self.entity_sun_relight();
        let map_light = self.world.as_ref().and_then(|world| world.entity_light_grid.as_ref())
            .filter(|_| !weather_light || self.sun_override)
            .map(|grid| MapLightSource { grid, relight, weather: weather.as_ref(), linear });
        if smoke {
            // Acid fumes keep their own light and strength.
            let (density, map_light) = if acid.is_some() { (1.0, None) } else { (look.density, map_light) };
            let state = &mut self.ninja_snow_volume;
            if state.smoke.as_ref().is_some_and(|smoke| smoke.key() != key) { state.smoke = None; }
            if state.smoke.is_none() && !state.smoke_failed {
                let made = AssetSearchPath::open_game(&self.base, self.detail_texture_game.as_deref())
                    .map_err(|error| error.to_string())
                    .and_then(|mut assets| Smoke::new(&self.device, &self.queue, &mut assets, key));
                match made {
                    Ok(made) => state.smoke = Some(made),
                    Err(error) => {
                        log::warn!("[SNOW] smoke sprites unavailable ({error})");
                        state.smoke_failed = true;
                    }
                }
            }
            if let Some(smoke) = &mut state.smoke {
                state.smoke_active = smoke.prepare(&self.device, &mut self.pipeline_jobs, Some(&field), camera,
                    self.weather_wind.sanitize().at(seconds), density, smoke_light, map_light, seconds);
            }
        }
        if fog {
            let lightmapped = map_light.filter(|_| self.lightmaps_hold_the_light()).and(self.world.as_ref())
                .and_then(|world| world.static_ao_source.as_ref()).map(|source| &source.lightmap_triangles);
            let on = FogFloor {
                field,
                snow: self.deep_snow.is_some().then_some(self.world.as_ref()).flatten().map(|world| Arc::clone(&world.deep_snow_ground)),
                snowing: self.surface_deformation.weather_ground() && !self.surface_deformation.weather_sand(),
            };
            let state = &mut self.ninja_snow_volume;
            if state.ground_fog.as_ref().is_none_or(|fog| !fog.is_for(key, &on)) {
                state.ground_fog = Some(GroundFog::new(&self.device, &self.queue, key, on));
            }
            if let Some(fog) = &mut state.ground_fog {
                let actors = self.river_ninja_entities.as_deref().map(Vec::as_slice).unwrap_or(&[]);
                state.ground_fog_active = fog.prepare(&self.device, &self.queue, &mut self.pipeline_jobs,
                    player.unwrap_or(camera), actors, self.weather_wind.sanitize().at(seconds), state.ground_fog_density, light, map_light, lightmapped, seconds);
            }
        }
        self.ninja_snow_volume.smoke_active || self.ninja_snow_volume.ground_fog_active
    }

    /// Hands the Stage 2 sim this map's slopes (`r_snowSlopeDrift`, `r_sandSlopeDrift`),
    /// built once on a worker. The strength is relative to the level's own wind, as in
    /// the Snow level's Stage 1.
    pub(in crate::renderer) fn sync_snow_slope(&mut self) {
        let drift = self.ninja_snow_volume.slope_drift;
        if !(drift > 0.0) || !self.surface_deformation.runs_ninja_composite() {
            self.surface_deformation.set_ninja_slope(None);
            return;
        }
        self.ensure_weather_occlusion();
        let Some(field) = self.weather.rain.shared_field() else {
            self.surface_deformation.set_ninja_slope(None);
            return;
        };
        let slopes = &mut self.ninja_snow_volume.slopes;
        if slopes.as_ref().is_none_or(|slopes| !Arc::ptr_eq(&slopes.source, field)) {
            let (tx, rx) = mpsc::channel();
            let source = Arc::clone(field);
            spawn_snow_shell_job(move || { let _ = tx.send(SlopeField::build(&source)); });
            *slopes = Some(Slopes { source: Arc::clone(field), job: Some(rx), built: None });
        }
        let built = slopes.as_mut().and_then(|slopes| {
            match slopes.job.as_ref().map(mpsc::Receiver::try_recv) {
                Some(Ok(field)) => { slopes.built = Some(Arc::new(field)); slopes.job = None; }
                Some(Err(mpsc::TryRecvError::Disconnected)) => slopes.job = None,
                Some(Err(mpsc::TryRecvError::Empty)) | None => {}
            }
            slopes.built.clone()
        });
        let level = self.surface_deformation.weather_level();
        let strength = drift * stage2_direct_speed(level) / stage2_direct_speed(SnowLevel::Snow);
        self.surface_deformation.set_ninja_slope(built.map(|slopes| (slopes, strength)));
    }

    /// Builds this map's open-sky volume once and binds it to the fog when done.
    fn sync_open_sky(&mut self) {
        if self.ninja_snow_volume.open_sky.is_none() {
            self.ensure_weather_occlusion();
            self.ninja_snow_volume.open_sky = self.weather.rain.shared_field().cloned().map(OpenSky::build);
        }
        let Some(sky) = self.ninja_snow_volume.open_sky.as_mut().filter(|sky| !sky.is_ready()) else { return };
        if sky.poll(&self.device, &self.queue) {
            self.rebuild_world_froxel_bind_group();
        }
    }

    /// The snow ground, melt, weather uniform and open-sky volume. A new map
    /// drops everything built for the last one.
    fn sync_snow_weather(&mut self, draw_world: bool, camera_position: Vec3) {
        let Some(world) = self.world.as_ref().filter(|world| draw_world && world.froxel_bind_group.is_some()) else {
            return;
        };
        let source = world.snow_shell.source.clone();
        let state = &mut self.ninja_snow_volume;
        if state.map.as_ref().is_none_or(|old| !Arc::ptr_eq(old, &source)) {
            *state = NinjaSnowVolumeState {
                level: state.level, placement: state.placement, ground: state.ground, deep_material: state.deep_material,
                weather_light: state.weather_light, sky_contribution: state.sky_contribution, ground_color: state.ground_color, melt: state.melt,
                slope_drift: state.slope_drift, ground_fog_density: state.ground_fog_density, smoke_dust_look: state.smoke_dust_look,
                cloud_color: state.cloud_color, light: state.light, ..Default::default()
            };
            state.map = Some(source);
        }
        let level = state.level;
        let ground = self.weather_snow_ground_wanted();
        self.set_weather_snow_level(level);
        self.set_weather_snow_crust(ground && level == SnowLevel::Snow && self.ninja_snow_volume.ground == SnowSurface::Wobble);
        // Snow ground: the composite receiver on exposed ground, with its Stage 2
        // sim. Exposure is the weather occlusion field the rain shelter rule uses.
        self.set_weather_snow_ground(ground);
        self.sync_deep_snow_material();
        // The weather surface uniform carries the occlusion field and the snow
        // light inputs; snowing without rain does not refresh it per frame.
        if ground { self.ensure_weather_occlusion(); }
        self.update_snow_melt(ground, camera_position);
        let key = if ground || self.surface_deformation.deep_snow() {
            let sun = self.snow_sun();
            crate::pipeline_jobs::hash_config(&(
                self.weather.rain.occlusion_ready(),
                self.ninja_snow_volume.weather_light_value().to_bits(),
                sun.direction.map(|v| (v * 512.0).round() as i32),
                sun.color.map(f32::to_bits),
                sun.intensity.to_bits(),
                (self.snow_ground_sky_rgb8(), self.weather_sun_cut().to_bits()),
                self.ninja_snow_volume.ground_color.map(f32::to_bits),
                (self.snow_light_key(), level, self.ninja_snow_volume.melt,
                    self.shadow_resources.snow_melt_view != self.shadow_resources.snow_melt_fallback,
                    self.flat_snow_look().map(f32::to_bits)),
            )).max(1)
        } else { 0 };
        if key != self.ninja_snow_volume.ground_uniform {
            self.ninja_snow_volume.ground_uniform = key;
            self.update_weather_surface_uniform();
        }
        if self.weather.fog.snow_fog.is_some() { self.sync_open_sky(); }
    }

    /// This frame's camera and textures for the clouds.
    pub(in crate::renderer) fn encode_snow_clouds(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene_view_proj: Mat4,
        camera_position: Vec3,
    ) {
        let lightmaps = self.world.as_ref().filter(|_| self.lightmaps_hold_the_light())
            .and_then(|world| world.lightmaps.get(..world.baked_sun_lightmap_count));
        let state = &mut self.ninja_snow_volume;
        if let (true, Some(smoke)) = (state.smoke_active, &state.smoke) {
            smoke.set_view(&self.queue, scene_view_proj, camera_position);
        }
        if let (true, Some(fog)) = (state.ground_fog_active, &mut state.ground_fog) {
            fog.set_view(&self.queue, scene_view_proj, camera_position);
            fog.encode(&self.device, encoder, lightmaps);
        }
    }
}

impl NinjaSnowVolumeState {
    /// The clouds, onto the scene target before its resolve and before the
    /// effects that write no depth.
    pub(in crate::renderer) fn encode_clouds(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene_view: &wgpu::TextureView,
        scene_depth_view: &wgpu::TextureView,
    ) {
        if let (true, Some(smoke)) = (self.smoke_active, &self.smoke) {
            smoke.draw(device, encoder, scene_view, scene_depth_view);
        }
        if let (true, Some(fog)) = (self.ground_fog_active, &self.ground_fog) {
            fog.draw(device, encoder, scene_view, scene_depth_view);
        }
    }
}

/// The sun's share of the smoke and ground fog light.
fn cloud_sun(sun: &DirectionalSun) -> Vec3 {
    Vec3::from_array(sun.color) * (0.42 * (sun.intensity / 250.0).clamp(0.0, 2.0))
}

/// This map's blurred open-sky volume (`weather::open_sky`).
enum OpenSky {
    Building(mpsc::Receiver<Option<OpenSkyVolume>>),
    /// None: no roof anywhere.
    Ready(Option<(OpenSkyVolume, wgpu::TextureView)>),
}

impl OpenSky {
    fn build(field: Arc<crate::weather::CpuField>) -> Self {
        let (tx, rx) = mpsc::channel();
        spawn_snow_shell_job(move || { let _ = tx.send(OpenSkyVolume::build(&field)); });
        Self::Building(rx)
    }

    /// Uploads a finished build. True once the fog can use it.
    fn poll(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if let Self::Building(rx) = self {
            let built = match rx.try_recv() {
                Ok(built) => built,
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => None,
            };
            *self = Self::Ready(built.map(|mut volume| {
                let view = volume.upload(device, queue);
                volume.release_texels();
                (volume, view)
            }));
        }
        true
    }

    /// Corner and cell side (0 = the whole map is open), inverse size.
    fn params(&self) -> ([f32; 4], [f32; 4]) {
        let Self::Ready(Some((volume, _))) = self else { return ([0.0; 4], [0.0; 4]) };
        let ([x, y, z], [w, h, d]) = (volume.min, volume.inv_size);
        ([x, y, z, volume.cell], [w, h, d, 0.0])
    }

    fn is_ready(&self) -> bool { matches!(self, Self::Ready(_)) }

    fn view(&self) -> Option<&wgpu::TextureView> {
        match self { Self::Ready(Some((_, view))) => Some(view), _ => None }
    }
}

impl NinjaSnowVolumeState {
    /// `OpenSky::params` for the fog; None while they are being built.
    pub(in crate::renderer) fn open_air(&self) -> Option<([f32; 4], [f32; 4])> {
        match &self.open_sky {
            Some(sky) => sky.is_ready().then(|| sky.params()),
            // A map with no weather field: open everywhere.
            None => Some(Default::default()),
        }
    }

    pub(in crate::renderer) fn open_sky_view(&self) -> Option<&wgpu::TextureView> {
        self.open_sky.as_ref().and_then(OpenSky::view)
    }
}
