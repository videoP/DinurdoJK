//! Optional Windows in-process PresentMon, for the `cg_drawFPS` present mode (64)
//! and input latency (1024) sections. Controlled at the existing 2 Hz render stats cadence; no ETW session,
//! threads, or allocations while both bits are clear. PresentMon's PresentData
//! is statically linked through jka-presentmon.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Off,
    Starting,
    Waiting,
    Live,
    Stale,
    Unsupported,
    Error(u32),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub status: Status,
    pub mode: u32,
    pub runtime: u32,
    pub result: u32,
    pub age_ms: f64,
    pub gpu_busy_ms: Option<f64>,
    pub present_event_to_display_ms: Option<f64>,
    /// Mean present start to first scanout of the presents displayed in the
    /// last half second. Discarded presents never reach the screen.
    pub display_ms: Option<f64>,
    /// DXGI/D3D9 SyncInterval of the latest present (0 = immediate); None
    /// when the runtime does not report it (Vulkan shows as OTHER).
    pub sync_interval: Option<i32>,
    /// The latest present can tear (immediate / allow-tearing path).
    pub tearing: bool,
    pub present_flags: u32,
    pub presented: u64,
    pub discarded: u64,
    pub invalid: u64,
    pub lost: u64,
    pub failed: u64,
    pub swapchain: u64,
    pub hwnd: u64,
    pub present_qpc: u64,
    pub displayed_qpc: u64,
    pub qpc_frequency: u64,
}
impl Snapshot {
    #[cfg_attr(not(all(windows, target_env = "msvc")), allow(dead_code))]
    fn status(status: Status) -> Self { Self { status, ..Self::default() } }
    /// Short reason a value is missing.
    pub fn unavailable(self) -> String {
        match self.status {
            Status::Off => "off".into(),
            Status::Starting | Status::Waiting => "waiting".into(),
            Status::Stale => "no recent frames".into(),
            Status::Unsupported => "Windows only".into(),
            Status::Error(5) => "needs admin".into(),
            Status::Error(1450) => "too many traces".into(),
            Status::Error(code) => format!("trace error {code}"),
            Status::Live => "unknown".into(),
        }
    }
    /// Upstream PresentMon present mode of the latest present.
    pub fn mode_label(self) -> Option<&'static str> {
        if !matches!(self.status, Status::Live | Status::Stale) { return None; }
        match self.mode {
            1 => Some("Legacy flip"),
            2 => Some("Legacy copy"),
            3 => Some("Independent flip"),
            8 => Some("Overlay flip (MPO)"),
            4 => Some("Composed flip"),
            5 => Some("Composed copy (GPU)"),
            6 => Some("Composed copy (CPU)"),
            _ => None,
        }
    }
}
#[derive(Default)]
pub struct Controller {
    desired: bool,
    #[cfg(all(windows, target_env = "msvc"))]
    worker: Option<win::Worker>,
}
impl Controller {
    /// Call only on render stats tick. Stopping and starting ETW happen off-thread.
    pub fn update(&mut self, desired: bool) {
        self.desired = desired;
        #[cfg(all(windows, target_env = "msvc"))]
        {
            if let Some(worker) = &mut self.worker {
                if !desired { worker.stop(); }
                if worker.stopping && worker.thread.as_ref().is_none_or(|t| t.is_finished()) {
                    self.worker = None;
                }
            }
            if desired && self.worker.is_none() { self.worker = Some(win::Worker::start()); }
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        if !self.desired { return Snapshot::default(); }
        #[cfg(all(windows, target_env = "msvc"))]
        { self.worker.as_ref().map_or(Snapshot::status(Status::Starting), |w| w.snapshot()) }
        #[cfg(not(all(windows, target_env = "msvc")))]
        { Snapshot::status(Status::Unsupported) }
    }
}

#[cfg(all(windows, target_env = "msvc"))]
mod win {
    use super::{Snapshot, Status};
    use std::{ffi::c_void, sync::{Arc, Mutex, mpsc}, thread, time::{Duration, Instant}};

    use jka_presentmon::Sample as Raw;
    fn snapshot(raw: &Raw) -> Snapshot {
        // Outcome counts are always reported, so a capture stuck waiting
        // still shows whether presents arrive but are lost or failed.
        let counts = Snapshot {
            presented: raw.presented, discarded: raw.discarded, invalid: raw.invalid,
            lost: raw.lost, failed: raw.failed, ..Snapshot::default()
        };
        if raw.frequency == 0 || raw.present_qpc == 0 || raw.now_qpc < raw.present_qpc {
            return Snapshot { status: Status::Waiting, ..counts };
        }
        let ms = |ticks: u64| 1000.0 * ticks as f64 / raw.frequency as f64;
        let age_ms = ms(raw.now_qpc - raw.present_qpc);
        Snapshot { status: if age_ms > 2500.0 { Status::Stale } else { Status::Live },
            mode: raw.mode, runtime: raw.runtime, result: raw.result,
            age_ms, gpu_busy_ms: (raw.flags & 1 != 0 && raw.gpu_ticks != 0).then(|| ms(raw.gpu_ticks)),
            present_event_to_display_ms: raw.displayed_qpc.checked_sub(raw.present_qpc)
                .filter(|_| raw.flags & 2 != 0).map(ms),
            sync_interval: (raw.sync_interval >= 0).then_some(raw.sync_interval),
            tearing: raw.flags & 4 != 0, present_flags: raw.present_flags,
            swapchain: raw.swapchain, hwnd: raw.hwnd, present_qpc: raw.present_qpc,
            displayed_qpc: raw.displayed_qpc, qpc_frequency: raw.frequency, ..counts }
    }
    /// PresentMon PresentData is statically linked (crates/jka-presentmon);
    /// opening a capture starts this process's own ETW session.
    struct Capture { handle: *mut c_void }
    impl Drop for Capture { fn drop(&mut self) { unsafe { jka_presentmon::din_pm_close(self.handle); } } }
    impl Capture {
        fn open() -> Result<Self, Status> {
            let mut handle = std::ptr::null_mut();
            let result = unsafe { jka_presentmon::din_pm_open(std::process::id(), &mut handle) };
            if result != 0 { return Err(Status::Error(result)); }
            if handle.is_null() { return Err(Status::Error(13)); } // ERROR_INVALID_DATA
            Ok(Self { handle })
        }
        fn poll(&self) -> Result<(Snapshot, Raw), Status> {
            let mut raw = Raw::default();
            let result = unsafe { jka_presentmon::din_pm_poll(self.handle, &mut raw) };
            if result != 0 { return Err(Status::Error(result)); }
            Ok((snapshot(&raw), raw))
        }
    }
    /// Half-second means of the bridge's running present-to-display totals.
    #[derive(Default)]
    struct DisplayMean { base: Option<(Instant, u64, u64)>, mean: Option<f64> }
    impl DisplayMean {
        fn update(&mut self, raw: &Raw, now: Instant) -> Option<f64> {
            let Some((at, ticks, count)) = self.base else {
                self.base = Some((now, raw.display_ticks, raw.display_count));
                return None;
            };
            if now.duration_since(at) >= Duration::from_millis(500) && raw.frequency != 0 {
                // ETW delivers in bursts, so an empty half second only
                // means "not yet"; keep the last mean for a few seconds.
                let shown = raw.display_count.saturating_sub(count);
                if shown != 0 || now.duration_since(at) >= Duration::from_secs(3) {
                    self.mean = (shown != 0).then(|| raw.display_ticks.saturating_sub(ticks) as f64
                        * 1000.0 / raw.frequency as f64 / shown as f64);
                    self.base = Some((now, raw.display_ticks, raw.display_count));
                }
            }
            self.mean
        }
    }
    pub struct Worker {
        stop_tx: Option<mpsc::Sender<()>>,
        pub thread: Option<thread::JoinHandle<()>>,
        pub stopping: bool,
        latest: Arc<Mutex<Snapshot>>,
    }
    impl Worker {
        pub fn start() -> Self {
            let (stop_tx, stop_rx) = mpsc::channel();
            let latest = Arc::new(Mutex::new(Snapshot::status(Status::Starting)));
            let output = latest.clone();
            let thread = thread::Builder::new().name("jka-presentmon".into()).spawn(move || {
                let publish = |sample| *output.lock().unwrap_or_else(|e| e.into_inner()) = sample;
                let capture = match Capture::open() {
                    Ok(capture) => capture,
                    Err(status) => { publish(Snapshot::status(status)); return; }
                };
                let mut display = DisplayMean::default();
                loop {
                    match capture.poll() {
                        Ok((mut sample, raw)) => {
                            sample.display_ms = display.update(&raw, Instant::now());
                            publish(sample);
                        }
                        Err(status) => { publish(Snapshot::status(status)); break; }
                    }
                    match stop_rx.recv_timeout(Duration::from_millis(33)) {
                        Err(mpsc::RecvTimeoutError::Timeout) => {},
                        _ => break,
                    }
                }
                // Capture drop stops our ETW session and joins the native trace.
            });
            // Thread creation failure is nonfatal and remains latched until toggle.
            let thread = match thread {
                Ok(thread) => thread,
                Err(error) => {
                    *latest.lock().unwrap_or_else(|e| e.into_inner()) = Snapshot::status(Status::Error(error.raw_os_error().unwrap_or(8) as u32));
                    return Self { stop_tx: None, thread: None, stopping: false, latest };
                }
            };
            Self { stop_tx: Some(stop_tx), thread: Some(thread), stopping: false, latest }
        }
        pub fn stop(&mut self) { self.stopping = true; if let Some(tx) = self.stop_tx.take() { let _ = tx.send(()); } }
        pub fn snapshot(&self) -> Snapshot {
            if self.stopping { return Snapshot::status(Status::Starting); }
            self.latest.try_lock().map(|s| *s).unwrap_or_else(|_| Snapshot::status(Status::Waiting))
        }
    }
    impl Drop for Worker {
        fn drop(&mut self) {
            self.stop();
            // Only joins on renderer shutdown/restart or after is_finished().
            if let Some(thread) = self.thread.take() { let _ = thread.join(); }
        }
    }
}
