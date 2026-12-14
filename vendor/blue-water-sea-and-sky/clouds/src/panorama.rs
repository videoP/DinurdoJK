//! Double-buffered angular cloud cache. No screen-sized cloud draw or camera-turn invalidation.
use std::time::Instant;
use crate::{gpu, shaders};
use super::CloudUniforms;

use crate::cached_sky::{CAPTURE_SECONDS as CAPTURE, blend_fraction, fade_duration, refresh_due};
const THREADS: u32 = 64;
// First/settings-triggered build trades a short bounded FPS reduction for a
// finished full-size cube. Normal animated refresh retains its old budget.
const BUILD_INITIAL_RAYS: u32 = 32_768;
const BUILD_MIN_RAYS: u32 = 4_096;
const BUILD_MAX_RAYS: u32 = 262_144;
const BUILD_FRAME_TARGET: f64 = 1.0 / 75.0;

pub(super) struct Panorama {
    size: u32,
    pub(super) frozen: wgpu::Buffer,
    job: wgpu::Buffer,
    capture: wgpu::ComputePipeline,
    capture_groups: [wgpu::BindGroup; 2],
    pub(super) field: Option<wgpu::BindGroup>,
    display: wgpu::Buffer,
    pub(super) display_layout: wgpu::BindGroupLayout,
    pub(super) display_groups: [wgpu::BindGroup; 2],
    front: usize,
    cursor: u32,
    valid: bool,
    previous_valid: bool,
    capturing: bool,
    started: Instant,
    tick: Instant,
    published: Instant,
    anchors: [[f32; 4]; 2],
    drifts: [[f32; 4]; 2],
    credit: f64,
    /// Seconds the last completed capture took. The crossfade lasts this long, so the clouds evolve
    /// for one capture interval and then hold for the next capture (two cubes only).
    fade: f64,
    restart: bool,
    rush: bool,
    build_cap: u32,
    build_batches: u32,
}
impl Panorama {
    pub(super) fn new(device: &wgpu::Device, sky: &wgpu::BindGroupLayout, field: &wgpu::BindGroupLayout, size: u32) -> Self {
        let buffer = |label, size| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let frozen = buffer("panorama frozen cloud uniforms", std::mem::size_of::<CloudUniforms>() as u64);
        let job = buffer("panorama tile", 16);
        let display = buffer("panorama display", 64);
        let cubes: [wgpu::Texture; 2] = std::array::from_fn(|_| device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Blue Water HDR panoramic clouds"), size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 6 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }));
        let storage = cubes.each_ref().map(|t| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }));
        let sampled = cubes.each_ref().map(|t| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::Cube), ..Default::default() }));
        let capture_layout = gpu::layout(device, "panorama capture", &[gpu::uniform_entry(0), gpu::storage_entry(1, wgpu::TextureFormat::Rgba16Float, wgpu::TextureViewDimension::D2Array)]);
        let module = shaders::shader_module(device, include_str!("../shaders/panorama_capture.wgsl"), "naval-clouds/shaders/panorama_capture.wgsl",
            &[("PANORAMA_CAPTURE", naga_oil::compose::ShaderDefValue::Bool(true))]);
        let capture = gpu::compute_pipeline(device, "Blue Water panorama capture", &module, "panorama_capture", &[None, Some(sky), Some(field), Some(&capture_layout)]);
        let capture_groups = std::array::from_fn(|i| gpu::bind_group(device, "panorama write", &capture_layout, &[(0, job.as_entire_binding()), (1, wgpu::BindingResource::TextureView(&storage[i]))]));
        let display_layout = gpu::layout(device, "panorama display", &[gpu::uniform_entry(0), gpu::texture_entry(1, wgpu::TextureViewDimension::Cube, true), gpu::texture_entry(2, wgpu::TextureViewDimension::Cube, true), gpu::sampler_entry(3)]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("panorama linear"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let display_groups = std::array::from_fn(|i| gpu::bind_group(device, "panorama read", &display_layout, &[(0, display.as_entire_binding()), (1, wgpu::BindingResource::TextureView(&sampled[i])), (2, wgpu::BindingResource::TextureView(&sampled[1-i])), (3, wgpu::BindingResource::Sampler(&sampler))]));
        let now = Instant::now();
        Self { size, frozen, job, capture, capture_groups, field: None, display, display_layout, display_groups, front: 0, cursor: 0, valid: false, previous_valid: false, capturing: false, started: now, tick: now, published: now, anchors: [[0.;4];2], drifts: [[0.;4];2], credit: 0., fade: CAPTURE, restart: false, rush: false, build_cap: BUILD_INITIAL_RAYS, build_batches: 0 }
    }
    pub(super) fn valid(&self) -> bool { self.valid }
    /// Abandon an in-flight capture (its frozen sky/sun inputs are stale) and request a fresh one.
    pub(super) fn cancel(&mut self) {
        self.capturing = false; self.field = None; self.restart = true; self.rush = true;
        // A settings-invalidated cube is not a preview: draw native clouds until
        // its replacement completes. Ordinary wind refresh does not call cancel.
        self.valid = false; self.previous_valid = false;
    }
    pub(super) fn restart_pending(&self) -> bool { self.restart || (self.capturing && self.rush) }
    pub(super) fn suspend(&mut self) { self.capturing = false; self.field = None; }
    pub(super) fn size(&self) -> u32 { self.size }
    pub(super) fn needs_start(&self, now: Instant) -> bool {
        !self.capturing && (!self.valid || self.restart || refresh_due(now.duration_since(self.published).as_secs_f64(), self.fade))
    }
    pub(super) fn start(&mut self, queue: &wgpu::Queue, mut u: CloudUniforms, now: Instant, height: f32) {
        // The panorama uses camera-independent sun-ray attenuation, not screen Beer cascades.
        // Screen-space shafts are not part of a world-direction cache.
        u.shafts[3] = 0.;
        let i = 1-self.front;
        self.anchors[i] = [u.camera[0], u.camera[1], u.camera[2], (u.heights[0] + height*(u.heights[1]-u.heights[0]) - u.camera[1]).abs().max(1000.)];
        self.drifts[i] = u.drift;
        queue.write_buffer(&self.frozen, 0, bytemuck::bytes_of(&u));
        self.rush = !self.valid || self.restart;
        self.restart = false; self.started = now; self.tick = now; self.cursor = 0; self.credit = 0.; self.capturing = true;
        self.build_cap = BUILD_INITIAL_RAYS; self.build_batches = 0;
        if self.rush { eprintln!("[BLUEWATER PANORAMA] full {}x{} capture started ({} rays); native clouds until complete", self.size, self.size, 6*self.size*self.size); }
    }
    pub(super) fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, sky: &wgpu::BindGroup, now: Instant, max_rays: u32) -> u32 {
        if !self.capturing { return 0; }
        let Some(field) = &self.field else { return 0; };
        let total = 6*self.size*self.size;
        let elapsed = now.duration_since(self.tick).as_secs_f64(); self.tick = now;
        let count = if self.rush {
            // Use real elapsed render time, independent of game/demo/frozen shader time.
            // Warm up for several batches before adjusting for queued GPU work.
            // Don't infer spare GPU capacity from a zero-work profiler sample.
            if self.build_batches >= 3 && self.build_batches % 3 == 0 && elapsed.is_finite() && elapsed > 0.0 {
                let ratio = if elapsed > 0.25 { 0.5 }
                    else { (BUILD_FRAME_TARGET / elapsed).clamp(0.5, 1.25) };
                self.build_cap = (((self.build_cap as f64 * ratio) as u32 / THREADS) * THREADS)
                    .clamp(BUILD_MIN_RAYS, BUILD_MAX_RAYS);
            }
            self.build_batches += 1;
            self.build_cap.min(total-self.cursor)
        } else {
            // Animated replacement remains paced; never steal the settled cache's FPS.
            let target = total as f64 / CAPTURE;
            self.credit = (self.credit + elapsed.min(0.1)*target).min(max_rays as f64);
            let count = ((self.credit as u32 / THREADS)*THREADS).min(total-self.cursor);
            self.credit -= count as f64;
            count
        };
        if count == 0 { return 0; }
        queue.write_buffer(&self.job, 0, bytemuck::cast_slice(&[self.cursor, count, self.size, 0u32]));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Blue Water panorama capture tile"), timestamp_writes: None });
        pass.set_pipeline(&self.capture); pass.set_bind_group(1, sky, &[]); pass.set_bind_group(2, field, &[]); pass.set_bind_group(3, &self.capture_groups[1-self.front], &[]);
        pass.dispatch_workgroups(count.div_ceil(THREADS), 1, 1); drop(pass);
        self.cursor += count;
        if self.cursor == total {
            if self.rush { eprintln!("[BLUEWATER PANORAMA] full capture recorded in {:.2} s, {} batches, {} rays", now.duration_since(self.started).as_secs_f64(), self.build_batches, total); }
            self.front = 1-self.front; self.published = now;
            self.fade = fade_duration(now.duration_since(self.started).as_secs_f64());
            if !self.valid { self.drifts[1-self.front] = self.drifts[self.front]; self.anchors[1-self.front] = self.anchors[self.front]; }
            self.previous_valid = self.valid; self.valid = true; self.capturing = false; self.rush = false; self.field = None;
        }
        count
    }
    pub(super) fn update_display(&self, queue: &wgpu::Queue, u: &CloudUniforms, now: Instant, sdr: bool, wind_scale: f32) {
        let mut params = [[0.0f32;4];4];
        for (j,i) in [self.front, 1-self.front].into_iter().enumerate() {
            let a = self.anchors[i]; let d = self.drifts[i];
            // World-anchored spherical shell approximation, plus actual Blue Water wind advection (tcMod-like).
            params[j] = [u.camera[0]-a[0]-wind_scale*(u.drift[0]-d[0]), u.camera[1]-a[1], u.camera[2]-a[2]-wind_scale*(u.drift[2]-d[2]), a[3].max(1.)];
        }
        let age = now.duration_since(self.published).as_secs_f64();
        // On first publication the other cube has never been rendered. Do not sample it.
        let fade = if self.valid && !self.capturing { blend_fraction(age,self.fade) } else { 1. };
        params[2] = [if self.valid {1.} else {0.}, fade, if sdr {1.} else {0.}, 0.];
        // Force no crossfade until two complete snapshots have existed (see previous_valid below).
        if !self.previous_valid { params[2][1] = 1.; }
        queue.write_buffer(&self.display, 0, bytemuck::cast_slice(&params));
    }
    pub(super) fn display_group(&self) -> &wgpu::BindGroup { &self.display_groups[self.front] }
}
