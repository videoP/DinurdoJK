//! Render-thread frame-cadence diagnostic.
//!
//! Sampling is per frame; native UI geometry refreshes at 30 Hz. Measured CPU
//! intervals are taken from the preceding successfully rendered frame. GPU
//! profiling is optional and *asynchronous*; resolved GPU subsystem values are
//! exposed in a separate readout/receipt-time lane, never added to CPU bars.
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::renderer::{Duration, FrameInfo, GpuPass, Instant, UiVertex, WorldGpu, WorldShaderVariantKey, ui};
use crate::renderer::diagnostics::profiling::GpuTiming;
use crate::performance::{self, overlay, HudHistory, GpuSummary, GpuPassCost};

const HISTORY: usize = 32768;
const MAX_GRAPH_BINS: usize = 2048;
const SUMMARY_REFRESH: Duration = Duration::from_millis(250);
const GPU_STALE: Duration = Duration::from_secs(1);
const STATS_SLOTS: usize = 3;
// A few expensive pipeline-statistics queries per second are enough for a
// diagnostic. Avoid measuring every frame on the high-FPS iGPU/RTX A/B path.
const STATS_REFRESH: Duration = Duration::from_millis(100);
const STATS_BYTES: u64 = 3 * 8;
/// Query 1 (ocean surface) resolves at the next legal resolve-buffer offset.
const OCEAN_STATS_OFFSET: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;
const RESOLVED_BYTES: u64 = OCEAN_STATS_OFFSET + STATS_BYTES;

/// Only the first/main BSP render pass is measured; this is NOT a count for
/// shadows, dynamic models, post, or the entire frame. These are real hardware
/// invocation/primitive counts, not shader instructions or RAM traffic.
/// Hardware counts for the `OceanSurface` interval (every ocean surface draw:
/// clipmaps, analytic tail, Blue Water original surface, near detail).
/// `fragment_invocations / ocean visibility samples_passed` is the overshade
/// ratio: overdraw, depth-rejected-late work and helper lanes per visible pixel.
#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct OceanSurfaceStats {
    pub vertex_invocations: u64,
    pub clipped_primitives: u64,
    pub fragment_invocations: u64,
}

#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct PrimaryBspStats {
    pub shader_mode: u8,
    pub vertex_invocations: u64,
    pub clipped_primitives: u64,
    pub fragment_invocations: u64,
}

struct StatsSlot {
    query: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    readback: wgpu::Buffer,
    pending: Option<Receiver<Result<(), wgpu::BufferAsyncError>>>,
    written: bool,
    resolved_this_frame: bool,
    ocean_written: bool,
    ocean_resolved: bool,
    shader_mode: u8,
}

const GRAPH_REFRESH: Duration = Duration::from_millis(33);
// All-map eligibility is descriptive and independent of frame-to-frame camera
// visibility; avoid distorting the FPS measurement by scanning every redraw.
const MAP_ELIGIBILITY_REFRESH: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Default)]
struct FrameSample {
    elapsed_ms: f32,
    // Prepare, Acquire, Encode, Submit, Present, Other/pacing.
    phases: [f32; 6],
}

impl FrameSample {
    fn new(elapsed_ms: f32, previous_info: Option<&FrameInfo>) -> Self {
        let phases = previous_info.map_or([0.0,0.0,0.0,0.0,0.0,elapsed_ms], |info|
            performance::cpu_segments(elapsed_ms as f64,
                [info.cpu_prepare_ms, info.cpu_acquire_ms, info.cpu_encode_ms,
                 info.cpu_submit_ms, info.cpu_present_ms], info.early_submit));
        Self { elapsed_ms, phases }
    }
}

pub(in crate::renderer) struct FrameTimeGraph {
    /// Render-thread `cg_drawFPS` sections currently shown (graph 4, renderer 32).
    flags: u16,
    previous_frame: Option<Instant>,
    last_upload: Option<Instant>,
    samples: VecDeque<(Instant, FrameSample)>,
    sorted_window: Vec<f32>,
    app_ticks: VecDeque<performance::AppTick>,
    app_stats: [f32; 5],
    history_active: bool,
    window_s: u8,
    last_summary: Option<Instant>,
    history: HudHistory,
    dropped_at: Option<Instant>,
    axis_shrink_since: Option<Instant>,
    buckets: Vec<Option<FrameSample>>,
    gpu_samples: VecDeque<(Instant, f32)>,
    gpu_buckets: Vec<f32>,
    gpu_generation: Option<u64>,
    gpu_received: Option<Instant>,
    frozen: bool,
    vertices: Vec<UiVertex>,
    buffer: Option<wgpu::Buffer>,
    buffer_vertices: usize,
    vertex_count: u32,
    /// `cg_drawFPS` card column, rebuilt with the transient UI (2 Hz) and
    /// drawn after every HUD layer.
    column_vertices: Vec<UiVertex>,
    column_buffer: Option<wgpu::Buffer>,
    column_buffer_vertices: usize,
    column_count: u32,
    size: (u32, u32),
    stats_slots: Vec<StatsSlot>,
    stats_current: Option<usize>,
    stats_latest: Option<PrimaryBspStats>,
    ocean_stats_latest: Option<OceanSurfaceStats>,
    stats_last_query: Option<Instant>,
    // World address, coarse batch count, active variant, computed-at, counts.
    fallback_cache: Option<(usize, usize, WorldShaderVariantKey, Instant, Option<[u32; 11]>)>,
}

impl Default for FrameTimeGraph {
    fn default() -> Self {
        Self {
            flags: 0,
            previous_frame: None,
            last_upload: None,
            samples: VecDeque::new(),
            sorted_window: Vec::new(),
            app_ticks: VecDeque::new(),
            app_stats: [0.0; 5],
            history_active: false,
            window_s: performance::DEFAULT_WINDOW_SECONDS,
            last_summary: None,
            history: HudHistory::default(),
            dropped_at: None,
            axis_shrink_since: None,
            buckets: Vec::new(),
            gpu_samples: VecDeque::new(),
            gpu_buckets: Vec::new(),
            gpu_generation: None,
            gpu_received: None,
            frozen: false,
            vertices: Vec::new(),
            buffer: None,
            buffer_vertices: 0,
            vertex_count: 0,
            column_vertices: Vec::new(),
            column_buffer: None,
            column_buffer_vertices: 0,
            column_count: 0,
            size: (0, 0),
            stats_slots: Vec::new(),
            stats_current: None,
            stats_latest: None,
            ocean_stats_latest: None,
            stats_last_query: None,
            fallback_cache: None,
        }
    }
}

impl FrameTimeGraph {
    fn enabled(&self) -> bool { self.flags != 0 }
    fn graph(&self) -> bool { self.flags & overlay::GRAPH != 0 }
    fn counters(&self) -> bool { self.flags & overlay::RENDERER != 0 }

    /// Follow `cg_drawFPS`. Cadence history is shared with the stats card, so
    /// toggling the graph or card alone never resets the live statistics.
    fn apply_flags(&mut self, flags: u16) {
        let flags = flags & overlay::RENDER_THREAD;
        if flags == self.flags { return; }
        let had_counters = self.counters();
        self.flags = flags;
        self.last_upload = None;
        self.frozen = false;
        performance::set_freeze_graph(false);
        self.vertex_count = 0;
        if had_counters && !self.counters() {
            self.stats_current = None;
            self.stats_last_query = None;
            self.stats_latest = None;
            self.ocean_stats_latest = None;
            self.fallback_cache = None;
        }
    }

    /// Nonblocking polling plus a free query slot. Never stall waiting for an
    /// earlier GPU frame, and don't overwrite buffers still mapped asynchronously.
    pub fn begin_stats_frame(&mut self, device: &wgpu::Device) {
        self.stats_current = None;
        // Only the renderer card shows these; a render_perf_capture also
        // records them (same 10 Hz cadence).
        if !self.counters() && !crate::renderer::diagnostics::perf_capture::enabled() { return; }
        if !device.features().contains(wgpu::Features::PIPELINE_STATISTICS_QUERY) { return; }
        if self.stats_slots.is_empty() {
            let flags = wgpu::PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS
                | wgpu::PipelineStatisticsTypes::CLIPPER_PRIMITIVES_OUT
                | wgpu::PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS;
            self.stats_slots = (0..STATS_SLOTS).map(|_| StatsSlot {
                query: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("FPS graph primary BSP pipeline statistics"),
                    ty: wgpu::QueryType::PipelineStatistics(flags), count: 3,
                }),
                resolved: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("BSP stats resolve"), size: RESOLVED_BYTES,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("BSP stats readback"), size: RESOLVED_BYTES,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                pending: None, written: false, resolved_this_frame: false,
                ocean_written: false, ocean_resolved: false,
                shader_mode: 0,
            }).collect();
        }
        let _ = device.poll(wgpu::PollType::Poll);
        for slot in &mut self.stats_slots {
            let Some(pending) = slot.pending.as_ref() else { continue; };
            match pending.try_recv() {
                Ok(Ok(())) => {
                    if let Ok(data) = slot.readback.slice(..).get_mapped_range() {
                        let values: &[u64] = bytemuck::cast_slice(&data);
                        if slot.resolved_this_frame && values.len() >= 3 {
                            self.stats_latest = Some(PrimaryBspStats {
                                shader_mode: slot.shader_mode,
                                vertex_invocations: values[0],
                                clipped_primitives: values[1],
                                fragment_invocations: values[2],
                            });
                        }
                        let ocean = (OCEAN_STATS_OFFSET / 8) as usize;
                        if slot.ocean_resolved && values.len() >= ocean + 3 {
                            self.ocean_stats_latest = Some(OceanSurfaceStats {
                                vertex_invocations: values[ocean],
                                clipped_primitives: values[ocean + 1],
                                fragment_invocations: values[ocean + 2],
                            });
                        }
                        drop(data);
                    }
                    slot.readback.unmap();
                    slot.pending = None;
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    slot.pending = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let now = Instant::now();
        if self.stats_last_query.is_some_and(|last| now.saturating_duration_since(last) < STATS_REFRESH) {
            return;
        }
        self.stats_current = self.stats_slots.iter().position(|slot| slot.pending.is_none());
        if let Some(current) = self.stats_current {
            self.stats_last_query = Some(now);
            self.stats_slots[current].written = false;
            self.stats_slots[current].resolved_this_frame = false;
            self.stats_slots[current].ocean_written = false;
            self.stats_slots[current].ocean_resolved = false;
        }
    }

    pub fn latest_primary_bsp_stats(&self) -> Option<PrimaryBspStats> {
        self.stats_latest
    }

    pub fn latest_ocean_surface_stats(&self) -> Option<OceanSurfaceStats> {
        self.ocean_stats_latest
    }

    /// Query index 0 brackets the primary BSP pass; index 1 the ocean surface.
    pub fn stats_query_set(&self) -> Option<wgpu::QuerySet> {
        self.stats_slots.get(self.stats_current?).map(|slot| slot.query.clone())
    }

    pub fn stats_query_ended(&mut self, shader_mode: u8) {
        if let Some(slot) = self.stats_current.and_then(|i| self.stats_slots.get_mut(i)) {
            slot.written = true;
            slot.shader_mode = shader_mode;
        }
    }

    pub fn ocean_stats_query_ended(&mut self) {
        if let Some(slot) = self.stats_current.and_then(|i| self.stats_slots.get_mut(i)) {
            slot.ocean_written = true;
        }
    }

    /// Call after the ocean surface pass ended, in the encoder that recorded it.
    pub fn resolve_ocean_stats(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(slot) = self.stats_current.and_then(|i| self.stats_slots.get_mut(i)) else { return; };
        if slot.ocean_written && !slot.ocean_resolved {
            encoder.resolve_query_set(&slot.query, 1..2, &slot.resolved, OCEAN_STATS_OFFSET);
            slot.ocean_resolved = true;
        }
    }

    /// Call after the main BSP pass ended and before a possible threaded encoder split.
    pub fn resolve_stats(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(slot) = self.stats_current.and_then(|i| self.stats_slots.get_mut(i)) else { return; };
        if slot.written && !slot.resolved_this_frame {
            encoder.resolve_query_set(&slot.query, 0..1, &slot.resolved, 0);
            slot.resolved_this_frame = true;
        }
    }

    /// Copy on a separate command buffer, matching the existing GPU timestamp
    /// profiler's Vulkan-safe resolve/readback ordering.
    pub fn stats_copy(&self, device: &wgpu::Device) -> Option<wgpu::CommandBuffer> {
        let slot = self.stats_slots.get(self.stats_current?)?;
        if !slot.resolved_this_frame && !slot.ocean_resolved { return None; }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("BSP pipeline statistics readback"),
        });
        encoder.copy_buffer_to_buffer(&slot.resolved, 0, &slot.readback, 0, RESOLVED_BYTES);
        Some(encoder.finish())
    }

    pub fn submit_stats(&mut self) {
        let Some(slot) = self.stats_current.take().and_then(|i| self.stats_slots.get_mut(i)) else { return; };
        if !slot.resolved_this_frame && !slot.ocean_resolved { return; }
        let (tx, rx) = mpsc::channel();
        slot.readback.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        slot.pending = Some(rx);
    }

    fn graph_ready(&self) -> bool {
        self.enabled() && self.vertex_count > 0 && self.buffer.is_some()
    }

    fn column_ready(&self) -> bool {
        self.column_count > 0 && self.column_buffer.is_some()
    }

    /// The column stays visible under an egui menu (status the player watches
    /// while changing settings); the graph and renderer card hide.
    pub fn draw_ready(&self, egui_active: bool) -> bool {
        self.column_ready() || (!egui_active && self.graph_ready())
    }

    /// Rebuild the card column; call with every transient UI rebuild.
    pub fn rebuild_column(
        &mut self, ui_state: &ui::UiSnapshot, device: &wgpu::Device, queue: &wgpu::Queue,
        width: u32, height: u32,
    ) {
        ui::build_perf_overlay_vertices(&mut self.column_vertices, ui_state, width, height);
        self.column_count = self.column_vertices.len() as u32;
        if self.column_vertices.is_empty() { return; }
        if self.column_vertices.len() > self.column_buffer_vertices {
            self.column_buffer_vertices = (self.column_vertices.len() + 1024).next_power_of_two();
            self.column_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA perf overlay column vertices"),
                size: (self.column_buffer_vertices * std::mem::size_of::<UiVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.column_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.column_vertices));
        }
    }

    pub fn hud_history(&self) -> HudHistory { self.history }

    fn reset_history(&mut self) {
        self.previous_frame = None;
        self.samples.clear();
        self.sorted_window.clear();
        self.gpu_samples.clear();
        self.gpu_generation = None;
        self.gpu_received = None;
        self.history = HudHistory::default();
        self.last_summary = None;
        self.dropped_at = None;
        self.axis_shrink_since = None;
    }

    fn refresh_summary(&mut self, now: Instant, gpu: Option<GpuTiming>) {
        self.sorted_window.clear();
        self.sorted_window.extend(self.samples.iter().map(|(_, s)| s.elapsed_ms));
        performance::sort_for_distribution(&mut self.sorted_window);
        let mut d = performance::distribution(&self.sorted_window,
            self.samples.back().map_or(0.0, |(_, s)| s.elapsed_ms));
        d.window_s = self.window_s;
        d.coverage_s = self.samples.front().map_or(0.0, |(at, sample)|
            (now.saturating_duration_since(*at).as_secs_f32() + sample.elapsed_ms * 0.001)
                .min(self.window_s as f32));
        d.capacity_limited = self.dropped_at.is_some_and(|at|
            now.saturating_duration_since(at) <= Duration::from_secs(self.window_s as u64));
        let target = performance::axis_target(d.p99_ms);
        if self.last_summary.is_none() || target > self.history.axis_ms {
            self.history.axis_ms = target;
            self.axis_shrink_since = None;
        } else if target < self.history.axis_ms {
            let since = *self.axis_shrink_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= Duration::from_secs(1) {
                self.history.axis_ms = target;
                self.axis_shrink_since = None;
            }
        } else { self.axis_shrink_since = None; }
        self.history.distribution = d;
        self.history.bins = [[0.0; 6]; performance::SPARK_BINS];
        let mut worst = [0.0_f32; performance::SPARK_BINS];
        let (mut phases, mut recent) = ([0.0_f64; 6], 0_u32);
        let mut slowest = 0.0_f32;
        for (at, sample) in &self.samples {
            let age = now.saturating_duration_since(*at).as_secs_f32();
            if let Some(i) = performance::bucket(age, self.window_s as f32, worst.len()) {
                if sample.elapsed_ms > worst[i] {
                    worst[i] = sample.elapsed_ms;
                    self.history.bins[i] = sample.phases;
                }
            }
            if age <= performance::LOWEST_SECONDS { slowest = slowest.max(sample.elapsed_ms); }
            if age <= 1.0 {
                recent += 1;
                for (sum, phase) in phases.iter_mut().zip(sample.phases) { *sum += f64::from(phase); }
            }
        }
        self.history.lowest_fps = (slowest > 0.0).then(|| 1000.0 / slowest);
        self.history.phase_ms = phases.map(|sum| (sum / f64::from(recent.max(1))) as f32);
        let mut result = GpuSummary::default();
        result.readback_age_ms = self.gpu_received.map(|at| now.saturating_duration_since(at).as_secs_f32()*1000.0);
        let (sum, count) = self.gpu_samples.iter().rev()
            .take_while(|(at, _)| now.saturating_duration_since(*at) <= GPU_STALE)
            .fold((0.0_f64, 0_u32), |(sum, count), (_, ms)| (sum + f64::from(*ms), count + 1));
        result.mean_ms = (count != 0).then(|| (sum / f64::from(count)) as f32);
        if let Some(timing) = gpu {
            let get = |pass: GpuPass| timing.milliseconds[pass.index()]
                .filter(|v| v.is_finite() && *v >= 0.0).map(|v| v as f32);
            result.frame_span_ms = get(GpuPass::Frame);
            // World and Post are totals. Rank what their timed main parts
            // leave over, so the list does not show the same cost twice.
            // Other spans can still nest.
            let rest = |total: f32, parts: &[GpuPass]|
                total - parts.iter().filter_map(|&part| get(part)).sum::<f32>();
            for pass in GpuPass::ALL {
                if matches!(pass, GpuPass::Frame) { continue; }
                let Some(ms) = get(pass) else { continue; };
                let (name, ms) = match pass {
                    GpuPass::World if get(GpuPass::WorldMainPass).is_some() =>
                        ("world_other", rest(ms, &[GpuPass::WorldMainPass])),
                    GpuPass::Post if get(GpuPass::PostFinal).is_some() =>
                        ("post_other", rest(ms, &[GpuPass::PostDof, GpuPass::PostBloom, GpuPass::PostFinal])),
                    _ => (pass.label(), ms),
                };
                if ms < 0.005 { continue; }
                let at = result.ranked[..result.ranked_count].iter().position(|v| ms > v.ms)
                    .unwrap_or(result.ranked_count);
                if at >= result.ranked.len() { continue; }
                let end = result.ranked_count.min(result.ranked.len()-1);
                for i in (at..end).rev() { result.ranked[i+1] = result.ranked[i]; }
                result.ranked[at] = GpuPassCost { name, ms };
                result.ranked_count = (result.ranked_count+1).min(result.ranked.len());
            }
        }
        self.history.gpu = result;
        self.last_summary = Some(now);
    }

    /// One sample per preceding successful render-loop interval. Failed or
    /// skipped draws are gaps, not fictitious completed frames. GPU samples
    /// have an independent clock (readback receipt, not execution timestamp).
    #[allow(clippy::too_many_arguments)]
    pub fn sample(
        &mut self, now: Instant, scene_at: Instant, previous_info: Option<&FrameInfo>,
        gpu_timing: Option<GpuTiming>, gpu_generation: u64, ui_state: &ui::UiSnapshot,
        device: &wgpu::Device, queue: &wgpu::Queue,
        width: u32, height: u32, world: Option<&WorldGpu>, ocean_samples_passed: u64,
    ) {
        let flags = ui_state.video.draw_fps;
        self.apply_flags(flags);
        if !overlay::history(flags) && !self.enabled() {
            if self.history_active { self.reset_history(); self.history_active = false; }
            return;
        }
        if !self.history_active {
            self.history_active = true;
            self.samples.reserve(HISTORY);
            self.sorted_window.reserve(HISTORY);
        }
        let window_s = performance::window_seconds();
        let window_changed = self.window_s != window_s;
        self.window_s = window_s;
        if let (Some(previous), Some(info)) = (self.previous_frame, previous_info) {
            let ms = now.saturating_duration_since(previous).as_secs_f32()*1000.0;
            if ms.is_finite() && ms > 0.0 {
                if self.samples.len() == HISTORY {
                    self.dropped_at = self.samples.pop_front().map(|(at, _)| at);
                }
                self.samples.push_back((now, FrameSample::new(ms, Some(info))));
            }
        }
        self.previous_frame = Some(now);
        let window = Duration::from_secs(window_s as u64);
        while self.samples.front().is_some_and(|(at, _)| now.saturating_duration_since(*at) > window) {
            self.samples.pop_front();
        }
        let gpu_availability_changed = self.gpu_generation.is_some() != gpu_timing.is_some();
        if let Some(timing) = gpu_timing {
            if self.gpu_generation != Some(gpu_generation) {
                self.gpu_generation = Some(gpu_generation);
                self.gpu_received = Some(now);
                if let Some(ms) = timing.frame_ms().filter(|v| v.is_finite() && *v > 0.0) {
                    if self.gpu_samples.len() == HISTORY { self.gpu_samples.pop_front(); }
                    self.gpu_samples.push_back((now, ms as f32));
                }
            }
        } else {
            self.gpu_generation = None;
            self.gpu_received = None;
            self.gpu_samples.clear();
        }
        while self.gpu_samples.front().is_some_and(|(at, _)| now.saturating_duration_since(*at) > window) {
            self.gpu_samples.pop_front();
        }
        let gpu_timing = gpu_timing.filter(|_| self.gpu_received.is_some_and(|at|
            now.saturating_duration_since(at) <= GPU_STALE));
        if window_changed || gpu_availability_changed || self.last_summary.is_none_or(|at| now.saturating_duration_since(at) >= SUMMARY_REFRESH) {
            self.refresh_summary(now, gpu_timing);
            if self.counters() {
                performance::drain_app_ticks(&mut self.app_ticks);
                while self.app_ticks.len() > HISTORY || self.app_ticks.front()
                    .is_some_and(|t| now.saturating_duration_since(t.0) > window)
                {
                    self.app_ticks.pop_front();
                }
                self.sorted_window.clear();
                self.sorted_window.extend(self.app_ticks.iter().map(|t| t.1));
                performance::sort_for_distribution(&mut self.sorted_window);
                let latest = self.app_ticks.back().copied().unwrap_or((now, 0.0, 0.0));
                let d = performance::distribution(&self.sorted_window, latest.1);
                self.app_stats = [latest.1, latest.2, d.p95_ms, d.p99_ms, d.worst_ms];
            }
        }
        if !self.enabled() { return; }
        let dimensions_changed = self.size != (width, height);
        if self.frozen && dimensions_changed { performance::set_freeze_graph(false); }
        let freeze = performance::freeze_graph();
        if self.frozen && freeze { return; }
        let freeze_changed = self.frozen != freeze;
        if !dimensions_changed && !freeze_changed && !window_changed
            && self.last_upload.is_some_and(|previous| now.saturating_duration_since(previous) < GRAPH_REFRESH)
        { return; }
        self.size = (width, height);
        self.last_upload = Some(now);
        if width == 0 || height == 0 || (self.samples.is_empty() && !self.counters()) {
            self.vertex_count = 0;
            return;
        }
        self.frozen = freeze;
        let count = if self.graph() { ui::frame_graph_columns(width, height).min(MAX_GRAPH_BINS) } else { 0 };
        self.buckets.clear();
        self.buckets.resize(count, None);
        self.gpu_buckets.clear();
        self.gpu_buckets.resize(count, 0.0);
        for (at, sample) in self.samples.iter().filter(|_| count > 0) {
            if let Some(i) = performance::bucket(now.saturating_duration_since(*at).as_secs_f32(), window_s as f32, count) {
                // Keep the actual worst frame AND its own CPU components. Do
                // not combine maxima from different frames into one bar.
                if self.buckets[i].is_none_or(|old| sample.elapsed_ms > old.elapsed_ms) {
                    self.buckets[i] = Some(*sample);
                }
            }
        }
        for (at, ms) in &self.gpu_samples {
            if let Some(i) = performance::bucket(now.saturating_duration_since(*at).as_secs_f32(), window_s as f32, count) {
                self.gpu_buckets[i] = self.gpu_buckets[i].max(*ms);
            }
        }
        let gpu = gpu_timing.map(|timing| {
            let get = |pass: GpuPass| timing.milliseconds[pass.index()]
                .filter(|ms| ms.is_finite() && *ms >= 0.0).map(|ms| ms as f32);
            [get(GpuPass::World), get(GpuPass::Depth), get(GpuPass::HiZ),
             get(GpuPass::Cull), get(GpuPass::Cluster), get(GpuPass::Post),
             get(GpuPass::Ui), get(GpuPass::OceanSim), get(GpuPass::OceanSurface),
             get(GpuPass::Clouds), get(GpuPass::BlueWaterClouds)]
        });
        let fallback_map = world.filter(|_| self.counters()).and_then(|world| {
            let address = world as *const WorldGpu as usize;
            let count = world.coarse_batches.len();
            let variant = world.active_pipeline_variant;
            let stale = self.fallback_cache.as_ref().is_none_or(|(old_address, old_count, old_variant, at, _)| {
                *old_address != address || *old_count != count || *old_variant != variant
                    || now.saturating_duration_since(*at) >= MAP_ELIGIBILITY_REFRESH
            });
            if stale {
                self.fallback_cache = Some((address, count, variant, now,
                    crate::renderer::world::programs::map_eligibility_counts(world)));
            }
            self.fallback_cache.as_ref()
                .and_then(|(_, _, _, _, counts)| *counts)
                .map(|counts| (crate::renderer::world::programs::active_mode(variant), counts))
        });
        let summary = ui::FrameGraphSummary {
            app: self.app_stats,
            scene_age_ms: now.saturating_duration_since(scene_at).as_secs_f32() * 1000.0,
            history: self.history,
            frozen: self.frozen,
            cpu: previous_info.map(|info| [info.cpu_prepare_ms, info.cpu_acquire_ms,
                info.cpu_encode_ms, info.cpu_submit_ms, info.cpu_present_ms]),
            shader: previous_info.map(|info| info.world_shader_programs),
            scene: previous_info.map(|info| info.scene_counts()),
            pipeline_counts: previous_info.map(|info| info.world_pipeline_counts),
            // Filled only while r_cullDebug runs.
            cull: previous_info.filter(|_| ui_state.video.cull_debug != ui::CullDebugMode::Off).map(|info| [info.cull_visible, info.cull_frustum_rejected,
                info.cull_hiz_rejected, info.cull_pvs_rejected, info.cull_area_rejected]),
            bsp: self.stats_latest.map(|v| (v.shader_mode, [v.vertex_invocations,
                v.clipped_primitives, v.fragment_invocations])),
            ocean: self.ocean_stats_latest.map(|v| ([v.vertex_invocations,
                v.clipped_primitives, v.fragment_invocations], ocean_samples_passed)),
            fallback_map,
        };
        ui::build_frame_time_graph_vertices(
            &mut self.vertices, ui_state, self.flags,
            self.buckets.iter().map(|sample| sample.map(|s| (s.elapsed_ms, s.phases))),
            self.buckets.len(), &self.gpu_buckets,
            width, height, gpu, summary,
        );
        self.vertex_count = self.vertices.len() as u32;
        if self.vertices.len() > self.buffer_vertices {
            self.buffer_vertices = (self.vertices.len() + 1024).next_power_of_two();
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA frametime graph cached vertices"),
                size: (self.buffer_vertices * std::mem::size_of::<UiVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer {
            if !self.vertices.is_empty() {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.vertices));
            }
        }
    }

    /// Call after all HUD batches so the overlay draws over every HUD element.
    pub fn draw<'a>(
        &'a self, pass: &mut wgpu::RenderPass<'a>,
        pipeline: &'a wgpu::RenderPipeline, bind_group: &'a wgpu::BindGroup, egui_active: bool,
    ) {
        if !self.draw_ready(egui_active) { return; }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        if let (true, Some(buffer)) = (!egui_active && self.graph_ready(), &self.buffer) {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.vertex_count, 0..1);
        }
        // Cards last: the right column sits above the graph strip anyway, and
        // drawing it last keeps it readable if the HUD editor moves it down.
        if let (true, Some(buffer)) = (self.column_ready(), &self.column_buffer) {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.column_count, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resets_when_toggled() {
        let mut graph = FrameTimeGraph::default();
        assert!(!graph.draw_ready(false));
        graph.apply_flags(overlay::GRAPH | overlay::CARD);
        assert!(graph.graph() && !graph.counters());
        graph.previous_frame = Some(Instant::now());
        graph.apply_flags(overlay::CARD);
        assert!(!graph.enabled());
        assert!(graph.previous_frame.is_some()); // the frame card may still own history
        graph.reset_history();
        assert!(graph.previous_frame.is_none());
        assert!(graph.samples.is_empty());
    }

    #[test]
    fn sample_parts_never_exceed_total() {
        let info = FrameInfo {
            cpu_prepare_ms: 2.0, cpu_acquire_ms: 1.0,
            cpu_encode_ms: 2.0, cpu_submit_ms: 1.0,
            cpu_present_ms: 1.0, ..FrameInfo::default()
        };
        let s = FrameSample::new(0.4, Some(&info));
        let total: f32 = s.phases.iter().sum();
        assert!((total - 0.4).abs() < 0.0001);
        let s = FrameSample::new(10.0, Some(&info));
        assert!((s.phases[5] - 3.0).abs() < 0.0001);
    }
}
