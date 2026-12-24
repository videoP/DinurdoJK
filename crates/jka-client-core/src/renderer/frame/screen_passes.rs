//! Fullscreen passes over the finished scene: temporal SSAO and SSR, and the
//! final post resolve.
use super::plan::FramePlan;
use crate::renderer::diagnostics::tile_cost;
use crate::renderer::*;

impl Renderer {
    /// Returns the history index the next readers use.
    pub(super) fn encode_temporal_ssao(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        capture_api_calls: bool,
    ) -> usize {
        let (Some(history), Some(bind_groups)) = (&self.targets.ssao_history, &self.ssao_temporal_bind_groups) else {
            return self.ssao_history_read_index;
        };
        let history_write_index = 1 - self.ssao_history_read_index;
        if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("JKA temporal SSAO"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &history.views[history_write_index],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        tile_cost::scissor(&mut pass, history._textures[history_write_index].width(), history._textures[history_write_index].height());
        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
        pass.set_pipeline(&self.ssao_temporal_pipeline);
        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
        pass.set_bind_group(0, &bind_groups[self.ssao_history_read_index], &[]);
        if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
        pass.draw(0..3, 0..1);
        drop(pass);
        history_write_index
    }

    /// Returns the history index the next readers use.
    pub(super) fn encode_temporal_ssr(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        capture_api_calls: bool,
    ) -> usize {
        let (Some(history), Some(bind_groups)) = (&self.targets.ssr_history, &self.ssr_temporal_bind_groups) else {
            return self.ssr_history_read_index;
        };
        let history_write_index = 1 - self.ssr_history_read_index;
        let color_attachments = [
            Some(wgpu::RenderPassColorAttachment {
                view: &history.radiance_views[history_write_index],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            }),
            Some(wgpu::RenderPassColorAttachment {
                view: &history.depth_views[history_write_index],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            }),
        ];
        if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("JKA half-resolution temporal SSR"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        tile_cost::scissor(&mut pass, history._radiance_textures[history_write_index].width(), history._radiance_textures[history_write_index].height());
        if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
        pass.set_pipeline(&self.ssr_temporal_pipeline);
        if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
        pass.set_bind_group(0, &bind_groups[self.ssr_history_read_index], &[]);
        if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
        pass.draw(0..3, 0..1);
        drop(pass);
        history_write_index
    }

    /// Tone map and grade into `post_output`, through TAA when it is on. Returns
    /// true when that wrote the other temporal history.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_final_post(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        info: &mut FrameInfo,
        plan: &FramePlan,
        rt_taa_active: bool,
        post_feature_mask: Option<u32>,
        post_output: &wgpu::TextureView,
        capture_api_calls: bool,
    ) -> bool {
        let regional = rt_taa_active.then_some(self.rt_taa_resources.as_ref()).flatten()
            .filter(|r| r.input.is_some() && r.pipeline.is_some());
        let temporal_pipeline = if self.taa_enabled {
            if self.thermal_vision == 6 { self.nir_taa_pipeline.as_ref().or(self.taa_post_pipeline.as_ref()) }
            else if self.thermal_vision != 0 { self.thermal_taa_pipeline.as_ref().or(self.taa_post_pipeline.as_ref()) }
            else { self.taa_post_pipeline.as_ref() }
        }
            else { regional.and_then(|r| r.pipeline.as_ref()) };
        if let Some(taa_post_pipeline) = temporal_pipeline {
            // Persist the *resolved* temporal color, not the raw jittered
            // scene. Ping-pong history avoids sampling and writing the same
            // texture while keeping TAA inside the existing fullscreen pass.
            let history_write_index = 1 - self.history_read_index;
            let color_attachments = [
                Some(wgpu::RenderPassColorAttachment {
                    view: post_output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.history_views[history_write_index],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ];
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA TAA/post-process resolve"),
                color_attachments: &color_attachments,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
            pass.set_pipeline(taa_post_pipeline);
            if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
            pass.set_bind_group(
                0,
                &self.post_bind_groups[self.history_read_index][self.ssao_history_read_index]
                    [self.ssr_history_read_index][self.cloud_history_read_index],
                &[],
            );
            if let Some(resources) = regional {
                pass.set_bind_group(1, resources.input.as_ref().unwrap(), &[]);
            }
            if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
            pass.draw(0..3, 0..1);
            drop(pass);
            return true;
        } else {
            let color_attachments = [Some(wgpu::RenderPassColorAttachment {
                view: post_output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })];
            if capture_api_calls { info.perf_encode_calls.render_passes = info.perf_encode_calls.render_passes.saturating_add(1); }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA brightness/gamma post-process"),
                color_attachments: &color_attachments,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            tile_cost::scissor(&mut pass, self.targets._scene_texture.width(), self.targets._scene_texture.height());
            if self.thermal_vision == 6 && self.nir_post_pipeline.is_some() {
                pass.set_pipeline(self.nir_post_pipeline.as_ref().unwrap());
                pass.set_bind_group(0,
                    &self.post_bind_groups[self.history_read_index]
                        [self.ssao_history_read_index][self.ssr_history_read_index]
                        [self.cloud_history_read_index], &[]);
            } else if (1..=5).contains(&self.thermal_vision) && self.thermal_post_pipeline.is_some() {
                pass.set_pipeline(self.thermal_post_pipeline.as_ref().unwrap());
                pass.set_bind_group(0,
                    &self.post_bind_groups[self.history_read_index]
                        [self.ssao_history_read_index][self.ssr_history_read_index]
                        [self.cloud_history_read_index], &[]);
            } else if plan.rain_only_post {
                if let Some(pipeline) = self.rain_post_pipeline.as_ref() {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        0,
                        &self.post_bind_groups[self.history_read_index]
                            [self.ssao_history_read_index][self.ssr_history_read_index]
                            [self.cloud_history_read_index],
                        &[],
                    );
                } else if let Some(pipeline) = self.post_pipeline.as_ref() {
                    // Keep visuals intact while the A/B PSO compiles.
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(
                        0,
                        &self.post_bind_groups[self.history_read_index]
                            [self.ssao_history_read_index][self.ssr_history_read_index]
                            [self.cloud_history_read_index],
                        &[],
                    );
                } else {
                    if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                    pass.set_pipeline(&self.gamma_post_pipeline);
                    if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                    pass.set_bind_group(0, &self.gamma_post_bind_group, &[]);
                }
            } else if plan.gamma_only_post || self.post_pipeline.is_none() {
                // Full post may still be compiling on a worker. Never block a
                // gameplay frame for it; the basic copy/gamma path is a safe
                // temporary presentation fallback.
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                pass.set_pipeline(&self.gamma_post_pipeline);
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(0, &self.gamma_post_bind_group, &[]);
            } else {
                if capture_api_calls { info.perf_encode_calls.set_pipeline = info.perf_encode_calls.set_pipeline.saturating_add(1); }
                // Same image: the specialized PSO only lacks branches this
                // frame's uniform turns off. General PSO while it compiles.
                pass.set_pipeline(post_feature_mask
                    .and_then(|mask| self.post_specialized.get(&(self.config.format, mask)))
                    .unwrap_or_else(|| self.post_pipeline.as_ref().expect("checked above")));
                if capture_api_calls { info.perf_encode_calls.set_bind_group = info.perf_encode_calls.set_bind_group.saturating_add(1); }
                pass.set_bind_group(
                    0,
                    &self.post_bind_groups[self.history_read_index]
                        [self.ssao_history_read_index][self.ssr_history_read_index]
                        [self.cloud_history_read_index],
                    &[],
                );
            }
            if capture_api_calls { info.perf_encode_calls.draw = info.perf_encode_calls.draw.saturating_add(1); }
            pass.draw(0..3, 0..1);
        }
        false
    }
}
