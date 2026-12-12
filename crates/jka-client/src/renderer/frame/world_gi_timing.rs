//! Private bake governor timing. Independent of r_gpuTimings, and never
//! allocates or records queries for a resident cache or a hidden/unpaced bake.
use std::sync::mpsc::{self, Receiver, TryRecvError};

const SLOT_COUNT: usize = 3;
const BYTES: u64 = 4 * 8;

#[derive(Clone, Copy)]
pub(in crate::renderer) struct Sample {
    pub stage: &'static str,
    pub allowance: u32,
    pub gi_ms: f64,
    pub render_ms: f64,
    pub calibrate: bool,
}

#[derive(Clone, Copy)]
struct Tag {
    run:u64,
    epoch: u64,
    stage: &'static str,
    allowance: u32,
    calibrate: bool,
}
struct Slot {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    tag: Tag,
    pending: Option<Receiver<Result<(), wgpu::BufferAsyncError>>>,
}

#[derive(Default)]
pub(in crate::renderer) struct WorldGiTiming {
    slots: Vec<Slot>,
    epoch: u64,
    period: f64,
}

/// Preview and the later sample tiers use the same tracing kernel. Transport,
/// final resolve and model probes have very different costs per allowance.
pub(in crate::renderer) fn compute_stage(stage: &'static str) -> Option<&'static str> {
    match stage {
        "WORLD GI: PREVIEW" | "WORLD GI: BAKING" => Some("WORLD GI: BAKING"),
        "WORLD GI: BUILDING TRANSPORT" | "WORLD GI: INJECTING LIGHT"
        | "WORLD GI: PROPAGATING" | "WORLD GI: RESOLVE" | "WORLD GI: PROBES" => Some(stage),
        _ => None,
    }
}

impl WorldGiTiming {
    pub fn invalidate(&mut self) {
        // Keep submitted buffers alive until their callbacks finish. Ignore
        // old results after a target change, pause, minimize or new bake.
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub fn begin(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder, stage: &'static str, allowance: u32) -> Option<usize> {
        if allowance == 0 || !device.features().contains(wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS) { return None; }
        if self.slots.is_empty() {
            self.period = f64::from(queue.get_timestamp_period()) / 1_000_000.0;
            if !self.period.is_finite() || self.period <= 0.0 { return None; }
            for _ in 0..SLOT_COUNT {
                let buffer = |label, usage| device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label), size: BYTES, usage, mapped_at_creation: false,
                });
                self.slots.push(Slot {
                    queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("World GI pacing timestamps"), ty: wgpu::QueryType::Timestamp, count: 4,
                    }),
                    resolve: buffer("World GI pacing resolve", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                    readback: buffer("World GI pacing readback", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
                    tag: Tag { run:0, epoch: 0, stage, allowance, calibrate: false }, pending: None,
                });
            }
        }
        let index = self.slots.iter().position(|s| s.pending.is_none())?;
        let slot = &mut self.slots[index];
        slot.tag = Tag { run:crate::renderer::light_bench::gi_run(), epoch: self.epoch, stage, allowance, calibrate: true };
        encoder.write_timestamp(&slot.queries, 0); // main frame start
        Some(index)
    }

    pub fn begin_bake(&self, index: usize, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.slots[index].queries, 1);
    }
    pub fn end_bake(&mut self, index: usize, encoder: &mut wgpu::CommandEncoder, stage: Option<&'static str>) {
        let slot = &mut self.slots[index];
        encoder.write_timestamp(&slot.queries, 2);
        // The end of a stage can consume less than the requested allowance;
        // don't learn an artificially cheap throughput from that batch.
        slot.tag.calibrate = stage == Some(slot.tag.stage);
    }
    pub fn end_frame(&self, index: usize, encoder: &mut wgpu::CommandEncoder) {
        let slot = &self.slots[index];
        encoder.write_timestamp(&slot.queries, 3);
        encoder.resolve_query_set(&slot.queries, 0..4, &slot.resolve, 0);
    }
    pub fn copy(&mut self, index: usize, device: &wgpu::Device) -> wgpu::CommandBuffer {
        let slot = &mut self.slots[index];
        // Follow the existing GPU profiler: copy from a separate command
        // buffer in the same submit to avoid stale Vulkan resolve results.
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("World GI pacing timestamp copy"),
        });
        encoder.copy_buffer_to_buffer(&slot.resolve, 0, &slot.readback, 0, BYTES);
        let (tx, rx) = mpsc::channel();
        encoder.map_buffer_on_submit(&slot.readback, wgpu::MapMode::Read, .., move |r| { let _ = tx.send(r); });
        slot.pending = Some(rx);
        encoder.finish()
    }

    pub fn collect(&mut self, device: &wgpu::Device) -> [Option<Sample>; SLOT_COUNT] {
        let mut out = [None; SLOT_COUNT];
        if !self.slots.iter().any(|slot| slot.pending.is_some()) { return out; }
        // Poll is nonblocking and only performed while a GI timing readback
        // remains outstanding. Never waits for a submitted batch to finish.
        let _ = device.poll(wgpu::PollType::Poll);
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Some(pending) = &slot.pending else { continue; };
            match pending.try_recv() {
                Ok(Ok(())) => {
                    if let Ok(bytes) = slot.readback.slice(..).get_mapped_range() {
                        let t: &[u64] = bytemuck::cast_slice(&bytes);
                        if t.len() == 4 && t[0] <= t[1]
                            && t[1] < t[2] && t[2] <= t[3] {
                            let gi_ms = (t[2] - t[1]) as f64 * self.period;
                            let total = (t[3] - t[0]) as f64 * self.period;
                            if gi_ms.is_finite() && total.is_finite() && gi_ms >= 0.05 && total <= 2000.0 {
                                crate::renderer::light_bench::gi_gpu(slot.tag.run,slot.tag.stage,slot.tag.allowance,gi_ms);
                                if slot.tag.epoch == self.epoch {out[i] = Some(Sample { stage: slot.tag.stage, allowance: slot.tag.allowance,
                                    gi_ms, render_ms: (total - gi_ms).max(0.0), calibrate: slot.tag.calibrate });}
                            }
                        }
                        drop(bytes);
                    }
                    slot.readback.unmap();
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {}
                Err(TryRecvError::Empty) => continue,
            }
            slot.pending = None;
        }
        out
    }
}
