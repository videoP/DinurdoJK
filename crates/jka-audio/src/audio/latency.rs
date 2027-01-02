//! `s_latencyTrace`: how long a one-shot takes from what caused it (a button,
//! a snapshot) until the device buffer reaches it. Off, it costs one relaxed
//! load per started sound. Times are QueryPerformanceCounter microseconds, the
//! clock WASAPI stamps loopback packets with, so an outside recording lines up.
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
        mpsc::{sync_channel, Receiver, SyncSender},
        Mutex, OnceLock,
    },
};

/// A press older than this did not cause the event being dispatched.
const PRESS_WINDOW_US: u64 = 150_000;
const MAX_ARRIVALS: usize = 64;

static ENABLED: AtomicBool = AtomicBool::new(false);
/// The device callback being served: when it began, and how many frames were
/// already queued ahead of the ones it asked for.
static CALLBACK: AtomicU64 = AtomicU64::new(0);
static CALLBACK_START_US: AtomicU64 = AtomicU64::new(0);
static BUFFER_FRAMES: AtomicU32 = AtomicU32::new(0);
static QUEUED_US: AtomicU64 = AtomicU64::new(0);

type Finished = (SyncSender<Box<Stamp>>, Mutex<Receiver<Box<Stamp>>>);
static FINISHED: OnceLock<Finished> = OnceLock::new();
fn finished() -> &'static Finished {
    FINISHED.get_or_init(|| { let (tx, rx) = sync_channel(512); (tx, Mutex::new(rx)) })
}

#[derive(Clone, Default)]
struct Cause { event: String, press_us: Option<u64>, command_us: Option<u64>, arrival_us: Option<u64> }

#[derive(Default)]
struct Client {
    press: Option<(u64, Option<u64>)>, // pressed, then first usercmd after it
    arrivals: VecDeque<(i32, u64)>,    // snapshot server time, when it came
    cause: Option<Cause>,
    pending: Option<Box<Stamp>>,
}
thread_local! { static CLIENT: RefCell<Client> = RefCell::default(); }

pub(super) struct Stamp { cause: Cause, qpath: String, entity: u16, lead_us: u64, play_us: u64, mix_us: u64, device_us: u64 }

pub fn enabled() -> bool { ENABLED.load(Relaxed) }
pub fn set_enabled(on: bool) {
    let _ = finished();
    CLIENT.with_borrow_mut(|client| *client = Client::default());
    ENABLED.store(on, Relaxed);
}

#[cfg(windows)]
pub fn now_us() -> u64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(value: *mut i64) -> i32;
        fn QueryPerformanceFrequency(value: *mut i64) -> i32;
    }
    static FREQUENCY: OnceLock<i64> = OnceLock::new();
    let frequency = *FREQUENCY.get_or_init(|| {
        let mut value = 0;
        // SAFETY: both calls only write the i64 they are given.
        unsafe { QueryPerformanceFrequency(&mut value) };
        value.max(1)
    });
    let mut value = 0;
    // SAFETY: as above.
    unsafe { QueryPerformanceCounter(&mut value) };
    (value as i128 * 1_000_000 / frequency as i128) as u64
}
#[cfg(not(windows))]
pub fn now_us() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64
}

/// A game button went down.
pub fn note_press() {
    if enabled() { CLIENT.with_borrow_mut(|client| client.press = Some((now_us(), None))); }
}
/// A usercmd was authored; the first one after a press carries it.
pub fn note_command() {
    if !enabled() { return; }
    CLIENT.with_borrow_mut(|client| if let Some((_, command @ None)) = &mut client.press { *command = Some(now_us()); });
}
pub fn note_snapshot(server_time: i32) {
    if !enabled() { return; }
    CLIENT.with_borrow_mut(|client| {
        if client.arrivals.len() >= MAX_ARRIVALS { client.arrivals.pop_front(); }
        client.arrivals.push_back((server_time, now_us()));
    });
}
/// Sounds started until [`end_event`] belong to this event. `own` is the local
/// player's: it may answer a press. Others came with a snapshot.
pub fn begin_event(event: &dyn std::fmt::Debug, own: bool, server_time: i32) {
    if !enabled() { return; }
    CLIENT.with_borrow_mut(|client| {
        let now = now_us();
        let press = client.press.filter(|(at, command)| own && command.is_some() && now - at < PRESS_WINDOW_US);
        let arrival_us = client.arrivals.iter().rev().find(|(time, _)| *time <= server_time).map(|(_, at)| *at);
        client.cause = Some(Cause { event: format!("{event:?}"), press_us: press.map(|p| p.0), command_us: press.and_then(|p| p.1), arrival_us });
    });
}
pub fn end_event() {
    if enabled() { CLIENT.with_borrow_mut(|client| client.cause = None); }
}

/// `AudioBackend::play` was called; the next voice connected carries the stamp.
pub(super) fn begin_play(qpath: &str, entity: u16, samples: &[f32], rate: u32, start: usize) {
    let peak = samples.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    // Silence still played from the head of the file: up to the first sample within 40 dB of its peak.
    let lead = samples.iter().position(|sample| sample.abs() >= peak * 0.01).unwrap_or(0).saturating_sub(start);
    CLIENT.with_borrow_mut(|client| client.pending = Some(Box::new(Stamp {
        cause: client.cause.clone().unwrap_or_default(), qpath: qpath.to_owned(), entity,
        lead_us: lead as u64 * 1_000_000 / u64::from(rate.max(1)), play_us: now_us(), mix_us: 0, device_us: 0,
    })));
}
pub(super) fn take_pending() -> Option<Box<Stamp>> {
    if enabled() { CLIENT.with_borrow_mut(|client| client.pending.take()) } else { None }
}

/// Audio thread: the device asks for `frames`. The first request after the
/// stream starts is the whole buffer; later ones only what has drained.
pub(super) fn begin_callback(frames: u32, rate: u32) {
    let buffer = BUFFER_FRAMES.fetch_max(frames, Relaxed).max(frames);
    if !enabled() { return; }
    QUEUED_US.store(u64::from(buffer - frames) * 1_000_000 / u64::from(rate.max(1)), Relaxed);
    CALLBACK_START_US.store(now_us(), Relaxed);
    CALLBACK.fetch_add(1, Relaxed);
}
/// A new stream may have a smaller buffer than the last one.
pub(super) fn reset_device() { BUFFER_FRAMES.store(0, Relaxed); }

/// Where a mixer was when the current callback began.
#[derive(Default)]
pub(super) struct CallbackClock { callback: u64, base_frames: u64 }
impl CallbackClock {
    pub(super) fn observe(&mut self, frames: u64) {
        let callback = CALLBACK.load(Relaxed);
        if callback != self.callback { *self = Self { callback, base_frames: frames }; }
    }
    /// Audio thread: `stamp`'s first sample goes into the block at `frames`.
    pub(super) fn picked_up(&self, mut stamp: Box<Stamp>, frames: u64, rate: u32) {
        let offset = (frames - self.base_frames) * 1_000_000 / u64::from(rate.max(1));
        stamp.mix_us = CALLBACK_START_US.load(Relaxed);
        stamp.device_us = stamp.mix_us + QUEUED_US.load(Relaxed) + offset;
        // Full: that sound goes unreported; never wait here.
        let _ = finished().0.try_send(stamp);
    }
}

/// Client thread, once a frame: print what the mixer has picked up.
pub(super) fn report() {
    if !enabled() { return; }
    let Ok(finished) = finished().1.lock() else { return };
    while let Ok(stamp) = finished.try_recv() {
        let ms = |from: Option<u64>, to: u64| from.map_or("-".to_owned(), |from| format!("{:.2}", (to as f64 - from as f64) / 1000.0));
        let cause = &stamp.cause;
        println!("[AUDIO LATENCY] event={} sound={} entity={} press_to_play={} press_to_cmd={} arrival_to_play={} play_to_mix={} mix_to_device={} file_silence={} play_qpc_us={} device_qpc_us={}",
            if cause.event.is_empty() { "-" } else { &cause.event }, stamp.qpath, stamp.entity,
            ms(cause.press_us, stamp.play_us), cause.command_us.map_or("-".to_owned(), |at| ms(cause.press_us, at)),
            ms(cause.arrival_us, stamp.play_us), ms(Some(stamp.play_us), stamp.mix_us), ms(Some(stamp.mix_us), stamp.device_us),
            ms(Some(0), stamp.lead_us), stamp.play_us, stamp.device_us);
    }
}
