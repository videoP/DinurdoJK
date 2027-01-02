//! Models pipelines.
use crate::renderer::{
    BlendFactor, camera_depth_compare, create_entity_shadow_pipeline, dynamic_model_writes_depth,
    gpu_blend_factor, pipeline_hash, polygon_offset_depth_bias, scene, BlendMode, CullMode,
    DrawClass, DynamicModelAlphaMode, DynamicModelRenderer, DynamicModelVertex,
    FxGpuSpriteInstance, Ghoul2GpuVertex, GpuVertex, PipelineJobKey, PipelineJobManager,
    MaterialFragmentKey, PipelineKey, Vec3, WorldShaderVariantKey, BLOB_MARK_PROJECTION, BLOB_MARK_SURFACE_LIFT,
    depth_format, DYNAMIC_MODEL_ALPHA_ORDER, DYNAMIC_MODEL_VERTEX_ATTRIBUTES,
    FX_GPU_SPRITE_INSTANCE_ATTRIBUTES, GHOUL2_GPU_VERTEX_ATTRIBUTES,
    LEGACY_DLIGHT_SURFACE_ID_ATTRIBUTES, RT_RECEIVER_RAW_COLOR_ATTRIBUTES, VERTEX_ATTRIBUTES,
};
use crate::renderer::lighting::rt_diagnostics;
use super::types::SaberPipeline;
use super::native::{self, Variant, Recipe};
use crate::renderer::reflections::planar::PLANAR_COLOR_FORMAT;

fn tidewater_model_mode(mode: DynamicModelAlphaMode) -> bool {
    matches!(mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask | DynamicModelAlphaMode::Blend
        | DynamicModelAlphaMode::BlendDepthWrite | DynamicModelAlphaMode::MaskBlend | DynamicModelAlphaMode::StageMaskBlend | DynamicModelAlphaMode::Glass)
}

fn studio_capture_blend(mode:DynamicModelAlphaMode, mut blend:Option<wgpu::BlendState>, capture:bool) -> Option<wgpu::BlendState> {
    if capture && matches!(mode, DynamicModelAlphaMode::AdditiveOne|DynamicModelAlphaMode::Additive
        |DynamicModelAlphaMode::Modulate|DynamicModelAlphaMode::DstColorAdd
        |DynamicModelAlphaMode::Modulate2x|DynamicModelAlphaMode::Darken
        |DynamicModelAlphaMode::Screen|DynamicModelAlphaMode::ForceProtect) {
        if let Some(blend)=&mut blend {
            // Retain the exact authored RGB equation, including SrcAlpha FX.
            // Light and color modifiers do not create geometric coverage.
            blend.alpha=wgpu::BlendComponent {src_factor:wgpu::BlendFactor::Zero,
                dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Add};
        }
    }
    blend
}

impl DynamicModelRenderer {
    pub(in crate::renderer) fn prepare_studio_capture(&mut self, device:&wgpu::Device) {
        // Render Studio deliberately CPU-skins the actors and tessellates its
        // attached FX. Compile only the material modes in this captured frame.
        for mode in self.draws.iter().map(|draw|draw.alpha_mode) {
            let slot=&mut self.studio_capture_pipelines[mode.index()];
            if slot.is_none() {
                let layout=if mode==DynamicModelAlphaMode::Glass {&self.glass_pipeline_layout}else{&self.lit_pipeline_layout};
                *slot=Some(create_dynamic_model_pipeline_inner(device,layout,&self.shader,
                    self.fx_sprite_surface_format,self.fx_sprite_samples,mode,
                    self.legacy_fog_compiled,self.model_wet_compiled,false,false,true));
            }
        }
    }
    pub(in crate::renderer) fn rebuild_pipelines(
        &mut self,
        _device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        samples: u32,
    ) {
        self.wireframe_pipeline = None;
        self.fx_sprite_wireframe_pipeline = None;
        self.fx_rope_pipeline = None;
        self.fx_rope_wireframe_pipeline = None;
        self.fx_saber_pipelines = Default::default();
        self.fx_sprite_surface_format = surface_format;
        self.fx_sprite_samples = samples;
        self.skin_wireframe_pipeline = None;
        if let Some(gore) = self.skin_gore_gpu.as_mut() { gore.pipeline = None; }
        self.speed_smear.drop_pipeline();
        // MD3 / Ghoul2 alpha-mode pipelines are lazy: recompiled by
        // ensure_model_pipelines for only the modes that have draws.
        self.model_bundles.clear();
        self.model_pipelines = Default::default();
        self.model_vertices = Default::default();
        self.planar_model_pipelines = Default::default();
        self.planar_skin_pipelines = Default::default();
        self.planar_skin_source_pipelines = Default::default();
        self.camera_portal_model_pipelines = Default::default();
        self.camera_portal_skin_pipelines = Default::default();
        self.camera_portal_skin_source_pipelines = Default::default();
        self.planar_fx_sprite_pipelines = Default::default();
        self.planar_fx_rope_pipeline = None;
        self.planar_model_format = None;
        self.legacy_blend_pipelines = Default::default();
        self.legacy_blend = None;
        self.studio_capture_pipelines = Default::default();
        self.model_glow_pipelines = Default::default();
        self.model_alpha_mask = 0;
        self.clear_fx_pipelines();
        self.stale_pipelines = Default::default();
        self.skin_pipelines = Default::default();
        self.skin_vertices = Default::default();
        self.skin_glow_pipelines = Default::default();
        self.skin_source_pipelines = Default::default();
        self.skin_source_vertices = Default::default();
        self.skin_alpha_mask = 0;
    }

    /// Request, for another scene target, every pipeline that is drawing now. After
    /// `rebuild_pipelines` the lazy paths find the finished jobs by their key.
    pub(in crate::renderer) fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32,
    ) {
        let current = (self.fx_sprite_surface_format, self.fx_sprite_samples);
        (self.fx_sprite_surface_format, self.fx_sprite_samples) = (format, samples);
        self.prewarm_core_model_pipelines(jobs, device);
        for mode in DYNAMIC_MODEL_ALPHA_ORDER {
            let index = mode.index();
            if self.model_pipelines[index].is_some() { self.request_model_pipeline_variant(jobs, device, mode, false); }
            if self.skin_pipelines[index].is_some() { self.request_model_pipeline_variant(jobs, device, mode, true); }
            if self.skin_source_pipelines[index].is_some() { self.request_ghoul2_source_pipeline_variant(jobs, device, mode); }
            if self.model_glow_pipelines[index].is_some() { self.request_model_glow_pipeline_variant(jobs, device, mode, false); }
            if self.skin_glow_pipelines[index].is_some() { self.request_model_glow_pipeline_variant(jobs, device, mode, true); }
            if self.fx_sprite_pipeline_ready(mode) { self.request_fx_sprite_pipeline(jobs, device, mode); }
        }
        self.request_skin_gore_pipeline(jobs, device);
        self.prewarm_legacy_blend(jobs, device);
        (self.fx_sprite_surface_format, self.fx_sprite_samples) = current;
    }

    /// The fog, wetness or Tidewater program of the model pipelines changed, but
    /// not their layouts or targets. The installed pipelines stay valid, so keep
    /// drawing with them until `ensure_model_pipelines` has the new ones: dropping
    /// them hid every model for as long as the replacements compiled.
    pub(in crate::renderer) fn respecialize_pipelines(&mut self) {
        self.wireframe_pipeline = None;
        self.skin_wireframe_pipeline = None;
        // `prepare_skin_gore` replaces the wound pipeline once the new one is built.
        self.speed_smear.drop_pipeline();
        // Mirror and portal views request theirs again on their next draw.
        self.planar_model_format = None;
        self.studio_capture_pipelines = Default::default();
        fn installed<T>(slots: &[Option<T>]) -> u32 {
            slots.iter().enumerate().fold(0, |mask, (index, slot)| mask | u32::from(slot.is_some()) << index)
        }
        self.stale_pipelines = super::types::StaleModelPipelines {
            model: installed(&self.model_pipelines),
            skin: installed(&self.skin_pipelines),
            skin_source: installed(&self.skin_source_pipelines),
            model_glow: installed(&self.model_glow_pipelines),
            skin_glow: installed(&self.skin_glow_pipelines),
        };
        for bank in &mut self.legacy_blend_pipelines {
            bank.stale_model = installed(&bank.model);
            bank.stale_skin = installed(&bank.skin);
        }
    }

    /// Effect sprites compile the fog in, but neither wetness nor Tidewater.
    pub(in crate::renderer) fn clear_fx_pipelines(&mut self) {
        self.fx_sprite_wireframe_pipeline = None;
        self.fx_rope_pipeline = None;
        self.fx_rope_wireframe_pipeline = None;
        self.fx_saber_pipelines = Default::default();
        self.fx_sprite_opaque_pipeline = None;
        self.fx_sprite_mask_pipeline = None;
        self.fx_sprite_blend_pipeline = None;
        self.fx_sprite_mask_blend_pipeline = None;
        self.fx_sprite_additive_one_pipeline = None;
        self.fx_sprite_additive_pipeline = None;
        self.fx_sprite_blend_unlit_pipeline = None;
        self.fx_sprite_modulate_pipeline = None;
        self.fx_sprite_dst_color_add_pipeline = None;
        self.fx_sprite_modulate2x_pipeline = None;
        self.fx_sprite_darken_pipeline = None;
        self.fx_sprite_screen_pipeline = None;
        self.fx_sprite_glow_pipelines = Default::default();
        if let Some(resident) = self.resident_fx.as_mut() { resident.rebuild(); }
    }

    pub(in crate::renderer) fn request_model_pipeline_variant(
        &self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        alpha_mode: DynamicModelAlphaMode,
        skin: bool,
    ) {
        let surface_format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let tidewater = self.tidewater_receiver.generation().is_some();
        let config = pipeline_hash(&(surface_format, samples, self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()));
        let index = alpha_mode.index();
        if skin {
            let key = PipelineJobKey::new("ghoul2-model", index as u32, config);
            let device = device.clone();
            let layout = if alpha_mode == DynamicModelAlphaMode::Glass { self.glass_skin_pipeline_layout.clone() } else { self.lit_skin_pipeline_layout.clone() };
            let shader = self.skin_shader.clone();
            let legacy_fog = self.legacy_fog_compiled;
            let model_wet = self.model_wet_compiled;
            jobs.request(key, "Ghoul2 alpha variant", move || {
                create_ghoul2_skin_pipeline_winding(
                    &device,
                    &layout,
                    &shader,
                    surface_format,
                    samples,
                    alpha_mode,
                    legacy_fog,
                    model_wet,
                    false, false, false, false, Variant::Ordinary.with_tidewater(tidewater && tidewater_model_mode(alpha_mode)),
                )
            });
        } else {
            let key = PipelineJobKey::new("dynamic-model", index as u32, config);
            let device = device.clone();
            let layout = if alpha_mode == DynamicModelAlphaMode::Glass { self.glass_pipeline_layout.clone() } else { self.lit_pipeline_layout.clone() };
            let shader = self.shader.clone();
            let legacy_fog = self.legacy_fog_compiled;
            let model_wet = self.model_wet_compiled;
            jobs.request(key, "dynamic model alpha variant", move || {
                create_dynamic_model_pipeline_inner_winding(
                    &device,
                    &layout,
                    &shader,
                    surface_format,
                    samples,
                    alpha_mode,
                    legacy_fog,
                    model_wet, false, false, false, false, Some(native::model(false, (if alpha_mode == DynamicModelAlphaMode::Glass {Variant::Glass} else {Variant::Ordinary}).with_tidewater(tidewater && tidewater_model_mode(alpha_mode)))),
                )
            });
        }
    }

    /// The `ENABLE_SOURCE_MATERIAL` twin of the lit Ghoul2 colour pipeline.
    /// Requested only once a Source 1 character is on screen, so startup and
    /// every stock session compile exactly what they compiled before.
    pub(in crate::renderer) fn request_ghoul2_source_pipeline_variant(
        &self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        alpha_mode: DynamicModelAlphaMode,
    ) {
        let surface_format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let tidewater = self.tidewater_receiver.generation().is_some();
        let config = pipeline_hash(&(surface_format, samples, self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()));
        let key = PipelineJobKey::new("ghoul2-model-source", alpha_mode.index() as u32, config);
        let device = device.clone();
        let layout = if alpha_mode == DynamicModelAlphaMode::Glass { self.glass_skin_pipeline_layout.clone() } else { self.lit_skin_pipeline_layout.clone() };
        let shader = self.skin_shader.clone();
        let legacy_fog = self.legacy_fog_compiled;
        let model_wet = self.model_wet_compiled;
        jobs.request(key, "Ghoul2 Source 1 material variant", move || {
            create_ghoul2_skin_pipeline_winding(
                &device,
                &layout,
                &shader,
                surface_format,
                samples,
                alpha_mode,
                legacy_fog,
                model_wet,
                false, true, false, false, Variant::Ordinary.with_tidewater(tidewater && tidewater_model_mode(alpha_mode)),
            )
        });
    }

    pub(in crate::renderer) fn request_model_glow_pipeline_variant(
        &self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        alpha_mode: DynamicModelAlphaMode,
        skin: bool,
    ) {
        let surface_format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let config = pipeline_hash(&(surface_format, samples, self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()));
        let index = alpha_mode.index();
        if skin {
            let key = PipelineJobKey::new("ghoul2-model-glow", index as u32, config);
            let device = device.clone();
            let layout = if alpha_mode == DynamicModelAlphaMode::Glass { self.glass_skin_pipeline_layout.clone() } else { self.lit_skin_pipeline_layout.clone() };
            let shader = self.skin_shader.clone();
            let legacy_fog = self.legacy_fog_compiled;
            let model_wet = self.model_wet_compiled;
            jobs.request(key, "Ghoul2 authored glow alpha variant", move || {
                create_ghoul2_skin_pipeline(
                    &device,
                    &layout,
                    &shader,
                    surface_format,
                    samples,
                    alpha_mode,
                    legacy_fog,
                    model_wet,
                    true,
                    false,
                )
            });
        } else {
            let key = PipelineJobKey::new("dynamic-model-glow", index as u32, config);
            let device = device.clone();
            let layout = if alpha_mode == DynamicModelAlphaMode::Glass { self.glass_pipeline_layout.clone() } else { self.lit_pipeline_layout.clone() };
            let shader = self.shader.clone();
            let legacy_fog = self.legacy_fog_compiled;
            let model_wet = self.model_wet_compiled;
            jobs.request(key, "dynamic model authored glow alpha variant", move || {
                create_dynamic_model_glow_pipeline(
                    &device,
                    &layout,
                    &shader,
                    surface_format,
                    samples,
                    alpha_mode,
                    legacy_fog,
                    model_wet,
                )
            });
        }
    }

    /// Opaque and alpha-tested models are ordinary gameplay content, not optional
    /// eye candy. Start their lazy jobs early so the first player/entity does not
    /// disappear for a frame merely because its PSO is still compiling. The rare
    /// blend/additive variants remain true first-use lazy jobs.
    pub(in crate::renderer) fn prewarm_core_model_pipelines(
        &self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
    ) {
        for alpha_mode in [DynamicModelAlphaMode::Opaque, DynamicModelAlphaMode::Mask] {
            self.request_model_pipeline_variant(jobs, device, alpha_mode, false);
            self.request_model_pipeline_variant(jobs, device, alpha_mode, true);
        }
    }

    fn skin_gore_config(&self) -> u64 {
        pipeline_hash(&(self.fx_sprite_surface_format, self.fx_sprite_samples,
            self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()))
    }

    fn request_skin_gore_pipeline(&self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        let Some(gpu) = self.skin_gore_gpu.as_ref() else { return };
        let key = PipelineJobKey::new("skin-gore", 0, self.skin_gore_config());
        if jobs.is_compiling(key) { return; }
        let (device, layout, shader) = (device.clone(), gpu.pipeline_layout.clone(), self.skin_shader.clone());
        let (format, samples) = (self.fx_sprite_surface_format, self.fx_sprite_samples);
        let (fog, wet) = (self.legacy_fog_compiled, self.model_wet_compiled);
        jobs.request(key, "saber wound overlay", move ||
            create_ghoul2_skin_gore_pipeline(&device, &layout, &shader, format, samples, fog, wet));
    }

    /// Uploads the wound textures once and builds the overlay pipeline on a job thread.
    /// The installed pipeline keeps drawing while its replacement compiles.
    pub(in crate::renderer) fn prepare_skin_gore(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.skin_gore_gpu.is_none() {
            self.skin_gore_gpu = super::skin_gore::SkinGoreGpu::new(device, queue,
                &self.camera_layout, &self.texture_layout, &self.skin_layout, &self.lighting_layout);
        }
        let config = self.skin_gore_config();
        let Some(gpu) = self.skin_gore_gpu.as_mut() else { return };
        if gpu.pipeline.is_some() && gpu.pipeline_config == config { return; }
        if let Some(pipeline) = jobs.take_ready::<wgpu::RenderPipeline>(PipelineJobKey::new("skin-gore", 0, config)) {
            gpu.pipeline = Some(pipeline);
            gpu.pipeline_config = config;
        } else {
            self.request_skin_gore_pipeline(jobs, device);
        }
    }

    /// Poll only the variants selected by the gameplay media plan. Install
    /// finished jobs into the same slots used by ordinary gameplay draws.
    pub(in crate::renderer) fn poll_gameplay_media_pipelines(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue,
        modes: &[DynamicModelAlphaMode], models: &[DynamicModelAlphaMode], skins: &[DynamicModelAlphaMode],
    ) -> (u32, u32, u32) {
        let mut ready = 0;
        let mut failed = 0;
        let mut total = 0;
        if super::skin_gore::wanted() {
            total += 1;
            self.prepare_skin_gore(jobs, device, queue);
            let config = self.skin_gore_config();
            if self.skin_gore_gpu.as_ref().is_some_and(|gpu| gpu.pipeline.is_some() && gpu.pipeline_config == config) { ready += 1; }
            else if jobs.is_failed(PipelineJobKey::new("skin-gore", 0, config)) { failed += 1; }
        }
        let model_config = pipeline_hash(&(self.fx_sprite_surface_format,
            self.fx_sprite_samples, self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()));
        let fx_config = pipeline_hash(&(self.fx_sprite_surface_format,
            self.fx_sprite_samples, self.legacy_fog_compiled, self.fx_zero_alpha_discard));
        for &mode in skins {
            let index = mode.index();
            total += 1;
            let key = PipelineJobKey::new("ghoul2-model", index as u32, model_config);
            if self.skin_pipelines[index].is_none() || self.stale_pipelines.skin & (1 << index) != 0 {
                if let Some(pipeline) = jobs.take_ready::<native::TrackedPipeline>(key) {
                    self.skin_vertices[index] = Some(pipeline.vertex);
                    self.skin_pipelines[index] = Some(pipeline.pipeline);
                    self.stale_pipelines.skin &= !(1 << index);
                } else {
                    self.request_model_pipeline_variant(jobs, device, mode, true);
                }
            }
            if self.skin_pipelines[index].is_some() && self.stale_pipelines.skin & (1 << index) == 0 { ready += 1; }
            else if jobs.is_failed(key) { failed += 1; }
        }
        let model_only = models.iter().copied().filter(|mode| !modes.contains(mode)).map(|mode| (mode, false));
        for (mode, sprite) in modes.iter().map(|&mode| (mode, true)).chain(model_only) {
            let index = mode.index();
            total += 1;
            let key = PipelineJobKey::new("dynamic-model", index as u32, model_config);
            if self.model_pipelines[index].is_none() || self.stale_pipelines.model & (1 << index) != 0 {
                if let Some(pipeline) = jobs.take_ready::<native::TrackedPipeline>(key) {
                    self.model_vertices[index] = Some(pipeline.vertex);
                    self.model_pipelines[index] = Some(pipeline.pipeline);
                    self.stale_pipelines.model &= !(1 << index);
                    self.model_bundles.clear();
                } else {
                    self.request_model_pipeline_variant(jobs, device, mode, false);
                }
            }
            if self.model_pipelines[index].is_some() && self.stale_pipelines.model & (1 << index) == 0 { ready += 1; }
            else if jobs.is_failed(key) { failed += 1; }

            // These authored model-only blend/depth modes have no sprite PSO.
            if !sprite || matches!(mode, DynamicModelAlphaMode::BlendDepthWrite
                | DynamicModelAlphaMode::BlendUnlitDepthWrite | DynamicModelAlphaMode::Glass
                | DynamicModelAlphaMode::SightShellNoDepth | DynamicModelAlphaMode::StageMaskBlend
                | DynamicModelAlphaMode::ForceProtect) {
                continue;
            }
            total += 1;
            self.ensure_fx_sprite_pipeline(jobs, device, mode);
            if self.fx_sprite_pipeline_ready(mode) { ready += 1; }
            else if jobs.is_failed(PipelineJobKey::new("fx-sprite-shader", 0, 0))
                || jobs.is_failed(PipelineJobKey::new("fx-sprite", index as u32, fx_config)) {
                failed += 1;
            }
        }
        (ready, failed, total)
    }

    /// Whether alpha-tested Ghoul2 surfaces with a Source material (the close-up fish) are drawn. Without the
    /// pipeline `draw_phase` leaves them out. Ray-traced shadows draw them through the MD3 pipelines.
    pub(in crate::renderer) fn source_mask_pipeline_ready(&self) -> bool {
        let index = DynamicModelAlphaMode::Mask.index();
        if self.rt_prepared { self.model_pipelines[index].is_some() } else { self.skin_source_pipelines[index].is_some() }
    }

    /// Requests the MD3 / Ghoul2 pipelines for exactly the alpha modes that
    /// have draws this frame. Finished worker jobs are installed immediately;
    /// still-compiling variants are simply skipped by draw_phase for this frame.
    pub(in crate::renderer) fn ensure_model_pipelines(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        prepare_authored_glow: bool,
    ) {
        self.ensure_speed_smear_pipeline(jobs, device);
        let mut model_mask = 0u32;
        for draw in &self.draws {
            model_mask |= 1 << draw.alpha_mode.index();
        }
        let mut skin_mask = 0u32;
        let mut skin_source_mask = 0u32;
        for draw in &self.skin_draws {
            if draw.skin_gore.is_some() { continue; }
            skin_mask |= 1 << draw.alpha_mode.index();
            if draw.source_material {
                skin_source_mask |= 1 << draw.alpha_mode.index();
            }
        }
        let mut model_glow_mask = 0u32;
        let mut skin_glow_mask = 0u32;
        if prepare_authored_glow {
            for draw in self.draws.iter().filter(|draw| draw.authored_glow) {
                model_glow_mask |= 1 << draw.alpha_mode.index();
            }
            for draw in self.skin_draws.iter().filter(|draw| draw.authored_glow) {
                skin_glow_mask |= 1 << draw.alpha_mode.index();
            }
        }
        self.prepare_legacy_blend(jobs, device, model_mask, skin_mask);
        self.model_alpha_mask = model_mask;
        self.skin_alpha_mask = skin_mask;
        self.skin_source_mask = skin_source_mask;
        if model_mask | skin_mask == 0 {
            return;
        }
        let surface_format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let config = pipeline_hash(&(surface_format, samples, self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()));
        for alpha_mode in DYNAMIC_MODEL_ALPHA_ORDER {
            let index = alpha_mode.index();
            if model_mask & (1 << index) != 0 && (self.model_pipelines[index].is_none() || self.stale_pipelines.model & (1 << index) != 0) {
                let key = PipelineJobKey::new("dynamic-model", index as u32, config);
                if let Some(pipeline) = jobs.take_ready::<native::TrackedPipeline>(key) {
                    self.model_vertices[index] = Some(pipeline.vertex);
                    self.model_pipelines[index] = Some(pipeline.pipeline);
                    self.stale_pipelines.model &= !(1 << index);
                    self.model_bundles.clear();
                } else {
                    self.request_model_pipeline_variant(jobs, device, alpha_mode, false);
                }
            }
            if skin_mask & (1 << index) != 0 && (self.skin_pipelines[index].is_none() || self.stale_pipelines.skin & (1 << index) != 0) {
                let key = PipelineJobKey::new("ghoul2-model", index as u32, config);
                if let Some(pipeline) = jobs.take_ready::<native::TrackedPipeline>(key) {
                    self.skin_vertices[index] = Some(pipeline.vertex);
                    self.skin_pipelines[index] = Some(pipeline.pipeline);
                    self.stale_pipelines.skin &= !(1 << index);
                } else {
                    self.request_model_pipeline_variant(jobs, device, alpha_mode, true);
                }
            }
            if skin_source_mask & (1 << index) != 0 && (self.skin_source_pipelines[index].is_none() || self.stale_pipelines.skin_source & (1 << index) != 0) {
                let key = PipelineJobKey::new("ghoul2-model-source", index as u32, config);
                if let Some(pipeline) = jobs.take_ready::<native::TrackedPipeline>(key) {
                    self.skin_source_vertices[index] = Some(pipeline.vertex);
                    self.skin_source_pipelines[index] = Some(pipeline.pipeline);
                    self.stale_pipelines.skin_source &= !(1 << index);
                } else {
                    self.request_ghoul2_source_pipeline_variant(jobs, device, alpha_mode);
                }
            }
            if model_glow_mask & (1 << index) != 0
                && (self.model_glow_pipelines[index].is_none() || self.stale_pipelines.model_glow & (1 << index) != 0)
            {
                let key = PipelineJobKey::new("dynamic-model-glow", index as u32, config);
                if let Some(pipeline) = jobs.take_ready(key) {
                    self.model_glow_pipelines[index] = Some(pipeline);
                    self.stale_pipelines.model_glow &= !(1 << index);
                } else {
                    self.request_model_glow_pipeline_variant(jobs, device, alpha_mode, false);
                }
            }
            if skin_glow_mask & (1 << index) != 0
                && (self.skin_glow_pipelines[index].is_none() || self.stale_pipelines.skin_glow & (1 << index) != 0)
            {
                let key = PipelineJobKey::new("ghoul2-model-glow", index as u32, config);
                if let Some(pipeline) = jobs.take_ready(key) {
                    self.skin_glow_pipelines[index] = Some(pipeline);
                    self.stale_pipelines.skin_glow &= !(1 << index);
                } else {
                    self.request_model_glow_pipeline_variant(jobs, device, alpha_mode, true);
                }
            }
        }
    }

    /// Portal views are single-sample regardless of the main camera AA mode.
    /// Lazily compile these only when an active reflector and prepared actors
    /// exist; reusing the primary-camera PSO would fail WGPU validation on MSAA.
    pub(in crate::renderer) fn ensure_planar_model_pipelines(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        authored_portal_visible: bool,
        camera_portal_visible: bool,
    ) {
        if self.planar_model_format != Some(format) {
            self.planar_model_format = Some(format);
            self.planar_model_pipelines = Default::default();
            self.planar_skin_pipelines = Default::default();
            self.planar_skin_source_pipelines = Default::default();
            self.camera_portal_model_pipelines = Default::default();
            self.camera_portal_skin_pipelines = Default::default();
            self.camera_portal_skin_source_pipelines = Default::default();
            self.planar_fx_sprite_pipelines = Default::default();
            self.planar_fx_rope_pipeline = None;
            self.fx_saber_pipelines[SaberPipeline::Mirror as usize] = None;
        }
        let tidewater = self.tidewater_receiver.generation().is_some();
        let config = pipeline_hash(&(format, 1u32, self.legacy_fog_compiled, self.model_wet_compiled, self.tidewater_receiver.generation().is_some()));
        for mode in DYNAMIC_MODEL_ALPHA_ORDER {
            // Screen-space glass has its own captured-scene bind group, which
            // the isolated portal does not own. Do not borrow the main view's.
            if mode == DynamicModelAlphaMode::Glass { continue; }
            let index = mode.index();
            if self.model_alpha_mask & (1 << index) != 0 && self.planar_model_pipelines[index].is_none() {
                let key = PipelineJobKey::new("planar-dynamic-model", index as u32, config);
                if let Some(pipeline) = jobs.take_ready(key) {
                    self.planar_model_pipelines[index] = Some(pipeline);
                } else {
                    let device = device.clone();
                    let layout = self.lit_pipeline_layout.clone();
                    let shader = self.shader.clone();
                    let legacy_fog = self.legacy_fog_compiled;
                    let model_wet = self.model_wet_compiled;
                    jobs.request(key, "mirror MD3 variant", move || {
                        create_dynamic_model_pipeline_inner_winding(&device, &layout, &shader,
                            format, 1, mode, legacy_fog, model_wet, false, false, false, true, Some(native::model(false, Variant::Ordinary.with_tidewater(tidewater && tidewater_model_mode(mode))))).pipeline
                    });
                }
            }
            for (source, needed) in [(false, self.skin_alpha_mask), (true, self.skin_source_mask)] {
                if needed & (1 << index) == 0 { continue; }
                let pipeline = if source {
                    &mut self.planar_skin_source_pipelines[index]
                } else {
                    &mut self.planar_skin_pipelines[index]
                };
                if pipeline.is_some() { continue; }
                let kind = if source { "planar-ghoul2-source" } else { "planar-ghoul2-model" };
                let key = PipelineJobKey::new(kind, index as u32, config);
                if let Some(ready) = jobs.take_ready(key) {
                    *pipeline = Some(ready);
                } else {
                    let device = device.clone();
                    let layout = self.lit_skin_pipeline_layout.clone();
                    let shader = self.skin_shader.clone();
                    let legacy_fog = self.legacy_fog_compiled;
                    let model_wet = self.model_wet_compiled;
                    jobs.request(key, "mirror Ghoul2 variant", move || {
                        create_ghoul2_skin_pipeline_winding(&device, &layout, &shader, format,
                            1, mode, legacy_fog, model_wet, false, source, true, false, Variant::Ordinary.with_tidewater(tidewater && tidewater_model_mode(mode))).pipeline
                    });
                }
            }
        }
        if camera_portal_visible {
            for mode in DYNAMIC_MODEL_ALPHA_ORDER {
                if mode == DynamicModelAlphaMode::Glass { continue; }
                let index = mode.index();
                if self.model_alpha_mask & (1 << index) != 0 && self.camera_portal_model_pipelines[index].is_none() {
                    let key = PipelineJobKey::new("camera-portal-dynamic-model", index as u32, config);
                    if let Some(ready) = jobs.take_ready(key) {
                        self.camera_portal_model_pipelines[index] = Some(ready);
                    } else {
                        let device = device.clone(); let layout = self.lit_pipeline_layout.clone();
                        let shader = self.shader.clone(); let fog = self.legacy_fog_compiled;
                        let wet = self.model_wet_compiled;
                        jobs.request(key, "camera portal MD3 variant", move || {
                            create_dynamic_model_pipeline_inner_winding(&device, &layout, &shader,
                                format, 1, mode, fog, wet, false, false, false, false, Some(native::model(false, Variant::Ordinary.with_tidewater(tidewater && tidewater_model_mode(mode))))).pipeline
                        });
                    }
                }
                for (source, needed) in [(false, self.skin_alpha_mask), (true, self.skin_source_mask)] {
                    if needed & (1 << index) == 0 { continue; }
                    let pipeline = if source { &mut self.camera_portal_skin_source_pipelines[index] }
                        else { &mut self.camera_portal_skin_pipelines[index] };
                    if pipeline.is_some() { continue; }
                    let kind = if source { "camera-portal-ghoul2-source" } else { "camera-portal-ghoul2-model" };
                    let key = PipelineJobKey::new(kind, index as u32, config);
                    if let Some(ready) = jobs.take_ready(key) { *pipeline = Some(ready); }
                    else {
                        let device = device.clone(); let layout = self.lit_skin_pipeline_layout.clone();
                        let shader = self.skin_shader.clone(); let fog = self.legacy_fog_compiled;
                        let wet = self.model_wet_compiled;
                        jobs.request(key, "camera portal Ghoul2 variant", move || {
                            create_ghoul2_skin_pipeline_winding(&device, &layout, &shader,
                                format, 1, mode, fog, wet, false, source, false, false, Variant::Ordinary.with_tidewater(tidewater && tidewater_model_mode(mode))).pipeline
                        });
                    }
                }
            }
        }
        if !authored_portal_visible { return; }
        // Saber blade/core/glow are FX, not Ghoul2 meshes. Mirror them with
        // single-sample PSOs; ordinary MSAA FX PSOs cannot target this texture.
        // Do not compile these on maps without active mirror views.
        let fx_config = pipeline_hash(&(format, 1u32, self.legacy_fog_compiled,
            self.fx_zero_alpha_discard));
        for mode in DYNAMIC_MODEL_ALPHA_ORDER {
            if mode == DynamicModelAlphaMode::Glass { continue; }
            let index = mode.index();
            if self.planar_fx_sprite_pipelines[index].is_some()
                || !self.fx_sprite_draws.iter().any(|draw| draw.alpha_mode == mode && draw.shader() == FxShader::Sprite)
            { continue; }
            let Some(shader) = self.fx_sprite_shader.as_ref() else { continue; };
            let key = PipelineJobKey::new("planar-fx-sprite", index as u32, fx_config);
            if let Some(ready) = jobs.take_ready(key) {
                self.planar_fx_sprite_pipelines[index] = Some(ready);
            } else {
                let device = device.clone();
                let layout = self.pipeline_layout.clone();
                let shader = shader.clone();
                let fog = self.legacy_fog_compiled;
                let discard = self.fx_zero_alpha_discard;
                jobs.request(key, "mirror FX sprite variant", move || {
                    create_fx_sprite_pipeline(&device, &layout, &shader, format, 1, mode,
                        fog, discard, false, FxShader::Sprite)
                });
            }
        }
        if self.fx_sprite_draws.iter().any(|draw| draw.saber) {
            self.ensure_fx_saber_pipeline(jobs, device, SaberPipeline::Mirror, format, 1);
        }
        if self.fx_sprite_draws.iter().any(|draw| draw.rope) && self.planar_fx_rope_pipeline.is_none() {
            if let Some(shader) = self.fx_rope_shader.as_ref() {
                let key = PipelineJobKey::new("planar-fx-rope", 0, fx_config);
                if let Some(ready) = jobs.take_ready(key) {
                    self.planar_fx_rope_pipeline = Some(ready);
                } else {
                    let device = device.clone();
                    let layout = self.pipeline_layout.clone();
                    let shader = shader.clone();
                    let fog = self.legacy_fog_compiled;
                    let discard = self.fx_zero_alpha_discard;
                    jobs.request(key, "mirror rope variant", move || {
                        create_fx_sprite_pipeline(&device, &layout, &shader, format, 1,
                            DynamicModelAlphaMode::BlendUnlit, fog, discard, false, FxShader::Rope)
                    });
                }
            }
        }
    }

    pub(in crate::renderer) fn fx_sprite_pipeline_ready(
        &self,
        alpha_mode: DynamicModelAlphaMode,
    ) -> bool {
        match alpha_mode {
            DynamicModelAlphaMode::Opaque => self.fx_sprite_opaque_pipeline.is_some(),
            DynamicModelAlphaMode::Mask => self.fx_sprite_mask_pipeline.is_some(),
            DynamicModelAlphaMode::Blend => self.fx_sprite_blend_pipeline.is_some(),
            DynamicModelAlphaMode::BlendDepthWrite | DynamicModelAlphaMode::BlendUnlitDepthWrite | DynamicModelAlphaMode::Glass | DynamicModelAlphaMode::SightShellNoDepth | DynamicModelAlphaMode::StageMaskBlend | DynamicModelAlphaMode::ForceProtect => false,
            DynamicModelAlphaMode::MaskBlend => self.fx_sprite_mask_blend_pipeline.is_some(),
            DynamicModelAlphaMode::AdditiveOne => self.fx_sprite_additive_one_pipeline.is_some(),
            DynamicModelAlphaMode::Additive => self.fx_sprite_additive_pipeline.is_some(),
            DynamicModelAlphaMode::BlendUnlit => self.fx_sprite_blend_unlit_pipeline.is_some(),
            DynamicModelAlphaMode::Modulate => self.fx_sprite_modulate_pipeline.is_some(),
            DynamicModelAlphaMode::DstColorAdd => self.fx_sprite_dst_color_add_pipeline.is_some(),
            DynamicModelAlphaMode::Modulate2x => self.fx_sprite_modulate2x_pipeline.is_some(),
            DynamicModelAlphaMode::Darken => self.fx_sprite_darken_pipeline.is_some(),
            DynamicModelAlphaMode::Screen => self.fx_sprite_screen_pipeline.is_some(),
        }
    }

    pub(in crate::renderer) fn fx_sprite_pipeline(
        &self,
        alpha_mode: DynamicModelAlphaMode,
    ) -> Option<&wgpu::RenderPipeline> {
        match alpha_mode {
            DynamicModelAlphaMode::Opaque => self.fx_sprite_opaque_pipeline.as_ref(),
            DynamicModelAlphaMode::Mask => self.fx_sprite_mask_pipeline.as_ref(),
            DynamicModelAlphaMode::Blend => self.fx_sprite_blend_pipeline.as_ref(),
            DynamicModelAlphaMode::BlendDepthWrite | DynamicModelAlphaMode::BlendUnlitDepthWrite | DynamicModelAlphaMode::Glass | DynamicModelAlphaMode::SightShellNoDepth | DynamicModelAlphaMode::StageMaskBlend | DynamicModelAlphaMode::ForceProtect => None,
            DynamicModelAlphaMode::MaskBlend => self.fx_sprite_mask_blend_pipeline.as_ref(),
            DynamicModelAlphaMode::AdditiveOne => self.fx_sprite_additive_one_pipeline.as_ref(),
            DynamicModelAlphaMode::Additive => self.fx_sprite_additive_pipeline.as_ref(),
            DynamicModelAlphaMode::BlendUnlit => self.fx_sprite_blend_unlit_pipeline.as_ref(),
            DynamicModelAlphaMode::Modulate => self.fx_sprite_modulate_pipeline.as_ref(),
            DynamicModelAlphaMode::DstColorAdd => self.fx_sprite_dst_color_add_pipeline.as_ref(),
            DynamicModelAlphaMode::Modulate2x => self.fx_sprite_modulate2x_pipeline.as_ref(),
            DynamicModelAlphaMode::Darken => self.fx_sprite_darken_pipeline.as_ref(),
            DynamicModelAlphaMode::Screen => self.fx_sprite_screen_pipeline.as_ref(),
        }
    }

    pub(in crate::renderer) fn set_fx_sprite_pipeline(
        &mut self,
        alpha_mode: DynamicModelAlphaMode,
        pipeline: wgpu::RenderPipeline,
    ) {
        match alpha_mode {
            DynamicModelAlphaMode::Opaque => self.fx_sprite_opaque_pipeline = Some(pipeline),
            DynamicModelAlphaMode::Mask => self.fx_sprite_mask_pipeline = Some(pipeline),
            DynamicModelAlphaMode::Blend => self.fx_sprite_blend_pipeline = Some(pipeline),
            DynamicModelAlphaMode::BlendDepthWrite | DynamicModelAlphaMode::BlendUnlitDepthWrite | DynamicModelAlphaMode::Glass | DynamicModelAlphaMode::SightShellNoDepth | DynamicModelAlphaMode::StageMaskBlend | DynamicModelAlphaMode::ForceProtect => {},
            DynamicModelAlphaMode::MaskBlend => self.fx_sprite_mask_blend_pipeline = Some(pipeline),
            DynamicModelAlphaMode::AdditiveOne => {
                self.fx_sprite_additive_one_pipeline = Some(pipeline)
            }
            DynamicModelAlphaMode::Additive => self.fx_sprite_additive_pipeline = Some(pipeline),
            DynamicModelAlphaMode::BlendUnlit => {
                self.fx_sprite_blend_unlit_pipeline = Some(pipeline)
            }
            DynamicModelAlphaMode::Modulate => self.fx_sprite_modulate_pipeline = Some(pipeline),
            DynamicModelAlphaMode::DstColorAdd => {
                self.fx_sprite_dst_color_add_pipeline = Some(pipeline)
            }
            DynamicModelAlphaMode::Modulate2x => {
                self.fx_sprite_modulate2x_pipeline = Some(pipeline)
            }
            DynamicModelAlphaMode::Darken => self.fx_sprite_darken_pipeline = Some(pipeline),
            DynamicModelAlphaMode::Screen => self.fx_sprite_screen_pipeline = Some(pipeline),
        }
    }

    pub(in crate::renderer) fn ensure_fx_rope_pipeline(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
    ) {
        if self.fx_rope_pipeline.is_some() { return; }
        if self.fx_rope_shader.is_none() {
            let key = PipelineJobKey::new("fx-grapple-rope-shader", 0, 0);
            if let Some(shader) = jobs.take_ready::<wgpu::ShaderModule>(key) {
                self.fx_rope_shader = Some(shader);
            } else {
                let device = device.clone();
                jobs.request(key, "grappling rope shader", move || {
                    crate::renderer::slang_source::no_module(&device)
                });
                return;
            }
        }
        let config = pipeline_hash(&(
            self.fx_sprite_surface_format, self.fx_sprite_samples,
            self.legacy_fog_compiled, self.fx_zero_alpha_discard,
        ));
        let key = PipelineJobKey::new("fx-grapple-rope", 0, config);
        if let Some(pipeline) = jobs.take_ready::<wgpu::RenderPipeline>(key) {
            self.fx_rope_pipeline = Some(pipeline);
            return;
        }
        let device = device.clone();
        let layout = self.pipeline_layout.clone();
        let shader = self.fx_rope_shader.as_ref().expect("rope module above").clone();
        let format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let fog = self.legacy_fog_compiled;
        let zero_alpha_discard = self.fx_zero_alpha_discard;
        jobs.request(key, "grappling rope blend pipeline", move || {
            create_fx_sprite_pipeline(&device, &layout, &shader, format,
                samples, DynamicModelAlphaMode::BlendUnlit, fog,
                zero_alpha_discard, false, FxShader::Rope)
        });
    }

    /// One pipeline of the modern saber blade, compiled in the background.
    pub(in crate::renderer) fn ensure_fx_saber_pipeline(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
        variant: SaberPipeline, format: wgpu::TextureFormat, samples: u32,
    ) {
        let index = variant as usize;
        if self.fx_saber_pipelines[index].is_some() { return; }
        let fog = self.legacy_fog_compiled;
        let key = PipelineJobKey::new("fx-saber", index as u32, pipeline_hash(&(format, samples, fog)));
        if let Some(pipeline) = jobs.take_ready::<wgpu::RenderPipeline>(key) {
            self.fx_saber_pipelines[index] = Some(pipeline);
            return;
        }
        let device = device.clone();
        let layout = self.pipeline_layout.clone();
        jobs.request(key, "modern saber blade", move || {
            let shader = crate::renderer::slang_source::no_module(&device);
            if variant == SaberPipeline::Wireframe {
                return create_fx_sprite_wireframe_pipeline(&device, &layout, &shader, format, samples, FxShader::Saber);
            }
            // The glow replay blurs its picture: fogged light must not add fog colour.
            create_fx_sprite_pipeline(&device, &layout, &shader, format, samples, DynamicModelAlphaMode::AdditiveOne,
                fog, false, variant == SaberPipeline::Glow, FxShader::Saber)
        });
    }

    pub(in crate::renderer) fn ensure_fx_sprite_pipeline(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        alpha_mode: DynamicModelAlphaMode,
    ) {
        if self.fx_sprite_pipeline_ready(alpha_mode) {
            return;
        }

        // This shader used to be parsed/validated synchronously at the first FX
        // sprite sighting. Keep that laziness, but move even module creation off
        // the render thread before requesting any alpha-mode PSO.
        if self.fx_sprite_shader.is_none() {
            let shader_key = PipelineJobKey::new("fx-sprite-shader", 0, 0);
            if let Some(shader) = jobs.take_ready::<wgpu::ShaderModule>(shader_key) {
                self.fx_sprite_shader = Some(shader);
            } else {
                let device = device.clone();
                jobs.request(shader_key, "FX sprite shader module", move || {
                    crate::renderer::slang_source::no_module(&device)
                });
                return;
            }
        }

        if let Some(pipeline) = jobs.take_ready(self.fx_sprite_job(alpha_mode)) {
            self.set_fx_sprite_pipeline(alpha_mode, pipeline);
            return;
        }
        self.request_fx_sprite_pipeline(jobs, device, alpha_mode);
    }

    fn fx_sprite_job(&self, alpha_mode: DynamicModelAlphaMode) -> PipelineJobKey {
        PipelineJobKey::new("fx-sprite", alpha_mode.index() as u32, pipeline_hash(&(
            self.fx_sprite_surface_format,
            self.fx_sprite_samples,
            self.legacy_fog_compiled,
            self.fx_zero_alpha_discard,
        )))
    }

    fn request_fx_sprite_pipeline(
        &self, jobs: &mut PipelineJobManager, device: &wgpu::Device, alpha_mode: DynamicModelAlphaMode,
    ) {
        let Some(shader) = self.fx_sprite_shader.clone() else { return; };
        let key = self.fx_sprite_job(alpha_mode);
        let device = device.clone();
        let layout = self.pipeline_layout.clone();
        let surface_format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let legacy_fog = self.legacy_fog_compiled;
        let zero_alpha_discard = self.fx_zero_alpha_discard;
        jobs.request(key, "FX sprite alpha variant", move || {
            create_fx_sprite_pipeline(
                &device,
                &layout,
                &shader,
                surface_format,
                samples,
                alpha_mode,
                legacy_fog,
                zero_alpha_discard,
                false,
                FxShader::Sprite,
            )
        });
    }

    pub(in crate::renderer) fn ensure_fx_sprite_glow_pipeline(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        alpha_mode: DynamicModelAlphaMode,
    ) {
        let index = alpha_mode.index();
        if self.fx_sprite_glow_pipelines[index].is_some() {
            return;
        }
        // The ordinary lazy path owns shader-module creation. If it is not
        // ready yet, the authored replay simply waits for that worker result.
        let Some(shader) = self.fx_sprite_shader.as_ref() else {
            return;
        };
        let config = pipeline_hash(&(
            self.fx_sprite_surface_format,
            self.fx_sprite_samples,
            self.legacy_fog_compiled,
            self.fx_zero_alpha_discard,
        ));
        let key = PipelineJobKey::new("fx-sprite-glow", index as u32, config);
        if let Some(pipeline) = jobs.take_ready(key) {
            self.fx_sprite_glow_pipelines[index] = Some(pipeline);
            return;
        }
        let device = device.clone();
        let layout = self.pipeline_layout.clone();
        let shader = shader.clone();
        let surface_format = self.fx_sprite_surface_format;
        let samples = self.fx_sprite_samples;
        let legacy_fog = self.legacy_fog_compiled;
        let zero_alpha_discard = self.fx_zero_alpha_discard;
        jobs.request(key, "FX sprite authored glow alpha variant", move || {
            create_fx_sprite_pipeline(
                &device,
                &layout,
                &shader,
                surface_format,
                samples,
                alpha_mode,
                legacy_fog,
                zero_alpha_discard,
                true,
                FxShader::Sprite,
            )
        });
    }

    pub(in crate::renderer) fn ensure_wireframe_pipelines(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        samples: u32,
    ) {
        self.ensure_static_impostor_wire(jobs, device, surface_format, samples);
        let config = pipeline_hash(&(surface_format, samples));
        if !self.draws.is_empty() && self.wireframe_pipeline.is_none() {
            let key = PipelineJobKey::new("dynamic-wireframe", 0, config);
            if let Some(pipeline) = jobs.take_ready(key) {
                self.wireframe_pipeline = Some(pipeline);
            } else {
                let device = device.clone();
                let layout = self.pipeline_layout.clone();
                let shader = self.shader.clone();
                jobs.request(key, "dynamic model wireframe", move || {
                    create_dynamic_wireframe_pipeline(
                        &device,
                        &layout,
                        &shader,
                        surface_format,
                        samples,
                    )
                });
            }
        }
        if !self.fx_sprite_draws.is_empty() && self.fx_sprite_wireframe_pipeline.is_none() {
            if let Some(shader) = self.fx_sprite_shader.as_ref() {
                let key = PipelineJobKey::new("dynamic-wireframe", 1, config);
                if let Some(pipeline) = jobs.take_ready(key) {
                    self.fx_sprite_wireframe_pipeline = Some(pipeline);
                } else {
                    let device = device.clone();
                    let layout = self.pipeline_layout.clone();
                    let shader = shader.clone();
                    jobs.request(key, "FX sprite wireframe", move || {
                        create_fx_sprite_wireframe_pipeline(
                            &device,
                            &layout,
                            &shader,
                            surface_format,
                            samples,
                            FxShader::Sprite,
                        )
                    });
                }
            }
        }
        if self.fx_sprite_draws.iter().any(|draw| draw.saber) {
            self.ensure_fx_saber_pipeline(jobs, device, SaberPipeline::Wireframe, surface_format, samples);
        }
        // Rope wireframe remains lazy even when r_showtris is enabled.
        if self.fx_sprite_draws.iter().any(|draw| draw.rope)
            && self.fx_rope_wireframe_pipeline.is_none()
        {
            if let Some(shader) = self.fx_rope_shader.as_ref() {
                let key = PipelineJobKey::new("dynamic-wireframe", 3, config);
                if let Some(pipeline) = jobs.take_ready(key) {
                    self.fx_rope_wireframe_pipeline = Some(pipeline);
                } else {
                    let device = device.clone();
                    let layout = self.pipeline_layout.clone();
                    let shader = shader.clone();
                    jobs.request(key, "grapple rope wireframe", move || {
                        create_fx_sprite_wireframe_pipeline(&device, &layout,
                            &shader, surface_format, samples, FxShader::Rope)
                    });
                }
            }
        }
        if !self.skin_draws.is_empty() && self.skin_wireframe_pipeline.is_none() {
            let key = PipelineJobKey::new("dynamic-wireframe", 2, config);
            if let Some(pipeline) = jobs.take_ready(key) {
                self.skin_wireframe_pipeline = Some(pipeline);
            } else {
                let device = device.clone();
                let layout = self.skin_pipeline_layout.clone();
                let shader = self.skin_shader.clone();
                jobs.request(key, "Ghoul2 wireframe", move || {
                    create_ghoul2_wireframe_pipeline(
                        &device,
                        &layout,
                        &shader,
                        surface_format,
                        samples,
                    )
                });
            }
        }
    }

    pub(in crate::renderer) fn ensure_entity_shadow_pipelines(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        reverse_z: bool,
        unclipped_depth: bool,
    ) {
        self.ensure_entity_shadow_slot(jobs, device, usize::from(reverse_z), reverse_z, unclipped_depth, crate::renderer::depth_format());
    }

    /// cg_shadows 3 character atlas: forward-Z, 16-bit depth (slot 2).
    pub(in crate::renderer) fn ensure_character_map_pipelines(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        unclipped_depth: bool,
    ) {
        self.ensure_entity_shadow_slot(jobs, device, 2, false, unclipped_depth, wgpu::TextureFormat::Depth16Unorm);
    }

    fn ensure_entity_shadow_slot(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        slot: usize,
        reverse_z: bool,
        unclipped_depth: bool,
        format: wgpu::TextureFormat,
    ) {
        if self.entity_shadow_pipelines[slot].is_some() {
            return;
        }
        let key = PipelineJobKey::new(
            "entity-shadow",
            slot as u32,
            pipeline_hash(&(reverse_z, unclipped_depth, format)),
        );
        if let Some(pipelines) = jobs.take_ready::<[wgpu::RenderPipeline; 4]>(key) {
            self.entity_shadow_pipelines[slot] = Some(pipelines);
            return;
        }
        let device = device.clone();
        let pipeline_layout = self.pipeline_layout.clone();
        let shader = self.shader.clone();
        let skin_pipeline_layout = self.skin_pipeline_layout.clone();
        let skin_shader = self.skin_shader.clone();
        jobs.request(key, "entity shadow variants", move || {
            let md3_vertex_layout = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<DynamicModelVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &DYNAMIC_MODEL_VERTEX_ATTRIBUTES,
            };
            let skin_vertex_layout = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Ghoul2GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &GHOUL2_GPU_VERTEX_ATTRIBUTES,
            };
            [
                create_entity_shadow_pipeline(
                    &device,
                    &pipeline_layout,
                    &shader,
                    md3_vertex_layout.clone(),
                    false,
                    reverse_z,
                    unclipped_depth,
                    format,
                    "JKA entity shadow pipeline",
                ),
                create_entity_shadow_pipeline(
                    &device,
                    &pipeline_layout,
                    &shader,
                    md3_vertex_layout,
                    true,
                    reverse_z,
                    unclipped_depth,
                    format,
                    "JKA entity shadow alpha-test pipeline",
                ),
                create_entity_shadow_pipeline(
                    &device,
                    &skin_pipeline_layout,
                    &skin_shader,
                    skin_vertex_layout.clone(),
                    false,
                    reverse_z,
                    unclipped_depth,
                    format,
                    "JKA Ghoul2 entity shadow pipeline",
                ),
                create_entity_shadow_pipeline(
                    &device,
                    &skin_pipeline_layout,
                    &skin_shader,
                    skin_vertex_layout,
                    true,
                    reverse_z,
                    unclipped_depth,
                    format,
                    "JKA Ghoul2 entity shadow alpha-test pipeline",
                ),
            ]
        });
    }
}

pub(in crate::renderer) fn create_dynamic_wireframe_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some("JKA dynamic model wireframe pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<DynamicModelVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &DYNAMIC_MODEL_VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Line,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(false),
            depth_compare: Some(camera_depth_compare()),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_wireframe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    native::render(device,native::model(false,Variant::Ordinary),&desc)
}

pub(in crate::renderer) fn create_ghoul2_wireframe_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some("JKA Ghoul2 wireframe pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Ghoul2GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &GHOUL2_GPU_VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Line,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(false),
            depth_compare: Some(camera_depth_compare()),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_wireframe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    native::render(device,native::model(true,Variant::Ordinary),&desc)
}

pub(in crate::renderer) fn fx_sprite_blend(
    alpha_mode: DynamicModelAlphaMode,
) -> Option<wgpu::BlendState> {
    model_blend(alpha_mode)
}

/// Authored model blend equations, shared by CPU models, Ghoul2 and FX sprites.
fn model_blend(alpha_mode: DynamicModelAlphaMode) -> Option<wgpu::BlendState> {
    match alpha_mode {
        DynamicModelAlphaMode::AdditiveOne => Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        DynamicModelAlphaMode::Additive | DynamicModelAlphaMode::SightShellNoDepth => Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        DynamicModelAlphaMode::Blend
        | DynamicModelAlphaMode::BlendDepthWrite
        | DynamicModelAlphaMode::BlendUnlitDepthWrite
        | DynamicModelAlphaMode::MaskBlend
        | DynamicModelAlphaMode::StageMaskBlend
        | DynamicModelAlphaMode::BlendUnlit => Some(wgpu::BlendState::ALPHA_BLENDING),
        // Glass is opaque (alpha 1), except the Dune Force Protect shield.
        DynamicModelAlphaMode::ForceProtect | DynamicModelAlphaMode::Glass => Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        DynamicModelAlphaMode::Modulate => Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        }),
        DynamicModelAlphaMode::DstColorAdd => Some(wgpu::BlendState {
            // Exact GL_DST_COLOR GL_ONE fixed-function equation:
            // src * dst + dst.
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::DstAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        DynamicModelAlphaMode::Modulate2x => Some(wgpu::BlendState {
            // Exact GL_DST_COLOR GL_SRC_COLOR: 2 * src * dst.
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Src,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::DstAlpha,
                dst_factor: wgpu::BlendFactor::SrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        DynamicModelAlphaMode::Darken => Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::OneMinusSrc,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        }),
        DynamicModelAlphaMode::Screen => Some(wgpu::BlendState {
            // OpenJK GL_ONE GL_ONE_MINUS_SRC_COLOR, NOT alpha blending.
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrc,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        _ => None,
    }
}

fn model_vertex_entry(alpha_mode: DynamicModelAlphaMode) -> &'static str {
    if alpha_mode == DynamicModelAlphaMode::ForceProtect { "vs_force_protect" } else { "vs_main" }
}

/// Shared model material entry points; SkinGore overrides this at its call site.
fn model_fragment_entry(alpha_mode: DynamicModelAlphaMode) -> &'static str {
    match alpha_mode {
        DynamicModelAlphaMode::Mask | DynamicModelAlphaMode::MaskBlend => "fs_mask",
        DynamicModelAlphaMode::StageMaskBlend => "fs_stage_mask_blend",
        DynamicModelAlphaMode::Glass => "fs_glass",
        DynamicModelAlphaMode::ForceProtect => "fs_force_protect",
        // OpenJK GLFOGOVERRIDE_BLACK for GL_ONE GL_ONE and
        // GL_DST_COLOR GL_ZERO stages under r_drawfog 2.
        DynamicModelAlphaMode::AdditiveOne | DynamicModelAlphaMode::Modulate => {
            "fs_unlit_fog_black"
        }
        DynamicModelAlphaMode::Additive
        | DynamicModelAlphaMode::SightShellNoDepth
        | DynamicModelAlphaMode::BlendUnlit
        | DynamicModelAlphaMode::BlendUnlitDepthWrite
        | DynamicModelAlphaMode::DstColorAdd
        | DynamicModelAlphaMode::Modulate2x
        | DynamicModelAlphaMode::Darken
        | DynamicModelAlphaMode::Screen => "fs_unlit",
        _ => "fs_main",
    }
}

/// CG_ImpactMark for one blob shadow. The request is in render space: `center`
/// on the collision plane, `left`/`up` the in-plane half axes (length = radius)
/// with `left x up` the plane normal. The shared projector works in JKA space,
/// which is a pure rotation away, so handedness carries over. UVs follow
/// CG_ImpactMark: 0.5 + delta . axis * 0.5 / radius.
#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn project_blob_shadow_mark(
    surfaces: &jka_assets::bsp::MarkSurfaces,
    buffer: &mut jka_assets::bsp::MarkBuffer,
    center: Vec3,
    left: Vec3,
    up: Vec3,
    tint: [f32; 4],
    shade: f32,
    legacy_blob: bool,
    // Deep snow darkens itself (`write_snow_blobs`).
    snow: Option<&crate::renderer::deep_snow::DeepSnow>,
    vertices: &mut Vec<DynamicModelVertex>,
    indices: &mut Vec<u32>,
) {
    let radius = left.length();
    let normal = left.cross(up).normalize_or_zero();
    if radius <= 0.0 || normal == Vec3::ZERO {
        return;
    }
    let to_jka = |v: Vec3| Vec3::from_array(scene::jka_position(v.to_array()));
    let to_render = |v: Vec3| Vec3::from_array(scene::render_position(v.to_array()));
    let (center_jka, u_axis, v_axis, normal_jka) = (
        to_jka(center),
        to_jka(left / radius),
        to_jka(up / radius),
        to_jka(normal),
    );
    // CG_ImpactMark winds its quad with axis1 x axis2 = -normal.
    let (a1, a2) = (u_axis * radius, -v_axis * radius);
    let quad = [
        center_jka - a1 - a2,
        center_jka + a1 - a2,
        center_jka + a1 + a2,
        center_jka - a1 + a2,
    ]
    .map(|point| point.to_array());
    surfaces.project_blob(
        &quad,
        (normal_jka * -BLOB_MARK_PROJECTION).to_array(),
        buffer,
    );
    let inverse_diameter = 0.5 / radius;
    for (polygon, surface_normal) in buffer.iter() {
        if let Some(snow) = snow {
            let middle = polygon.iter().map(|point| Vec3::from_array(*point)).sum::<Vec3>() / polygon.len().max(1) as f32;
            if snow.covers(to_render(middle)) { continue; }
        }
        let base = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
        let render_normal = to_render(Vec3::from_array(surface_normal));
        for point in polygon {
            let world = Vec3::from_array(*point);
            let delta = world - center_jka;
            vertices.push(DynamicModelVertex { foliage_wind: 0.0,
                position: (to_render(world) + render_normal * BLOB_MARK_SURFACE_LIFT).to_array(),
                normal: render_normal.to_array(),
                uv: [
                    0.5 + delta.dot(u_axis) * inverse_diameter,
                    0.5 + delta.dot(v_axis) * inverse_diameter,
                ],
                // Stock markShadow uses alphaGen vertex and source-alpha
                // blending. Ground rings tint the projected white outline;
                // classic blobs stay black and modulate only their alpha.
                color: [tint[0], tint[1], tint[2], tint[3] * shade],
                // Negative metadata tags classic blobs without a new vertex
                // layout or changing the positive RF_DEPTHHACK values.
                depth_hack: if legacy_blob { -1.0 } else { 0.0 },
                water_wetness: 0.0,
            });
        }
        // The mark index keeps the world mesh's OpenJK (clockwise) winding for BSP
        // maps but already-reversed render winding for source-map worlds, and the
        // dynamic-model pipeline culls back faces. Wind each triangle to face along
        // the surface normal so both come out visible.
        for fan in 1..polygon.len() as u32 - 1 {
            let corner =
                |offset: u32| Vec3::from_array(vertices[(base + offset) as usize].position);
            let facing = (corner(fan) - corner(0))
                .cross(corner(fan + 1) - corner(0))
                .dot(render_normal);
            if facing < 0.0 {
                indices.extend_from_slice(&[base, base + fan + 1, base + fan]);
            } else {
                indices.extend_from_slice(&[base, base + fan, base + fan + 1]);
            }
        }
    }
}

/// Which FX vertex/fragment module a sprite pipeline was built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::renderer) enum FxShader {
    /// Instanced quads and GPU lightning ribbons.
    Sprite,
    Rope,
    /// Modern saber blades.
    Saber,
    /// Storage-pulled particles: no vertex buffer, extra bind group.
    Resident,
}

impl FxShader {
    fn recipe(self) -> Recipe<'static> {
        const SPRITE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/fx_sprite.slang"));
        const ROPE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/fx_rope.slang"));
        const SABER: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/fx_saber.slang"));
        const RESIDENT: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/fx_resident_sprite.slang"));
        const CAMERA: &[u32] = &[0, 1, 2, 3, 4];
        const MATERIAL: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let (source, groups): (&'static str, &'static [&'static [u32]]) = match self {
            Self::Sprite => (SPRITE, &[CAMERA, MATERIAL]),
            Self::Rope => (ROPE, &[CAMERA, MATERIAL]),
            Self::Saber => (SABER, &[CAMERA, MATERIAL]),
            Self::Resident => (RESIDENT, &[CAMERA, MATERIAL, &[0, 1, 2]]),
        };
        Recipe { tidewater: false, vertex: source, fragment: source, groups }
    }
}

pub(in crate::renderer) fn create_fx_sprite_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    alpha_mode: DynamicModelAlphaMode,
    legacy_fog: bool,
    zero_alpha_discard: bool,
    force_fog_black: bool,
    kind: FxShader,
) -> wgpu::RenderPipeline {
    let sprite_attributes = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<FxGpuSpriteInstance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &FX_GPU_SPRITE_INSTANCE_ATTRIBUTES,
    })];
    native::render(device, kind.recipe(), &wgpu::RenderPipelineDescriptor {
        label: Some(match alpha_mode {
            DynamicModelAlphaMode::Opaque => "JKA GPU FX sprite opaque pipeline",
            DynamicModelAlphaMode::Mask => "JKA GPU FX sprite alpha-test pipeline",
            DynamicModelAlphaMode::Blend => "JKA GPU FX sprite blend pipeline",
            DynamicModelAlphaMode::BlendDepthWrite | DynamicModelAlphaMode::BlendUnlitDepthWrite => "JKA GPU FX sprite blended depth-writing pipeline",
            DynamicModelAlphaMode::StageMaskBlend => "JKA authored masked blend stage",
            DynamicModelAlphaMode::MaskBlend => {
                "JKA GPU FX sprite alpha-test forced-alpha pipeline"
            }
            DynamicModelAlphaMode::AdditiveOne => "JKA GPU FX sprite GL_ONE GL_ONE pipeline",
            DynamicModelAlphaMode::Additive | DynamicModelAlphaMode::SightShellNoDepth => "JKA GPU FX sprite src-alpha additive pipeline",
            DynamicModelAlphaMode::BlendUnlit => "JKA GPU FX sprite alpha-blend pipeline",
            DynamicModelAlphaMode::Modulate => "JKA GPU FX sprite modulate pipeline",
            DynamicModelAlphaMode::DstColorAdd => "JKA GPU FX sprite GL_DST_COLOR GL_ONE pipeline",
            DynamicModelAlphaMode::Modulate2x => "JKA GPU FX sprite modulate2x pipeline",
            DynamicModelAlphaMode::Darken => "JKA GPU FX sprite darken pipeline",
            DynamicModelAlphaMode::Screen => "JKA GPU FX sprite GL_ONE GL_ONE_MINUS_SRC_COLOR pipeline",
            DynamicModelAlphaMode::Glass => "JKA GPU FX sprite glass fallback pipeline",
            DynamicModelAlphaMode::ForceProtect => "JKA GPU FX sprite without a shell pipeline",
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: if kind == FxShader::Resident { &[] } else { &sprite_attributes },
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(dynamic_model_writes_depth(alpha_mode)),
            depth_compare: Some(if alpha_mode == DynamicModelAlphaMode::SightShellNoDepth {
                wgpu::CompareFunction::Always
            } else { camera_depth_compare() }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(match alpha_mode {
                DynamicModelAlphaMode::Mask | DynamicModelAlphaMode::MaskBlend => "fs_mask",
                DynamicModelAlphaMode::AdditiveOne | DynamicModelAlphaMode::Modulate => {
                    "fs_unlit_fog_black"
                }
                DynamicModelAlphaMode::Additive
                | DynamicModelAlphaMode::SightShellNoDepth
                | DynamicModelAlphaMode::Blend
                | DynamicModelAlphaMode::BlendUnlit
                    if zero_alpha_discard =>
                {
                    "fs_unlit_zero_alpha"
                }
                DynamicModelAlphaMode::Additive
                | DynamicModelAlphaMode::SightShellNoDepth
                | DynamicModelAlphaMode::BlendUnlit
                | DynamicModelAlphaMode::BlendUnlitDepthWrite
                | DynamicModelAlphaMode::DstColorAdd
                | DynamicModelAlphaMode::Modulate2x
                | DynamicModelAlphaMode::Darken
                | DynamicModelAlphaMode::Screen => "fs_unlit",
                _ => "fs_main",
            }),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[
                    ("ENABLE_LEGACY_FOG", f64::from(u8::from(legacy_fog))),
                    ("FORCE_FOG_BLACK", f64::from(u8::from(force_fog_black))),
                ],
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: if kind == FxShader::Saber { Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) }
                    else { fx_sprite_blend(alpha_mode) },
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

pub(in crate::renderer) fn create_fx_sprite_wireframe_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    kind: FxShader,
) -> wgpu::RenderPipeline {
    native::render(device, kind.recipe(), &wgpu::RenderPipelineDescriptor {
        label: Some("JKA GPU FX sprite wireframe pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<FxGpuSpriteInstance>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &FX_GPU_SPRITE_INSTANCE_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Line,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(false),
            depth_compare: Some(camera_depth_compare()),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_wireframe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

pub(in crate::renderer) fn create_dynamic_model_glow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    alpha_mode: DynamicModelAlphaMode,
    legacy_fog: bool,
    model_wet: bool,
) -> wgpu::RenderPipeline {
    create_dynamic_model_pipeline_inner(
        device,
        layout,
        shader,
        surface_format,
        samples,
        alpha_mode,
        legacy_fog,
        model_wet,
        false,
        true,
        false,
    )
}

pub(in crate::renderer) fn create_dynamic_model_pipeline_inner(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    alpha_mode: DynamicModelAlphaMode,
    legacy_fog: bool,
    // ENABLE_MODEL_WET; ignored for RT receivers, whose module keeps the default.
    model_wet: bool,
    rt_receiver: bool,
    force_fog_black: bool,
    studio_capture: bool,
) -> wgpu::RenderPipeline {
    create_dynamic_model_pipeline_inner_winding(device, layout, shader, surface_format,
        samples, alpha_mode, legacy_fog, model_wet, rt_receiver, force_fog_black,
        studio_capture, false, if rt_receiver { None } else { Some(native::model(false, if alpha_mode == DynamicModelAlphaMode::Glass { Variant::Glass } else { Variant::Ordinary })) }).pipeline
}

pub(in crate::renderer) fn create_dynamic_model_pipeline_recipe(
    device:&wgpu::Device, layout:&wgpu::PipelineLayout, shader:&wgpu::ShaderModule,
    format:wgpu::TextureFormat, samples:u32, mode:DynamicModelAlphaMode, fog:bool, wet:bool,
    raw_tint:bool, recipe:Recipe<'_>,
)->wgpu::RenderPipeline {
    create_dynamic_model_pipeline_inner_winding(device,layout,shader,format,samples,mode,fog,wet,raw_tint,false,false,false,Some(recipe)).pipeline
}

pub(in crate::renderer) fn create_dynamic_model_pipeline_recipe_tracked(
    device:&wgpu::Device, layout:&wgpu::PipelineLayout, shader:&wgpu::ShaderModule,
    format:wgpu::TextureFormat, samples:u32, mode:DynamicModelAlphaMode, fog:bool, wet:bool,
    raw_tint:bool, recipe:Recipe<'_>,
)->native::TrackedPipeline {
    create_dynamic_model_pipeline_inner_winding(device,layout,shader,format,samples,mode,fog,wet,raw_tint,false,false,false,Some(recipe))
}

fn create_dynamic_model_pipeline_inner_winding(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    alpha_mode: DynamicModelAlphaMode,
    legacy_fog: bool,
    model_wet: bool,
    rt_receiver: bool,
    force_fog_black: bool,
    studio_capture: bool,
    mirror_view: bool,
    recipe: Option<Recipe<'_>>,
) -> native::TrackedPipeline {
    let mut fragment_constants = vec![
        ("ENABLE_LEGACY_FOG", f64::from(u8::from(legacy_fog))),
        ("FORCE_FOG_BLACK", f64::from(u8::from(force_fog_black))),
    ];
    if !rt_receiver {
        fragment_constants.push(("ENABLE_MODEL_WET", f64::from(u8::from(model_wet))));
    }
    if studio_capture {
        fragment_constants.push(("CAPTURE_OPAQUE_ALPHA",f64::from(u8::from(matches!(alpha_mode,
            DynamicModelAlphaMode::Opaque|DynamicModelAlphaMode::Mask)))));
    }
    let vertex_layouts = [
        Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<DynamicModelVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &DYNAMIC_MODEL_VERTEX_ATTRIBUTES,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &RT_RECEIVER_RAW_COLOR_ATTRIBUTES,
        }),
    ];
    let blend = model_blend(alpha_mode);
    let blend=studio_capture_blend(alpha_mode,blend,studio_capture);
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some(match alpha_mode {
            DynamicModelAlphaMode::Opaque => "JKA dynamic model opaque pipeline",
            DynamicModelAlphaMode::Mask => "JKA dynamic model alpha-test pipeline",
            DynamicModelAlphaMode::Blend => "JKA dynamic model blend pipeline",
            DynamicModelAlphaMode::BlendDepthWrite => "JKA dynamic model blended depth-writing pipeline",
            DynamicModelAlphaMode::BlendUnlitDepthWrite => "JKA dynamic model unlit blended depth-writing pipeline",
            DynamicModelAlphaMode::StageMaskBlend => "JKA authored masked blend stage",
            DynamicModelAlphaMode::MaskBlend => {
                "JKA dynamic model alpha-test forced-alpha pipeline"
            }
            DynamicModelAlphaMode::AdditiveOne => {
                "JKA dynamic model GL_ONE GL_ONE additive unlit pipeline"
            }
            DynamicModelAlphaMode::Additive | DynamicModelAlphaMode::SightShellNoDepth => {
                "JKA dynamic model src-alpha additive unlit pipeline"
            }
            DynamicModelAlphaMode::BlendUnlit => "JKA dynamic model alpha-blend unlit pipeline",
            DynamicModelAlphaMode::Modulate => "JKA dynamic model modulate unlit pipeline",
            DynamicModelAlphaMode::DstColorAdd => "JKA dynamic model GL_DST_COLOR GL_ONE pipeline",
            DynamicModelAlphaMode::Modulate2x => {
                "JKA dynamic model GL_DST_COLOR GL_SRC_COLOR pipeline"
            }
            DynamicModelAlphaMode::Darken => "JKA dynamic model darken unlit pipeline",
            DynamicModelAlphaMode::Screen => "JKA dynamic model GL_ONE GL_ONE_MINUS_SRC_COLOR pipeline",
            DynamicModelAlphaMode::Glass => "JKA dynamic model glass transmission pipeline",
            DynamicModelAlphaMode::ForceProtect => "JKA dynamic model Force Protect pipeline",
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(model_vertex_entry(alpha_mode)),
            compilation_options: Default::default(),
            buffers: &vertex_layouts[..if rt_receiver { 2 } else { 1 }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            // Reflection matrices reverse handedness; TaystJK GL_Cull switches
            // GL_FRONT/GL_BACK when viewParms.isMirror.
            front_face: if mirror_view { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw },
            cull_mode: Some(wgpu::Face::Back),
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(dynamic_model_writes_depth(alpha_mode)),
            depth_compare: Some(if alpha_mode == DynamicModelAlphaMode::SightShellNoDepth {
                wgpu::CompareFunction::Always
            } else { camera_depth_compare() }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(model_fragment_entry(alpha_mode)),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &fragment_constants,
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    // Every view asks for its ordinary recipe; the shell has its own in all of them.
    let recipe = if alpha_mode == DynamicModelAlphaMode::ForceProtect { recipe.map(|_| native::force_protect(false)) } else { recipe };
    if let Some(recipe) = recipe { native::render_tracked(device, recipe, &desc) } else { native::as_given_tracked(device,&desc) }
}

pub(in crate::renderer) fn create_ghoul2_skin_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    alpha_mode: DynamicModelAlphaMode,
    legacy_fog: bool,
    model_wet: bool,
    force_fog_black: bool,
    source_material: bool,
) -> wgpu::RenderPipeline {
    create_ghoul2_skin_pipeline_winding(device, layout, shader, surface_format, samples,
        alpha_mode, legacy_fog, model_wet, force_fog_black, source_material, false, false, Variant::Ordinary).pipeline
}

/// Lazy, source-only overlay pipeline: Mask retains the stock Ghoul2 GPU
/// vertex skinning, but presents the original SkinGore wound material.
pub(in crate::renderer) fn create_ghoul2_skin_gore_pipeline(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat, samples: u32, fog: bool, wet: bool,
) -> wgpu::RenderPipeline {
    create_ghoul2_skin_pipeline_winding(device,layout,shader,format,samples,
        DynamicModelAlphaMode::Mask,fog,wet,false,false,false,true,Variant::Gore).pipeline
}

pub(in crate::renderer) fn create_ghoul2_skin_pipeline_variant(
    device:&wgpu::Device,layout:&wgpu::PipelineLayout,shader:&wgpu::ShaderModule,
    format:wgpu::TextureFormat,samples:u32,mode:DynamicModelAlphaMode,fog:bool,wet:bool,
    source_material:bool,variant:Variant,
)->wgpu::RenderPipeline {
    create_ghoul2_skin_pipeline_winding(device,layout,shader,format,samples,mode,fog,wet,false,source_material,false,false,variant).pipeline
}


fn create_ghoul2_skin_pipeline_winding(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    alpha_mode: DynamicModelAlphaMode,
    legacy_fog: bool,
    model_wet: bool,
    force_fog_black: bool,
    source_material: bool,
    mirror_view: bool,
    skin_gore: bool,
    variant: Variant,
) -> native::TrackedPipeline {
    let blend = model_blend(alpha_mode);
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some(match alpha_mode {
            DynamicModelAlphaMode::Opaque => "JKA Ghoul2 GPU skin opaque pipeline",
            DynamicModelAlphaMode::Mask => "JKA Ghoul2 GPU skin alpha-test pipeline",
            DynamicModelAlphaMode::Blend => "JKA Ghoul2 GPU skin blend pipeline",
            DynamicModelAlphaMode::BlendDepthWrite => "JKA Ghoul2 GPU skin blended depth-writing pipeline",
            DynamicModelAlphaMode::BlendUnlitDepthWrite => "JKA Ghoul2 GPU skin unlit blended depth-writing pipeline",
            DynamicModelAlphaMode::StageMaskBlend => "JKA authored masked blend stage",
            DynamicModelAlphaMode::MaskBlend => {
                "JKA Ghoul2 GPU skin alpha-test forced-alpha pipeline"
            }
            DynamicModelAlphaMode::AdditiveOne => {
                "JKA Ghoul2 GPU skin GL_ONE GL_ONE additive unlit pipeline"
            }
            DynamicModelAlphaMode::Additive | DynamicModelAlphaMode::SightShellNoDepth => {
                "JKA Ghoul2 GPU skin src-alpha additive unlit pipeline"
            }
            DynamicModelAlphaMode::BlendUnlit => "JKA Ghoul2 GPU skin alpha-blend unlit pipeline",
            DynamicModelAlphaMode::Modulate => "JKA Ghoul2 GPU skin modulate unlit pipeline",
            DynamicModelAlphaMode::DstColorAdd => {
                "JKA Ghoul2 GPU skin GL_DST_COLOR GL_ONE pipeline"
            }
            DynamicModelAlphaMode::Modulate2x => {
                "JKA Ghoul2 GPU skin GL_DST_COLOR GL_SRC_COLOR pipeline"
            }
            DynamicModelAlphaMode::Darken => "JKA Ghoul2 GPU skin darken unlit pipeline",
            DynamicModelAlphaMode::Screen => "JKA Ghoul2 GPU skin GL_ONE GL_ONE_MINUS_SRC_COLOR pipeline",
            DynamicModelAlphaMode::Glass => "JKA Ghoul2 GPU skin glass transmission pipeline",
            DynamicModelAlphaMode::ForceProtect => "JKA Ghoul2 GPU skin Force Protect pipeline",
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(model_vertex_entry(alpha_mode)),
            // vs_main reads this one too: a Source material's lighting is
            // evaluated per pixel, so the vertex stage must not also fold the
            // light grid into the draw colour.
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[(
                    "ENABLE_SOURCE_MATERIAL",
                    f64::from(u8::from(source_material)),
                )],
                ..Default::default()
            },
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Ghoul2GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &GHOUL2_GPU_VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            // Mirror-view camera reverses triangle winding (TaystJK GL_Cull).
            front_face: if mirror_view { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw },
            cull_mode: Some(wgpu::Face::Back),
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(dynamic_model_writes_depth(alpha_mode)),
            depth_compare: Some(if alpha_mode == DynamicModelAlphaMode::SightShellNoDepth {
                wgpu::CompareFunction::Always
            } else { camera_depth_compare() }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            alpha_to_coverage_enabled: skin_gore && samples > 1,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if skin_gore { "fs_skin_gore" } else { model_fragment_entry(alpha_mode) }),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[
                    ("ENABLE_LEGACY_FOG", f64::from(u8::from(legacy_fog))),
                    ("FORCE_FOG_BLACK", f64::from(u8::from(force_fog_black))),
                    ("ENABLE_MODEL_WET", f64::from(u8::from(model_wet))),
                    (
                        "ENABLE_SOURCE_MATERIAL",
                        f64::from(u8::from(source_material)),
                    ),
                ],
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    if alpha_mode == DynamicModelAlphaMode::ForceProtect {
        return native::render_tracked(device, native::force_protect(true), &desc);
    }
    native::render_tracked(device,native::model(true, if alpha_mode == DynamicModelAlphaMode::Glass { Variant::Glass.with_tidewater(variant.tidewater()) } else { variant }),&desc)
}

pub(in crate::renderer) fn create_world_wireframe_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    surface_format: wgpu::TextureFormat,
    msaa_samples: u32,
    shader_variant: WorldShaderVariantKey,
) -> wgpu::RenderPipeline {
    let shader_variant = shader_variant.without_ubershader();
    let shader_constants = shader_variant.compilation_constants().into_iter()
        .filter(|(name, _)| *name != "JK2_LEGACY_COLOR")
        .collect::<Vec<_>>();
    let vertex_constants = shader_constants.iter().copied()
        .filter(|(name, _)| !matches!(*name, "ENABLE_RAY_TRACED_SHADOWS" | "ENABLE_ALPHA_TEST"))
        .collect::<Vec<_>>();
    let vertex_entry = "vs_main";
    let modules = world_stage_modules(device, layout, Some(shader_variant), None, vertex_entry, "fs_wireframe",
        &vertex_constants, &shader_constants);
    let pipeline_cache = crate::pipeline_cache::get();
    let descriptor = wgpu::RenderPipelineDescriptor {
        label: Some("JKA deformed-world wireframe pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &modules.vertex,
            entry_point: Some(vertex_entry),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Line,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &modules.fragment,
            entry_point: Some("fs_wireframe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    create_world_descriptor(device, &descriptor, vertex_entry, "fs_wireframe")
}

/// Both Slang stages of a world pipeline, or placeholders without entry points
/// when one did not compile (`prepare` reported why).
fn world_stage_modules(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, variant: Option<WorldShaderVariantKey>,
    material: Option<MaterialFragmentKey>, vertex_entry: &str, fragment_entry: &str,
    vertex_constants: &[(&str, f64)], fragment_constants: &[(&str, f64)],
) -> crate::renderer::world::shader_input::StageModules {
    crate::renderer::world::shader_input::prepare(device, layout, variant, material,
        vertex_entry, fragment_entry, vertex_constants, fragment_constants)
        .unwrap_or_else(|| {
            let module = crate::renderer::slang_source::no_module(device);
            crate::renderer::world::shader_input::StageModules { vertex: module.clone(), fragment: module }
        })
}

/// Create a world pipeline from Slang modules and name it if wgpu rejects it.
fn create_world_descriptor(
    device: &wgpu::Device, descriptor: &wgpu::RenderPipelineDescriptor<'_>, vertex_entry: &str, fragment_entry: &str,
) -> wgpu::RenderPipeline {
    use crate::renderer::world::shader_input::{log_slang_failure, record_compiler};
    use wgpu::hal::djk_shader_progress::{self as shader_progress, Origin};
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let pipeline = shader_progress::with_native_pair(Some((Origin::Slang, Origin::Slang)),
        || device.create_render_pipeline(descriptor));
    let validation = futures_lite::future::block_on(validation.pop());
    let internal = futures_lite::future::block_on(internal.pop());
    match validation.or(internal) {
        Some(error) => log_slang_failure(&format!("world pipeline vs={vertex_entry} fs={fragment_entry}: {error}")),
        None => record_compiler(true, vertex_entry, fragment_entry, "trusted vertex and fragment"),
    }
    pipeline
}

pub(in crate::renderer) fn create_world_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    surface_format: wgpu::TextureFormat,
    key: PipelineKey,
    msaa_samples: u32,
    legacy_fog: bool,
    fog_pass: bool,
    shader_variant: WorldShaderVariantKey,
    legacy_dlight_pass: bool,
    shader_complexity: bool,
) -> wgpu::RenderPipeline {
    create_world_pipeline_specialized(device, layout, surface_format, key, msaa_samples,
        legacy_fog, fog_pass, Some(shader_variant), legacy_dlight_pass, shader_complexity, None, false, false, false, false, None)
}

/// The reduced program of a companion camera (its own two-group layout).
pub(in crate::renderer) fn create_companion_world_pipeline(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, surface_format: wgpu::TextureFormat,
    key: PipelineKey, msaa_samples: u32, jk2_legacy_color: bool,
) -> wgpu::RenderPipeline {
    create_world_pipeline_specialized(device, layout, surface_format, key, msaa_samples,
        false, false, None, false, false, None, false, false, false, jk2_legacy_color, None)
}

/// The planar capture shares the ordinary world shader and authored RGB blends,
/// but its alpha channel also records whether the lake must supply sky radiance.
/// Additive stages cannot claim coverage just because their JPG has alpha=1.
pub(in crate::renderer) fn create_reflection_world_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    key: PipelineKey,
    legacy_fog: bool,
    shader_variant: WorldShaderVariantKey,
) -> wgpu::RenderPipeline {
    create_world_pipeline_specialized(device, layout, PLANAR_COLOR_FORMAT, key, 1,
        legacy_fog, false, Some(shader_variant), false, false, None, false, true, false, false, None)
}

/// In a reflected lake view the unrendered sky has alpha=-1. The lake later
/// adds its own Blue Water sky wherever this marker survives. GL_ONE GL_ONE
/// writes source alpha 1 even for black texels in opaque JPG cloud sprites;
/// that would change -1 to 0 across the entire quad and erase the sky. An
/// additive stage adds light, not geometric coverage: preserve destination
/// alpha while applying the exact authored RGB blend. Opaque stages still
/// write their actual alpha and thus correctly cover the sky.
fn reflection_capture_blend(
    blend_mode: BlendMode,
    additive_fusion_count: u8,
    mut blend: Option<wgpu::BlendState>,
    capture: bool,
) -> Option<wgpu::BlendState> {
    if capture && (additive_fusion_count >= 2
        || matches!(blend_mode, BlendMode::Custom(_, BlendFactor::One)))
    {
        if let Some(state) = &mut blend {
            state.alpha = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            };
        }
    }
    blend
}

/// Fragment entry point of a base-pass world PSO.
pub(in crate::renderer) fn world_base_fragment_entry(
    key: PipelineKey,
    legacy_fog: bool,
    has_variant: bool,
) -> &'static str {
    if key.class == DrawClass::Sky {
        if key.sky_outer && has_variant { "fs_sky_outer" } else { "fs_sky" }
    } else if key.additive_fusion_count >= 2 {
        match key.additive_fusion_count {
            2 => "fs_additive_fused2",
            _ => "fs_additive_fused3",
        }
    } else if key.legacy_srgb_three_stage {
        // Separate entry: conversion math cannot leak into any unrelated PSO.
        "fs_legacy_srgb_three_stage"
    } else if legacy_fog {
        "fs_main_legacy_fog"
    } else {
        "fs_main"
    }
}

pub(in crate::renderer) struct WorldStageInputs {
    pub vertex_entry_point: &'static str,
    pub fragment_entry_point: &'static str,
    pub vertex_shader_constants: Option<Vec<(&'static str, f64)>>,
    pub shader_constants: Option<Vec<(&'static str, f64)>>,
    legacy_dlight_vertex_stream: bool,
    is_rt: bool,
    debug_material: bool,
    debug_skip: bool,
}

// Both the map-load dependency pass and PSO creation must select exactly
// the same entries, interfaces and compile-time overrides.
#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn world_stage_inputs(
    key: PipelineKey, legacy_fog: bool, fog_pass: bool,
    shader_variant: Option<WorldShaderVariantKey>, legacy_dlight_pass: bool,
    shader_complexity: bool, material_key: Option<MaterialFragmentKey>,
    minimal_entry: bool, reflection_capture: bool, encoded_blend: bool,
) -> WorldStageInputs {
    let material_map_debug = shader_variant.map_or(0, |variant| variant.material_map_debug);
    let debug_material = material_map_debug != 0
        && !shader_complexity
        && !reflection_capture
        && key.class != DrawClass::Sky
        && key != PipelineKey::authored_ocean();
    let debug_skip = debug_material && (fog_pass || legacy_dlight_pass || key.additive_fusion_count >= 2);
    // ENABLE_ALPHA_TEST is per pipeline rather than per variant: an Opaque stage
    // never has an alpha cutoff, and leaving the discard out keeps early depth
    // rejection for ordinary walls and floors.
    // The ubershader reads the settings while drawing, and always has the alpha test:
    // a material without a cutoff rejects nothing.
    let ubershader = shader_variant.is_some_and(|variant| variant.ubershader);
    let global_shader_constants = shader_variant.map(|variant| {
        let mut constants = if ubershader {
            vec![("ENABLE_LEGACY_DLIGHTS", f64::from(u8::from(variant.legacy_dlights)))]
        } else { variant.compilation_constants() };
        if encoded_blend {
            constants.push(("LEGACY_WORLD_ENCODED_BLEND", 1.0));
        }
        constants.push((
            "ENABLE_ALPHA_TEST",
            f64::from(u8::from(ubershader || key.class != DrawClass::Opaque)),
        ));
        constants
    });
    let legacy_dlight_vertex_stream = shader_variant.is_some_and(|variant|
        variant.legacy_dlights || variant.baked_sun_relight);
    // Select the fused UV vertex interface only when paired with a fused
    // fragment entry point. Legacy projected light and separate fog passes
    // consume the ordinary VertexOut interface, even for fused source batches.
    let generated_entry = material_key.is_some_and(|key| matches!(key.program,
        crate::renderer::world::programs::StageProgram::GeneratedBasic
        | crate::renderer::world::programs::StageProgram::GeneratedEnhanced));
    let vertex_entry_point = if key.auto_sprite {
        if legacy_dlight_vertex_stream { "vs_autosprite_legacy" } else { "vs_autosprite" }
    } else if key.auto_sprite2 {
        if legacy_dlight_vertex_stream { "vs_autosprite2_legacy" } else { "vs_autosprite2" }
    } else if key.deform_move {
        if legacy_dlight_vertex_stream { "vs_move_legacy" } else { "vs_move" }
    } else if generated_entry {
        "vs_generated"
    } else if minimal_entry {
        "vs_world_minimal"
    } else if !debug_material && key.additive_fusion_count >= 2
        && !legacy_dlight_pass
        && !fog_pass
        && !(key.auto_sprite || key.auto_sprite2)
        && key.class != DrawClass::Sky
    {
        match (legacy_dlight_vertex_stream, key.additive_fusion_count) {
            (true, 2) => "vs_additive_fused2_legacy",
            (true, _) => "vs_additive_fused3_legacy",
            (false, 2) => "vs_additive_fused2",
            (false, _) => "vs_additive_fused3",
        }
    } else {
        match (key.class, legacy_dlight_vertex_stream) {
            (DrawClass::Sky, true) => "vs_sky_legacy",
            (DrawClass::Sky, false) => "vs_sky",
            (_, true) => "vs_main_legacy",
            (_, false) => "vs_main",
        }
    };
    let fragment_entry_point = if shader_complexity {
        "fs_cost"
    } else if debug_material {
        if debug_skip {
            "fs_material_map_skip"
        } else {
            "fs_material_map_debug"
        }
    } else if legacy_dlight_pass {
        "fs_legacy_dlight_pass"
    } else if fog_pass {
        "fs_legacy_fog_pass"
    } else if generated_entry {
        "fs_generated"
    } else if minimal_entry {
        "fs_world_minimal"
    } else {
        // The ubershader's fogged entry serves both fog states.
        world_base_fragment_entry(key, legacy_fog || ubershader, shader_variant.is_some())
    };
    let is_rt = shader_variant.is_some_and(|variant| variant.ray_traced_shadows);
    let ordinary_fragment = !is_rt && matches!(fragment_entry_point, "fs_main" | "fs_main_legacy_fog");
    let vertex_shader_constants = global_shader_constants.as_ref().map(|global| {
        let mut constants: Vec<_> = global.iter().copied()
            .filter(|(name, _)| {
                !matches!(*name, "ENABLE_RAY_TRACED_SHADOWS" | "LEGACY_WORLD_ENCODED_BLEND" | "JK2_LEGACY_COLOR" | "ENABLE_ALPHA_TEST")
            })
            .collect();
        if let Some(mut material) = material_key {
            // Bits the vertex code never tests would only add duplicate compiles.
            if !is_rt {
                material = if generated_entry {
                    material.for_generated_vertex()
                } else {
                    material.for_ordinary_vertex()
                };
            }
            constants.extend(material.compilation_constants());
        }
        constants
    });
    let shader_constants = global_shader_constants.map(|mut constants| {
        if shader_variant.is_some_and(|v| v.tidewater_lighting) && !ubershader
            && key.class != DrawClass::Sky && key != PipelineKey::authored_ocean()
            && matches!(fragment_entry_point, "fs_main" | "fs_main_legacy_fog" | "fs_generated") {
            constants.push(("ENABLE_TIDEWATER_LIGHTING", 1.0));
        }
        if fragment_entry_point == "fs_material_map_debug" {
            constants.push(("MATERIAL_MAP_DEBUG", f64::from(material_map_debug)));
        }
        if let Some(mut material) = material_key {
            if ordinary_fragment {
                material = material.for_ordinary_fragment();
            }
            constants.extend(material.compilation_constants());
        }
        constants
    });
    WorldStageInputs {
        vertex_entry_point, fragment_entry_point, vertex_shader_constants, shader_constants,
        legacy_dlight_vertex_stream, is_rt, debug_material, debug_skip,
    }
}

/// `create_world_pipeline` plus an optional per-material key (r_fragmentShaderMode 5),
/// whose header bits become override constants of this PSO.
pub(in crate::renderer) fn create_world_pipeline_specialized(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    surface_format: wgpu::TextureFormat,
    key: PipelineKey,
    msaa_samples: u32,
    legacy_fog: bool,
    fog_pass: bool,
    shader_variant: Option<WorldShaderVariantKey>,
    legacy_dlight_pass: bool,
    shader_complexity: bool,
    material_key: Option<MaterialFragmentKey>,
    // vs_world_minimal / fs_world_minimal (see programs::uses_minimal_entry);
    // only for a plain base-pass stage.
    minimal_entry: bool,
    reflection_capture: bool,
    encoded_blend: bool,
    // JK2 colour rules for the companion program (`shader_variant` is None).
    jk2_companion: bool,
    prepared: Option<&crate::renderer::world::shader_input::StageModules>,
) -> wgpu::RenderPipeline {
    let WorldStageInputs {
        vertex_entry_point, fragment_entry_point, vertex_shader_constants, shader_constants,
        legacy_dlight_vertex_stream, is_rt, debug_material, debug_skip,
    } = world_stage_inputs(key, legacy_fog, fog_pass, shader_variant, legacy_dlight_pass,
        shader_complexity, material_key, minimal_entry, reflection_capture, encoded_blend);
    let shader_constants = shader_constants.or_else(|| jk2_companion.then(|| vec![("JK2_LEGACY_COLOR", 1.0)]));
    let blend = if shader_complexity {
        // Additive floating-point per-fragment accumulation, NOT alpha blending.
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        })
    } else if debug_material {
        None
    } else if key.additive_fusion_count >= 2 && !legacy_dlight_pass {
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        })
    } else if legacy_dlight_pass {
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            // The projected-light redraw contributes RGB only. Preserve the
            // alpha produced by the authored material/fog passes.
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        })
    } else {
        match key.blend {
            BlendMode::Opaque => None,
            BlendMode::Custom(src, dst) => {
                let component = wgpu::BlendComponent {
                    src_factor: gpu_blend_factor(src),
                    dst_factor: gpu_blend_factor(dst),
                    operation: wgpu::BlendOperation::Add,
                };
                // TaystJK rd-vanilla uses glBlendFunc(src, dst), so the same
                // factors apply to RGB and destination alpha. Keep exact factors
                // for e.g. GL_SRC_ALPHA GL_ONE additive BSP materials; do not
                // "improve" them to separate alpha factors or override BSP
                // vertex alpha. Modern linear/sRGB compositing is a separate
                // display-compatibility investigation, not a blend-state hack.
                Some(wgpu::BlendState {
                    color: component,
                    alpha: component,
                })
            }
        }
    };
    let blend = reflection_capture_blend(
        key.blend, key.additive_fusion_count, blend, reflection_capture,
    );
    let color_write = if debug_skip { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL };
    let base_vertex_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    };
    let legacy_surface_id_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<u32>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &LEGACY_DLIGHT_SURFACE_ID_ATTRIBUTES,
    };
    let vertex_buffers = if legacy_dlight_vertex_stream {
        vec![Some(base_vertex_layout), Some(legacy_surface_id_layout)]
    } else {
        vec![Some(base_vertex_layout)]
    };
    let _compile_guard = rt_diagnostics::compile_guard(is_rt);
    let traced = crate::pipeline_jobs::pipeline_trace_enabled()
        || (is_rt && rt_diagnostics::config().trace);
    let fingerprint = pipeline_hash(&(key, shader_variant, surface_format, msaa_samples,
        legacy_fog, fog_pass, legacy_dlight_pass, vertex_entry_point, fragment_entry_point,
        material_key, reflection_capture, encoded_blend));
    // This line is flushed by the logger BEFORE entering the native compiler.
    // BEGIN without a matching END identifies an in-flight compilation on crash.
    let compile_id = if traced {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let current_thread = std::thread::current();
        let kind = if is_rt { "RT" } else { "BSP" };
        println!("[{kind} pipeline BEGIN] id={id} hash={fingerprint:016x} thread={:?} key={key:?} variant={shader_variant:?} vs={vertex_entry_point} fs={fragment_entry_point} format={surface_format:?} msaa={msaa_samples} legacy_fog={legacy_fog} fog_pass={fog_pass} legacy_dlight_pass={legacy_dlight_pass}", current_thread.name());
        Some(id)
    } else { None };
    let modules = prepared.cloned().unwrap_or_else(|| world_stage_modules(
        device, layout, shader_variant, material_key, vertex_entry_point, fragment_entry_point,
        vertex_shader_constants.as_deref().unwrap_or(&[]), shader_constants.as_deref().unwrap_or(&[])));
    let explicit_cache = crate::pipeline_cache::get();
    let targets = [Some(wgpu::ColorTargetState {
        format: if shader_complexity { wgpu::TextureFormat::Rgba16Float } else { surface_format },
        blend,
        write_mask: color_write,
    })];
    let descriptor = wgpu::RenderPipelineDescriptor {
        label: Some(if legacy_dlight_pass {
            "JKA BSP Legacy projected-dlight pass pipeline"
        } else if fog_pass {
            "JKA BSP legacy fog-pass pipeline"
        } else if shader_variant.is_some_and(|variant| variant.ubershader)
            && key.class != DrawClass::Sky
        {
            // wgpu-hal shares its compiled parts between every pipeline with this label.
            "JKA BSP ubershader pipeline"
        } else if encoded_blend && !is_rt && key.additive_fusion_count < 2
            && matches!(key.class, DrawClass::Opaque | DrawClass::Mask)
            && matches!(fragment_entry_point, "fs_main" | "fs_main_legacy_fog")
        {
            "JKA encoded BSP pipeline"
        } else {
            "JKA BSP pipeline"
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &modules.vertex,
            entry_point: Some(vertex_entry_point),
            compilation_options: Default::default(),
            buffers: &vertex_buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: match key.cull {
                CullMode::None => None,
                CullMode::Front => Some(wgpu::Face::Front),
                CullMode::Back => Some(wgpu::Face::Back),
            },
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(if shader_complexity || debug_skip || legacy_dlight_pass || key.depth_test_disabled {
                false
            } else {
                key.depth_write
            }),
            depth_compare: Some(if shader_complexity {
                // Test against the finished scene depth; don't blindly
                // inherit Equal from the original stage's depth-fill contract.
                camera_depth_compare()
            } else if key.depth_test_disabled && !legacy_dlight_pass {
                wgpu::CompareFunction::Always
            } else if legacy_dlight_pass || key.depth_equal {
                wgpu::CompareFunction::Equal
            } else {
                camera_depth_compare()
            }),
            stencil: wgpu::StencilState::default(),
            bias: if key.offset {
                polygon_offset_depth_bias()
            } else {
                wgpu::DepthBiasState::default()
            },
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &modules.fragment,
            entry_point: Some(fragment_entry_point),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: explicit_cache.as_ref(),
    };
    let native_compile_started = std::time::Instant::now();
    let pipeline = create_world_descriptor(device, &descriptor, vertex_entry_point, fragment_entry_point);
    if let Some(id) = compile_id {
        let kind = if is_rt { "RT" } else { "BSP" };
        println!("[{kind} pipeline END] id={id} hash={fingerprint:016x} elapsed_ms={:.2}",
            native_compile_started.elapsed().as_secs_f64() * 1000.0);
    }
    pipeline
}

#[cfg(test)]
mod reflection_capture_blend_tests {
    use super::*;

    #[test]
    fn additive_cloud_preserves_lake_sky_alpha_but_not_rgb() {
        let authored = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let result = reflection_capture_blend(
            BlendMode::Custom(BlendFactor::One, BlendFactor::One), 0,
            Some(wgpu::BlendState { color: authored, alpha: authored }), true,
        ).unwrap();
        assert_eq!(result.color, authored);
        assert_eq!(result.alpha.src_factor, wgpu::BlendFactor::Zero);
        assert_eq!(result.alpha.dst_factor, wgpu::BlendFactor::One);
        // Black cloud JPG texel = zero additive RGB, leaving Blue Water's
        // fallback untouched; bright texels still add their color above it.
        let background_alpha = -1.0_f32;
        let source_alpha = 1.0_f32;
        let preserved = 0.0 * source_alpha + 1.0 * background_alpha;
        assert_eq!(preserved, -1.0);
        assert_eq!(1.0 - (preserved + 1.0).clamp(0.0, 1.0), 1.0);
    }

    #[test]
    fn normal_world_and_alpha_blends_keep_their_authored_alpha_equation() {
        let authored = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let state = Some(wgpu::BlendState { color: authored, alpha: authored });
        assert_eq!(reflection_capture_blend(
            BlendMode::Custom(BlendFactor::One, BlendFactor::One), 0, state, false,
        ), state);
        assert_eq!(reflection_capture_blend(
            BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
            0, state, true,
        ), state);
    }
}
