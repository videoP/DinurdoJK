//! The renderer's Ponlai bloom (environment/ponlai/bloom.rs): its pipeline job, its targets and
//! the frame's encode. It runs in place of the host's modern bloom while `r_glow` holds the bloom
//! (bloom or combined) and the Ponlai frame grade is displayed; no setting of its own.
use super::ponlai::bloom::{Bloom, Config, Frame, Pipelines};
use super::ponlai::cloud_runtime::ShaderLanguage;
use crate::pipeline_jobs::{hash_config, PipelineJobKey};
use crate::renderer::Renderer;
use crate::ui::GlowMode;

#[derive(Default)]
pub(in crate::renderer) struct Slot {
    pipelines: Option<Pipelines>,
    job: Option<(Config, PipelineJobKey)>,
    failed: Option<Config>,
    bloom: Option<Bloom>,
}

impl Renderer {
    fn ponlai_bloom_config(&self) -> Config {
        Config {
            language: if self.shader_input_mode == 5 { ShaderLanguage::SlangExperimental } else { ShaderLanguage::Wgsl },
            samples: self.targets._depth_texture.sample_count(),
        }
    }

    /// The player's bloom over Ponlai's frame grade: tone mapping 6 with a displayed, metered cube.
    fn ponlai_bloom_wanted(&self) -> bool {
        matches!(self.glow_mode, GlowMode::ModernBloom | GlowMode::JkaAndBloom)
            && self.ponlai_frame_grade_wanted() && !crate::renderer::collision_world_only()
            && self.ponlai_cached_sky.as_ref().is_some_and(|sky| sky.frame_grade().is_some())
    }

    /// Whether this frame's bloom is Ponlai's: its pipelines ready and its inputs there. Post's
    /// `color.z` (2) and the bloom pass both read it, so they always agree.
    pub(in crate::renderer) fn ponlai_bloom_active(&self) -> bool {
        self.ponlai_bloom_wanted()
            && self.ponlai_bloom.pipelines.as_ref().is_some_and(|p| p.config == self.ponlai_bloom_config())
            && self.targets.bloom.is_some()
            && self.ponlai_cached_sky.as_ref().is_some_and(|sky| sky.cloud_layers().is_some() && sky.sky_exposure().is_some()
                && self.ponlai_host.as_ref().is_some_and(|host| host.displayed_look(sky).is_some()))
    }

    /// Requests the bloom's pipelines on the worker while it is wanted (once per language and
    /// depth sample count).
    pub(in crate::renderer) fn tick_ponlai_bloom(&mut self) {
        if !self.ponlai_bloom_wanted() { return; }
        let config = self.ponlai_bloom_config();
        let slot = &mut self.ponlai_bloom;
        if slot.pipelines.as_ref().is_some_and(|p| p.config == config) || slot.failed == Some(config) { return; }
        let key = PipelineJobKey::new("ponlai-bloom", 0, hash_config(&config));
        if slot.job.map(|(c, _)| c) != Some(config) {
            if let Some((_, old)) = slot.job.take() { self.pipeline_jobs.cancel_slot(old.family, old.slot); }
            let device = self.device.clone();
            self.pipeline_jobs.request(key, "Ponlai bloom", move || Pipelines::new(&device, config));
            slot.job = Some((config, key));
        }
        let result = if self.pipeline_jobs.is_failed(key) { Some(Err("Ponlai bloom worker failed".to_owned())) }
            else { self.pipeline_jobs.take_ready::<Result<Pipelines, String>>(key) };
        match result {
            None => {}
            Some(Ok(pipelines)) => { slot.pipelines = Some(pipelines); slot.job = None; }
            Some(Err(e)) => {
                eprintln!("[PONLAI] bloom: {e}");
                self.pipeline_jobs.cancel_slot(key.family, key.slot);
                slot.failed = Some(config); slot.job = None;
            }
        }
    }

    /// Whether this frame's bloom is Ponlai's, with its targets sized to the host bloom's half
    /// level. Called before the frame borrows its SMAA target, so the encode can take fields.
    pub(in crate::renderer) fn prepare_ponlai_bloom(&mut self) -> bool {
        if !self.ponlai_bloom_active() { return false; }
        let Some(half) = self.targets.bloom.as_ref().map(|b| &b._textures[0]) else { return false; };
        let size = (half.width(), half.height());
        if self.ponlai_bloom.bloom.as_ref().is_none_or(|b| b.size() != size) {
            self.ponlai_bloom.bloom = Some(Bloom::new(&self.device, size));
        }
        true
    }
}

/// The renderer fields the bloom's encode reads (disjoint from the frame's SMAA borrow).
pub(in crate::renderer) struct EncodeInputs<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub targets: &'a crate::renderer::targets::RenderTargets,
    pub glow_mode: GlowMode,
    pub sky: Option<&'a super::ponlai::bsp_display::Display>,
    pub host: Option<&'a super::ponlai::host::Host>,
}

impl Slot {
    /// Encodes the bloom into the host bloom's half level (after `prepare_ponlai_bloom` returned true).
    pub(in crate::renderer) fn encode(&self, inputs: EncodeInputs, encoder: &mut wgpu::CommandEncoder,
        view_projection: glam::Mat4, projection: glam::Mat4, render_size: (u32, u32)) {
        let EncodeInputs { device, queue, targets, glow_mode, sky, host } = inputs;
        let (Some(host_bloom), Some(pipelines), Some(bloom), Some(sky), Some(host)) =
            (targets.bloom.as_ref(), self.pipelines.as_ref(), self.bloom.as_ref(), sky, host) else { return; };
        let (Some(look), Some(clouds), Some(sky_exposure)) = (host.displayed_look(sky), sky.cloud_layers(), sky.sky_exposure()) else { return; };
        let authored = if glow_mode.authored() { targets.authored_glow.as_ref().map(|t| &t.view) } else { None };
        bloom.encode(device, queue, encoder, pipelines, &Frame {
            scene: &targets.scene_view, depth: &targets.depth_view, authored,
            output: &host_bloom.views[0], render_size,
            camera: sky.screen_camera(), clouds, look, sky_exposure, view_projection, projection,
        });
    }
}
