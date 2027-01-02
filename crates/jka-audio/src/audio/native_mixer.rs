//! Owned stereo software transport. CPAL is only the device sink; the local
//! Source trait describes interleaved PCM and DSP streams.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use super::Source;
use std::{
    num::NonZeroU32,
    sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering}, mpsc::{self, Receiver, SyncSender}, Arc},
    time::Duration,
};

// Greater than the game voice, merged-loop, ambience and music budgets combined.
// The queue is bounded and only the producer allocates new voice state.
const MAX_INPUTS: usize = 512;
// Small enough to keep command latency below 3 ms even at 11.025 kHz.
// Offline pulls stay frame-exact (no speculative rendering across events).
const LIVE_BLOCK_FRAMES: usize = 32;

struct Control {
    stopped: AtomicBool,
    finished: AtomicBool,
    paused: AtomicBool,
    speed: AtomicU32,
    source_water: AtomicBool,
}

pub(super) struct Player {
    control: Arc<Control>,
    detached: bool,
    legacy: bool,
}
impl Player {
    pub(super) fn stop(&self) { self.control.stopped.store(true, Ordering::Release); }
    pub(super) fn empty(&self) -> bool {
        self.control.stopped.load(Ordering::Acquire) || self.control.finished.load(Ordering::Acquire)
    }
    pub(super) fn pause(&self) { self.control.paused.store(true, Ordering::Release); }
    pub(super) fn play(&self) { self.control.paused.store(false, Ordering::Release); }
    pub(super) fn is_paused(&self) -> bool { self.control.paused.load(Ordering::Acquire) }
    pub(super) fn set_speed(&self, speed: f32) {
        if speed.is_finite() && speed > 0.0 { self.control.speed.store(speed.to_bits(), Ordering::Relaxed); }
    }
    pub(super) fn speed(&self) -> f32 { f32::from_bits(self.control.speed.load(Ordering::Relaxed)) }
    pub(super) fn is_legacy(&self) -> bool { self.legacy }
    pub(super) fn set_source_water(&self, wet: bool) {
        self.control.source_water.store(wet, Ordering::Relaxed);
    }
    pub(super) fn detach(mut self) { self.detached = true; }
}
impl Drop for Player {
    fn drop(&mut self) { if !self.detached { self.stop(); } }
}

/// How the audio device's requests were met: a request that comes later than
/// 1.5 periods after the last one, or a mix that takes longer than a period,
/// is where the device can run dry (heard as chop or crackle).
pub struct CallbackTiming {
    pub callbacks: u64,
    pub late: u64,
    pub max_gap_ms: f32,
    pub max_work_ms: f32,
    pub period_ms: f32,
}
static CB_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static CB_LATE: AtomicU64 = AtomicU64::new(0);
static CB_MAX_GAP_US: AtomicU64 = AtomicU64::new(0);
static CB_MAX_WORK_US: AtomicU64 = AtomicU64::new(0);
static CB_PERIOD_US: AtomicU64 = AtomicU64::new(0);

/// The device timing since the last call, then starts counting anew.
pub fn take_callback_timing() -> CallbackTiming {
    CallbackTiming {
        callbacks: CB_CALLBACKS.swap(0, Ordering::Relaxed),
        late: CB_LATE.swap(0, Ordering::Relaxed),
        max_gap_ms: CB_MAX_GAP_US.swap(0, Ordering::Relaxed) as f32 / 1000.0,
        max_work_ms: CB_MAX_WORK_US.swap(0, Ordering::Relaxed) as f32 / 1000.0,
        period_ms: CB_PERIOD_US.load(Ordering::Relaxed) as f32 / 1000.0,
    }
}

// Interleaved input is consumed only as complete frames. No lookahead on
// integer positions, and no interpolation on the legacy sample-selection path.
struct FrameReader {
    source: Box<dyn Source + Send>,
    channels: u16,
    rate: u32,
    current: Option<[f32; 2]>,
    ahead: Option<[f32; 2]>,
    eof: bool,
    frac: f64,
    linear: bool,
}
impl FrameReader {
    fn new<S: Source + Send + 'static>(source: S, linear: bool) -> Self {
        Self { channels: source.channels().get(), rate: source.sample_rate().get(), source: Box::new(source),
            current: None, ahead: None, eof: false, frac: 0.0, linear }
    }
    fn read(&mut self) -> Option<[f32; 2]> {
        if self.eof { return None; }
        let Some(left) = self.source.next() else { self.eof = true; return None; };
        let right = if self.channels > 1 { self.source.next().unwrap_or(0.0) } else { left };
        for _ in 2..self.channels { let _ = self.source.next(); }
        Some([left, right])
    }
    fn step(&self, output_rate: u32, speed: f32) -> f64 {
        (self.rate as f64 / output_rate as f64 * speed as f64).clamp(0.0001, 256.0)
    }
    fn frame(&mut self, output_rate: u32, speed: f32) -> Option<[f32; 2]> {
        self.frame_with_step(self.step(output_rate, speed))
    }
    fn frame_with_step(&mut self, step: f64) -> Option<[f32; 2]> {
        if self.current.is_none() { self.current = self.read(); }
        while self.frac >= 1.0 {
            self.current = self.ahead.take().or_else(|| self.read());
            self.frac -= 1.0;
            self.current?;
        }
        let mut frame = self.current?;
        if self.linear && self.frac > 0.0 {
            if self.ahead.is_none() { self.ahead = self.read(); }
            if let Some(ahead) = self.ahead {
                for i in 0..2 { frame[i] += (ahead[i] - frame[i]) * self.frac as f32; }
            }
        }
        self.frac += step;
        Some(frame)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MixPart { Direct, Wet, Native }
struct Input { reader: FrameReader, control: Arc<Control>, part: MixPart, water_mix: f32, stamp: Option<Box<super::latency::Stamp>> }
impl Drop for Input {
    fn drop(&mut self) { self.control.finished.store(true, Ordering::Release); }
}

pub(super) struct Mixer {
    sender: SyncSender<Input>,
    clock: Arc<AtomicU64>,
    retired: std::sync::Mutex<Receiver<Input>>,
}
impl Mixer {
    pub(super) fn clock(&self) -> Arc<AtomicU64> { Arc::clone(&self.clock) }
    pub(super) fn frames(&self) -> u64 { self.clock.load(Ordering::Acquire) }
    pub(super) fn reap_retired(&self) {
        let retired = self.retired.lock().unwrap_or_else(|e| e.into_inner());
        while let Ok(input) = retired.try_recv() { drop(input); }
    }
    pub(super) fn connect<S: Source + Send + 'static>(&self, source: S, legacy: bool) -> Player {
        self.connect_part(source, legacy, MixPart::Direct)
    }
    pub(super) fn connect_part<S: Source + Send + 'static>(&self, source: S, legacy: bool, part: MixPart) -> Player {
        self.reap_retired();
        let control = Arc::new(Control { stopped: AtomicBool::new(false), finished: AtomicBool::new(false),
            paused: AtomicBool::new(false), speed: AtomicU32::new(1.0f32.to_bits()), source_water: AtomicBool::new(false) });
        let input = Input { reader: FrameReader::new(source, !legacy), control: Arc::clone(&control), part, water_mix: 0.0,
            stamp: super::latency::take_pending() };
        // On overflow/disconnect the rejected Input is dropped and marks the
        // returned handle finished. Never block the simulation or audio thread.
        let _ = self.sender.try_send(input);
        Player { control, detached: false, legacy }
    }
    pub(super) fn add<S: Source + Send + 'static>(&self, source: S) { self.connect(source, false).detach(); }
}

pub(super) fn mixer(rate: NonZeroU32) -> (Mixer, MixerSource) {
    mixer_with_block(rate, 1)
}

pub(super) fn live_mixer(rate: NonZeroU32) -> (Mixer, MixerSource) {
    mixer_with_block(rate, LIVE_BLOCK_FRAMES)
}

fn mixer_with_block(rate: NonZeroU32, block_frames: usize) -> (Mixer, MixerSource) {
    let (sender, receiver) = mpsc::sync_channel(MAX_INPUTS);
    let (retire, retired) = mpsc::sync_channel(MAX_INPUTS);
    let clock = Arc::new(AtomicU64::new(0));
    (Mixer { sender, clock: Arc::clone(&clock), retired: std::sync::Mutex::new(retired) },
        MixerSource { receiver, active: Vec::with_capacity(MAX_INPUTS), retire,
            clock, rate, block_frames, block: [[0.0; 2]; LIVE_BLOCK_FRAMES],
            cursor: block_frames * 2, diagnostic_game: false, water_filters: None, latency: Default::default() })
}

pub(super) struct MixerSource {
    receiver: Receiver<Input>,
    active: Vec<Input>,
    retire: SyncSender<Input>,
    clock: Arc<AtomicU64>,
    rate: NonZeroU32,
    block_frames: usize,
    block: [[f32; 2]; LIVE_BLOCK_FRAMES],
    cursor: usize,
    diagnostic_game: bool,
    water_filters: Option<[super::underwater::UnderwaterFilter; 2]>,
    latency: super::latency::CallbackClock,
}
impl MixerSource {
    pub(super) fn enable_acoustic_stems(&mut self) { self.diagnostic_game = true; }
    pub(super) fn enable_water_buses(&mut self, air: super::underwater::UnderwaterControl, water: super::underwater::UnderwaterControl) {
        let rate = self.rate.get();
        self.water_filters = Some([air, water].map(|c| super::underwater::UnderwaterFilter::new(c, rate)));
    }
    fn retire_input(retire: &SyncSender<Input>, input: Input) {
        // Publish completion now, not when the control thread frees the DSP.
        input.control.finished.store(true, Ordering::Release);
        // Bounded, nonblocking. If the owner is gone or the queue fills,
        // drop here rather than leak a source or stall the audio callback.
        let _ = retire.try_send(input);
    }

    fn render_block(&mut self) {
        // Preserve summation order. Process replacements before new voices.
        let mut i = 0;
        while i < self.active.len() {
            if self.active[i].control.stopped.load(Ordering::Acquire) {
                Self::retire_input(&self.retire, self.active.remove(i));
            } else { i += 1; }
        }
        let frames = self.clock.load(Ordering::Relaxed);
        self.latency.observe(frames);
        for _ in 0..MAX_INPUTS {
            let Ok(mut input) = self.receiver.try_recv() else { break; };
            if let Some(stamp) = input.stamp.take() { self.latency.picked_up(stamp, frames, self.rate.get()); }
            if !input.control.stopped.load(Ordering::Acquire) && self.active.len() < MAX_INPUTS {
                self.active.push(input);
            } else { Self::retire_input(&self.retire, input); }
        }
        let block = &mut self.block[..self.block_frames];
        block.fill([0.0; 2]);
        let mut water = [[0.0_f32; 2]; LIVE_BLOCK_FRAMES];
        let water_enabled = self.water_filters.is_some();
        let rate = self.rate.get();
        let stem = if self.diagnostic_game { super::acoustic_stem() } else { 0 };
        let mut i = 0;
        // Voice-major contiguous f32 accumulation. Read transport atomics
        // once per block, not once per stereo sample frame per voice.
        while i < self.active.len() {
            let voice = &mut self.active[i];
            if voice.control.paused.load(Ordering::Acquire) { i += 1; continue; }
            let speed = f32::from_bits(voice.control.speed.load(Ordering::Relaxed));
            let step = voice.reader.step(rate, speed);
            let audible = match stem {
                1 => voice.part != MixPart::Wet,
                2 => voice.part != MixPart::Direct,
                _ => true,
            };
            let mut done = false;
            // One routing decision per voice/block; no per-voice filter or raycast.
            let target = if water_enabled && voice.control.source_water.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
            let route_step = 1.0 / (rate as f32 * 0.01).max(1.0);
            if voice.water_mix == 0.0 && target == 0.0 {
                for sum in block.iter_mut() {
                    let Some(frame) = voice.reader.frame_with_step(step) else { done = true; break; };
                    if audible { sum[0] += frame[0]; sum[1] += frame[1]; }
                }
            } else if voice.water_mix == 1.0 && target == 1.0 {
                for sum in water[..self.block_frames].iter_mut() {
                    let Some(frame) = voice.reader.frame_with_step(step) else { done = true; break; };
                    if audible { sum[0] += frame[0]; sum[1] += frame[1]; }
                }
            } else {
                for (air, wet) in block.iter_mut().zip(water.iter_mut()) {
                    let Some(frame) = voice.reader.frame_with_step(step) else { done = true; break; };
                    voice.water_mix += (target - voice.water_mix).clamp(-route_step, route_step);
                    if audible {
                        for ch in 0..2 {
                            let v = frame[ch] * voice.water_mix;
                            air[ch] += frame[ch] - v;
                            wet[ch] += v;
                        }
                    }
                }
            }
            if done { Self::retire_input(&self.retire, self.active.remove(i)); }
            else { i += 1; }
        }
        if let Some([air_filter, water_filter]) = &mut self.water_filters {
            for (air, wet) in block.iter_mut().zip(water.iter()) {
                for ch in 0..2 {
                    air[ch] = air_filter.process(air[ch], rate) + water_filter.process(wet[ch], rate);
                }
            }
        }
        self.clock.fetch_add(self.block_frames as u64, Ordering::Release);
        self.cursor = 0;
    }
}
impl Iterator for MixerSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.cursor == self.block_frames * 2 { self.render_block(); }
        let sample = self.block[self.cursor / 2][self.cursor % 2];
        self.cursor += 1;
        Some(sample)
    }
}
impl Source for MixerSource {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> crate::audio::source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> crate::audio::source::SampleRate { self.rate }
    fn total_duration(&self) -> Option<Duration> { None }
}

/// A pull-driven, fixed 48 kHz stereo capture stream (also used by movie export).
pub struct OfflineOutput { reader: FrameReader, right: Option<f32> }
impl OfflineOutput {
    pub(super) fn new<S: Source + Send + 'static>(source: S) -> Self {
        Self { reader: FrameReader::new(source, true), right: None }
    }
}
impl Iterator for OfflineOutput {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() { return Some(right); }
        let [left, right] = self.reader.frame(48_000, 1.0)?;
        self.right = Some(right);
        Some(left)
    }
}

/// `s_lowLatency`, for streams opened from now on.
static LOW_LATENCY: AtomicBool = AtomicBool::new(false);
pub fn low_latency() -> bool { LOW_LATENCY.load(Ordering::Relaxed) }
pub fn set_low_latency(on: bool) { LOW_LATENCY.store(on, Ordering::Relaxed); }

enum DeviceStream {
    Cpal { _stream: cpal::Stream },
    #[cfg(windows)]
    LowLatency { _stream: super::low_latency::Stream },
}
pub(super) struct DeviceOutput {
    _stream: DeviceStream,
    buffer: String,
}
impl DeviceOutput {
    pub(super) fn buffer(&self) -> &str { &self.buffer }
}
pub(super) struct DeviceConfig {
    device: cpal::Device,
    config: cpal::StreamConfig,
    format: cpal::SampleFormat,
}
impl DeviceConfig {
    pub(super) fn default_output() -> Result<Self, String> {
        let device = cpal::default_host().default_output_device().ok_or("No default audio output device")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        Ok(Self { config: supported.config(), format: supported.sample_format(), device })
    }
    pub(super) fn channels(&self) -> u16 { self.config.channels }
    pub(super) fn rate(&self) -> u32 { self.config.sample_rate }
    pub(super) fn format(&self) -> String { format!("{:?}", self.format) }
    pub(super) fn start<S: Source + Send + 'static>(self, source: S) -> Result<DeviceOutput, String> {
        let mut reader = DeviceRender::new(FrameReader::new(source, true), self.channels(), self.rate());
        use cpal::SampleFormat::*;
        #[cfg(windows)]
        if low_latency() && self.format == F32 {
            match super::low_latency::start(reader, self.rate(), self.channels()) {
                Ok((stream, buffer)) => return Ok(DeviceOutput { _stream: DeviceStream::LowLatency { _stream: stream }, buffer }),
                Err((unused, error)) => {
                    eprintln!("s_lowLatency: {error}; using the normal output");
                    reader = unused;
                }
            }
        }
        let stream = match self.format {
            F32 => self.build::<f32>(reader), F64 => self.build::<f64>(reader),
            I8 => self.build::<i8>(reader), I16 => self.build::<i16>(reader),
            I24 => self.build::<cpal::I24>(reader), I32 => self.build::<i32>(reader), I64 => self.build::<i64>(reader),
            U8 => self.build::<u8>(reader), U16 => self.build::<u16>(reader), U32 => self.build::<u32>(reader), U64 => self.build::<u64>(reader),
            other => return Err(format!("Unsupported CPAL output sample format: {other:?}")),
        }.map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(DeviceOutput { _stream: DeviceStream::Cpal { _stream: stream }, buffer: format!("{:?}", self.config.buffer_size) })
    }
    fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(&self, mut render: DeviceRender) -> Result<cpal::Stream, cpal::BuildStreamError> {
        self.device.build_output_stream(&self.config, move |data: &mut [T], _| render.fill(data),
            |err| eprintln!("CPAL output error: {err}"), None)
    }
}

/// What the device plays, whichever stream asks for it.
pub(super) struct DeviceRender {
    reader: FrameReader,
    channels: usize,
    rate: u32,
    last_call: Option<std::time::Instant>,
}
impl DeviceRender {
    fn new(reader: FrameReader, channels: u16, rate: u32) -> Self {
        super::latency::reset_device();
        Self { reader, channels: usize::from(channels), rate, last_call: None }
    }
    pub(super) fn fill<T: cpal::SizedSample + cpal::FromSample<f32>>(&mut self, data: &mut [T]) {
        let (channels, rate) = (self.channels, self.rate);
        let started = std::time::Instant::now();
        let period_us = (data.len() / channels.max(1)) as u64 * 1_000_000 / u64::from(rate.max(1));
        CB_PERIOD_US.store(period_us, Ordering::Relaxed);
        super::latency::begin_callback((data.len() / channels.max(1)) as u32, rate);
        CB_CALLBACKS.fetch_add(1, Ordering::Relaxed);
        if let Some(last) = self.last_call {
            let gap = started.duration_since(last).as_micros() as u64;
            CB_MAX_GAP_US.fetch_max(gap, Ordering::Relaxed);
            if gap * 2 > period_us * 3 { CB_LATE.fetch_add(1, Ordering::Relaxed); }
        }
        self.last_call = Some(started);
        for frame in data.chunks_mut(channels) {
            let [l, r] = self.reader.frame(rate, 1.0).unwrap_or([0.0; 2]);
            // Legacy stereo; don't duplicate it into the surround/LFE speakers.
            for (i, sample) in frame.iter_mut().enumerate() {
                let value = if channels == 1 { (l + r) * 0.5 } else { match i { 0 => l, 1 => r, _ => 0.0 } };
                *sample = T::from_sample(value);
            }
        }
        CB_MAX_WORK_US.fetch_max(started.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
}

/// A sequential, bounded PCM queue for Studio's imported-audio preview.
/// It uses the same device transport as gameplay, but no legacy quantization.
/// Unlike independent mixer voices, appending a chunk never overlaps the last.
pub struct PreviewOutput {
    _device: DeviceOutput,
    sender: SyncSender<Vec<f32>>,
    played: Arc<AtomicU64>,
    volume: Arc<AtomicU32>,
}
impl PreviewOutput {
    pub fn new(rate: u32, samples: Vec<f32>, volume: f32) -> Result<Self, String> {
        let rate = NonZeroU32::new(rate).ok_or("invalid preview rate")?;
        if samples.is_empty() || samples.len() % 2 != 0 { return Err("invalid preview PCM".into()); }
        let (sender, receiver) = mpsc::sync_channel(16);
        let played = Arc::new(AtomicU64::new(0));
        let gain = Arc::new(AtomicU32::new(preview_gain(volume).to_bits()));
        let source = PreviewSource {
            receiver, current: samples.into_iter(), rate, right: None,
            played: Arc::clone(&played), volume: Arc::clone(&gain),
        };
        // Prime real PCM before starting the CPAL stream.
        let device = DeviceConfig::default_output()?.start(source)?;
        Ok(Self { _device: device, sender, played, volume: gain })
    }
    /// False means the chunk was not queued; the caller must not advance its timeline.
    pub fn append(&self, samples: Vec<f32>) -> bool {
        !samples.is_empty() && samples.len() % 2 == 0 && self.sender.try_send(samples).is_ok()
    }
    pub fn played_frames(&self) -> u64 { self.played.load(Ordering::Relaxed) }
    pub fn set_volume(&self, volume: f32) {
        self.volume.store(preview_gain(volume).to_bits(), Ordering::Relaxed);
    }
}
fn preview_gain(volume: f32) -> f32 { if volume.is_finite() { volume.max(0.0) } else { 0.0 } }
struct PreviewSource {
    receiver: Receiver<Vec<f32>>,
    current: std::vec::IntoIter<f32>,
    rate: NonZeroU32,
    right: Option<(f32, bool)>,
    played: Arc<AtomicU64>,
    volume: Arc<AtomicU32>,
}
impl Iterator for PreviewSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some((right, consumed)) = self.right.take() {
            if consumed { self.played.fetch_add(1, Ordering::Relaxed); }
            return Some(right);
        }
        if self.current.len() == 0 {
            if let Ok(samples) = self.receiver.try_recv() { self.current = samples.into_iter(); }
        }
        let gain = f32::from_bits(self.volume.load(Ordering::Relaxed));
        if let Some(left) = self.current.next() {
            let right = self.current.next().expect("queued preview contains complete stereo frames");
            self.right = Some(((right * gain).clamp(-1.0, 1.0), true));
            Some((left * gain).clamp(-1.0, 1.0))
        } else {
            // A temporary underrun is silence, not EOF or elapsed media time.
            self.right = Some((0.0, false));
            Some(0.0)
        }
    }
}
impl Source for PreviewSource {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> crate::audio::source::ChannelCount { std::num::NonZeroU16::new(2).unwrap() }
    fn sample_rate(&self) -> NonZeroU32 { self.rate }
    fn total_duration(&self) -> Option<Duration> { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_chunks_are_sequential_and_underrun_does_not_advance_clock() {
        let (sender, receiver) = mpsc::sync_channel(2);
        let played = Arc::new(AtomicU64::new(0));
        let mut source = PreviewSource {
            receiver, current: vec![0.25, -0.25].into_iter(),
            rate: NonZeroU32::new(48_000).unwrap(), right: None,
            played: Arc::clone(&played), volume: Arc::new(AtomicU32::new(1.0f32.to_bits())),
        };
        sender.try_send(vec![0.5, -0.5]).unwrap();
        assert_eq!(source.by_ref().take(4).collect::<Vec<_>>(), vec![0.25, -0.25, 0.5, -0.5]);
        assert_eq!(played.load(Ordering::Relaxed), 2);
        assert_eq!(source.by_ref().take(2).collect::<Vec<_>>(), vec![0.0, 0.0]);
        assert_eq!(played.load(Ordering::Relaxed), 2);
        sender.try_send(vec![0.75, -0.75]).unwrap();
        assert_eq!(source.by_ref().take(2).collect::<Vec<_>>(), vec![0.75, -0.75]);
        assert_eq!(played.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn live_blocks_mix_f32_and_publish_finished_before_reclaim() {
        let (m, mut out) = live_mixer(std::num::NonZero::new(44100).unwrap());
        let a = m.connect(crate::audio::source::PcmSource::new(std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(44100).unwrap(), vec![0.25, -0.25]), true);
        let _b = m.connect(crate::audio::source::PcmSource::new(std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(44100).unwrap(), vec![0.5, 0.5]), true);
        assert_eq!(out.next(), Some(0.75));
        assert_eq!(out.next(), Some(0.25));
        assert!(a.empty());
        assert_eq!(m.frames(), LIVE_BLOCK_FRAMES as u64);
        assert!(out.by_ref().take(LIVE_BLOCK_FRAMES * 2 - 2).all(|v| v == 0.0));
        m.reap_retired();
    }
    #[test]
    fn frame_clock_and_replacement() {
        let (m, mut out) = mixer(std::num::NonZero::new(44100).unwrap());
        assert_eq!(out.next(), Some(0.0)); assert_eq!(out.next(), Some(0.0));
        let first = m.connect(crate::audio::source::PcmSource::new(std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(44100).unwrap(), vec![0.2, -0.2, 0.3, -0.3]), true);
        assert_eq!(out.next(), Some(0.2));
        first.stop();
        let _second = m.connect(crate::audio::source::PcmSource::new(std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(44100).unwrap(), vec![0.5, -0.5]), true);
        assert_eq!(out.next(), Some(-0.2)); // finish the old stereo frame
        assert_eq!(out.next(), Some(0.5)); assert_eq!(out.next(), Some(-0.5));
        assert_eq!(m.frames(), 3);
    }
}
