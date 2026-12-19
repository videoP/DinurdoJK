//! World pipelines.
use crate::material_flags::*;
use crate::renderer::reflections::planar::PLANAR_COLOR_FORMAT;
use crate::renderer::{
    camera_depth_compare, create_cull_debug_pipeline, create_ssr_visibility_resources,
    create_surface_inspector_pipeline, create_taa_post_pipeline, create_targets,
    create_reflection_world_pipeline, create_world_pipeline, gpu_blend_factor, pipeline_hash, scene, thread, AlphaGen, BTreeMap, BTreeSet, BlendFactor,
    BlendMode, CullDebugMode, CullMode, DrawBatch, DrawClass, GpuVertex, Instant, MaterialFragmentKey,
    MaterialUniform,
    OnceLock, Ordering, PipelineJobKey, PipelineKey, Renderer, RgbGen, TcGen, TcMod, Vec3,
    WorldBatch, WorldPipelineCompilePlan, WorldPipelineVariant, WorldShaderFamily,
    WorldShaderVariantKey, depth_format, SHADOW_CASTER_CULL, VERTEX_ATTRIBUTES,
};

impl Renderer {
    pub(in crate::renderer) fn native_display_mapping_active(&self) -> bool {
        // The meter reads the Blue Water sky's environment map, so it is only
        // meaningful when that sky is the one on screen (native clouds alone
        // leave the JKA skybox visible).
        // SDR direct sky has already mapped its radiance into display range.
        self.gameplay_scene_format() == wgpu::TextureFormat::Rgba16Float
            && self.native_sky_surface_visible() && self.blue_water_sky.is_some() && self.blue_water_environment.filmic
    }

    pub(in crate::renderer) fn effective_auto_exposure_strength(&self) -> f32 {
        if self.native_display_mapping_active() {
            // Native display mode owns sky-referenced eye adaptation and AgX.
            1.0
        } else if self.hdr_enabled && self.tone_mapping_enabled && self.auto_exposure_enabled {
            self.auto_exposure_strength
        } else {
            0.0
        }
    }
    /// Format the gameplay scene renders into, ignoring the asset viewer.
    /// r_ponlaiFrameGrade: the Ponlai dome writes exposed linear radiance and the
    /// post composite applies upstream's SDR display chain to the whole frame.
    /// Settings-only so the scene format never depends on bake progress.
    pub(in crate::renderer) fn ponlai_frame_grade_wanted(&self) -> bool {
        self.sky_backend == 2 && self.fast_sky == 0 && !self.sky_fractal_override
            && self.hdr_output.is_none() && self.blue_water_environment.ponlai_frame_grade
    }

    pub(in crate::renderer) fn gameplay_scene_format(&self) -> wgpu::TextureFormat {
        // Legacy OpenGL starts with GL_DITHER enabled, and the OpenJK/TaystJK
        // vanilla renderer path leaves that default in place. WGPU has no
        // equivalent fixed-function framebuffer dither, so r_drawfog 2 otherwise
        // quantizes its smooth EXP2
        // blend directly into our 8-bit sRGB scene target and produces obvious
        // contour bands. Keep only Legacy 2 on a float scene target, then do the
        // single 8-bit quantization in the presentation pass where we can dither
        // it explicitly. This is deliberately narrower than r_hdr: it changes
        // precision/order only, not tone mapping or any HDR lighting semantics.
        let legacy2_precision = self.weather.fog.legacy2_precision_active();
        // The clear sky and clouds map radiance to SDR when the scene is SDR.
        // Clouds keep their own FP16 overlay; enabling them must not change
        // the world attachment or invalidate its pipelines. Native weather
        // still requires a float scene for its rain/lightning composites.
        if self.hdr_enabled
            || self.blue_water_environment.weather_backend == 1
            || self.glow_mode.enabled()
            || self.halation_enabled
            || legacy2_precision
            || self.ponlai_frame_grade_wanted()
        {
            wgpu::TextureFormat::Rgba16Float
        } else {
            self.config.format
        }
    }

    /// The asset viewer draws without a gameplay post pass. Its color PSOs and
    /// MSAA resolve must match the actual preview destination: SDR swapchain
    /// or, when native HDR is active, the Rgba16Float HDR compositor input.
    /// Gameplay HDR/bloom settings alone must not force an FP16 SDR preview.
    pub(in crate::renderer) fn preview_scene_format(&self) -> wgpu::TextureFormat {
        if self.hdr_output.is_some() {
            wgpu::TextureFormat::Rgba16Float
        } else {
            self.config.format
        }
    }

    pub(in crate::renderer) fn scene_format(&self) -> wgpu::TextureFormat {
        // Preview uses the exact gameplay world/Ghoul2/MD3/FX pipelines and
        // scene targets. Only the final presentation format differs. Switching
        // menus must never trigger a synchronous world PSO rebuild.
        self.gameplay_scene_format()
    }

    pub(in crate::renderer) fn set_asset_preview_mode(&mut self, enabled: bool) {
        self.asset_preview_mode = enabled;
        if !enabled {
            self.asset_preview_viewport = None;
        }
    }

    pub(in crate::renderer) fn rebuild_world_pipelines(&mut self) {
        // A format/MSAA transition requires matching PSOs before the next draw,
        // but not a full synchronous PBR/Hybrid compilation. The shared raster
        // fallback is installed first and the requested variant is queued on
        // the world pipeline worker, exactly as for a newly uploaded BSP.
        let started = Instant::now();
        self.pipeline_jobs.cancel_slot("world-variant", 0);
        self.world_variant_pending = None;
        let mut key = self.world_shader_variant_key();
        let rt_requested = key.ray_traced_shadows;
        if rt_requested {
            key.ray_traced_shadows = false;
            key.rt_receiver_glass = false;
        }
        let pbr_requested = key.pbr;
        if pbr_requested {
            key = key.initial_upload_fallback();
        }
        let scene_format = self.scene_format();
        let samples = self.msaa_samples;
        let (layout, shader) = match key.family() {
            WorldShaderFamily::Enhanced => (&self.world_pipeline_layout, &self.world_shader),
            WorldShaderFamily::Lean => (&self.world_pipeline_layout_lean, &self.world_shader_lean),
        };
        let Some(world) = self.world.as_ref() else { return; };
        // Retain old-format handles with their original format in the identity,
        // so a later switch back can reuse them but never bind an invalid PSO.
        self.world_pipeline_catalog.extend_from_variants(
            &world.pipeline_variants, world.remap_scene_format, world.remap_msaa_samples,
        );
        let plan = WorldPipelineCompilePlan::from_world(world, self.world_pipeline_catalog.encoded_specialization);
        let never_cancel = std::sync::atomic::AtomicBool::new(false);
        let compiled = create_world_pipeline_variant_from_plan(
            &self.device, layout, shader, &self.world_shader_lean,
            scene_format, samples, key, &plan, &self.world_pipeline_catalog,
            &never_cancel, false,
        ).expect("uncancelled BSP format/MSAA rebuild must create a complete variant");
        if let Some(world) = &mut self.world {
            world.pipeline_variants.clear();
            world.pipeline_variants.insert(key, compiled);
            world.active_pipeline_variant = key;
            world.refresh_pso_slots();
            world.remap_scene_format = scene_format;
            world.remap_msaa_samples = samples;
            world.fast_pipelines.clear();
            world.complexity_pipelines.clear();
            self.world_pipeline_catalog.extend_from_variants(
                &world.pipeline_variants, scene_format, samples,
            );
        }
        rverbose!(1, "[WORLD PSO] Format/MSAA fallback ready in {:.1} ms (PBR deferred: {pbr_requested}, RT deferred: {rt_requested})",
            started.elapsed().as_secs_f64() * 1000.0);
        if pbr_requested || rt_requested {
            self.activate_world_pipeline_variant();
        }
    }

    /// Lazy lightweight BSP pipelines serve the optional companion camera only.
    /// They are not selected by the primary gameplay view.
    pub(in crate::renderer) fn ensure_fast_world_pipelines(&mut self) -> bool {
        let scene_format = self.scene_format();
        let samples = self.msaa_samples;
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if !world.fast_pipelines.is_empty() {
            return true;
        }
        let unique_keys = world
            .coarse_batches
            .iter()
            .map(|batch| batch.source.pipeline)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let jk2_legacy_color = self.jk2_legacy_color;
        let key = PipelineJobKey::new(
            "companion-world",
            0,
            pipeline_hash(&(scene_format, samples, &unique_keys, jk2_legacy_color)),
        );
        if let Some(pipelines) = self
            .pipeline_jobs
            .take_ready::<BTreeMap<PipelineKey, wgpu::RenderPipeline>>(key)
        {
            world.fast_pipelines = pipelines;
            return true;
        }
        let device = self.device.clone();
        let layout = self.fast_world_pipeline_layout.clone();
        let shader = self.fast_world_shader.clone();
        let batches = world.coarse_batches.clone();
        self.pipeline_jobs
            .request(key, "companion-world set", move || {
                // bsp_fast has no full WorldShaderVariantKey overrides. Build
                // a JK2-only copy on the lazy companion worker; JKA reuses the
                // original fast module and incurs no new shader cost.
                let jk2_shader = jk2_legacy_color.then(|| {
                    let source = format!("{}\n{}\n{}",
                        include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_fast.wgsl")),
                        crate::foliage::surface_shader(),
                        include_str!("../../sky_fractal.wgsl")).replace(
                        "override JK2_LEGACY_COLOR: bool = false;",
                        "override JK2_LEGACY_COLOR: bool = true;",
                    );
                    device.create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some("JK2 companion legacy-color world shader"),
                        source: wgpu::ShaderSource::Wgsl(source.into()),
                    })
                });
                create_world_pipelines(
                    &device,
                    &layout,
                    jk2_shader.as_ref().unwrap_or(&shader),
                    scene_format,
                    samples,
                    &batches,
                    false,
                    None,
                )
            });
        false
    }

    /// Queue the scene rebuild instead of running it inline.
    ///
    /// Several independent settings request target-resource rebuilds â€” bloom,
    /// SSAO, SSR, depth of field, cloud resolution and MSAA. Collapse bursts of
    /// changes into one target refresh. World PSOs are invalidated only for
    /// actual format/MSAA changes; slow RT variants remain asynchronous.
    pub(in crate::renderer) fn request_scene_rebuild(&mut self) {
        self.scene_rebuild_pending = true;
    }

    pub(in crate::renderer) fn apply_pending_scene_rebuild(&mut self) {
        // DLSS upscaling (mode, failure, toggles) changes the render size.
        let render_size_changed = self.targets.render_size != self.render_extent();
        if std::mem::take(&mut self.scene_rebuild_pending) || render_size_changed {
            self.rebuild_scene_targets_and_pipelines();
            if render_size_changed {
                self.rebuild_frame_plan();
            }
        }
    }

    pub(in crate::renderer) fn rebuild_scene_targets_and_pipelines(&mut self) {
        let scene_format = self.scene_format();
        let samples = self.msaa_samples;
        // Post-resource changes (bloom, SSAO, SSR, DOF, cloud resolution) do NOT
        // invalidate render pipelines that still target the same format/MSAA.
        // In particular, avoid recompiling expensive RT BSP variants here.
        // A resize / surface reconfigure may have recreated `targets` using
        // the new HDR scene format *before* the pending rebuild is processed.
        // Therefore target texture compatibility alone cannot prove that the
        // BSP, Ghoul2, MD3, grass and weather PSOs also match. Compare against
        // the last completed PIPELINE rebuild, not just the current texture.
        let target_compat_changed = self.targets._scene_texture.format() != scene_format
            || self.targets._msaa_texture.as_ref().map_or(1, |texture| texture.sample_count()) != samples;
        let pipeline_compat_changed = target_compat_changed
            || self.scene_pipeline_compat != (scene_format, samples)
            || self.dynamic_model_renderer.fx_sprite_surface_format != scene_format
            || self.dynamic_model_renderer.fx_sprite_samples != samples;
        if crate::pipeline_jobs::pipeline_trace_enabled() {
            println!("[scene rebuild] format={scene_format:?} samples={samples} target_changed={target_compat_changed} last_pipeline_compat={:?} model_format={:?} model_samples={} rebuild_pipelines={pipeline_compat_changed}",
                self.scene_pipeline_compat,
                self.dynamic_model_renderer.fx_sprite_surface_format,
                self.dynamic_model_renderer.fx_sprite_samples);
        }
        // Companion scene textures/pipelines share the gameplay scene format and
        // MSAA count. Recreate them lazily after this rebuild; the presentation
        // worker keeps showing its last safe texture until the new ring arrives.
        self.companion_scene_targets.clear();
        self.dlss.release();
        let (render_width, render_height) = self.render_extent();
        // Its bind group references the previous scene color texture.
        // Preserve the core renderer pipelines, only refresh this small blit.
        self.preview_present = None;
        self.targets = create_targets(
            &self.device,
            render_width,
            render_height,
            scene_format,
            samples,
            self.glow_mode.enabled() || self.halation_enabled,
            self.glow_mode.authored(),
            self.depth_of_field_strength > 0.001,
            self.ssao_enabled,
            self.ssr_enabled,
            self.needs_resolved_depth_target(),
            self.taa_enabled || self.rt_taa_mode > 0,
            false,
            self.cloud_render_resolution,
            (self.config.width, self.config.height),
        );
        self.world_flares.invalidate_depth_binding();
        self.world_flares_sky.invalidate_depth_binding();
        let ssr_visibility_resources =
            create_ssr_visibility_resources(&self.device, &self.targets, samples);
        let (ssr_visibility_layout, ssr_visibility_pipeline, ssr_visibility_bind_group) =
            ssr_visibility_resources
                .map_or((None, None, None), |(layout, pipeline, bind_group)| {
                    (Some(layout), Some(pipeline), Some(bind_group))
                });
        self._ssr_visibility_layout = ssr_visibility_layout;
        self.ssr_visibility_pipeline = ssr_visibility_pipeline;
        self.ssr_visibility_bind_group = ssr_visibility_bind_group;
        if pipeline_compat_changed {
            self.weather
                .rain
                .rebuild_render_pipelines(&self.device, scene_format, samples);
            self.weather
                .snow
                .rebuild_render_pipeline(scene_format, samples);
            self.weather
                .atmosphere
                .rebuild_render_pipeline(scene_format, samples);
            self.weather
                .wind_visuals
                .rebuild_render_pipelines(scene_format, samples);
            self.grass_renderer
                .rebuild_pipeline(&self.device, scene_format, samples);
            self.surface_sprite_effect_renderer
                .rebuild_pipelines(&self.device, scene_format, samples);
            self.dynamic_model_renderer
                .rebuild_pipelines(&self.device, scene_format, samples);
            self.dynamic_model_renderer
                .prewarm_core_model_pipelines(&mut self.pipeline_jobs, &self.device);
        }
        // One shared spray pipeline serves every ocean; recompiled on demand by
        // ensure_lazy_scene_pipelines only while some ocean has sea spray on.
        self.ocean_spray_pipeline = None;
        self.rebuild_planar_reflection_resources();
        // TAA resolve and diagnostic pipelines depend on the scene target
        // format/MSAA; drop them and let ensure_lazy_scene_pipelines recompile
        // only the ones the current settings actually use.
        self.taa_post_pipeline = None;
        self.thermal_taa_pipeline = None;
        self.rebuild_post_bind_group();
        self.rebuild_rain_haze_mask_bind_group();
        self.rebuild_gpu_visibility_resources();
        self.history_valid = false;
        self.cloud_history_valid = false;
        self.cloud_history_read_index = 0;
        self.cloud_temporal_frame_index = 0;
        self.taa_frame_index = 0;
        self.history_read_index = 0;
        self.ssao_history_valid = false;
        self.ssao_history_read_index = 0;
        self.ssr_history_valid = false;
        self.ssr_history_read_index = 0;
        self.ssr_frame_index = 0;
        self.update_post_uniform();
        self.update_lighting_settings();
        if pipeline_compat_changed {
            // True format/MSAA changes still need compatible PSOs. These are
            // relatively rare; a transactional async format switch is separate
            // work because old targets must remain valid until all PSOs are ready.
            self.rebuild_world_pipelines();
            self.cull_debug_pipeline = None;
            self.wireframe_pipeline = Default::default();
            self.world_wireframe_pipelines.clear();
            self.debug_volumes.clear_pipelines();
            self.surface_inspector_pipeline = None;
            // Commit compatibility only after every format-sensitive pipeline
            // cache has been invalidated/rebuilt. Async variants include their
            // format in the job key and are installed when ready.
            self.scene_pipeline_compat = (scene_format, samples);
        } else {
            // In a resource-only rebuild, keep the old GPU pipelines cached,
            // but pick up any shader-key change (e.g. legacy fog) asynchronously.
            self.activate_world_pipeline_variant();
        }
    }

    /// Compiles the pipelines that are only needed while TAA, the surface
    /// inspector, or the cull-rejection overlay are active. Runs on the cold
    /// pre-frame path so the frame recorder can borrow them immutably.
    pub(in crate::renderer) fn ensure_lazy_scene_pipelines(&mut self) {
        self.ensure_rt_taa_pipeline();
        let scene_format = self.scene_format();
        let samples = self.msaa_samples;

        if self.taa_enabled && self.taa_post_pipeline.is_none() {
            let key = PipelineJobKey::new(
                "taa-post",
                0,
                pipeline_hash(&(self.config.format, scene_format)),
            );
            if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                self.taa_post_pipeline = Some(pipeline);
            } else {
                let device = self.device.clone();
                let layout = self.post_pipeline_layout.clone();
                let shader = self.post_shader.clone();
                let output_format = self.config.format;
                self.pipeline_jobs.request(key, "TAA post", move || {
                    create_taa_post_pipeline(&device, &layout, &shader, output_format, scene_format)
                });
            }
        }

        if self.inspector_vertex_range.is_some() && self.surface_inspector_pipeline.is_none() {
            let key = PipelineJobKey::new(
                "surface-inspector",
                0,
                pipeline_hash(&(scene_format, samples)),
            );
            if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                self.surface_inspector_pipeline = Some(pipeline);
            } else {
                let device = self.device.clone();
                let layout = self.wireframe_pipeline_layout.clone();
                let shader = self.surface_inspector_shader.clone();
                self.pipeline_jobs
                    .request(key, "surface inspector", move || {
                        create_surface_inspector_pipeline(
                            &device,
                            &layout,
                            &shader,
                            scene_format,
                            samples,
                        )
                    });
            }
        }

        if self.ocean_spray_pipeline.is_none()
            && (self
                .ocean
                .as_ref()
                .is_some_and(|ocean| ocean.spray_active())
                || self
                    .authored_oceans
                    .iter()
                    .any(|(_, ocean)| ocean.spray_active()))
        {
            let key =
                PipelineJobKey::new("ocean-spray", 0, pipeline_hash(&(scene_format, samples)));
            if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                self.ocean_spray_pipeline = Some(pipeline);
            } else {
                let device = self.device.clone();
                let camera_layout = self.camera_layout.clone();
                let ocean_layout = self.ocean_layout.clone();
                self.pipeline_jobs.request(key, "ocean spray", move || {
                    crate::ocean::create_spray_pipeline(
                        &device,
                        &camera_layout,
                        &ocean_layout,
                        scene_format,
                        samples,
                    )
                });
            }
        }

        if self.cull_debug_mode.draws_overlay()
            && self.cull_debug_pipeline.is_none()
        {
            let hiz_only = self.cull_debug_mode == CullDebugMode::HiZOnly;
            let key = PipelineJobKey::new("cull-debug", 0, pipeline_hash(&(scene_format, samples, hiz_only)));
            if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                self.cull_debug_pipeline = Some(pipeline);
            } else {
                let device = self.device.clone();
                let layout = self.cull_debug_pipeline_layout.clone();
                let shader = self.cull_debug_shader.clone();
                self.pipeline_jobs
                    .request(key, "cull rejection debug", move || {
                        create_cull_debug_pipeline(&device, &layout, &shader, scene_format, samples, hiz_only)
                    });
            }
        }
    }
}

pub(in crate::renderer) fn material_uniform(
    source: &DrawBatch,
    detail_texture_eligible: bool,
) -> MaterialUniform {
    let mut out = MaterialUniform::default();
    // Reserved wave_funcs.w is a stable authored lightmap page ID + 1.
    // No new uniform bytes or shader specialization key; zero = no chart.
    out.wave_funcs[3] = source.lightmap.and_then(|i| u32::try_from(i).ok())
        .and_then(|i| i.checked_add(1)).unwrap_or(0);
    match source.tc_gen {
        TcGen::Base => out.header[0] = 0,
        TcGen::Lightmap => out.header[0] = 1,
        TcGen::Vector(s, t) => {
            out.header[0] = 2;
            // tcGen vectors are authored in JKA coordinates. Vertex positions in
            // the renderer use [x,z,-y], so transform the basis once here.
            out.vector_s = [s[0], s[2], -s[1], 0.0];
            out.vector_t = [t[0], t[2], -t[1], 0.0];
        }
        TcGen::Environment => out.header[0] = 3,
        TcGen::SkyCloud(height) => {
            // Per-pixel view-direction projection onto the cloud layer; the
            // sky fragment shader consumes the height from params[2].
            out.header[0] = 4;
            out.params[2] = height;
        }
    }
    let count = source.tc_mods.len().min(4);
    out.header[1] = count as u32;
    // Keep RGB and alpha generation independent, matching id Tech 3's
    // separate rgbGen/alphaGen state. Bit 0 remains the legacy "RGB from
    // vertex color" flag so existing shader paths keep their compact layout.
    if matches!(source.rgb_gen, RgbGen::Vertex | RgbGen::ExactVertex) {
        out.header[2] |= MATERIAL_FLAG_RGB_VERTEX;
    } else if matches!(source.rgb_gen, RgbGen::OneMinusVertex) {
        out.header[2] |= MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX;
    }

    // ParseStage already resolved the implicit vertex-alpha rule, including
    // an explicit `alphaGen identity` before or after `rgbGen vertex`.
    let alpha_from_vertex = matches!(source.alpha_gen, AlphaGen::Vertex);
    if alpha_from_vertex {
        out.header[2] |= MATERIAL_FLAG_ALPHA_VERTEX;
    } else if matches!(source.alpha_gen, AlphaGen::OneMinusVertex) {
        out.header[2] |= MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX;
    } else if matches!(source.alpha_gen, AlphaGen::LightingSpecular) {
        // The vertex shader replaces only the interpolated alpha, allowing
        // both WGSL and Slang fragment paths to use their existing alphaGen.
        out.header[2] |= MATERIAL_FLAG_ALPHA_VERTEX;
        out.header[3] |= MATERIAL_FLAG_WORLD_SPECULAR_ALPHA;
    }

    // Waveform generators replace the stage's RGB / alpha in the shader.
    if let RgbGen::Wave(wave) = source.rgb_gen {
        out.header[2] |= MATERIAL_FLAG_RGB_WAVE;
        out.wave_rgb = [wave.base, wave.amplitude, wave.phase, wave.frequency];
        out.wave_funcs[0] = wave.func.id();
    }
    if let AlphaGen::Wave(wave) = source.alpha_gen {
        out.header[2] |= MATERIAL_FLAG_ALPHA_WAVE;
        out.wave_alpha = [wave.base, wave.amplitude, wave.phase, wave.frequency];
        out.wave_funcs[1] = wave.func.id();
    }
    if let AlphaGen::Portal(range) = source.alpha_gen {
        // vector_s.w is unused for the ordinary tcGen basis and keeps this
        // shader-authored parameter out of global reflection/texture settings.
        out.vector_s[3] = range;
    }

    if let Some(moving) = source.move_deform {
        let v = moving.vector;
        out.deform_move_vector = [v[0], v[2], -v[1], 1.0];
        let w = moving.wave;
        out.deform_move_wave = [w.base, w.amplitude, w.phase, w.frequency];
        out.wave_funcs[2] = w.func.id();
    }
    if source.modulate_lightmap {
        out.header[2] |= MATERIAL_FLAG_IMPLICIT_LIGHTMAP;
    }
    // Only the additional BSP lightstyle pass: shader skips runtime relighting,
    // local dynamic lights and material overlays already drawn in style 0.
    if source.lightstyle_slot != 0 {
        out.header[2] |= MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE;
    }
    if source.texture_is_lightmap {
        out.header[2] |= MATERIAL_FLAG_EXPLICIT_LIGHTMAP;
    }
    if source.lightmap.is_some() {
        out.header[2] |= MATERIAL_FLAG_HAS_LIGHTMAP;
    }
    if matches!(source.pipeline.blend, BlendMode::Opaque) {
        out.header[2] |= MATERIAL_FLAG_OPAQUE_STAGE;
    }
    if source.reverse_lightmap_fold_role == 2 {
        out.header[3] |= MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE;
    }
    // Fused additive stage source factor: keep GL_ONE GL_ONE distinct from
    // GL_SRC_ALPHA GL_ONE without adding a native PSO permutation. This bit is
    // read only by fs_additive_fused2/3, never by regular material shaders.
    // Header.w bit 21 is intentionally outside MaterialFragmentKey's masks.
    if source.pipeline.blend == BlendMode::Custom(BlendFactor::One, BlendFactor::One) {
        out.header[3] |= MATERIAL_FLAG_ADDITIVE_ONE;
    }
    // One legacy RGB policy for the original fused overlay and the additive
    // source approximation. The exact fusion uses its existing opaque shader
    // entry point; only the additive mode needs a fragment-uniform bit.
    // No new pipeline variant, render pass, or draw is introduced here.
    // General encoded rgbGen modulation; supersedes the constant-tint case below.
    let encoded_modulation = source.legacy_encoded_modulation();
    if encoded_modulation {
        out.header[3] |= MATERIAL_FLAG_ENCODED_MODULATION;
    }
    if matches!(source.legacy_rgb_compositing(),
        scene::LegacyRgbCompositing::EncodedAdditiveSource)
    {
        out.header[2] |= MATERIAL_FLAG_LEGACY_SRGB;
        if !encoded_modulation
            && source.pipeline.class == DrawClass::Transparent
            && matches!(source.rgb_gen, RgbGen::Const)
            && source.color[..3] != [1.0; 3]
            && !source.modulate_lightmap
            && !source.texture_is_lightmap
            && !matches!(source.tc_gen, TcGen::Lightmap | TcGen::Environment)
            && !source.planar_reflection
            && !source.glass_primary
        {
            out.header[3] |= MATERIAL_FLAG_LEGACY_CONSTANT_TINT;
        }
    }
    // Depth prepass packs this into the reflection-policy attachment so the
    // final Legacy 1 display-space fog affects exactly the BSP surfaces that
    // participate in the compiled/recovered global fog (q3map_nofog stays out).
    if source.fog_is_global && source.fog[3] > 0.001 && source.global_fog_post_eligible {
        out.header[2] |= MATERIAL_FLAG_GLOBAL_FOG;
    }
    // This draw is an environmental overlay over an authored $lightmap. The
    // baked sky gain is stored alongside static sun aux when the sky bake is
    // active. Decode it only on these prepared stages (including fused ones).
    if source.baked_sky_overlay {
        out.header[3] |= MATERIAL_FLAG_SKY_OVERLAY;
    }
    // Authored full-brightness overlay (rgbGen identityLighting, alpha blend) over a
    // vertex-lit base: relighting scales it with the base. Other blends stay exact.
    if source.vertex_lit
        && matches!(source.rgb_gen, RgbGen::IdentityLighting)
        && matches!(source.pipeline.blend, BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha))
    {
        out.header[3] |= MATERIAL_FLAG_VERTEX_OVERLAY;
    }
    // Dedicated cached-AO receiver bit for q3map LIGHTMAP_BY_VERTEX stages.
    // Restrict it to the stage that actually consumes BSP vertex RGB so
    // emissive/additive sibling stages do not get incorrectly darkened.
    if source.vertex_lit && source.rgb_gen.uses_vertex_color() {
        out.header[2] |= MATERIAL_FLAG_VERTEX_LIT;
    }
    let pbr_eligible = source.pbr_eligible();
    if pbr_eligible && source.normal_texture.is_some() {
        out.header[2] |= MATERIAL_FLAG_NORMAL_MAP;
    }
    if pbr_eligible && source.roughness_texture.is_some() {
        out.header[2] |= MATERIAL_FLAG_ROUGHNESS_MAP;
    }
    if pbr_eligible && source.height_texture.is_some() {
        out.header[2] |= MATERIAL_FLAG_HEIGHT_MAP;
    }
    if pbr_eligible && source.metallic_texture.is_some() {
        out.header[2] |= MATERIAL_FLAG_METALLIC_MAP;
    }
    if pbr_eligible && source.specular_texture.is_some() {
        out.header[2] |= MATERIAL_FLAG_SPECULAR_MAP;
    }
    if pbr_eligible && source.emissive_texture.is_some() {
        out.header[2] |= MATERIAL_FLAG_EMISSIVE_MAP;
    }
    if pbr_eligible && source.rmo_packed {
        out.header[2] |= MATERIAL_FLAG_PACKED_RMO;
    }
    if pbr_eligible && source.rmo_specular_alpha {
        out.header[2] |= MATERIAL_FLAG_RMO_SPECULAR_ALPHA;
    }
    if pbr_eligible && source.height_from_alpha {
        out.header[2] |= MATERIAL_FLAG_HEIGHT_FROM_ALPHA;
    }
    if source.water || source.water_overlay {
        out.header[3] |= crate::material_flags::MATERIAL_FLAG_VANILLA_WATER_WAKE;
    }
    if source.water && source.authored_ocean.is_none() {
        out.ocean_waves = [1.0, source.water_amplitude, 0.0, 0.0];
    }
    if source.water_primary {
        // Enhanced-water promotion: the authored first stage becomes the single
        // GodotOceanWaves surface pass while sibling authored stages are skipped.
        out.header[2] |= MATERIAL_FLAG_WATER_PRIMARY;
    }
    for (i, modifier) in source.tc_mods.iter().take(4).enumerate() {
        let a = i * 2;
        match *modifier {
            TcMod::Scroll(x, y) => out.mods[a] = [1.0, x, y, 0.0],
            TcMod::Scale(x, y) => out.mods[a] = [2.0, x, y, 0.0],
            TcMod::Rotate(degrees) => out.mods[a] = [3.0, degrees, 0.0, 0.0],
            TcMod::Transform(v) => {
                // `tcMod transform m00 m01 m10 m11 t0 t1` is applied by the
                // engine as s' = s*m00 + t*m10 + t0, t' = s*m01 + t*m11 + t1,
                // so the shader's first row is (m00, m10) and second (m01, m11).
                out.mods[a] = [4.0, v[0], v[2], v[4]];
                out.mods[a + 1] = [v[1], v[3], v[5], 0.0];
            }
            TcMod::Stretch(wave) => {
                // Store the authored waveform in the existing two-vec4 mod slot.
                out.mods[a] = [6.0, wave.base, wave.amplitude, wave.phase];
                out.mods[a + 1] = [wave.frequency, wave.func.id() as f32, 0.0, 0.0];
            }
            TcMod::Turb {
                base,
                amplitude,
                phase,
                frequency,
            } => {
                out.mods[a] = [5.0, base, amplitude, phase];
                out.mods[a + 1] = [frequency, 0.0, 0.0, 0.0];
            }
        }
    }
    if !source.texture_is_lightmap
        && source.pipeline.class != DrawClass::Sky
        && source.pipeline.blend == BlendMode::Opaque
    {
        out.header[2] |= MATERIAL_FLAG_DYNAMIC_RECEIVER;
    }
    if source.skybox.is_some() {
        out.header[3] |= MATERIAL_FLAG_SKYBOX;
    }
    if source.dlight_in_lightmap_stage {
        out.header[3] |= MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP;
    }
    if detail_texture_eligible {
        out.header[3] |= MATERIAL_FLAG_DETAIL;
    }
    out.header[3] |= (u32::from(source.surface_material) << MATERIAL_SURFACE_KIND_SHIFT) & MATERIAL_SURFACE_KIND_MASK;
    // Thermal-specific classifier reads these low unused header.w bits only
    // when the lazy thermal prepass is active. Regular shaders ignore them.
    if source.thermal_lava { out.header[3] |= MATERIAL_FLAG_THERMAL_LAVA; }
    // Stage-level glow/additive emission is resolved by the authored thermal
    // capture at individual texels, not in the opaque depth prepass. Only an
    // explicit q3map_surfacelight has whole-surface heat (level 3).
    if source.thermal_emission == 3 { out.header[3] |= MATERIAL_FLAG_THERMAL_SURFACELIGHT; }
    if source.foliage_wind {
        out.header[3] |= MATERIAL_FLAG_FOLIAGE_WIND;
    }
    if source.glass_primary {
        out.header[3] |= MATERIAL_FLAG_GLASS;
        out.ocean_color = [source.glass_tint[0], source.glass_tint[1], source.glass_tint[2], source.glass_reflectance];
    }
    out.color = source.color;
    // TaystJK rd-vanilla/tr_shade_calc.cpp RB_CalcDiffuseColor evaluates
    // the CURRENT refEntity's ambient + max(dot(N,L),0)*directed lighting.
    // BSP world surfaces use tr.worldEntity, whose ambient/directed fields
    // are zero (unlike dynamic refEntities, which have lightgrid lighting).
    // Accordingly CGEN_LIGHTING_DIFFUSE on a world surface produces black
    // RGB. The static BSP presentation policy has already handled AGEN_SKIP
    // or the opt-in baked ExactVertex fallback on the derived draw batch.
    // Models retain their own existing lightgrid/model-lighting path.
    if matches!(source.rgb_gen, RgbGen::LightingDiffuse | RgbGen::LightingDiffuseEntity) {
        out.color[..3].fill(0.0);
    }
    // The map loader can recover the specific GE128/127 depth-seed boundary
    // without changing the shader script or globally forcing BSP vertex alpha.
    if source.alpha_test_texture_only {
        out.header[2] |= MATERIAL_FLAG_MASK_TEXTURE_ALPHA;
    }
    // Opaque world pipelines are compiled with ENABLE_ALPHA_TEST off.
    debug_assert!(
        source.pipeline.class != DrawClass::Opaque || source.alpha_cutoff == 0.0,
        "Opaque batch with alpha cutoff {}",
        source.alpha_cutoff
    );
    out.params[0] = source.alpha_cutoff;
    out.params[1] = source.parallax_depth;
    if source.pipeline.class != DrawClass::Sky {
        // Relative *stage* complexity estimate, fixed at material preparation.
        // This isn't driver ISA instruction count or measured GPU time. Separate
        // stages produce separate diagnostic draws; fused additive stages get
        // an explicit multiplier because the renderer draws them together.
        let mut cost = 2.0f32;
        cost += source.tc_mods.len().min(4) as f32 * 0.35;
        if source.lightmap.is_some() || source.modulate_lightmap { cost += 1.2; }
        if source.alpha_cutoff != 0.0 { cost += 0.8; }
        if source.pipeline.blend != BlendMode::Opaque { cost += 2.5; }
        if source.normal_texture.is_some() { cost += 2.0; }
        if source.height_texture.is_some() { cost += 3.0; }
        if source.roughness_texture.is_some() { cost += 0.6; }
        if source.metallic_texture.is_some() { cost += 0.6; }
        if source.specular_texture.is_some() { cost += 0.6; }
        if source.emissive_texture.is_some() { cost += 0.6; }
        if source.reflection_probe.is_some() { cost += 1.5; }
        out.params[2] = cost * f32::from(source.pipeline.additive_fusion_count.max(1));
    }
    // Tayst/OpenJK R_RemapShader's timeOffset is subtracted from shader time.
    // params.w was intentionally unused by world materials, so carrying it
    // here does not grow MaterialUniform or alter bind-group layouts.
    out.params[3] = source.shader_time_offset;
    // tcGen vector uses xyz only; the reserved w lane also exists in depth/shadow/RT materials.
    out.vector_t[3] = source.shader_clamp_time.unwrap_or(0.0);
    out.pbr_params0 = [
        source.normal_scale[0],
        source.normal_scale[1],
        source.roughness_override.unwrap_or(-1.0),
        source.reflection_roughness_hint,
    ];
    if let Some(reflectance) = source.specular_reflectance {
        out.pbr_params1 = [reflectance[0], reflectance[1], reflectance[2], 1.0];
    }
    let has_pbr_companion = source.normal_texture.is_some()
        || source.roughness_texture.is_some()
        || source.metallic_texture.is_some()
        || source.specular_texture.is_some()
        || source.roughness_override.is_some()
        || source.specular_reflectance.is_some();
    if pbr_eligible && has_pbr_companion && source.reflection_probe.is_some() {
        out.header[2] |= MATERIAL_FLAG_REFLECTION_PROBE;
        out.reflection_probe = source.reflection_probe_position_radius;
    }
    if (source.reflection_cache_flags & scene::REFLECTION_CACHE_SSR) != 0 {
        out.header[2] |= MATERIAL_FLAG_SSR;
    }
    // Preserve the authored environment composite in its own header.w flag.
    // This authored-material guard requires no new bindings or pipeline variants.
    if source.authored_environment_composite {
        out.header[3] |= MATERIAL_FLAG_AUTHORED_ENVIRONMENT;
    }
    if source.planar_reflection {
        // Portal stages are foreground shaders over the reflected secondary
        // view, NOT replacement textures. Identify the exact legacy blend so
        // the reflection background can be composited before WGPU blending.
        match source.pipeline.blend {
            BlendMode::Custom(BlendFactor::One, BlendFactor::SrcAlpha) => out.header[3] |= MATERIAL_FLAG_PLANAR_SRC_ALPHA,
            BlendMode::Custom(BlendFactor::One, BlendFactor::OneMinusSrcAlpha) => out.header[3] |= MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA,
            _ => {}
        }
        out.header[2] |= MATERIAL_FLAG_PLANAR_REFLECTION;
        out.planar_plane = source.planar_plane;
    } else if source.planar_environment_candidate {
        out.header[2] |= MATERIAL_FLAG_PLANAR_ENVIRONMENT;
        // A blended tcGen-environment stage is not a mirror replacement in the
        // material sense: its legacy environment texture also authored the
        // strength/tint of the reflection contribution. Preserve that response
        // when substituting the live planar scene.
        if source.pipeline.blend != BlendMode::Opaque {
            out.header[2] |= MATERIAL_FLAG_BLENDED_ENVIRONMENT;
        }
        out.planar_plane = source.planar_plane;
    }
    let planar_normal = Vec3::new(
        source.planar_plane[0],
        source.planar_plane[1],
        source.planar_plane[2],
    );
    if planar_normal.length_squared() > 0.5 {
        // Debug-only bit. assign_planar_reflection_planes propagates the
        // resolved plane to sibling stages so diagnostics cannot be hidden by
        // a later alpha/lightmap pass of the same material.
        out.header[2] |= MATERIAL_FLAG_PLANAR_DEBUG;
        out.planar_plane = source.planar_plane;
    }
    out
}

/// Effective native identity of a BSP pass. Cache keys live at the native PSO
/// level, not at the menu/preset level. Shader-specialization constants remain
/// compile-time WGSL overrides; this is NOT a universal shader or runtime branch.
///
/// Each pass declares its dependency boundary here. Base rendering excludes
/// Legacy dlights because those execute in their own additional pass; fog and
/// reflection passes keep their distinct entry points and vertex formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::renderer) enum WorldPipelinePass {
    Base { authored_fog: bool },
    LegacyDlight,
    LegacyFog,
    EncodedWorld,
    Reflection { authored_fog: bool },
    ReflectionFog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::renderer) struct WorldPassPipelineIdentity {
    pub variant: WorldShaderVariantKey,
    /// Physical group-2 bind layout, not the reduced dry-stage shader variant.
    pub layout_enhanced: bool,
    pub pass: WorldPipelinePass,
    pub native_key: PipelineKey,
    pub target_format: wgpu::TextureFormat,
    pub samples: u32,
    /// Narrowed material key of a specialized base-pass PSO; None for general ones.
    pub material: Option<MaterialFragmentKey>,
    /// The specialized PSO uses the minimal entry points (r_fragmentShaderMode 2).
    pub minimal: bool,
}

impl WorldPassPipelineIdentity {
    pub(in crate::renderer) fn new(
        variant: WorldShaderVariantKey, pass: WorldPipelinePass,
        native_key: PipelineKey, target_format: wgpu::TextureFormat, samples: u32,
    ) -> Self {
        // Per-pass normalization is explicit and centralized. Other features
        // must NEVER be stripped unless their pipeline code actually disables
        // them; keeping an extra permutation is safer than aliasing wrong code.
        let mut variant = match pass {
            WorldPipelinePass::Base { .. } => variant.base_pass_key(),
            _ => variant,
        };
        // The flags only add specialized PSOs; the general ones are the same program
        // in every mode, so switching r_fragmentShaderMode reuses them.
        variant.material_specialization = false;
        variant.minimal_entries = false;
        variant.program_mode = super::programs::WorldProgramMode::Specialized;
        variant.material_reduction = false;
        Self { layout_enhanced: variant.family() == super::variants::WorldShaderFamily::Enhanced,
            variant, pass, native_key, target_format, samples, material: None, minimal: false }
    }

    pub(in crate::renderer) fn specialized(
        variant: WorldShaderVariantKey, authored_fog: bool, native_key: PipelineKey,
        material: MaterialFragmentKey, minimal: bool, target_format: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        Self {
            material: Some(material),
            minimal,
            // A SpecializedLean shader under Hybrid Ocean uses the Enhanced
            // pipeline layout, even though its code variant has ocean=false.
            // Reusing that native PSO in the Lean family caused the missing
            // group-2 bindings 10..14 validation panic on switching to JKA.
            layout_enhanced: variant.family() == super::variants::WorldShaderFamily::Enhanced,
            ..Self::new(super::programs::program_variant(variant, material), WorldPipelinePass::Base { authored_fog }, specialized_native_key(native_key),
                target_format, samples)
        }
    }
}

/// TaystJK skybox_pipeline: one PSO per outer-box face (rt, bk, lf, ft, up, dn),
/// each a single texture sample (`vs_sky_box_*` / `fs_sky_box_*`). Drawn after
/// the opaque world at far depth with depth writes off, so only uncovered pixels
/// are shaded.
/// Fullscreen analytic far ocean, compiled lazily on the existing pipeline
/// worker. It uses the active enhanced BSP module, so FFT/optics/materials
/// are identical to the normal ocean; it is NOT another renderer path.
pub(in crate::renderer) fn create_ocean_far_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
    variant: WorldShaderVariantKey,
) -> wgpu::RenderPipeline {
    // The fullscreen vertex stage uses no shader overrides. Pass only
    // overrides reachable from fs_ocean_far (ocean_surface_sample and its
    // lighting/fog helpers). Supplying the fs_main-only set can cause a WGPU
    // validation error when this optional pipeline first compiles.
    let mut constants = variant.base_pass_key().compilation_constants();
    constants.retain(|(name, _)| matches!(*name,
        "ENABLE_PBR" | "ENABLE_POINT_LIGHTS" | "ENABLE_MAP_LIGHT_SIMULATION"
        | "ENABLE_LEGACY_DLIGHTS" | "ENABLE_VERTEX_DLIGHTS"
        | "ENABLE_AREA_LIGHTS"
        | "ENABLE_IRRADIANCE_VOLUME" | "ENABLE_VOXEL_GI"
        | "ENABLE_LOCAL_SHADOWS" | "ENABLE_CASCADED_SHADOWS"
        | "ENABLE_PLANAR_REFLECTIONS" | "ENABLE_LEGACY_FOG"
        | "ENABLE_JUMP_SHADE"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("JKA analytic far ocean (mesh free)"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader, entry_point: Some("vs_ocean_far"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None, ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(true),
            depth_compare: Some(camera_depth_compare()),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples, ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader, entry_point: Some("fs_ocean_far"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants, ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format, blend: None, write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

impl Renderer {
    /// The OceanSurface PSO: `ocean_pipeline_key()` state through vs_ocean /
    /// fs_ocean, always on the Enhanced (ocean-capable) layout and module, so a
    /// live ocean never changes the world family. Compiled on the pipeline
    /// worker like the far ocean; until it is ready the authored water draws.
    pub(in crate::renderer) fn ensure_ocean_surface_pipeline(&mut self) {
        if !self.ocean_enabled { return; }
        let Some(world) = self.world.as_ref() else { return; };
        let variant = world.active_pipeline_variant;
        if !variant.ocean { return; }
        if world.pipeline_variants.get(&variant)
            .is_none_or(|p| p.ocean_surface_pipeline.is_some()) { return; }
        let format = self.scene_format();
        let samples = self.msaa_samples;
        let key = PipelineJobKey::new("ocean-surface", 0, pipeline_hash(&(variant, format, samples)));
        if let Some(pipeline) = self.pipeline_jobs.take_ready::<wgpu::RenderPipeline>(key) {
            if let Some(pipelines) = self.world.as_mut()
                .and_then(|world| world.pipeline_variants.get_mut(&variant)) {
                pipelines.ocean_surface_pipeline = Some(pipeline);
            }
            return;
        }
        let surface = variant.ocean_surface_variant().base_pass_key();
        let (layout, shader) = if variant.ray_traced_shadows {
            let Some(rt) = self.ray_traced_shadows.as_ref() else { return; };
            (rt.world_pipeline_layout.clone(), rt.world_shader_for_variant(surface).clone())
        } else {
            (self.world_pipeline_layout.clone(), self.world_shader.clone())
        };
        let device = self.device.clone();
        self.pipeline_jobs.request(key, "ocean surface", move || {
            crate::renderer::create_world_pipeline(&device, &layout, &shader, format,
                ocean_pipeline_key(), samples, false, false, Some(surface), false, None)
        });
    }

    /// Enqueue work only when infinite far water is actively requested, with
    /// the same cancellation/worker machinery as other optional pipelines.
    pub(in crate::renderer) fn ensure_ocean_far_pipeline(&mut self) {
        if !self.ocean_sky_infinite || !self.ocean_enabled { return; }
        let Some(world) = self.world.as_ref() else { return; };
        if !world.ocean_sky_regions.iter().any(Option::is_some) { return; }
        let variant = world.active_pipeline_variant;
        if !variant.ocean {return;}
        if self.world.as_ref().and_then(|world|
            world.pipeline_variants.get(&variant))
            .is_some_and(|p| p.ocean_far_pipeline.is_some()) {return;}
        let format = self.scene_format();
        let samples = self.msaa_samples;
        let key = PipelineJobKey::new("ocean-far", 0, pipeline_hash(&(variant,format,samples)));
        if let Some(pipeline) = self.pipeline_jobs.take_ready::<wgpu::RenderPipeline>(key) {
            if let Some(pipelines) = self.world.as_mut()
                .and_then(|world| world.pipeline_variants.get_mut(&variant)) {
                pipelines.ocean_far_pipeline = Some(pipeline);
            }
            return;
        }
        let (layout, shader) = if variant.ray_traced_shadows {
            let Some(rt) = self.ray_traced_shadows.as_ref() else {return;};
            (rt.world_pipeline_layout.clone(), rt.world_shader_for_variant(variant.ocean_surface_variant()).clone())
        } else {
            (self.world_pipeline_layout.clone(), self.world_shader.clone())
        };
        let device = self.device.clone();
        self.pipeline_jobs.request(key, "analytic far ocean", move || {
            create_ocean_far_pipeline(&device,&layout,&shader,format,samples,variant)
        });
    }
}

/// Submerged Hybrid: Blue Water's own clipmap vertices (`OceanVertex`) through
/// the Godot ocean material, `vs_ocean_native` with the ocean key's `fs_ocean`
/// state, so only the mesh differs from the Godot water drawn above. With
/// `wireframe`, its r_showtris overlay (`fs_wireframe`, lines, depth tested).
pub(in crate::renderer) fn create_ocean_native_mesh_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
    variant: WorldShaderVariantKey,
    wireframe: bool,
) -> wgpu::RenderPipeline {
    // Exactly what `create_world_pipeline` gives `ocean_pipeline_key()`: the
    // base-pass constants, alpha test on (a Transparent class), no RT in the VS.
    let mut constants = variant.base_pass_key().compilation_constants();
    constants.push(("ENABLE_ALPHA_TEST", 1.0));
    let vertex_constants = constants.iter().copied()
        .filter(|(name, _)| !matches!(*name, "ENABLE_RAY_TRACED_SHADOWS" | "JK2_LEGACY_COLOR" | "ENABLE_ALPHA_TEST"))
        .collect::<Vec<_>>();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if wireframe { "JKA submerged native ocean wireframe" } else { "JKA submerged native ocean mesh" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader, entry_point: Some("vs_ocean_native"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &vertex_constants, ..Default::default()
            },
            buffers: &[Some(blue_water_gpu::geometry::OceanVertex::LAYOUT)],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: if wireframe { wgpu::PolygonMode::Line } else { wgpu::PolygonMode::Fill },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(!wireframe),
            depth_compare: Some(if wireframe { wgpu::CompareFunction::Always } else { camera_depth_compare() }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples, ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader, entry_point: Some(if wireframe { "fs_wireframe" } else { "fs_ocean" }),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: if wireframe { &[] } else { constants.as_slice() }, ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format, blend: None, write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

impl Renderer {
    /// Hybrid r_hybridUnderwaterMode 4 draws the native mesh with the Godot
    /// material while submerged. Compile it as soon as that mode is live, so it
    /// is ready before the camera first dives; the overlay only on r_showtris.
    /// The submerged Hybrid native mesh can draw: its pipeline is compiled and
    /// the native surface, whose slots build its indices, exists.
    pub(in crate::renderer) fn native_submerged_mesh_ready(&self) -> bool {
        self.world.as_ref()
            .and_then(|world| world.pipeline_variants.get(&world.active_pipeline_variant))
            .is_some_and(|variant| variant.ocean_native_mesh_pipeline.is_some())
            && self.ocean.as_ref().is_some_and(|gpu| gpu.original_surface_prepared())
    }

    pub(in crate::renderer) fn ensure_ocean_native_mesh_pipelines(&mut self, wireframe: bool) {
        let Some(world) = self.world.as_ref() else { return; };
        let variant = world.active_pipeline_variant;
        if !variant.ocean { return; }
        let Some(compiled) = world.pipeline_variants.get(&variant) else { return; };
        let wanted = [compiled.ocean_native_mesh_pipeline.is_none(),
            wireframe && self.wireframe_supported && compiled.ocean_native_mesh_wireframe_pipeline.is_none()];
        let format = self.scene_format();
        let samples = self.msaa_samples;
        for (wire, needed) in [false, true].into_iter().zip(wanted) {
            if !needed { continue; }
            let key = PipelineJobKey::new("ocean-native-mesh", u32::from(wire),
                pipeline_hash(&(variant, format, samples, wire)));
            if let Some(pipeline) = self.pipeline_jobs.take_ready::<wgpu::RenderPipeline>(key) {
                if let Some(pipelines) = self.world.as_mut()
                    .and_then(|world| world.pipeline_variants.get_mut(&variant)) {
                    if wire { pipelines.ocean_native_mesh_wireframe_pipeline = Some(pipeline); }
                    else { pipelines.ocean_native_mesh_pipeline = Some(pipeline); }
                }
                continue;
            }
            let (layout, shader) = if variant.ray_traced_shadows {
                let Some(rt) = self.ray_traced_shadows.as_ref() else { return; };
                (rt.world_pipeline_layout.clone(), rt.world_shader_for_variant(variant.ocean_surface_variant()).clone())
            } else {
                (self.world_pipeline_layout.clone(), self.world_shader.clone())
            };
            let device = self.device.clone();
            self.pipeline_jobs.request(key, "submerged native ocean mesh", move || {
                create_ocean_native_mesh_pipeline(&device, &layout, &shader, format, samples, variant, wire)
            });
        }
    }
}

pub(in crate::renderer) fn create_sky_box_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
    enhanced: bool,
) -> [wgpu::RenderPipeline; 6] {
    // Built on the render thread before the first world frame. Each face
    // re-specializes the whole BSP WGSL module, so compile the six concurrently.
    let faces = vec!["rt", "bk", "lf", "ft", "up", "dn"];
    let pipelines = compile_pipeline_jobs("sky-box-faces", faces, |face| {
        let vertex = format!("vs_sky_box_{face}");
        let fragment = format!("fs_sky_box_{face}");
        crate::renderer::world::shader_input::create_sky_pipeline(device, enhanced, &wgpu::RenderPipelineDescriptor {
            label: Some("JKA sky box face pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(&vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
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
                entry_point: Some(&fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        })
    });
    pipelines.try_into().unwrap_or_else(|_| unreachable!("six sky box faces"))
}

/// One cloud-layer PSO (`vs_sky_cloud` / `fs_sky_cloud`) for an authored blend.
pub(in crate::renderer) fn create_sky_cloud_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
    blend: BlendMode,
    enhanced: bool,
) -> wgpu::RenderPipeline {
    let blend = match blend {
        BlendMode::Opaque => None,
        BlendMode::Custom(src, dst) => {
            // Same glBlendFunc(src, dst) mapping as create_world_pipeline.
            let component = wgpu::BlendComponent {
                src_factor: gpu_blend_factor(src),
                dst_factor: gpu_blend_factor(dst),
                operation: wgpu::BlendOperation::Add,
            };
            Some(wgpu::BlendState { color: component, alpha: component })
        }
    };
    crate::renderer::world::shader_input::create_sky_pipeline(device, enhanced, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA sky cloud layer pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_sky_cloud"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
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
            entry_point: Some("fs_sky_cloud"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

/// Sky stage that the box path draws as a cloud layer (tcGen sky cloud).
pub(in crate::renderer) fn is_sky_cloud_stage(source: &DrawBatch) -> bool {
    source.pipeline.class == DrawClass::Sky && matches!(source.tc_gen, TcGen::SkyCloud(_))
}

impl Renderer {
    /// Builds the sky box face PSOs for the current scene format, sample count
    /// and world shader family (six tiny pipelines), plus one cloud-layer PSO per
    /// blend the loaded map's cloud stages use. Rebuilt only when one of those
    /// changes or a different map is loaded.
    pub(in crate::renderer) fn ensure_sky_box_pipelines(&mut self, enhanced: bool) {
        let key = (self.scene_format(), self.msaa_samples, enhanced);
        let (layout, shader) = if enhanced {
            (&self.world_pipeline_layout, &self.world_shader)
        } else {
            (&self.world_pipeline_layout_lean, &self.world_shader_lean)
        };
        if !self.sky_box_pipelines.as_ref().is_some_and(|(built, _)| *built == key) {
            // Normally finished by the time the first world frame needs it.
            let prewarmed = self.sky_box_prewarm.take()
                .filter(|(pending, _)| *pending == key)
                .and_then(|(_, handle)| handle.join().ok());
            let pipelines = prewarmed.unwrap_or_else(||
                create_sky_box_pipelines(&self.device, layout, shader, key.0, key.1, enhanced));
            self.sky_box_pipelines = Some((key, pipelines));
            self.sky_cloud_pipelines.clear();
            self.sky_cloud_world = None;
        }
        let Some(world) = self.world.as_ref() else { return };
        if self.sky_cloud_world.as_ref() == Some(&world.index_buffer) {
            return;
        }
        for batch in world.coarse_batches.iter().filter(|batch| is_sky_cloud_stage(&batch.source)) {
            let blend = batch.source.pipeline.blend;
            self.sky_cloud_pipelines.entry(blend).or_insert_with(|| {
                create_sky_cloud_pipeline(&self.device, layout, shader, key.0, key.1, blend, enhanced)
            });
        }
        self.sky_cloud_world = Some(world.index_buffer.clone());
    }

    /// Start building the sky box faces off the render thread during map upload.
    /// They depend only on scene format, MSAA and shader family, not the map.
    pub(in crate::renderer) fn prewarm_sky_box_pipelines(&mut self, enhanced: bool) {
        let key = (self.scene_format(), self.msaa_samples, enhanced);
        if self.sky_box_pipelines.as_ref().is_some_and(|(built, _)| *built == key)
            || self.sky_box_prewarm.as_ref().is_some_and(|(pending, _)| *pending == key)
        {
            return;
        }
        let (layout, shader) = if enhanced {
            (self.world_pipeline_layout.clone(), self.world_shader.clone())
        } else {
            (self.world_pipeline_layout_lean.clone(), self.world_shader_lean.clone())
        };
        let device = self.device.clone();
        self.sky_box_prewarm = std::thread::Builder::new()
            .name("sky-box-prewarm".into())
            .spawn(move || create_sky_box_pipelines(&device, &layout, &shader, key.0, key.1, enhanced))
            .ok()
            .map(|handle| (key, handle));
    }

    /// The six sky box faces for lake planar captures (planar colour format,
    /// one sample). Built once per world shader family.
    pub(in crate::renderer) fn ensure_planar_sky_box_pipelines(&mut self, enhanced: bool) {
        if self.planar_sky_box_pipelines.as_ref().is_some_and(|(built, _)| *built == enhanced) {
            return;
        }
        let (layout, shader) = if enhanced {
            (&self.world_pipeline_layout, &self.world_shader)
        } else {
            (&self.world_pipeline_layout_lean, &self.world_shader_lean)
        };
        let pipelines = create_sky_box_pipelines(&self.device, layout, shader,
            crate::renderer::reflections::planar::PLANAR_COLOR_FORMAT, 1, enhanced);
        self.planar_sky_box_pipelines = Some((enhanced, pipelines));
    }
}

/// r_fragmentShaderMode 2: plain stages draw with `vs_world_minimal` /
/// `fs_world_minimal` (default world vertex input, fs_main semantics) when the
/// variant allows it. Fused additive, three-stage sRGB and autoSprite2 stages keep
/// their own entry points.
pub(in crate::renderer) fn material_minimal_entry(
    variant: WorldShaderVariantKey,
    key: &PipelineKey,
) -> bool {
    variant.minimal_entry_compatible()
        && material_specialization_eligible(key)
        && !key.legacy_srgb_three_stage
        && !(key.auto_sprite || key.auto_sprite2 || key.deform_move)
}

/// Base-pass pipelines that use the shared `shade_surface` material code. Sky and
/// fused additive entry points keep the general program, and so does the ocean's
/// key (stages sharing it; the ocean surface has its own PSO). Every other stage is specialized,
/// transparent ones included, as in TaystJK: with the classification key
/// (`MaterialFragmentKey::for_variant`) blended stages collapse into a few PSOs.
pub(in crate::renderer) fn material_specialization_eligible(key: &PipelineKey) -> bool {
    key.class != DrawClass::Sky && key.additive_fusion_count < 2 && *key != ocean_pipeline_key()
}

pub(in crate::renderer) fn material_specialization_jobs<'a>(
    batches: impl Iterator<Item = &'a WorldBatch>,
) -> Vec<(PipelineKey, MaterialFragmentKey)> {
    batches
        .filter(|batch| material_specialization_eligible(&batch.source.pipeline))
        .map(|batch| (batch.source.pipeline, batch.fragment_key))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Looked up for every world batch every frame (`base_pipeline`): use the fold
/// hasher, not SipHash, for the ~60-byte key.
pub(in crate::renderer) type SpecializedWorldPipelines = std::collections::HashMap<
    (PipelineKey, MaterialFragmentKey),
    (MaterialFragmentKey, wgpu::RenderPipeline),
    std::hash::BuildHasherDefault<crate::scene::FoldHasher>,
>;

/// Canonical descriptor identity for eligible specialized base passes only.
/// `create_world_pipeline_specialized` uses Mask and Transparent identically:
/// both select ENABLE_ALPHA_TEST=true, with blend/depth/cull taken separately.
/// Non-sky stages ignore sky_outer; fusion counts 0 and 1 select the same
/// ordinary entries/blend. Disabled depth always means Always + no writes.
/// Never canonicalize the authored key used by batching, lookups or the builder.
fn specialized_native_key(mut key: PipelineKey) -> PipelineKey {
    if !material_specialization_eligible(&key) {
        return key;
    }
    if key.class == DrawClass::Mask {
        key.class = DrawClass::Transparent;
    }
    key.sky_outer = false;
    key.additive_fusion_count = 0;
    if key.depth_test_disabled {
        key.depth_write = false;
        key.depth_equal = false;
    }
    key
}

/// Narrows each (pipeline, full material key) job for `variant` and returns the
/// distinct PSOs to build plus, per job, the index of its PSO.
fn specialized_pipeline_plan(
    jobs: &[(PipelineKey, MaterialFragmentKey)],
    variant: WorldShaderVariantKey,
) -> (Vec<(PipelineKey, MaterialFragmentKey)>, Vec<usize>) {
    let mut unique = Vec::new();
    let mut index = std::collections::HashMap::new();
    let traced = crate::pipeline_jobs::pipeline_trace_enabled();
    let mut original_identities = BTreeSet::new();
    let slots = jobs
        .iter()
        .map(|&(key, material)| {
            let narrowed = super::programs::program_key(variant, key, material);
            let native_key = specialized_native_key(key);
            let slot = *index.entry((native_key, narrowed)).or_insert_with(|| {
                unique.push((key, narrowed));
                unique.len() - 1
            });
            if traced {
                original_identities.insert((key, narrowed));
                println!("[WORLD SPECIALIZED PLAN] slot={slot} key={key:?} native_key={native_key:?} material={narrowed:?}");
            }
            slot
        })
        .collect();
    if traced {
        println!("[WORLD SPECIALIZED PLAN SUMMARY] jobs={} original_unique={} unique={} descriptor_aliases={} variant={variant:?}",
            jobs.len(), original_identities.len(), unique.len(), original_identities.len() - unique.len());
    }
    (unique, slots)
}

fn specialized_pipeline_map(
    jobs: &[(PipelineKey, MaterialFragmentKey)],
    unique: &[(PipelineKey, MaterialFragmentKey)],
    slots: &[usize],
    pipelines: Vec<wgpu::RenderPipeline>,
) -> SpecializedWorldPipelines {
    jobs.iter()
        .zip(slots)
        .map(|(&job, &slot)| (job, (unique[slot].1, pipelines[slot].clone())))
        .collect()
}

/// r_fragmentShaderMode 1 on the synchronous paths (map load, format/MSAA rebuild).
/// Empty unless the variant asks for specialization.
pub(in crate::renderer) fn create_specialized_world_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    lean_shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    msaa_samples: u32,
    jobs: &[(PipelineKey, MaterialFragmentKey)],
    variant: WorldShaderVariantKey,
) -> SpecializedWorldPipelines {
    if !variant.material_specialization {
        return Default::default();
    }
    let started = Instant::now();
    let (unique, slots) = specialized_pipeline_plan(jobs, variant);
    let modules = super::programs::ProgramModules::default();
    let pipelines = compile_pipeline_jobs("world-specialized", unique.clone(), |&(key, material)| {
        modules.pipeline(device, layout, shader, lean_shader, surface_format, msaa_samples, variant, key, material)
    });
    log_material_specialization(jobs, &unique, variant, started);
    if variant.shader_input_mode != 0 {
        let (hits, misses, fallbacks) = super::shader_input::counters();
        eprintln!("[SHADER INPUT] mode={} (BSP world) stage-cache hits={} misses={} WGSL fallbacks={} [session totals]",
            variant.shader_input_mode, hits, misses, fallbacks);
    }
    if matches!(variant.program_mode, super::programs::WorldProgramMode::Generated | super::programs::WorldProgramMode::Hybrid) {
        let (shapes, modules_count) = modules.module_count();
        println!("[WORLD SHADER MODULES] mode={} structural_shapes={} unique_wgsl_modules={} specialized_psos={}",
            super::programs::active_mode(variant), shapes, modules_count, unique.len());
    }
    specialized_pipeline_map(jobs, &unique, &slots, pipelines)
}

fn log_material_specialization(
    jobs: &[(PipelineKey, MaterialFragmentKey)],
    pipelines: &[(PipelineKey, MaterialFragmentKey)],
    variant: WorldShaderVariantKey,
    started: Instant,
) {
    let count = |class| pipelines.iter().filter(|(key, _)| key.class == class).count();
    rverbose!(1, "Fragment specialization: {} material key(s) -> {} specialized PSO(s)         (opaque {}, mask {}, transparent {}) in {:.1} ms",
        jobs.len(), pipelines.len(), count(DrawClass::Opaque), count(DrawClass::Mask),
        count(DrawClass::Transparent), started.elapsed().as_secs_f64() * 1000.0);
    use super::programs::{StageProgram, WorldProgramMode, program_key, program_variant};
    if variant.program_mode != WorldProgramMode::Specialized {
        let mut families = BTreeMap::<StageProgram, usize>::new();
        let mut fallbacks = BTreeMap::<&str, usize>::new();
        for &(pipeline, raw) in jobs {
            let choice = program_key(variant, pipeline, raw);
            *families.entry(choice.program).or_default() += 1;
            if matches!(choice.program, StageProgram::Specialized | StageProgram::SpecializedLean) {
                // In mode 5 reusing a specialized program can be a deliberate
                // choice, not a compatibility failure.
                let reason = if variant.program_mode == WorldProgramMode::Hybrid
                    && super::programs::stage_rejection_reasons(variant, pipeline, raw, 5).is_empty()
                {
                    "hybrid policy: reusable material-specialized program"
                } else {
                    super::programs::fallback_reason(variant, pipeline, raw)
                };
                *fallbacks.entry(reason).or_default() += 1;
            }
        }
        let programs = pipelines.iter().map(|&(pipeline, material)| (
            program_variant(variant, material), material, pipeline.class != DrawClass::Opaque,
            (pipeline.auto_sprite || pipeline.auto_sprite2), pipeline.legacy_srgb_three_stage,
        )).collect::<BTreeSet<_>>();
        println!("[WORLD STAGE RECIPES] mode={} variant=[{}] prepared_recipes={} program_pairs={} pipelines={} coverage={families:?} fallbacks={fallbacks:?} compile_ms={:.1}",
            super::programs::active_mode(variant), variant.short_label(), jobs.len(), programs.len(), pipelines.len(), started.elapsed().as_secs_f64()*1000.0);
    }
}

/// PSOs are GPU-device-local. Keep a bounded history across BSP replacements so
/// the same stage program can be reused on a reload or a map switch. The cache
/// holds native handles, not material textures or world bind groups.
const MAX_RESIDENT_WORLD_PSOS: usize = 384;

#[derive(Default, Clone)]
pub(in crate::renderer) struct WorldPipelineReuseCatalog {
    pub(in crate::renderer) encoded_specialization: bool,
    // Shared with the compile-only snapshots; lifetime follows this renderer.
    final_identity: std::sync::Arc<super::shader_input::FinalIdentityCache>,
    encoded_fragment: std::sync::Arc<std::sync::OnceLock<wgpu::ShaderModule>>,
    pipelines: std::collections::HashMap<WorldPassPipelineIdentity, wgpu::RenderPipeline>,
    insertion_order: std::collections::VecDeque<WorldPassPipelineIdentity>,
}

impl WorldPipelineReuseCatalog {
    pub fn from_variants(
        variants: &BTreeMap<WorldShaderVariantKey, WorldPipelineVariant>,
        format: wgpu::TextureFormat, samples: u32,
    ) -> Self {
        let mut catalog = Self::default();
        catalog.extend_from_variants(variants, format, samples);
        catalog
    }

    pub fn extend_from_catalog(&mut self, other: &Self) {
        self.encoded_specialization = other.encoded_specialization;
        self.final_identity = std::sync::Arc::clone(&other.final_identity);
        self.encoded_fragment = std::sync::Arc::clone(&other.encoded_fragment);
        for key in &other.insertion_order {
            if let Some(pipeline) = other.pipelines.get(key) {
                self.insert(*key, pipeline);
            }
        }
    }

    pub fn extend_from_variants(
        &mut self,
        variants: &BTreeMap<WorldShaderVariantKey, WorldPipelineVariant>,
        format: wgpu::TextureFormat, samples: u32,
    ) {
        for (&variant, set) in variants {
            if let Some(no_height) = &set.encoded_no_height_keys {
                let encoded_format = super::legacy_blend::encoded_format(format);
                for (&key, pipeline) in &set.encoded_world_pipelines {
                    self.insert(WorldPassPipelineIdentity::new(
                        super::legacy_blend::effective_variant(variant, key, no_height),
                        WorldPipelinePass::EncodedWorld, key, encoded_format, samples,
                    ), pipeline);
                }
            }
            for (&key, pipeline) in &set.pipelines {
                let fog = variant.legacy_fog;
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::Base { authored_fog: fog },
                    key, format, samples,
                ), pipeline);
            }
            for (&(key, _), (material, pipeline)) in &set.specialized_pipelines {
                self.insert(WorldPassPipelineIdentity::specialized(
                    variant, variant.legacy_fog, key, *material,
                    super::programs::uses_minimal_entry(*material), format, samples,
                ), pipeline);
            }
            for (&original, pipeline) in &set.legacy_dlight_pipelines {
                let mut key = original;
                key.depth_write = false;
                key.depth_equal = true;
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::LegacyDlight, key, format, samples,
                ), pipeline);
            }
            for (&(original, writes_depth), pipeline) in &set.fog_pass_pipelines {
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::LegacyFog,
                    legacy_fog_pass_pipeline_key(original, writes_depth), format, samples,
                ), pipeline);
            }
            for (&original, pipeline) in &set.camera_portal_pipelines {
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::Reflection { authored_fog: variant.legacy_fog },
                    original, PLANAR_COLOR_FORMAT, 1,
                ), pipeline);
            }
            for (&(original, writes_depth), pipeline) in &set.camera_portal_fog_pass_pipelines {
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::ReflectionFog,
                    legacy_fog_pass_pipeline_key(original, writes_depth), PLANAR_COLOR_FORMAT, 1,
                ), pipeline);
            }
            for (&original, pipeline) in &set.reflection_pipelines {
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::Reflection { authored_fog: variant.legacy_fog },
                    reflected_pipeline_key(original), PLANAR_COLOR_FORMAT, 1,
                ), pipeline);
            }
            for (&(original, writes_depth), pipeline) in &set.reflection_fog_pass_pipelines {
                self.insert(WorldPassPipelineIdentity::new(
                    variant, WorldPipelinePass::ReflectionFog,
                    reflected_pipeline_key(legacy_fog_pass_pipeline_key(original, writes_depth)),
                    PLANAR_COLOR_FORMAT, 1,
                ), pipeline);
            }
        }
    }

    fn insert(&mut self, identity: WorldPassPipelineIdentity, pipeline: &wgpu::RenderPipeline) {
        if self.pipelines.contains_key(&identity) {
            // This is only called during loading/variant installation, not on
            // the frame path. Promote hot PSOs to the back of the eviction FIFO.
            self.insertion_order.retain(|key| *key != identity);
            self.insertion_order.push_back(identity);
            return;
        }
        // A bounded cache avoids pinning every permutation ever encountered.
        if self.pipelines.len() >= MAX_RESIDENT_WORLD_PSOS {
            if let Some(oldest) = self.insertion_order.pop_front() {
                self.pipelines.remove(&oldest);
            }
        }
        self.insertion_order.push_back(identity);
        self.pipelines.insert(identity, pipeline.clone());
    }
}

fn reflected_pipeline_key(mut original: PipelineKey) -> PipelineKey {
    original.cull = match original.cull {
        CullMode::None => CullMode::None,
        CullMode::Front => CullMode::Back,
        CullMode::Back => CullMode::Front,
    };
    original
}

/// The runtime world worker can build independent misses under the shared
/// compile limit. Synchronous rebuild callers keep the serial path.
fn compile_cached_world_pass<K: Sync + std::fmt::Debug>(
    label: &str,
    jobs: &[K],
    catalog: &WorldPipelineReuseCatalog,
    cancelled: &std::sync::atomic::AtomicBool,
    identity: impl Fn(&K) -> WorldPassPipelineIdentity,
    create: impl Fn(&K) -> wgpu::RenderPipeline + Sync,
    parallel_load: bool,
) -> Option<Vec<wgpu::RenderPipeline>> {
    let start = Instant::now();
    let on_world_worker = thread::current().name() == Some("pipeline-compile-world");
    if parallel_load || on_world_worker {
        let progress = on_world_worker
            .then(|| crate::pipeline_jobs::ParallelWorldPipelinePass::begin(jobs.len()))
            .flatten();
        // Resolve hits and coalesce identical misses before any native calls.
        // Preserve input order, including multiple logical jobs sharing a PSO.
        let mut outputs = Vec::with_capacity(jobs.len());
        let mut missing = Vec::new();
        let mut missing_slots = std::collections::HashMap::new();
        let mut slots = Vec::with_capacity(jobs.len());
        for (index, job) in jobs.iter().enumerate() {
            if cancelled.load(Ordering::Acquire) { return None; }
            let key = identity(job);
            if let Some(existing) = catalog.pipelines.get(&key) {
                if let Some(progress) = &progress {
                    progress.observe(index, label, job, true, || ());
                }
                outputs.push(Some(existing.clone()));
                slots.push(None);
            } else {
                let slot = *missing_slots.entry(key).or_insert_with(|| {
                    let slot = missing.len();
                    missing.push((index, job));
                    slot
                });
                outputs.push(None);
                slots.push(Some((slot, missing[slot].0 != index)));
            }
        }
        let new_count = missing.len();
        // A generated pair can require two full compiles. Start these before
        // cheap fixed-interface jobs and defer repeats of the same material
        // so workers don't all block on one shader. Only change dispatch,
        // never the logical slots, representative or published output order.
        let mut dispatch = Vec::new();
        if on_world_worker && new_count > 1 && missing_slots.keys().any(|key|
            key.material.is_some() && key.variant.shader_input_mode == 5)
        {
            use super::programs::StageProgram;
            let mut materials = vec![None; new_count];
            for (key, &slot) in &missing_slots {
                materials[slot] = key.material;
            }
            let mut seen = std::collections::HashSet::new();
            let mut priority = Vec::with_capacity(new_count);
            for material in materials {
                priority.push(match material {
                    Some(m) if !seen.insert(m) => 2,
                    Some(m) if matches!(m.program, StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced) => 0,
                    _ => 1,
                });
            }
            dispatch.extend(0..new_count);
            dispatch.sort_by_key(|&i| priority[i]);
        }
        let compiled = compile_pipeline_jobs_until(label, missing, &dispatch, Some(cancelled), |&(index, job)| {
            if let Some(progress) = &progress {
                progress.observe(index, label, job, false, || create(job))
            } else {
                create(job)
            }
        })?;
        if cancelled.load(Ordering::Acquire) { return None; }
        let mut result = Vec::with_capacity(jobs.len());
        for (index, (output, slot)) in outputs.into_iter().zip(slots).enumerate() {
            result.push(match (output, slot) {
                (Some(pipeline), _) => pipeline,
                (None, Some((i, duplicate))) => {
                    if duplicate {
                        if let Some(progress) = &progress {
                            progress.observe(index, label, &jobs[index], true, || ());
                        }
                    }
                    compiled.get(i)?.clone()
                }
                _ => return None,
            });
        }
        rverbose!(1, "[WORLD PSO] {label}: {new_count} new / {} reused (resident or deduplicated) in {:.1} ms wall",
            jobs.len().saturating_sub(new_count), start.elapsed().as_secs_f64() * 1000.0);
        return Some(result);
    }
    let mut reused = 0usize;
    let mut created = 0usize;
    let mut outputs = Vec::with_capacity(jobs.len());
    let mut created_cache = std::collections::HashMap::new();
    for (i, job) in jobs.iter().enumerate() {
        if cancelled.load(Ordering::Acquire) {
            rverbose!(1, "Renderer pipeline compile [{label}]: cancelled after {created} new / {reused} reused PSO(s)");
            return None;
        }
        let stage = crate::pipeline_jobs::WorldPipelineStageGuard::begin(
            (i + 1) as u32, jobs.len() as u32,
        );
        let key = identity(job);
        if let Some(existing) = catalog.pipelines.get(&key)
            .or_else(|| created_cache.get(&key))
        {
            reused += 1;
            outputs.push(existing.clone());
            stage.finish(label, job, true);
            continue;
        }
        let detail = format!("{job:?}");
        let concise = detail.split("class: ").nth(1)
            .and_then(|rest| rest.split(", cull:").next())
            .unwrap_or("world pipeline");
        let began = Instant::now();
        // This worker's own job is one of the active compiles.
        let others_at_start = crate::pipeline_jobs::active_compiles().saturating_sub(1);
        let pipeline = stage.build(|| create(job));
        let elapsed = began.elapsed();
        stage.finish(label, job, false);
        if elapsed.as_secs_f32() >= 1.0 {
            eprintln!("[SLOW WORLD PIPELINE] {label} {}/{} {} {:.1} ms (other compiles: {} at start, {} at end)",
                i + 1, jobs.len(), concise, elapsed.as_secs_f64() * 1000.0, others_at_start,
                crate::pipeline_jobs::active_compiles().saturating_sub(1));
        }
        created_cache.insert(key, pipeline.clone());
        outputs.push(pipeline);
        created += 1;
    }
    crate::pipeline_jobs::trace_readiness(format_args!(
        "phase=serial-pass pass={label:?} new={created} reused={reused} wall_ms={:.3}",
        start.elapsed().as_secs_f64() * 1000.0,
    ));
    rverbose!(1, "Renderer pipeline compile [{label}]: {} new / {} reused in {:.1} ms wall",
        created, reused, start.elapsed().as_secs_f64() * 1000.0);
    Some(outputs)
}

pub(in crate::renderer) fn create_world_pipeline_variant_from_plan(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    lean_shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    msaa_samples: u32,
    shader_variant: WorldShaderVariantKey,
    plan: &WorldPipelineCompilePlan,
    reusable: &WorldPipelineReuseCatalog,
    cancelled: &std::sync::atomic::AtomicBool,
    parallel_load: bool,
) -> Option<WorldPipelineVariant> {
    let parallel_passes = parallel_load || thread::current().name() == Some("pipeline-compile-world");
    // Runtime settings changes also compile a whole set of passes. Keep
    // completed Slang modules alive until this variant finishes or cancels,
    // including reuse across serial groups and non-adjacent material jobs.
    let _stage_scope = (parallel_passes && shader_variant.shader_input_mode == 5)
        .then(|| super::shader_input::map_stage_scope(device));
    // Every eligible material has a specialized PSO in this complete variant.
    // The general base PSO is never selected for such a key; retain general
    // pipelines for sky, fused stages and the ocean-key stages only. The ocean
    // surface itself has its own PSO (`ensure_ocean_surface_pipeline`).
    let base_jobs = plan.base_keys.iter().copied()
        .filter(|key| !shader_variant.material_specialization || !material_specialization_eligible(key))
        .map(|key| (key, shader_variant.legacy_fog)).collect::<Vec<_>>();
    // The first seven pass groups already have exact logical job counts.
    // Publish them together on the runtime worker, without extra scans or
    // moving specialization/dedup work ahead of cancellation checkpoints.
    // The remaining groups discover their counts in their existing order.
    if !parallel_load && thread::current().name() == Some("pipeline-compile-world") {
        let reflect = plan.has_planar_reflectors && shader_variant.planar_reflections;
        let portal = plan.has_camera_portals && shader_variant.planar_reflections;
        let fog = shader_variant.legacy_fog;
        let known = base_jobs.len()
            + usize::from(shader_variant.legacy_dlights) * plan.legacy_dlight_keys.len()
            + usize::from(fog) * plan.fog_jobs.len()
            + usize::from(reflect) * plan.base_keys.len()
            + usize::from(reflect && fog) * plan.fog_jobs.len()
            + usize::from(portal) * plan.base_keys.len()
            + usize::from(portal && fog) * plan.fog_jobs.len();
        crate::pipeline_jobs::reserve_world_pipeline_work(known);
    }
    // The variant's enabled features, so a slow-compile line says what it built.
    let base_label = format!("world-runtime [{}]", shader_variant.short_label());
    // Each pass group below is an independent closure. Map loads run them
    // concurrently (the join then waits for the slowest group, not the sum);
    // runtime variant jobs keep the serial order their progress HUD tracks.
    let base_group = || -> Option<_> {
        let identity = |&(key, fog): &(PipelineKey, bool)| WorldPassPipelineIdentity::new(
            shader_variant, WorldPipelinePass::Base { authored_fog: fog },
            key, surface_format, msaa_samples);
        let variant = shader_variant.base_pass_key();
        let prepared = if parallel_load && variant.shader_input_mode == 5 {
            let missing = base_jobs.iter().copied()
                .filter(|job| !reusable.pipelines.contains_key(&identity(job)))
                .collect::<Vec<_>>();
            super::shader_input::plan_base_stages(device, layout, variant, &missing, cancelled)
        } else {
            None
        };
        let pipelines = compile_cached_world_pass(&base_label, &base_jobs, reusable, cancelled,
            identity, |&(key, fog)| crate::renderer::create_world_pipeline_specialized(
                device, layout, shader, surface_format, key, msaa_samples,
                fog, false, Some(variant), false, None, None, false, false, false, None, None,
                prepared.as_ref().and_then(|batch| batch.resolve(device, (key, fog), cancelled))
                    .as_ref()), parallel_load)?;
        Some(pipelines.into_iter().zip(base_jobs.iter().copied())
            .map(|(pipeline, (key, _))| (key, pipeline)).collect::<BTreeMap<_, _>>())
    };

    let legacy_dlight_group = || -> Option<_> { Some(if shader_variant.legacy_dlights {
        let originals = &plan.legacy_dlight_keys;
        compile_cached_world_pass("legacy-dlight-runtime", originals, reusable, cancelled,
            |&original| {
                let mut key = original;
                key.depth_write = false;
                key.depth_equal = true;
                WorldPassPipelineIdentity::new(shader_variant,
                    WorldPipelinePass::LegacyDlight, key, surface_format, msaa_samples)
            },
            |&original| {
                let mut key = original;
                key.depth_write = false;
                key.depth_equal = true;
                create_world_pipeline(device, layout, shader, surface_format,
                    key, msaa_samples, false, false, Some(shader_variant), true, None)
            }, parallel_load)?.into_iter().zip(originals.iter().copied())
            .map(|(pipeline,key)| (key,pipeline)).collect()
    } else { BTreeMap::new() }) };

    let fog_pass_group = || -> Option<_> { Some(if shader_variant.legacy_fog {
        let jobs = &plan.fog_jobs;
        compile_cached_world_pass("legacy-fog-runtime", jobs, reusable, cancelled,
            |&(original, writes_depth)| WorldPassPipelineIdentity::new(
                shader_variant, WorldPipelinePass::LegacyFog,
                legacy_fog_pass_pipeline_key(original, writes_depth), surface_format, msaa_samples),
            |&(original, writes_depth)| create_world_pipeline(
                device, layout, shader, surface_format,
                legacy_fog_pass_pipeline_key(original, writes_depth),
                msaa_samples, true, true, Some(shader_variant), false, None), parallel_load)?
            .into_iter().zip(jobs.iter().copied())
            .map(|(pipeline,key)| (key,pipeline)).collect()
    } else { BTreeMap::new() }) };

    let reflection_group = || -> Option<_> { Some(if plan.has_planar_reflectors && shader_variant.planar_reflections {
        let originals = &plan.base_keys;
        compile_cached_world_pass("reflection-runtime", originals, reusable, cancelled,
            |&original| WorldPassPipelineIdentity::new(
                shader_variant, WorldPipelinePass::Reflection { authored_fog: shader_variant.legacy_fog },
                reflected_pipeline_key(original), PLANAR_COLOR_FORMAT, 1),
            |&original| create_reflection_world_pipeline(
                device, layout, shader, reflected_pipeline_key(original),
                shader_variant.legacy_fog, shader_variant), parallel_load)?
            .into_iter().zip(originals.iter().copied())
            .map(|(pipeline,key)| (key,pipeline)).collect()
    } else { BTreeMap::new() }) };

    let reflection_fog_group = || -> Option<_> { Some(if shader_variant.legacy_fog
        && plan.has_planar_reflectors && shader_variant.planar_reflections {
        let jobs = &plan.fog_jobs;
        compile_cached_world_pass("reflection-fog-runtime", jobs, reusable, cancelled,
            |&(original, writes_depth)| WorldPassPipelineIdentity::new(
                shader_variant, WorldPipelinePass::ReflectionFog,
                reflected_pipeline_key(legacy_fog_pass_pipeline_key(original, writes_depth)),
                PLANAR_COLOR_FORMAT, 1),
            |&(original, writes_depth)| create_world_pipeline(
                device, layout, shader, PLANAR_COLOR_FORMAT,
                reflected_pipeline_key(legacy_fog_pass_pipeline_key(original, writes_depth)),
                1, true, true, Some(shader_variant), false, None), parallel_load)?
            .into_iter().zip(jobs.iter().copied())
            .map(|(pipeline,key)| (key,pipeline)).collect()
    } else { BTreeMap::new() }) };

    // TaystJK: a remote misc_portal_camera view has ordinary (non-mirrored)
    // winding. Match all authored material/depth/fog states, but compile this
    // second family only for maps actually containing targeted camera portals.
    let camera_portal_group = || -> Option<_> { Some(if plan.has_camera_portals && shader_variant.planar_reflections {
        let originals = &plan.base_keys;
        compile_cached_world_pass("camera-portal-runtime", originals, reusable, cancelled,
            |&original| WorldPassPipelineIdentity::new(shader_variant,
                WorldPipelinePass::Reflection { authored_fog: shader_variant.legacy_fog },
                original, PLANAR_COLOR_FORMAT, 1),
            |&original| create_reflection_world_pipeline(device, layout, shader,
                original, shader_variant.legacy_fog, shader_variant), parallel_load)?
            .into_iter().zip(originals.iter().copied()).map(|(p,k)| (k,p)).collect()
    } else { BTreeMap::new() }) };

    let camera_portal_fog_group = || -> Option<_> { Some(if plan.has_camera_portals
        && shader_variant.legacy_fog && shader_variant.planar_reflections {
        let jobs = &plan.fog_jobs;
        compile_cached_world_pass("camera-portal-fog-runtime", jobs, reusable, cancelled,
            |&(original, writes_depth)| WorldPassPipelineIdentity::new(shader_variant,
                WorldPipelinePass::ReflectionFog,
                legacy_fog_pass_pipeline_key(original, writes_depth), PLANAR_COLOR_FORMAT, 1),
            |&(original, writes_depth)| create_world_pipeline(device, layout, shader,
                PLANAR_COLOR_FORMAT, legacy_fog_pass_pipeline_key(original, writes_depth),
                1, true, true, Some(shader_variant), false, None), parallel_load)?
            .into_iter().zip(jobs.iter().copied()).map(|(p,k)| (k,p)).collect()
    } else { BTreeMap::new() }) };

    let specialized_group = || -> Option<_> { Some(if shader_variant.material_specialization {
        let started = Instant::now();
        let (unique, slots) = specialized_pipeline_plan(&plan.material_jobs, shader_variant);
        let modules = super::programs::ProgramModules::with_final_identity(
            std::sync::Arc::clone(&reusable.final_identity));
        let label = format!("world-specialized-runtime [{}]", shader_variant.short_label());
        let compiled = compile_cached_world_pass(&label, &unique, reusable, cancelled,
            |&(key, material)| WorldPassPipelineIdentity::specialized(
                shader_variant, shader_variant.legacy_fog, key, material,
                super::programs::uses_minimal_entry(material), surface_format, msaa_samples),
            |&(key, material)| modules.pipeline(
                device, layout, shader, lean_shader, surface_format, msaa_samples, shader_variant, key, material), parallel_load)?;
        log_material_specialization(&plan.material_jobs, &unique, shader_variant, started);
        if matches!(shader_variant.program_mode, super::programs::WorldProgramMode::Generated | super::programs::WorldProgramMode::Hybrid) {
            let (shapes, modules_count) = modules.module_count();
            println!("[WORLD SHADER MODULES] mode={} structural_shapes={} unique_wgsl_modules={} specialized_psos={}",
                super::programs::active_mode(shader_variant), shapes, modules_count, unique.len());
        }
        specialized_pipeline_map(&plan.material_jobs, &unique, &slots, compiled)
    } else {
        Default::default()
    }) };

    let encoded_fog_group = || -> Option<_> {
        let encoded_fog_start = Instant::now();
        let encoded_fog_pipelines = super::legacy_blend::fog_pipelines(
            device, layout, shader, surface_format, msaa_samples,
            plan.base_keys.iter().copied(), shader_variant, parallel_passes, cancelled)?;
        if !parallel_load {
            crate::pipeline_jobs::trace_readiness(format_args!(
                "phase=encoded-fog count={} wall_ms={:.3}",
                encoded_fog_pipelines.len(), encoded_fog_start.elapsed().as_secs_f64() * 1000.0,
            ));
        }
        Some(encoded_fog_pipelines)
    };
    let encoded_world_group = || -> Option<_> { Some(if let Some(no_height) = &plan.encoded_no_height_keys {
        if plan.base_keys.iter().copied().any(super::legacy_blend::additive_pipeline) {
            let encoded_format = super::legacy_blend::encoded_format(surface_format);
            let jobs: Vec<_> = plan.base_keys.iter().copied().filter(|key| key.class != DrawClass::Sky)
                .map(|key| (key, super::legacy_blend::effective_variant(shader_variant, key, no_height)))
                .collect();
            if crate::pipeline_jobs::pipeline_trace_enabled() {
                let with_pom = jobs.iter().filter(|(_, variant)| variant.pom).count();
                eprintln!("[WORLD ENCODED SPECIALIZATION] pipelines={} height_free={} pom={} with_pom={with_pom}",
                    jobs.len(), no_height.len(), shader_variant.pom);
            }
            compile_cached_world_pass("encoded-world-runtime", &jobs, reusable, cancelled,
                |&(key, effective)| WorldPassPipelineIdentity::new(
                    effective, WorldPipelinePass::EncodedWorld, key, encoded_format, msaa_samples),
                |&(key, effective)| {
                    let fragment = (effective.family() == WorldShaderFamily::Enhanced
                        && !effective.ray_traced_shadows
                        && super::legacy_blend::ordinary_fragment(key))
                        .then_some(reusable.encoded_fragment.as_ref());
                    super::legacy_blend::create_pipeline(
                        device, layout, shader, encoded_format, msaa_samples, key, effective, fragment)
                },
                parallel_load)?
                .into_iter().zip(jobs).map(|(pipeline, (key, _))| (key, pipeline)).collect()
        } else {
            BTreeMap::new()
        }
    } else {
        super::legacy_blend::pipelines(
            device, layout, shader, surface_format, msaa_samples,
            plan.base_keys.iter().copied(), shader_variant, parallel_passes, cancelled)?
    }) };

    let (pipelines, legacy_dlight_pipelines, fog_pass_pipelines, reflection_pipelines,
        reflection_fog_pass_pipelines, camera_portal_pipelines, camera_portal_fog_pass_pipelines,
        specialized_pipelines, encoded_fog_pipelines, encoded_world_pipelines) = if parallel_load {
        std::thread::scope(|scope| {
            let spawn = |name: &str| std::thread::Builder::new().name(format!("map-world-pso-{name}"));
            let base = spawn("base").spawn_scoped(scope, &base_group).expect("spawn PSO group");
            let dlight = spawn("dlight").spawn_scoped(scope, &legacy_dlight_group).expect("spawn PSO group");
            let fog = spawn("fog").spawn_scoped(scope, &fog_pass_group).expect("spawn PSO group");
            let reflection = spawn("reflection").spawn_scoped(scope, &reflection_group).expect("spawn PSO group");
            let reflection_fog = spawn("reflection-fog").spawn_scoped(scope, &reflection_fog_group).expect("spawn PSO group");
            let portal = spawn("portal").spawn_scoped(scope, &camera_portal_group).expect("spawn PSO group");
            let portal_fog = spawn("portal-fog").spawn_scoped(scope, &camera_portal_fog_group).expect("spawn PSO group");
            let specialized = spawn("specialized").spawn_scoped(scope, &specialized_group).expect("spawn PSO group");
            let encoded_fog = spawn("encoded-fog").spawn_scoped(scope, &encoded_fog_group).expect("spawn PSO group");
            let encoded_world = spawn("encoded-world").spawn_scoped(scope, &encoded_world_group).expect("spawn PSO group");
            const PANIC: &str = "map world PSO group panicked";
            (base.join().expect(PANIC), dlight.join().expect(PANIC), fog.join().expect(PANIC),
                reflection.join().expect(PANIC), reflection_fog.join().expect(PANIC),
                portal.join().expect(PANIC), portal_fog.join().expect(PANIC),
                specialized.join().expect(PANIC), encoded_fog.join().expect(PANIC),
                encoded_world.join().expect(PANIC))
        })
    } else {
        (Some(base_group()?), Some(legacy_dlight_group()?), Some(fog_pass_group()?), Some(reflection_group()?),
            Some(reflection_fog_group()?), Some(camera_portal_group()?), Some(camera_portal_fog_group()?),
            Some(specialized_group()?), Some(encoded_fog_group()?), Some(encoded_world_group()?))
    };
    if cancelled.load(Ordering::Acquire) { return None; }
    let (pipelines, legacy_dlight_pipelines, fog_pass_pipelines, reflection_pipelines,
        reflection_fog_pass_pipelines, camera_portal_pipelines, camera_portal_fog_pass_pipelines,
        specialized_pipelines, encoded_fog_pipelines, encoded_world_pipelines) = (
        pipelines?, legacy_dlight_pipelines?, fog_pass_pipelines?, reflection_pipelines?,
        reflection_fog_pass_pipelines?, camera_portal_pipelines?, camera_portal_fog_pass_pipelines?,
        specialized_pipelines?, encoded_fog_pipelines?, encoded_world_pipelines?);

    Some(WorldPipelineVariant {
        encoded_fog_pipelines,
        encoded_world_pipelines,
        encoded_no_height_keys: plan.encoded_no_height_keys.clone(),
        ocean_surface_pipeline: None,
        ocean_far_pipeline: None,
        ocean_native_mesh_pipeline: None,
        ocean_native_mesh_wireframe_pipeline: None,
        pipelines,
        legacy_dlight_pipelines,
        fog_pass_pipelines,
        reflection_pipelines,
        reflection_fog_pass_pipelines,
        camera_portal_pipelines,
        camera_portal_fog_pass_pipelines,
        specialized_pipelines,
        slot_pipelines: Vec::new(),
    })
}

pub(in crate::renderer) fn create_shader_complexity_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    samples: u32,
    keys: &[PipelineKey],
    variant: Option<WorldShaderVariantKey>,
) -> BTreeMap<PipelineKey, wgpu::RenderPipeline> {
    // This shader module and all diagnostic PSOs exist ONLY in the optional
    // worker job. Normal BSP modules never see these declarations.
    let complexity_fragment = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("BSP shader complexity (diagnostics only)"),
        source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", crate::material_flags::shader_constants(), include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_complexity.wgsl"))).into()),
    });
    let jobs = keys.to_vec();
    let pipelines = compile_pipeline_jobs("bsp-shader-complexity", jobs.clone(), |&key| {
        create_world_pipeline(device, layout, shader, surface_format, key, samples,
            false, false, variant.map(WorldShaderVariantKey::base_pass_key), false, Some(&complexity_fragment))
    });
    jobs.into_iter().zip(pipelines).collect()
}

pub(in crate::renderer) fn create_world_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    msaa_samples: u32,
    batches: &[WorldBatch],
    legacy_fog: bool,
    shader_variant: Option<WorldShaderVariantKey>,
) -> BTreeMap<PipelineKey, wgpu::RenderPipeline> {
    // OpenJK projects Legacy dlights in a separate additive pass. Keep the base
    // material variant free of the dlight loop even when the user selected
    // Legacy; the dedicated pass below compiles the original key.
    let base_shader_variant = shader_variant.map(WorldShaderVariantKey::base_pass_key);
    let mut jobs = batches
        .iter()
        .map(|batch| batch.source.pipeline)
        .filter(|key| !shader_variant.is_some_and(|v| v.material_specialization)
            || !material_specialization_eligible(key))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|key| (key, legacy_fog))
        .collect::<Vec<_>>();
    let keys = jobs.iter().map(|&(key, _)| key).collect::<Vec<_>>();
    let compiled = compile_pipeline_jobs("world", jobs, |&(key, fog)| {
        create_world_pipeline(
            device,
            layout,
            shader,
            surface_format,
            key,
            msaa_samples,
            fog,
            false,
            base_shader_variant,
            false,
            None,
        )
    });
    keys.into_iter().zip(compiled).collect()
}

/// Worker count for parallel pipeline compilation. `JKA_PIPELINE_COMPILE_THREADS`
/// overrides it (1 = serial) for A/B timing; otherwise use most logical cores while
/// leaving one for the game thread.
pub(in crate::renderer) fn pipeline_compile_workers(jobs: usize) -> usize {
    static CONFIGURED: OnceLock<usize> = OnceLock::new();
    let configured = *CONFIGURED.get_or_init(|| {
        std::env::var("JKA_PIPELINE_COMPILE_THREADS")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|&count| count > 0)
            .unwrap_or_else(|| {
                thread::available_parallelism()
                    .map_or(4, |count| count.get())
                    .saturating_sub(1)
                    .clamp(1, 16)
            })
    });
    configured.min(jobs).max(1)
}

/// Runs `create` for every job, in parallel across scoped worker threads, and returns
/// the results in job order. wgpu pipeline creation is thread-safe, so the driver
/// compiles overlap instead of stalling the render thread one after another.
/// Logs the pipeline count and wall/summed/slowest compile times.
pub(in crate::renderer) fn compile_pipeline_jobs<K, T>(
    label: &str,
    jobs: Vec<K>,
    create: impl Fn(&K) -> T + Sync,
) -> Vec<T>
where
    K: Sync + std::fmt::Debug,
    T: Send,
{
    compile_pipeline_jobs_until(label, jobs, &[], None, create).expect("uncancellable pipeline batch")
}

fn compile_pipeline_jobs_until<K, T>(
    label: &str,
    jobs: Vec<K>,
    dispatch: &[usize],
    cancelled: Option<&std::sync::atomic::AtomicBool>,
    create: impl Fn(&K) -> T + Sync,
) -> Option<Vec<T>>
where
    K: Sync + std::fmt::Debug,
    T: Send,
{
    if jobs.is_empty() {
        return Some(Vec::new());
    }
    let started = Instant::now();
    // Runtime-lazy jobs already execute inside the bounded persistent pipeline
    // pool. A general worker already holds a runtime permit, so it stays serial.
    // The world worker fans its PSOs out to the runtime limit (16 loading, 8 in
    // menus, 4 in game), taking one shared permit per native compile so the total stays
    // bounded. Loading/rebuild-time callers retain the wide parallel compiler.
    let current_thread = thread::current();
    let thread_name = current_thread.name();
    let on_runtime_pipeline_worker = thread_name
        .is_some_and(|name| name.starts_with("pipeline-compile-") || name == "pipeline-world-scoped");
    let on_world_worker = thread_name == Some("pipeline-compile-world");
    let workers = if on_world_worker {
        crate::pipeline_jobs::runtime_compile_limit().min(jobs.len()).max(1)
    } else if on_runtime_pipeline_worker {
        1
    } else {
        pipeline_compile_workers(jobs.len())
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let is_cancelled = || cancelled.is_some_and(|flag| flag.load(Ordering::Acquire));
    let run_worker = || {
        let mut done = Vec::new();
        while !is_cancelled() {
            let position = next.fetch_add(1, Ordering::Relaxed);
            let index = dispatch.get(position).copied().unwrap_or(position);
            let Some(job) = jobs.get(index) else {
                break;
            };
            let _permit = on_world_worker
                .then(crate::pipeline_jobs::RuntimeCompilePermit::acquire);
            if is_cancelled() {
                break;
            }
            let _active = (!on_runtime_pipeline_worker)
                .then(crate::pipeline_jobs::ActiveCompileGuard::begin);
            let job_started = Instant::now();
            // The single world worker compiles a whole set of native PSOs as
            // one outer job. Publish the inner index while
            // the driver is inside create_render_pipeline. This is diagnostics
            // only: it never changes the shader, ordering or pipeline key.
            let detail = format!("{job:?}");
            let concise = detail.split("class: ").nth(1)
                .and_then(|rest| rest.split(", cull:").next())
                .unwrap_or("world pipeline");
            // The cancellable world pass owns progress for its original indices.
            let stage = if cancelled.is_none() {
                crate::pipeline_jobs::WorldPipelineStageGuard::begin_if_tracked(
                    (index + 1) as u32, jobs.len() as u32,
                )
            } else {
                None
            };
            let value = if let Some(stage) = &stage {
                stage.build(|| create(job))
            } else {
                create(job)
            };
            let elapsed = job_started.elapsed();
            if let Some(stage) = stage {
                stage.finish(label, job, false);
            }
            if on_runtime_pipeline_worker && elapsed.as_secs_f32() >= 1.0 {
                eprintln!("[SLOW WORLD PIPELINE] {label} {}/{} {} {:.1} ms",
                    index + 1, jobs.len(), concise, elapsed.as_secs_f64() * 1000.0);
            }
            done.push((index, value, elapsed));
        }
        done
    };
    let mut finished = if workers <= 1 {
        run_worker()
    } else {
        thread::scope(|scope| {
            let handles = (0..workers)
                .map(|_| std::thread::Builder::new().name("pipeline-world-scoped".into()).spawn_scoped(scope, &run_worker).expect("spawn named worker"))
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().expect("pipeline compile worker panicked"))
                .collect::<Vec<_>>()
        })
    };
    if is_cancelled() {
        return None;
    }
    finished.sort_unstable_by_key(|&(index, ..)| index);
    let summed = finished
        .iter()
        .map(|(_, _, elapsed)| elapsed.as_secs_f64() * 1000.0)
        .sum::<f64>();
    let slowest = finished
        .iter()
        .map(|(_, _, elapsed)| elapsed.as_secs_f64() * 1000.0)
        .fold(0.0_f64, f64::max);
    rverbose!(
        1,
        "Renderer pipeline compile [{}]: {} pipeline(s) on {} worker(s) in {:.1} ms wall ({:.1} ms summed, {:.1} ms slowest, {:.1} ms avg)",
        label,
        finished.len(),
        workers,
        started.elapsed().as_secs_f64() * 1000.0,
        summed,
        slowest,
        summed / finished.len() as f64,
    );
    Some(finished.into_iter().map(|(_, value, _)| value).collect())
}

pub(super) fn compile_world_pipeline_jobs<K, T>(
    label: &str,
    jobs: &[K],
    cancelled: &std::sync::atomic::AtomicBool,
    create: impl Fn(&K) -> T + Sync,
) -> Option<Vec<T>>
where
    K: Sync + std::fmt::Debug,
    T: Send,
{
    let progress = crate::pipeline_jobs::ParallelWorldPipelinePass::begin(jobs.len());
    compile_pipeline_jobs_until(label, jobs.iter().enumerate().collect(), &[], Some(cancelled), |&(i, job)| {
        if let Some(progress) = &progress {
            progress.observe(i, label, job, false, || create(job))
        } else {
            create(job)
        }
    })
}

pub(in crate::renderer) fn legacy_dlight_receives(source: &DrawBatch) -> bool {
    !source.texture_is_lightmap
        && source.pipeline.class != DrawClass::Sky
        && source.pipeline.blend == BlendMode::Opaque
}

pub(in crate::renderer) fn create_legacy_dlight_pass_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    msaa_samples: u32,
    batches: &[WorldBatch],
    shader_variant: WorldShaderVariantKey,
) -> BTreeMap<PipelineKey, wgpu::RenderPipeline> {
    let originals = batches
        .iter()
        .filter(|batch| legacy_dlight_receives(&batch.source))
        .map(|batch| batch.source.pipeline)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let compiled = compile_pipeline_jobs("legacy-dlight", originals.clone(), |&original| {
        let mut dlight_key = original;
        dlight_key.depth_write = false;
        dlight_key.depth_equal = true;
        create_world_pipeline(
            device,
            layout,
            shader,
            surface_format,
            dlight_key,
            msaa_samples,
            false,
            false,
            Some(shader_variant),
            true,
            None,
        )
    });
    originals.into_iter().zip(compiled).collect()
}

/// Distinct `(pipeline, surface_writes_depth)` pairs of the legacy fog passes, in the
/// order the batches first introduce them. Sky is skipped, as the passes never fog it.
pub(in crate::renderer) fn legacy_fog_pass_jobs(
    batches: &[WorldBatch],
) -> Vec<(PipelineKey, bool)> {
    let mut seen = BTreeSet::new();
    let mut jobs = Vec::new();
    let mut start = 0usize;
    while start < batches.len() {
        let mut end = start + 1;
        while end < batches.len() && same_world_surface(&batches[start], &batches[end]) {
            end += 1;
        }
        let surface_writes_depth = batches[start..end]
            .iter()
            .any(|batch| batch.source.pipeline.depth_write);
        for batch in &batches[start..end] {
            let original = batch.source.pipeline;
            if original.class != DrawClass::Sky && seen.insert((original, surface_writes_depth)) {
                jobs.push((original, surface_writes_depth));
            }
        }
        start = end;
    }
    jobs
}

pub(in crate::renderer) fn legacy_fog_pass_pipeline_key(
    source: PipelineKey,
    depth_equal: bool,
) -> PipelineKey {
    PipelineKey {
        legacy_srgb_three_stage: false,
        additive_fusion_count: 0,
        auto_sprite: source.auto_sprite,
        auto_sprite2: source.auto_sprite2,
        deform_move: source.deform_move,
        sky_outer: source.sky_outer,
        class: source.class,
        blend: BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
        cull: source.cull,
        offset: source.offset,
        depth_write: false,
        // OpenJK chooses FP_EQUAL for shaders whose material wrote depth and
        // ordinary depth testing for genuinely translucent/no-depth shaders.
        depth_equal,
        depth_test_disabled: source.depth_test_disabled,
    }
}

pub(in crate::renderer) fn same_world_surface(a: &WorldBatch, b: &WorldBatch) -> bool {
    a.source.vertices == b.source.vertices && a.source.bsp_shader_index == b.source.bsp_shader_index
}

pub(in crate::renderer) fn create_legacy_fog_pass_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    msaa_samples: u32,
    batches: &[WorldBatch],
    shader_variant: Option<WorldShaderVariantKey>,
) -> BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline> {
    let jobs = legacy_fog_pass_jobs(batches);
    let compiled = compile_pipeline_jobs(
        "legacy-fog-pass",
        jobs.clone(),
        |&(original, writes_depth)| {
            create_world_pipeline(
                device,
                layout,
                shader,
                surface_format,
                legacy_fog_pass_pipeline_key(original, writes_depth),
                msaa_samples,
                true,
                true,
                shader_variant,
                false,
                None,
        )
        },
    );
    jobs.into_iter().zip(compiled).collect()
}

pub(in crate::renderer) fn ocean_pipeline_key() -> PipelineKey {
    PipelineKey::authored_ocean()
}

pub(in crate::renderer) fn create_reflection_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    _surface_format: wgpu::TextureFormat,
    batches: &[WorldBatch],
    legacy_fog: bool,
    shader_variant: WorldShaderVariantKey,
) -> BTreeMap<PipelineKey, wgpu::RenderPipeline> {
    let originals = batches
        .iter()
        .map(|batch| batch.source.pipeline)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let compiled = compile_pipeline_jobs("reflection", originals.clone(), |&original| {
        let mut reflected = original;
        reflected.cull = match reflected.cull {
            CullMode::None => CullMode::None,
            CullMode::Front => CullMode::Back,
            CullMode::Back => CullMode::Front,
        };
        create_reflection_world_pipeline(
            device,
            layout,
            shader,
            reflected,
            legacy_fog,
            shader_variant,
        )
    });
    originals.into_iter().zip(compiled).collect()
}

pub(in crate::renderer) fn create_reflection_fog_pass_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    _surface_format: wgpu::TextureFormat,
    batches: &[WorldBatch],
    shader_variant: WorldShaderVariantKey,
) -> BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline> {
    let jobs = legacy_fog_pass_jobs(batches);
    let compiled = compile_pipeline_jobs(
        "reflection-fog-pass",
        jobs.clone(),
        |&(original, writes_depth)| {
            let mut reflected = legacy_fog_pass_pipeline_key(original, writes_depth);
            reflected.cull = match reflected.cull {
                CullMode::None => CullMode::None,
                CullMode::Front => CullMode::Back,
                CullMode::Back => CullMode::Front,
            };
            create_world_pipeline(
                device,
                layout,
                shader,
                PLANAR_COLOR_FORMAT,
                reflected,
                1,
                true,
                true,
                Some(shader_variant),
                false,
                None,
        )
        },
    );
    jobs.into_iter().zip(compiled).collect()
}

pub(in crate::renderer) fn create_depth_prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    thermal: bool,
) -> wgpu::RenderPipeline {
    create_depth_prepass_pipeline_with_entry(device, layout, shader,
        if thermal { "fs_thermal" } else { "fs_main" })
}

pub(in crate::renderer) fn create_depth_prepass_pipeline_with_entry(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment_entry: &str,
) -> wgpu::RenderPipeline {
    create_world_mrt_prepass_pipeline(device, layout, shader, fragment_entry, false)
}

// Camera depth convention is shared; light-space shadow casters keep their
// own bias and comparison policy.
fn camera_prepass_depth_state() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: depth_format(),
        depth_write_enabled: Some(true),
        depth_compare: Some(camera_depth_compare()),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

fn create_world_mrt_prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment_entry: &str,
    alpha_test: bool,
) -> wgpu::RenderPipeline {
    let sky = fragment_entry == if alpha_test { "fs_sky_mask" } else { "fs_sky" };
    let mut buffers = vec![Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTEX_ATTRIBUTES,
    })];
    if sky { buffers.push(Some(wgpu::VertexBufferLayout {
        array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 6 }],
    })); }
    let mut targets = vec![
        Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R32Float, blend: None, write_mask: wgpu::ColorWrites::ALL }),
        Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rg16Float, blend: None, write_mask: wgpu::ColorWrites::ALL }),
        Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL }),
    ];
    if sky { targets.push(Some(wgpu::ColorTargetState {
        format: wgpu::TextureFormat::Rg16Float, blend: None, write_mask: wgpu::ColorWrites::ALL,
    })); }
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::DepthPrepass, &wgpu::RenderPipelineDescriptor {
        label: Some(if alpha_test { "JKA alpha-tested depth prepass pipeline" } else { "JKA AO depth prepass pipeline" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(match (sky, alpha_test) {
                (true, true) => "vs_sky_mask",
                (true, false) => "vs_sky",
                (false, true) => "vs_mask",
                (false, false) => "vs_main",
            }),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(camera_prepass_depth_state()),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}


/// Rain-only linear-depth pipeline: one R32F target instead of the general
/// prepass's linear-depth + motion-vector + reflection-policy MRT set.
pub(in crate::renderer) fn create_rain_depth_prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    alpha_test: bool,
) -> wgpu::RenderPipeline {
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::DepthPrepass, &wgpu::RenderPipelineDescriptor {
        label: Some(if alpha_test {
            "JKA rain lean alpha-tested depth prepass pipeline"
        } else {
            "JKA rain lean depth prepass pipeline"
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(if alpha_test { "vs_mask" } else { "vs_main" }),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(camera_prepass_depth_state()),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if alpha_test { "fs_rain_mask" } else { "fs_rain" }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

/// Depth-only world pipeline for the Hi-Z early pass. Opaque surfaces have no
/// fragment stage at all; alpha-tested ones run only the cutout test.
pub(in crate::renderer) fn create_hiz_prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    alpha_test: bool,
) -> wgpu::RenderPipeline {
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::DepthPrepass, &wgpu::RenderPipelineDescriptor {
        label: Some(if alpha_test {
            "JKA Hi-Z early alpha-tested depth pipeline"
        } else {
            "JKA Hi-Z early depth pipeline"
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(if alpha_test { "vs_mask" } else { "vs_main" }),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(camera_prepass_depth_state()),
        multisample: wgpu::MultisampleState::default(),
        fragment: alpha_test.then(|| wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_depth_mask"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

pub(in crate::renderer) fn create_depth_prepass_mask_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    thermal: bool,
) -> wgpu::RenderPipeline {
    create_depth_prepass_mask_pipeline_with_entry(device, layout, shader,
        if thermal { "fs_thermal_mask" } else { "fs_mask" })
}

pub(in crate::renderer) fn create_depth_prepass_mask_pipeline_with_entry(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment_entry: &str,
) -> wgpu::RenderPipeline {
    create_world_mrt_prepass_pipeline(device, layout, shader, fragment_entry, true)
}

pub(in crate::renderer) fn create_entity_prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex_layout: wgpu::VertexBufferLayout<'_>,
    alpha_test: bool,
    // Some(vertex entry): DLSS variant that writes object motion vectors.
    motion: Option<&'static str>,
    label: &'static str,
) -> wgpu::RenderPipeline {
    let skin = vertex_layout.array_stride == std::mem::size_of::<crate::renderer::Ghoul2GpuVertex>() as u64;
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(motion.unwrap_or("vs_prepass")),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout)],
        },
        // Same winding/culling as the entity colour pipelines.
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(camera_prepass_depth_state()),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(match (alpha_test, motion.is_some()) {
                (false, false) => "fs_prepass",
                (true, false) => "fs_prepass_mask",
                (false, true) => "fs_prepass_motion",
                (true, true) => "fs_prepass_mask_motion",
            }),
            compilation_options: Default::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::R32Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                // TAA keeps its existing entity behavior: no entity motion,
                // the pixels retain what the world prepass wrote. The DLSS
                // variants write object motion (models/motion.rs).
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rg16Float,
                    blend: None,
                    write_mask: if motion.is_some() {
                        wgpu::ColorWrites::ALL
                    } else {
                        wgpu::ColorWrites::empty()
                    },
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    use crate::renderer::models::native::{self, Variant};
    native::render(device,native::model(skin,if motion.is_some() { Variant::Motion } else { Variant::Ordinary }),&desc)
}

pub(in crate::renderer) fn create_entity_rain_prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex_layout: wgpu::VertexBufferLayout<'_>,
    alpha_test: bool,
    label: &'static str,
) -> wgpu::RenderPipeline {
    let skin = vertex_layout.array_stride == std::mem::size_of::<crate::renderer::Ghoul2GpuVertex>() as u64;
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_prepass"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout)],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(camera_prepass_depth_state()),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if alpha_test {
                "fs_rain_prepass_mask"
            } else {
                "fs_rain_prepass"
            }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    use crate::renderer::models::native::{self, Variant};
    native::render(device,native::model(skin,Variant::Ordinary),&desc)
}

/// Depth-only entity pipeline for the Entity map shadow pass. Reuses each entity
/// shader's `vs_prepass` (same skinning as the colour pass) with the light's
/// view-projection in the camera slot. Opaque casters have no fragment stage;
/// alpha-tested ones discard through `fs_shadow_mask`. Two-sided with the same
/// slope-scaled bias as the BSP cascade casters, so thin open Ghoul2 surfaces
/// (hair, cloth, robes) still cast.
pub(in crate::renderer) fn create_entity_shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex_layout: wgpu::VertexBufferLayout<'_>,
    alpha_test: bool,
    reverse_z: bool,
    unclipped_depth: bool,
    format: wgpu::TextureFormat,
    label: &'static str,
) -> wgpu::RenderPipeline {
    let skin = vertex_layout.array_stride == std::mem::size_of::<crate::renderer::Ghoul2GpuVertex>() as u64;
    let pipeline_cache = crate::pipeline_cache::get();
    let desc = wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_prepass"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout)],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: SHADOW_CASTER_CULL,
            unclipped_depth,
            ..Default::default()
        },
        // Same depth convention and bias as `create_shadow_pipeline`, so entities
        // and BSP casters agree inside one cascade layer.
        depth_stencil: Some(wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(true),
            depth_compare: Some(if reverse_z {
                wgpu::CompareFunction::GreaterEqual
            } else {
                wgpu::CompareFunction::LessEqual
            }),
            stencil: wgpu::StencilState::default(),
            bias: if reverse_z {
                wgpu::DepthBiasState::default()
            } else {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                }
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: alpha_test.then(|| wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_shadow_mask"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: pipeline_cache.as_ref(),
    };
    use crate::renderer::models::native::{self, Variant};
    native::render(device,native::model(skin,Variant::Ordinary),&desc)
}

#[cfg(test)]
mod ocean_dry_layout_reuse_tests {
    use super::*;
    fn ordinary_key() -> PipelineKey {
        let mut key = ocean_pipeline_key();
        key.class = DrawClass::Mask;
        key.blend = BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha);
        key
    }

    #[test]
    fn specialized_planner_coalesces_only_equivalent_descriptor_state() {
        let variant = WorldShaderVariantKey {
            material_specialization: true,
            program_mode: super::super::programs::WorldProgramMode::Hybrid,
            ..Default::default()
        };
        let key = ordinary_key();
        let material = MaterialFragmentKey::from_material([0, 0, 0, 0], 0.5);
        let alias = PipelineKey { class: DrawClass::Transparent, sky_outer: true,
            additive_fusion_count: 1, ..key };
        let changed = PipelineKey { depth_equal: !key.depth_equal, ..key };
        let opaque = PipelineKey { class: DrawClass::Opaque, ..key };
        let changed_alpha = MaterialFragmentKey::from_material([0, 0, 0, 0], -0.5);
        let jobs = [(key, material), (alias, material), (changed, material),
            (opaque, material), (key, changed_alpha)];
        let (unique, slots) = specialized_pipeline_plan(&jobs, variant);
        assert_eq!(slots, vec![0, 0, 1, 2, 3]);
        assert_eq!(unique.len(), 4);
        assert_eq!(unique[0].0, key, "builder retains the original representative");
        let identity = |p| WorldPassPipelineIdentity::specialized(variant, false, p,
            unique[0].1, true, wgpu::TextureFormat::Rgba8Unorm, 1);
        assert_eq!(identity(key), identity(alias));
        assert_ne!(identity(key), identity(changed));
    }

    #[test]
    fn disabled_depth_alias_does_not_erase_live_descriptor_state() {
        let key = PipelineKey { depth_test_disabled: true, depth_write: true,
            depth_equal: true, ..ordinary_key() };
        let canonical = specialized_native_key(key);
        assert!(canonical.depth_test_disabled);
        assert!(!canonical.depth_write && !canonical.depth_equal);
        assert_eq!(canonical, specialized_native_key(PipelineKey {
            depth_write: false, depth_equal: false, ..key
        }));
        for distinct in [
            PipelineKey { depth_test_disabled: false, ..key },
            PipelineKey { cull: CullMode::Front, ..key },
            PipelineKey { offset: !key.offset, ..key },
            PipelineKey { blend: BlendMode::Opaque, ..key },
            PipelineKey { auto_sprite: true, ..key },
            PipelineKey { legacy_srgb_three_stage: true, ..key },
        ] {
            assert_ne!(canonical, specialized_native_key(distinct));
        }
        let sky = PipelineKey { class: DrawClass::Sky, ..key };
        let fused = PipelineKey { additive_fusion_count: 2, ..key };
        assert_eq!(specialized_native_key(sky), sky);
        assert_eq!(specialized_native_key(fused), fused);
        assert_eq!(specialized_native_key(ocean_pipeline_key()), ocean_pipeline_key());
    }

    #[test]
    fn ocean_dry_specialized_pso_cannot_alias_lean_layout() {
        let lean = WorldShaderVariantKey::default();
        let enhanced = WorldShaderVariantKey { ocean: true, ..lean };
        let material = MaterialFragmentKey {
            program: crate::renderer::world::programs::StageProgram::SpecializedLean,
            ..Default::default()
        };
        let key = ocean_pipeline_key();
        let a = WorldPassPipelineIdentity::specialized(lean, false, key, material, false,
            wgpu::TextureFormat::Rgba8Unorm, 1);
        let b = WorldPassPipelineIdentity::specialized(enhanced, false, key, material, false,
            wgpu::TextureFormat::Rgba8Unorm, 1);
        assert_eq!(a.variant, b.variant, "dry shader programs alias before layout identity");
        assert!(!a.layout_enhanced);
        assert!(b.layout_enhanced);
        assert_ne!(a, b, "physical layout is part of the PSO reuse identity");
    }
}
