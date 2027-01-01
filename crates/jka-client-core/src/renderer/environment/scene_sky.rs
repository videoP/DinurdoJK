//! The sky the waters, haze, tornado and rivers stand under: one environment atlas and one key light, whichever
//! sky is drawn. Ponlai's sky brings both (ponlai_relight.rs). The map's sky box is baked here as it is drawn,
//! with its night and rain tone and the Ponlai clouds laid over it, and its sun is dimmed by those clouds.
//! Readers take `SkyInput`; none of them asks which sky it is.
use blue_water_gpu::{map_environment::MapEnvironment, sky_environment::{CelestialLight, EnvironmentUniforms}};
use glam::Vec3;
use super::ponlai_relight;
use crate::ocean::SkyInput;
use crate::pipeline_jobs::{PipelineJobKey, PipelineJobManager};
use crate::renderer::{DirectionalSun, Renderer};
use crate::renderer::lighting::sun::overcast_direct_fraction;

const JOB: PipelineJobKey = PipelineJobKey::new("scene-sky", 0, 1);
/// How often clouds that move or fade are laid over the atlas again.
const CLOUD_REFRESH: std::time::Duration = std::time::Duration::from_millis(250);

/// What the atlas was baked from.
#[derive(PartialEq)]
struct Baked {
    faces: Option<[wgpu::TextureView; 6]>,
    /// Night, rain overcast.
    tone: [f32; 2],
    clouds: Option<u64>,
}

pub(in crate::renderer) struct SceneSky {
    map: Option<MapEnvironment>,
    baked: Option<(Baked, std::time::Instant)>,
    light: CelestialLight,
    /// Ponlai's sky is the one shown; else the map's.
    ponlai: bool,
    written: Option<(CelestialLight, u64)>,
}

impl Default for SceneSky {
    fn default() -> Self {
        Self { map: None, baked: None, ponlai: false, written: None,
            light: CelestialLight { direction: Vec3::Y, color: Vec3::ONE, intensity: 0.0, night: false } }
    }
}

impl SceneSky {
    /// Starts its pipelines on a worker.
    pub(in crate::renderer) fn request(&self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        if self.map.is_some() || jobs.is_compiling(JOB) { return; }
        let device = device.clone();
        jobs.request(JOB, "scene sky atlas", move || MapEnvironment::new(&device));
    }

    /// Whether the sky can be handed to its readers from this frame on.
    pub(in crate::renderer) fn ready(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device) -> bool {
        if self.map.is_none() {
            self.map = jobs.take_ready::<MapEnvironment>(JOB);
            self.request(jobs, device);
        }
        self.map.is_some()
    }

    /// The sky and light of this frame, borrowing these fields alone; None before the first tick.
    pub(in crate::renderer) fn sky<'a>(&'a self, ponlai: &'a ponlai_relight::Slot) -> Option<SkyInput<'a>> {
        self.pick(ponlai.environment())
    }

    /// As `sky`, for a sea that reflects the sky as seen rather than as it lights the land
    /// (r_tidewaterPonlaiReflection): only Ponlai's differ.
    pub(in crate::renderer) fn sea_sky<'a>(&'a self, ponlai: &'a ponlai_relight::Slot) -> Option<SkyInput<'a>> {
        self.pick(ponlai.sea_environment())
    }

    fn pick<'a>(&'a self, ponlai: Option<&'a blue_water_gpu::sky_environment::EnvironmentMap>) -> Option<SkyInput<'a>> {
        if let Some(environment) = ponlai.filter(|_| self.ponlai) {
            return Some(SkyInput { environment, light: self.light, shown: true });
        }
        let (baked, _) = self.baked.as_ref()?;
        Some(SkyInput { environment: &self.map.as_ref()?.map, light: self.light, shown: baked.faces.is_some() })
    }

    /// The authored sky stages do not show the sky as it is: a reflection of the scene leaves it to the atlas.
    pub(in crate::renderer) fn replaces_authored(&self) -> bool {
        self.ponlai || self.baked.as_ref().is_some_and(|(baked, _)| baked.clouds.is_some())
    }
}

impl Renderer {
    /// Ponlai's sky is the one the water stands under: selected, and its first capture filtered.
    pub(in crate::renderer) fn ponlai_lights_scene(&self) -> bool {
        self.ponlai_sky_selected() && self.ponlai_relight.environment().is_some()
    }

    /// How much of the sky the clouds cover, 0..1: over the map's own sky, or Ponlai's. The relit sun is the engine's
    /// and not Ponlai's key, so nothing else puts it behind Ponlai's clouds.
    pub(in crate::renderer) fn overlay_cloud_cover(&self) -> f32 {
        if !self.ponlai_clouds_enabled || !self.ponlai_display_requested() { return 0.0; }
        let settings = &self.blue_water_environment;
        settings.ponlai_cloud_cover[usize::from(settings.ponlai_weather.min(6))].clamp(0.0, 1.0)
    }

    /// The map's sun or relit moon as its sky lets it through, in map units (255 = daylight).
    pub(in crate::renderer) fn map_sky_sun(&self) -> DirectionalSun {
        // The relit light is dimmed where it is resolved (`relight_direct_fraction`).
        if self.sun_override { return self.relit_celestial(); }
        let mut sun = self.rain_sun();
        sun.intensity *= overcast_direct_fraction((self.overlay_cloud_cover() * 20.0).round() as u8);
        sun
    }

    fn scene_light(&self) -> CelestialLight {
        if let Some(mut light) = self.ponlai_relight.water_light().filter(|_| self.ponlai_lights_scene()) {
            light.intensity *= self.water_direct_fraction();
            return light;
        }
        let sun = self.map_sky_sun();
        if self.sun_override && self.blue_water_night() {
            return CelestialLight { direction: -Vec3::from_array(sun.direction), color: Vec3::from_array(sun.color), night: true,
                intensity: sun.intensity / 255.0 * crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY };
        }
        crate::ocean::map_sun_light(sun.direction, sun.color, sun.intensity)
    }

    /// Something on this map reads the scene's sky.
    pub(in crate::renderer) fn scene_sky_wanted(&self) -> bool {
        self.world.as_ref().is_some_and(|world| self.ocean_enabled && !world.ocean_surfaces.is_empty())
            || (self.ocean_settings.sea_haze && !self.map_water.is_empty()) || self.tornado.shown() || (self.sun_override && !self.live_rivers.is_empty())
            || !self.source_rivers.is_empty()
    }

    /// Resolves this frame's sky and light. After Ponlai's display took the frame's camera: `clouds` says that it
    /// lays its clouds over the map's sky.
    pub(in crate::renderer) fn tick_scene_sky(&mut self, encoder: &mut wgpu::CommandEncoder, area_mask: Option<&[u8; 32]>, clouds: bool) {
        if !self.scene_sky_wanted() || !self.scene_sky.ready(&mut self.pipeline_jobs, &self.device) { return; }
        // Water on a map without a sun is lit by its rooms and shows no sky but the map's.
        let rooms = self.ocean.as_ref().is_some_and(crate::ocean::OceanGpu::lit_by_rooms) || self.source_rivers.lit_by_rooms();
        let mut light = self.scene_light();
        if rooms { light.intensity = 0.0; }
        let ponlai = self.ponlai_lights_scene() && !rooms;
        let tone = [night_steps(self.vanilla_sky_night_strength()), self.rain_overcast()];
        self.scene_sky.light = light;
        self.scene_sky.ponlai = ponlai;
        if ponlai { return; }
        let Some(world) = self.world.as_ref() else { return };
        let faces = crate::renderer::visibility::pvs::water_skybox(world, self.pvs_mode, area_mask).and_then(|indices| {
            let views: Option<Vec<_>> = indices.iter().map(|&index| world.textures.get(index).map(|image| &image.view)).collect();
            <[&wgpu::TextureView; 6]>::try_from(views?).ok()
        });
        let overlay = self.ponlai_cached_sky.as_ref().filter(|sky| clouds && faces.is_some() && sky.overlays_atlas());
        let next = Baked { faces: faces.map(|faces| faces.map(Clone::clone)), tone, clouds: overlay.map(|sky| sky.cloud_stamp()) };
        let slot = &mut self.scene_sky;
        let Some(map) = slot.map.as_mut() else { return };
        // The clouds move every frame, the atlas follows them at its own rate; anything else shows at once.
        let current = slot.baked.as_ref().is_some_and(|(baked, at)| *baked == next
            || (baked.faces == next.faces && baked.tone == next.tone && baked.clouds.is_some() && next.clouds.is_some()
                && at.elapsed() < CLOUD_REFRESH));
        if !current {
            match faces {
                Some(faces) => {
                    let lay = overlay.map(|sky| |encoder: &mut wgpu::CommandEncoder, under: &wgpu::TextureView, atlas: &wgpu::TextureView|
                        sky.overlay_atlas(&self.device, encoder, under, atlas));
                    map.bake(&self.device, &self.queue, encoder, faces, tone,
                        lay.as_ref().map(|lay| lay as blue_water_gpu::map_environment::CloudOverlay<'_>));
                }
                None => map.stand_in(&self.queue),
            }
            slot.baked = Some((next, std::time::Instant::now()));
        }
        let state = (light, map.map.generation);
        if slot.written != Some(state) {
            self.queue.write_buffer(&map.map.uniforms, 0, bytemuck::bytes_of(&EnvironmentUniforms::new(
                &map.map.layout, map.map.generation, &light, light.direction, -light.direction, 0.5)));
            slot.written = Some(state);
        }
    }
}

/// The night tone in steps, so a moving clock does not bake every frame.
fn night_steps(night: f32) -> f32 { (night * 100.0).round() / 100.0 }
