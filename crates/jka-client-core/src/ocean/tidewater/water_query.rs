//! Tidewater `src/ocean/WaterQuery.js:4,25–45,123–150,153–224`,
//! `src/engine/gpu/Readback.js:12–71`, `src/App.js:638–649`,
//! `src/post/Underwater.js:36` (LENS_REACH).
//! CPU-only state. GPU slot 0 results feed the lens in the SAME frame; do not
//! replace that storage-buffer path with these delayed CPU results.
use std::collections::HashMap;

pub const MAX_QUERIES: usize = 64;
pub const QUERY_BYTES: usize = MAX_QUERIES * 16;
/// DinurdoJK: the water's sky irradiance and horizon colour after the query results
/// (WaterSkyLight.slang), never read back.
pub const SKY_LIGHT_BYTES: usize = 2 * 16;
pub const READBACK_RING: usize = 3;
pub const LENS_REACH: f64 = 0.35;
// Three physical centreline samples per blade; slot zero remains the camera.
pub const SABER_PROBES: usize = 3;
// allocate() has no free operation, so this range is claimed permanently.
// Only the nearest wave-band blades are probed; keep the rest of the pool
// (local_fishing, ...) free.
pub const MAX_SABER_BLADES: usize = 8;
const SABER_MAX_AGE: f64 = 0.15;
const SABER_MAX_MOVE_SQ: f32 = 0.35 * 0.35; // metres squared
pub const DISPATCH_GROUPS: [u32; 3] = [1, 1, 1];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotRange { pub start: usize, pub n: usize }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QueryResult { pub height: f32, pub nx: f32, pub nz: f32, pub floor: f32 }

/// Identifies the staging slot and GPU frame of a recorded copy. Generation is
/// Rust-side callback routing only; the JS closure captures the staging slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadbackTicket { pub slot: usize, pub frame: u64, generation: u64 }
#[derive(Clone, Copy, Debug, Default)]
struct StagingSlot { busy: bool, frame: u64, generation: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadbackOutcome { Accepted, StaleFrame, InvalidTicket, InvalidLength }

pub struct WaterQuery {
    /// Inputs are (x,z,0,0); all 64 slots are uploaded and dispatched.
    pub inputs: [[f32; 4]; MAX_QUERIES],
    pub count: usize,
    pub cpu: [[f32; 4]; MAX_QUERIES],
    pub cpu_valid: bool,
    pub version: u64,
    pub result_time: f64,
    pub result_inputs: [[f32; 4]; MAX_QUERIES],
    pub latency: f64,
    /// Upstream initializes but never writes this field.
    pub frame_latency: u32,
    pub slots: HashMap<String, SlotRange>,
    pub readback_frame: Option<u64>,
    pending: bool,
    issued: f64,
    issue_inputs: [[f32; 4]; MAX_QUERIES],
    ring: [StagingSlot; READBACK_RING],
    generation: u64,
}
impl Default for WaterQuery {
    fn default() -> Self { Self::new() }
}
impl WaterQuery {
    pub fn new() -> Self {
        Self { inputs: [[0.0;4];MAX_QUERIES], count: 1, cpu: [[0.0;4];MAX_QUERIES],
            cpu_valid: false, version: 0, result_time: 0.0,
            result_inputs: [[0.0;4];MAX_QUERIES], latency: 0.05, frame_latency: 0,
            slots: HashMap::new(), readback_frame: None, pending: false, issued: 0.0,
            issue_inputs: [[0.0;4];MAX_QUERIES], ring: [StagingSlot::default();READBACK_RING],
            generation: 0 }
    }
    pub fn set_camera(&mut self, x: f64, z: f64) { self.set_point(0, x, z); }
    /// Same name returns its existing start, even if n differs. No free operation.
    pub fn allocate(&mut self, name: &str, n: usize) -> Result<usize, &'static str> {
        if let Some(range) = self.slots.get(name) { return Ok(range.start); }
        let start = self.count;
        if n > MAX_QUERIES - start { return Err("WaterQuery: out of slots"); }
        self.slots.insert(name.to_owned(), SlotRange { start, n });
        self.count += n;
        Ok(start)
    }
    /// Float32Array ignores out-of-range writes. No check against allocated count.
    pub fn set_point(&mut self, i: usize, x: f64, z: f64) {
        if let Some(p) = self.inputs.get_mut(i) { p[0] = x as f32; p[1] = z as f32; }
    }
    /// Reset just the reserved saber range; keep the camera and other consumers intact.
    pub fn begin_saber_queries(&mut self) -> Option<usize> {
        let start = self.allocate("saber_fx", MAX_SABER_BLADES * SABER_PROBES).ok()?;
        self.inputs[start..start + MAX_SABER_BLADES * SABER_PROBES].fill([0.0; 4]);
        Some(start)
    }
    pub fn set_saber_points(&mut self, start: usize, points: [[f32; 2]; SABER_PROBES]) {
        for (i, p) in points.into_iter().enumerate() {
            // z is a host-only active marker; the GPU reads only xy.
            self.inputs[start + i] = [p[0], p[1], 1.0, 0.0];
        }
    }
    /// Match the entire previously issued triplet by position, not slot number:
    /// visible blades can be reordered, added or removed while a copy is pending.
    pub fn saber_heights(&self, now: f64, points: [[f32; 2]; SABER_PROBES]) -> Option<[f32; SABER_PROBES]> {
        if !self.cpu_valid || !(0.0..=SABER_MAX_AGE).contains(&(now - self.result_time)) {
            return None;
        }
        let range = self.slots.get("saber_fx")?;
        (range.start..range.start + range.n).step_by(SABER_PROBES)
            .filter_map(|start| {
                let mut score = 0.0;
                let mut heights = [0.0; SABER_PROBES];
                for (i, p) in points.iter().enumerate() {
                    let old = self.result_inputs[start + i];
                    let d = (old[0] - p[0]).powi(2) + (old[1] - p[1]).powi(2);
                    let h = self.cpu[start + i][0];
                    if old[2] != 1.0 || !h.is_finite() || !(d <= SABER_MAX_MOVE_SQ) { return None; }
                    score += d;
                    heights[i] = h;
                }
                Some((score, heights))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, heights)| heights)
    }
    /// The last CPU readback, including initial zeroes before cpu_valid.
    /// None represents JS undefined components for out-of-range indexing.
    pub fn get(&self, i: usize) -> Option<QueryResult> {
        self.cpu.get(i).map(|v| QueryResult { height: v[0], nx: v[1], nz: v[2], floor: v[3] })
    }
    /// Upstream inputBuffer.write(inputs). Upload the entire 1024-byte buffer.
    pub fn input_bytes(&self) -> [u8; QUERY_BYTES] {
        let mut bytes = [0; QUERY_BYTES];
        for (i, v) in self.inputs.iter().enumerate() {
            for (j, x) in v.iter().enumerate() {
                let off = i * 16 + j * 4;
                bytes[off..off+4].copy_from_slice(&x.to_le_bytes());
            }
        }
        bytes
    }
    pub fn pending(&self) -> bool { self.pending }
    /// After recording the full one-workgroup GPU query dispatch, request a
    /// copy of its entire results buffer to the returned staging index. Caller
    /// records the copy and maps after submit; do NOT call before dispatch.
    /// now is G.time (unscaled sim seconds), frame is GPU.frame.
    pub fn request_readback(&mut self, now: f64, frame: u64) -> Option<ReadbackTicket> {
        if self.pending { return None; }
        self.issue_inputs = self.inputs;
        let slot = self.ring.iter().position(|s| !s.busy)?;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.ring[slot] = StagingSlot { busy: true, frame, generation };
        self.pending = true;
        self.issued = now;
        Some(ReadbackTicket { slot, frame, generation })
    }
    fn valid_ticket(&self, ticket: ReadbackTicket) -> bool {
        self.ring.get(ticket.slot).map_or(false, |s| s.busy && s.frame == ticket.frame && s.generation == ticket.generation)
    }
    /// Readback.mapAsync success callback. Call after copying the mapped bytes
    /// and unmapping the real buffer; now is the current G.time, not FFT time.
    pub fn complete_readback(&mut self, ticket: ReadbackTicket, bytes: &[u8], now: f64) -> ReadbackOutcome {
        if !self.valid_ticket(ticket) { return ReadbackOutcome::InvalidTicket; }
        if bytes.len() != QUERY_BYTES { return ReadbackOutcome::InvalidLength; }
        self.ring[ticket.slot].busy = false;
        // Readback.js discards older frames (equal frame is accepted).
        if self.readback_frame.map_or(false, |f| ticket.frame < f) { return ReadbackOutcome::StaleFrame; }
        self.readback_frame = Some(ticket.frame);
        for (i, v) in self.cpu.iter_mut().enumerate() {
            for (j, x) in v.iter_mut().enumerate() {
                let off = i * 16 + j * 4;
                *x = f32::from_le_bytes([bytes[off], bytes[off+1], bytes[off+2], bytes[off+3]]);
            }
        }
        self.cpu_valid = true;
        self.pending = false;
        self.latency += ((now - self.issued).min(0.25) - self.latency) * 0.2;
        self.result_time = self.issued;
        self.result_inputs = self.issue_inputs;
        self.version += 1;
        ReadbackOutcome::Accepted
    }
    /// Readback.js mapAsync rejection: frees the staging slot without invoking
    /// onData. Upstream WaterQuery._pending remains true (no automatic retry).
    /// Intentionally preserved; integrator may choose a separate recovery policy.
    pub fn fail_readback(&mut self, ticket: ReadbackTicket) -> bool {
        if !self.valid_ticket(ticket) { return false; }
        self.ring[ticket.slot].busy = false;
        true
    }
    /// DinurdoJK recovery after `fail_readback`: allow the next request. Not in
    /// upstream (a rejected map there stops the camera readback for good).
    pub fn reset_pending(&mut self) { self.pending = false; }
    /// App.js CPU camera fallback, deliberately not the GPU lens classification.
    /// None: no readback yet, retain the current frame values unchanged.
    /// Returns (cameraWaterHeight, cameraUnderwater); previous_height is the
    /// cached cameraWaterHeight (None before a finite/fallback height was stored).
    pub fn cpu_camera_state(&self, camera_y: f64, previous_height: Option<f64>) -> Option<(f64, bool)> {
        if !self.cpu_valid { return None; }
        let h0 = self.cpu[0][0];
        let h = if h0.is_finite() { h0 as f64 } else { previous_height.unwrap_or(0.0) };
        Some((h, camera_y < h - LENS_REACH))
    }
}

#[cfg(test)]
mod saber_tests {
    use super::*;
    #[test]
    fn saber_triplets_follow_positions_not_slot_order_and_expire() {
        let mut q = WaterQuery::new();
        let start = q.begin_saber_queries().unwrap();
        assert_eq!(start, 1);
        q.set_camera(9.0, 8.0);
        let a = [[1.0, 2.0], [1.5, 2.0], [2.0, 2.0]];
        let b = [[10.0, 2.0], [10.5, 2.0], [11.0, 2.0]];
        q.set_saber_points(start, a);
        q.set_saber_points(start + 3, b);
        let ticket = q.request_readback(1.0, 1).unwrap();
        let mut bytes = [0u8; QUERY_BYTES];
        for (i, h) in [1.0f32, 2.0, 3.0].into_iter().enumerate() {
            let offset = (start + i) * 16;
            bytes[offset..offset + 4].copy_from_slice(&h.to_le_bytes());
        }
        assert_eq!(q.complete_readback(ticket, &bytes, 1.02), ReadbackOutcome::Accepted);
        q.begin_saber_queries();
        q.set_saber_points(start, b);
        q.set_saber_points(start + 3, a);
        assert_eq!(q.saber_heights(1.03, a), Some([1.0, 2.0, 3.0]));
        assert_eq!(q.saber_heights(1.03, [[0.0; 2]; 3]), None);
        assert_eq!(q.saber_heights(1.2, a), None);
        assert_eq!(q.inputs[0][..2], [9.0, 8.0]);
    }
}
