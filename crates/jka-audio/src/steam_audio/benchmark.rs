//! AUDIOBENCH v1 Steam adapter. Host-only APIs; no callback waits or file I/O.
//! The room barrier is NOT a deterministic mixer/direct-solver barrier.
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::mpsc, time::{Duration, Instant}};

pub const OFFLINE_DETERMINISTIC: bool = false;
pub const OFFLINE_REASON: &str = "Steam direct worker uses wall-clock smoothing; SDK reflection accumulation/seed and mixer effect consumption are not synchronized";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub generation: u64,
    pub epoch: u64,
    pub sample: u64,
}

/// A runtime is tied to one generation. A reset/map change requires a new
/// runtime AND new voice Gains/RoomLink/DSP state, not just a new stamp.
#[derive(Default)]
pub(crate) struct EpochGuard(Option<Stamp>);
impl EpochGuard {
    pub(crate) fn check(&self, stamp: Stamp) -> Result<(), String> {
        if let Some(last) = self.0 {
            if stamp.generation != last.generation || stamp.epoch <= last.epoch || stamp.sample < last.sample {
                return Err("Steam benchmark stale/duplicate epoch or generation changed; recreate runtime on reset".into());
            }
        }
        Ok(())
    }
    pub(crate) fn accepted(&mut self, stamp: Stamp) { self.0 = Some(stamp); }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Prepare, Measurement }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Offline, Realtime }

/// Map the existing per-voice pointer IDs to explicit scene IDs at submit.
/// Never write pointer IDs into persistent telemetry.
pub struct RoomRequest {
    pub stamp: Stamp,
    pub phase: Phase,
    pub mode: Mode,
    /// True only during explicit cold preparation; warm preparation must not bake.
    pub allow_echo_bake: bool,
    pub source_ids: BTreeMap<u64, String>,
    /// SHA256 of the exact EAL bytes, checked by the host against raw_data().
    pub eal_sha256: Option<String>,
}

pub(crate) struct Job {
    pub request: RoomRequest,
    pub queued: Instant,
    pub reply: mpsc::SyncSender<Result<RoomResult, String>>,
}

/// One result per accepted frame, no global unbounded result queue. A frame
/// coalesced away by realtime scheduling disconnects its ticket explicitly.
pub struct Ticket {
    stamp: Stamp,
    receiver: mpsc::Receiver<Result<RoomResult, String>>,
}
impl Ticket {
    pub(crate) fn pair(request: RoomRequest) -> (Self, Job) {
        let (reply, receiver) = mpsc::sync_channel(1);
        let stamp = request.stamp;
        (Self { stamp, receiver }, Job { request, queued: Instant::now(), reply })
    }
    fn validate(&self, result: Result<RoomResult, String>) -> Result<RoomResult, String> {
        let result = result?;
        if result.stamp != self.stamp { return Err("Steam benchmark mismatched result epoch".into()); }
        Ok(result)
    }
    /// Only offline host/preparation thread may call this. Never retry a timed
    /// out frame: abort/reset so late writes cannot enter the next measurement.
    pub fn wait(self, timeout: Duration) -> Result<RoomResult, String> {
        if timeout.is_zero() { return Err("Steam benchmark zero timeout".into()); }
        let result = self.receiver.recv_timeout(timeout).map_err(|e| format!("Steam room barrier: {e}"))?;
        self.validate(result)
    }
    /// Realtime host polls; None is pending; disconnected is a dropped frame
    /// or stopped worker (not a successful result).
    pub fn poll(&self) -> Result<Option<RoomResult>, String> {
        match self.receiver.try_recv() {
            Ok(result) => self.validate(result).map(Some),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(e) => Err(format!("Steam room result unavailable: {e}")),
        }
    }
}

#[derive(Debug)]
pub struct RoomResult {
    pub stamp: Stamp,
    pub rows: Vec<Value>,
    pub completed: Instant,
    pub measurement_ready: bool,
}
impl RoomResult {
    /// Must be called for the generation being captured. Age on sample clock
    /// (not wall time) plus separate time since completion for realtime.
    pub fn performance(&self, now: Stamp, deadline_samples: u64) -> Result<Value, String> {
        if now.generation != self.stamp.generation || now.epoch < self.stamp.epoch || now.sample < self.stamp.sample {
            return Err("Steam benchmark result is from another generation or future sample".into());
        }
        let age = now.sample - self.stamp.sample;
        Ok(row(now, "performance", None, json!({
            "result_age_ms": age as f64 / 48.0,
            "extensions": {"steam": {"result_epoch": self.stamp.epoch, "result_sample": self.stamp.sample,
                "deadline_samples": deadline_samples, "deadline_missed": age > deadline_samples,
                "since_completion_wall_us": micros(self.completed.elapsed())}}
        })))
    }
}

pub fn row(stamp: Stamp, kind: &str, source_id: Option<&str>, data: Value) -> Value {
    let mut row = json!({"schema_version":1, "engine":"steam", "sample":stamp.sample,
        "generation":stamp.generation, "epoch":stamp.epoch, "kind":kind, "data":data});
    if let Some(id) = source_id { row["source_id"] = json!(id); }
    row
}
pub(crate) fn micros(duration: Duration) -> u64 { duration.as_micros().min(u64::MAX as u128) as u64 }

/// Direct worker lives in shared audio.rs (worker 01). Call at the actual
/// successful publication site, not by rerunning the solver. `eal_limit` is
/// the actual Option returned from obstruction(), not a cvar. Inputs are
/// visibility fractions (1 = clear), linear transmission coefficients.
/// Host must tag the direct frame independently and map its source ID.
pub fn direct_row(stamp: Stamp, source_id: &str, raw_open: f32, raw_bands: [f32; 3],
    smoothed_open: f32, smoothed_bands: [f32; 3], eal_limit: Option<[f32; 3]>,
    published_open: f32, published_bands: [f32; 3], eal_sha256: Option<&str>,
    occlusion_samples_configured: u32, transmission_rays_configured: u32) -> Value {
    row(stamp, "acoustics", Some(source_id), json!({
        "occlusion":published_open, "transmission_bands":published_bands,
        "eal_used":eal_limit.is_some(),
        "extensions":{"steam":{"stage":"direct_solver_publication", "occlusion_semantics":"unoccluded_fraction",
            "raw_occlusion":raw_open,"raw_transmission_bands":raw_bands,
            "smoothed_occlusion":smoothed_open,"smoothed_transmission_bands":smoothed_bands,
            "eal_obstruction_limit":eal_limit,"eal_sha256":eal_sha256,
            "occlusion_samples_configured":occlusion_samples_configured,
            "transmission_rays_configured":transmission_rays_configured,
            "ray_count_measured":null}}
    }))
}

pub(crate) fn valid_sha256(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stamp(generation: u64, epoch: u64, sample: u64) -> Stamp { Stamp { generation, epoch, sample } }
    fn request(s: Stamp) -> RoomRequest { RoomRequest { stamp:s, phase:Phase::Measurement, mode:Mode::Offline, allow_echo_bake:false, source_ids:BTreeMap::new(), eal_sha256:None } }
    fn result(s: Stamp) -> RoomResult { RoomResult { stamp:s, rows:vec![], completed:Instant::now(), measurement_ready:true } }
    #[test]
    fn reset_duplicate_and_rewind_rejected() {
        let mut guard = EpochGuard::default();
        let s = stamp(1, 1, 480);
        assert!(guard.check(s).is_ok()); guard.accepted(s);
        for bad in [s, stamp(2, 2, 480), stamp(1, 2, 0)] { assert!(guard.check(bad).is_err()); }
        assert!(guard.check(stamp(1, 2, 480)).is_ok());
        assert!(EpochGuard::default().check(stamp(2, 1, 0)).is_ok());
    }
    #[test]
    fn ticket_never_accepts_other_generation_or_epoch() {
        let s = stamp(1, 2, 480);
        let (ticket, job) = Ticket::pair(request(s));
        job.reply.try_send(Ok(result(stamp(2, 2, 480)))).unwrap();
        assert!(ticket.wait(Duration::from_millis(10)).is_err());
        let (ticket, job) = Ticket::pair(request(s));
        job.reply.try_send(Ok(result(s))).unwrap();
        let r = ticket.wait(Duration::from_millis(10)).unwrap();
        assert!(r.performance(stamp(2, 3, 960), 480).is_err());
        assert_eq!(r.performance(stamp(1, 3, 1440), 480).unwrap()["data"]["result_age_ms"], json!(20.0));
    }
    #[test]
    fn coalesced_and_late_jobs_fail_closed() {
        let (ticket, job) = Ticket::pair(request(stamp(1, 1, 0)));
        assert!(ticket.poll().unwrap().is_none()); drop(job);
        assert!(ticket.poll().is_err());
        let (ticket, job) = Ticket::pair(request(stamp(1, 1, 0)));
        assert!(ticket.wait(Duration::from_millis(1)).is_err());
        assert!(job.reply.try_send(Ok(result(stamp(1, 1, 0)))).is_err());
    }
    #[test]
    fn eal_direct_presence_is_not_selection() {
        let make = |limit| direct_row(stamp(1, 1, 0), "tone01", 0.8, [0.5;3], 0.8, [0.5;3], limit, 0.8, [0.5;3], None, 16, 4);
        assert_eq!(make(None)["data"]["eal_used"], json!(false));
        assert_eq!(make(Some([0.3;3]))["data"]["eal_used"], json!(true));
    }
}
