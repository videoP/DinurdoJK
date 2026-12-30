//! Moving the scene to another colour format or MSAA count while a map is on screen.
//!
//! Every pipeline is built for one format and sample count, so HDR, thermal vision,
//! glow and MSAA need a second set. The settings themselves apply at once, but the
//! scene keeps its old target while workers build that set. Target and pipelines then
//! change together in one frame.
use super::pipelines::{create_sky_box_pipelines, create_sky_cloud_pipeline};
use crate::renderer::models::legacy_blend::TransferPasses;
use crate::renderer::{
    pipeline_hash, BlendMode, HashMap, Instant, PipelineJobKey, Renderer, WorldPipelineVariant,
    WorldShaderVariantKey,
};

/// Colour format and sample count.
pub(in crate::renderer) type SceneTarget = (wgpu::TextureFormat, u32);

/// A finished world pipeline set and the settings it was built for.
pub(in crate::renderer) type PreparedWorld = (WorldShaderVariantKey, WorldPipelineVariant);

pub(in crate::renderer) struct SceneSwitch {
    target: SceneTarget,
    started: Instant,
    /// Everything but the world set: requested once, for what was drawing at the start.
    jobs: Vec<PipelineJobKey>,
    pub(super) world: Option<PreparedWorld>,
}

struct SkyPipelines {
    faces: [wgpu::RenderPipeline; 6],
    clouds: HashMap<BlendMode, wgpu::RenderPipeline>,
}

fn sky_job(target: SceneTarget) -> PipelineJobKey {
    PipelineJobKey::new("scene-target-sky", 0, pipeline_hash(&target))
}

fn transfer_job(target: SceneTarget) -> PipelineJobKey {
    PipelineJobKey::new("scene-target-transfer", 0, pipeline_hash(&target))
}

impl Renderer {
    pub(in crate::renderer) fn scene_target(&self) -> SceneTarget {
        (self.scene_target_format, self.msaa_samples)
    }

    /// What the settings ask for. It differs from `scene_target` during a switch.
    pub(in crate::renderer) fn wanted_scene_target(&self) -> SceneTarget {
        let format = self.gameplay_scene_format();
        let unsupported = format == wgpu::TextureFormat::Rgba16Float
            && !self.hdr_supported_msaa.contains(&self.requested_msaa);
        (format, if unsupported { 1 } else { self.requested_msaa })
    }

    pub(in crate::renderer) fn scene_switch_pending(&self) -> bool {
        self.scene_target() != self.wanted_scene_target()
    }

    /// Change to the wanted target without waiting. `apply_pending_scene_rebuild`
    /// then replaces the textures and every pipeline before the next frame.
    pub(in crate::renderer) fn adopt_scene_target(&mut self) {
        self.cancel_scene_switch();
        if self.scene_switch_pending() {
            (self.scene_target_format, self.msaa_samples) = self.wanted_scene_target();
            self.request_scene_rebuild();
        }
    }

    fn cancel_scene_switch(&mut self) {
        let Some(switch) = self.scene_switch.take() else { return; };
        for job in switch.jobs {
            self.pipeline_jobs.cancel_slot(job.family, job.slot);
        }
        self.pipeline_jobs.cancel_slot("world-variant", 0);
        self.world_variant_pending = None;
    }

    /// Once per frame, before the scene rebuild. Changes the target as soon as its
    /// pipelines are ready, and returns the world set to install with it.
    pub(in crate::renderer) fn advance_scene_switch(&mut self) -> Option<PreparedWorld> {
        if !self.scene_switch_pending() {
            self.cancel_scene_switch();
            return None;
        }
        // Nothing on screen to keep, or a capture that must match its settings exactly.
        if self.world.is_none() || self.offscreen_output.is_some() {
            self.adopt_scene_target();
            return None;
        }
        let (old, target) = (self.scene_target(), self.wanted_scene_target());
        if self.scene_switch.as_ref().is_none_or(|switch| switch.target != target) {
            self.cancel_scene_switch();
            let started = Instant::now();
            let jobs = self.request_scene_target_pipelines(target);
            self.scene_switch = Some(SceneSwitch { target, started, jobs, world: None });
        }
        let key = self.drawable_world_variant_key();
        let mut switch = self.scene_switch.take()?;
        if switch.world.as_ref().is_none_or(|(built, _)| *built != key) {
            switch.world = self.poll_world_variant(key, target).map(|variant| (key, variant));
        }
        // A worker that failed is not retried: the synchronous rebuild takes over.
        let failed = switch.world.is_none() && self.world_variant_pending
            .is_some_and(|(.., job)| self.pipeline_jobs.is_failed(job));
        let ready = switch.world.is_some()
            && !switch.jobs.iter().any(|&job| self.pipeline_jobs.is_compiling(job));
        if !ready && !failed {
            self.scene_switch = Some(switch);
            return None;
        }
        self.world_variant_pending = None;
        self.adopt_scene_target();
        self.install_scene_target_pipelines(target);
        rverbose!(1, "[SCENE TARGET] {old:?} -> {target:?}, pipelines {} after {:.1} ms in the background",
            if failed { "failed" } else { "ready" }, switch.started.elapsed().as_secs_f64() * 1000.0);
        switch.world
    }

    /// Ask the workers for what draws now, built for `target`. The owners find most of
    /// it by job key once their old pipelines are dropped.
    fn request_scene_target_pipelines(&mut self, target: SceneTarget) -> Vec<PipelineJobKey> {
        let (format, samples) = target;
        let current = self.scene_target();
        let (width, height) = self.targets.render_size;
        let (width, height) = (width.max(1), height.max(1));
        let glass = self.glass_world.is_some()
            .then(|| self.glass_world_inputs(crate::glass::settings(), target));
        let (device, jobs) = (&self.device, &mut self.pipeline_jobs);
        jobs.record_requests();

        self.dynamic_model_renderer.prewarm_scene_target(jobs, device, format, samples);
        self.spectator_highlight.prewarm_scene_target(jobs, device, &self.dynamic_model_renderer, samples);
        self.surface_sprite_effect_renderer.prewarm_scene_target(jobs, device, format, samples);
        self.grass_renderer.prewarm_scene_target(jobs, device, format, samples);
        self.weather.rain.prewarm_scene_target(jobs, device, format, samples);
        self.weather.snow.prewarm_scene_target(jobs, device, format, samples);
        self.weather.atmosphere.prewarm_scene_target(jobs, device, format, samples);
        self.weather.wind_visuals.prewarm_scene_target(jobs, device, format, samples);
        self.weather.ground_debris.prewarm_scene_target(jobs, device, format, samples);
        if self.world_flares_mode != 0 {
            use crate::renderer::world_flares::{SCENE_JOB, SKY_JOB};
            let thermal = (1..=5).contains(&self.thermal_vision);
            self.world_flares.prewarm_scene_target(jobs, device, SCENE_JOB, format, samples, thermal);
            self.world_flares_sky.prewarm_scene_target(jobs, device, SKY_JOB, format, samples, false);
        }
        if let Some(ocean) = self.ocean.as_ref().filter(|ocean| ocean.original_surface_prepared()) {
            let faces = self.world.as_ref().and_then(|world| world.primary_sky_faces());
            ocean.request_pipelines(jobs, device, &self.queue, (width, height, samples, format), faces);
        }
        if self.sky_box_pipelines.is_some() {
            let (device, layout) = (device.clone(), self.world_pipeline_layout_lean.clone());
            let blends = self.sky_cloud_pipelines.keys().copied().collect::<Vec<_>>();
            jobs.request(sky_job(target), "sky box", move || SkyPipelines {
                faces: create_sky_box_pipelines(&device, &layout, format, samples),
                clouds: blends.into_iter().map(|blend|
                    (blend, create_sky_cloud_pipeline(&device, &layout, format, samples, blend))).collect(),
            });
        }
        // Blended stages leave an sRGB scene through an alias, any other through this copy.
        if !format.is_srgb() {
            let device = device.clone();
            jobs.request(transfer_job(target), "display-space transfer", move ||
                TransferPasses::new(&device, (samples, format, wgpu::TextureFormat::Rgba16Float)));
        }
        if self.ocean_optics.key == (width, height, current.1, current.0) {
            let key = (width, height, samples, format);
            let (device, output, ocean) = (device.clone(), self.ocean_optics_layout.clone(), self.ocean_layout.clone());
            jobs.request(crate::renderer::glass::optics_job(key), "glass capture", move ||
                crate::ocean::optics::Resources::new(&device, &output, &ocean, key));
        }
        if let Some(inputs) = glass {
            jobs.request(crate::renderer::glass::world_job(target), "glass transmission", move || inputs.build());
        }
        jobs.take_recorded_requests()
    }

    /// The parts whose owners would otherwise build them inside the next frame.
    fn install_scene_target_pipelines(&mut self, target: SceneTarget) {
        let (width, height) = self.targets.render_size;
        let optics = crate::renderer::glass::optics_job((width.max(1), height.max(1), target.1, target.0));
        if let Some(sky) = self.pipeline_jobs.take_ready::<SkyPipelines>(sky_job(target)) {
            self.sky_box_pipelines = Some((target, sky.faces));
            self.sky_cloud_pipelines = sky.clouds;
        }
        if let Some(passes) = self.pipeline_jobs.take_ready(transfer_job(target)) {
            self.dynamic_model_renderer.legacy_blend_passes = Some(passes);
        }
        if let Some(resources) = self.pipeline_jobs.take_ready(optics) {
            self.ocean_optics = resources;
        }
        if let Some(glass) = self.pipeline_jobs.take_ready(crate::renderer::glass::world_job(target)) {
            self.glass_world = Some(glass);
        }
    }
}
