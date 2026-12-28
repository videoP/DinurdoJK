//! Self-contained steps of `Renderer::render`, moved out of its body.
//!
//! The encode functions run inside the scene and take only the fields they need.
//! The submit methods run after the SMAA resolve.
use crate::renderer::api::PerfEncodeCallCounts;
use crate::renderer::context::RenderFrame;
use crate::renderer::diagnostics::tile_cost;
use crate::renderer::targets::{BloomPyramid, DofTarget};
use crate::renderer::capture::ScreenshotReadback;
use crate::renderer::{block_on, CullDebugMode, FrameInfo, Instant, RenderError, Renderer};

/// Count one fullscreen pass: a pipeline, a bind group and a draw.
fn count_fullscreen_pass(calls: Option<&mut PerfEncodeCallCounts>) {
    if let Some(calls) = calls {
        calls.render_passes = calls.render_passes.saturating_add(1);
        calls.set_pipeline = calls.set_pipeline.saturating_add(1);
        calls.set_bind_group = calls.set_bind_group.saturating_add(1);
        calls.draw = calls.draw.saturating_add(1);
    }
}

fn color_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Horizontal half of the Gaussian DOF. `everywhere` draws the full screen;
/// otherwise only a `river` whose surface is above the eye draws.
pub(super) fn encode_dof_horizontal<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    calls: Option<&mut PerfEncodeCallCounts>,
    target: &DofTarget,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    everywhere: bool,
    river: Option<&'a crate::river_surface::RiverSurface>,
) {
    count_fullscreen_pass(calls);
    let mut pass = color_pass(encoder, "JKA Gaussian DOF horizontal", &target.view,
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
    tile_cost::scissor(&mut pass, target._texture.width(), target._texture.height());
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    if everywhere {
        pass.draw(0..3, 0..1);
    } else if let Some(water) = river {
        water.draw_if_eye_submerged(&mut pass);
    }
}

/// Bloom extraction and its two downsamples. Every level is cleared until both
/// pipelines exist: a mode change must not display stale or partial glow.
pub(super) fn encode_bloom(
    encoder: &mut wgpu::CommandEncoder,
    mut calls: Option<&mut PerfEncodeCallCounts>,
    bloom: &BloomPyramid,
    bind_groups: &[wgpu::BindGroup],
    pipelines: Option<(&wgpu::RenderPipeline, &wgpu::RenderPipeline)>,
) {
    const LABELS: [&str; 3] = [
        "JKA bloom half-resolution extract",
        "JKA bloom quarter-resolution downsample",
        "JKA bloom eighth-resolution downsample",
    ];
    for level in 0..bloom.views.len() {
        let mut pass = color_pass(encoder, LABELS[level], &bloom.views[level],
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        tile_cost::scissor(&mut pass, bloom._textures[level].width(), bloom._textures[level].height());
        let Some((extraction, downsample)) = pipelines else {
            if let Some(calls) = calls.as_deref_mut() {
                calls.render_passes = calls.render_passes.saturating_add(1);
            }
            continue;
        };
        count_fullscreen_pass(calls.as_deref_mut());
        pass.set_pipeline(if level == 0 { extraction } else { downsample });
        pass.set_bind_group(0, &bind_groups[level], &[]);
        pass.draw(0..3, 0..1);
    }
}

/// `r_planardebug` preview of the reflection texture in the top-right corner.
pub(super) fn encode_planar_debug_preview(
    encoder: &mut wgpu::CommandEncoder,
    calls: Option<&mut PerfEncodeCallCounts>,
    output: &wgpu::TextureView,
    window: [u32; 2],
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
) {
    let [frame_width, frame_height] = window.map(|size| size.max(1) as f32);
    let margin = 16.0_f32.min(frame_width * 0.02);
    let preview_width = (frame_width * 0.36)
        .clamp(160.0, 560.0)
        .min(frame_width - margin * 2.0);
    let aspect = frame_height / frame_width;
    let preview_height = (preview_width * aspect).min(frame_height * 0.42);
    let preview_x = (frame_width - preview_width - margin).max(0.0);
    let preview_y = margin.max(0.0);
    count_fullscreen_pass(calls);
    let mut pass = color_pass(encoder, "JKA planar reflection debug texture preview", output, wgpu::LoadOp::Load);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.set_viewport(preview_x, preview_y, preview_width.max(1.0), preview_height.max(1.0), 0.0, 1.0);
    pass.draw(0..3, 0..1);
}

impl Renderer {
    /// Hand the finished scene to the stream sender before any local UI is drawn.
    /// `offscreen` frames live in the early-present target, not the swapchain.
    pub(super) fn submit_deferred_stream(
        &mut self,
        frame: Option<&RenderFrame>,
        frame_view: &wgpu::TextureView,
        offscreen: bool,
        crt_everything: bool,
        studio_composite: bool,
        now: Instant,
    ) {
        if self.hdr_output.is_some() {
            self.stream_output.pause_unsupported("HDR output has no isolated SDR stream resolve");
        } else if studio_composite || self.studio_world_viewport.is_some() || self.studio_export_size.is_some() {
            // Never stream the editor compositor and accidentally include
            // its private chrome or unrelated sources.
            self.stream_output.pause_unsupported("Render Studio viewport is active");
        } else {
            // For CRT Everything, the normal CRT presentation is after
            // UI. Produce a scene-only CRT resolve for the Spout sender.
            if crt_everything {
                self.submit_crt(frame_view);
            }
            // Cloning the handle releases the field borrow before stream
            // submission prepares lazy encoded pipelines.
            let source = if offscreen {
                self.early_present_target.as_ref().map(|target| target.texture.clone())
            } else {
                frame.map(|frame| frame.texture.clone())
            };
            if let Some(source) = source {
                let mut stream = std::mem::take(&mut self.stream_output);
                stream.submit_scene(self, &source, now);
                self.stream_output = stream;
            }
        }
    }

    /// Copy the scene for a menu snapshot after its post and backdrop, but before
    /// egui or any late native UI draws over it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn submit_scene_snapshot(
        &self,
        readback: &mut ScreenshotReadback,
        frame: Option<&RenderFrame>,
        frame_view: &wgpu::TextureView,
        surface_view: &wgpu::TextureView,
        offscreen: bool,
        crt_everything: bool,
        studio_composite: bool,
    ) {
        // When CRT includes UI, render a separate scene-only CRT image for
        // this one readback; the ordinary UI+CRT composite still follows.
        if crt_everything {
            self.submit_crt(frame_view);
        }
        if studio_composite && !self.asset_preview_mode {
            let source = &self.early_present_target.as_ref()
                .expect("Studio worlds always render into their own color texture")
                .texture;
            self.submit_screenshot_copy(source, readback);
        } else if let Some(output) = &self.hdr_output {
            // Independent SDR capture from HDR, while UI is absent.
            output.submit(&self.device, &self.queue, surface_view, true);
            self.submit_screenshot_copy(&output.capture, readback);
        } else if offscreen {
            // Both options render to the early-present offscreen target,
            // not the swapchain texture (which can be absent or stale).
            let source = &self.early_present_target.as_ref()
                .expect("early/present-copy target must exist")
                .texture;
            self.submit_screenshot_copy(source, readback);
        } else if let Some(frame) = frame {
            self.submit_screenshot_copy(&frame.texture, readback);
        }
        // The dedicated pre-egui submission already performed the copy.
        // The regular after-UI screenshot stage must not copy again.
        readback.inline_copy = true;
    }

    /// Submit egui through the output path this frame uses. `over_native` keeps
    /// the native UI already in the shared HDR layer.
    pub(super) fn submit_timed_egui(
        &mut self,
        target: &wgpu::TextureView,
        deferred_hdr: bool,
        over_native: bool,
        perf_timing: bool,
        info: &mut FrameInfo,
    ) {
        let started = perf_timing.then(Instant::now);
        match (deferred_hdr, over_native) {
            (false, _) => self.submit_egui(target),
            (true, false) => self.submit_egui_deferred_hdr(target),
            (true, true) => self.submit_egui_deferred_hdr_over_native(target),
        }
        if let Some(started) = started {
            info.perf_followup_egui_ms += started.elapsed().as_secs_f64() * 1000.0;
        }
    }

    /// Early submit: the GPU already has this frame. Wait for the image now and
    /// copy the offscreen result into it.
    pub(super) fn acquire_early_frame(&mut self, perf_timing: bool, info: &mut FrameInfo) -> Result<RenderFrame, RenderError> {
        match self.acquire_render_frame(info) {
            Ok(frame) => {
                let started = perf_timing.then(Instant::now);
                self.submit_early_present_copy(&frame);
                if let Some(started) = started {
                    info.perf_early_present_copy_ms = started.elapsed().as_secs_f64() * 1000.0;
                }
                Ok(frame)
            }
            Err(error) => {
                // The frame's readback copies were already submitted.
                self.submit_frame_readbacks();
                Err(error)
            }
        }
    }

    /// Start mapping this frame's diagnostic readbacks.
    pub(super) fn submit_frame_readbacks(&mut self) {
        self.gpu_profiler.submit();
        self.frame_time_graph.submit_stats();
        if self.cull_debug_mode != CullDebugMode::Off {
            self.cull_diagnostics_readback.submit();
        }
        self.ocean_visibility.submit();
        self.sky_visibility.submit();
    }

    /// Print the validation result of the first diagnostic frame.
    pub(super) fn report_frame_validation(&mut self, scope: wgpu::ErrorScopeGuard) {
        // Validation is normally generated synchronously during command
        // recording/finish/submit. Poll once so any queued device-side
        // validation is also surfaced before the scope is popped.
        let _ = self.device.poll(wgpu::PollType::Poll);
        match block_on(scope.pop()) {
            Some(error) => {
                eprintln!("[JKA FRAME DIAG] VALIDATION ERROR: {error}");
                eprintln!("[JKA FRAME DIAG] debug: {error:?}");
            }
            None => {
                eprintln!("[JKA FRAME DIAG] first diagnostic frame produced no validation error");
            }
        }
        self.frame_diag_pending = false;
    }
}
