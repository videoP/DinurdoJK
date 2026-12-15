//! Underwater gameplay bus, after Steam Audio/EAL and before the master saturation stage.
//!
//! Tidewater src/audio/SoundScape.js (_mix and _build): two serial low-pass
//! stages, depth-dependent gain and 40/50 ms parameter time constants.
//! Tidewater copyright (c) 2026 DRG Software Solutions LLC, MIT; see
//! tidewater-underwater-audio.LICENSE in this directory.
//! Existing RBJ/Godot low-pass code adapted for Web Audio Q and two stages.
//! Godot Engine contributors (MIT), servers/audio/audio_filter_sw.cpp.
//! Native stereo streaming DSP; no Web Audio dependency.
//! Music lives on a different mixer and never passes through this stage.
use std::sync::{atomic::{AtomicU32, Ordering}, Arc};
use std::time::Duration;
use super::Source;
use super::native_mixer::MixerSource;

/// One atomic f32 (depth metres + 1, encoded as bits; zero is dry/off).
/// A zero-depth wet listener is distinct from a dry listener.
pub(super) type UnderwaterControl = Arc<AtomicU32>;
// Reserved NaN bit pattern, never produced by encode_depth.
pub(super) const MILD_WATER: u32 = u32::MAX;

pub(super) fn encode_depth(depth: Option<f32>) -> u32 {
    depth.filter(|d| d.is_finite()).map_or(0, |d| (1.0 + d.max(0.0)).to_bits())
}

fn tidewater_targets(depth: f32) -> (f32, f32, f32) {
    let deep = (depth / 12.0).clamp(0.0, 1.0);
    let f = 520.0 + (260.0 - 520.0) * deep;
    (f, (f * 1.4).min(20_000.0), 0.4 / (1.0 + depth / 5.0))
}

#[derive(Clone, Copy, Debug)]
struct Coefficients { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32 }
impl Coefficients {
    fn lowpass(cutoff: f32, q_db: f32, sample_rate: f32) -> Self {
        let omega = std::f32::consts::TAU * cutoff.min(sample_rate * 0.499) / sample_rate;
        let (sin, cos) = omega.sin_cos();
        // Web Audio BiquadFilterNode LOWPASS interprets Q in dB, not
        // linear Q. Match the upstream values 0.707 and 0.54 exactly.
        let alpha = sin / (2.0 * 10.0_f32.powf(q_db / 20.0));
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - cos) * 0.5 * inv_a0,
            b1: (1.0 - cos) * inv_a0,
            b2: (1.0 - cos) * 0.5 * inv_a0,
            a1: -2.0 * cos * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
    #[inline]
    fn glide(&mut self, target: Self, rate: f32) {
        self.b0 += (target.b0 - self.b0) * rate;
        self.b1 += (target.b1 - self.b1) * rate;
        self.b2 += (target.b2 - self.b2) * rate;
        self.a1 += (target.a1 - self.a1) * rate;
        self.a2 += (target.a2 - self.a2) * rate;
    }
}

struct Stage {
    current: Coefficients,
    target: Coefficients,
    z1: [f32; 2],
    z2: [f32; 2],
}
impl Stage {
    fn new(c: Coefficients) -> Self {
        Self { current: c, target: c, z1: [0.0; 2], z2: [0.0; 2] }
    }
    #[inline]
    fn process(&mut self, x: f32, channel: usize) -> f32 {
        let y = self.current.b0 * x + self.z1[channel];
        self.z1[channel] = self.current.b1 * x - self.current.a1 * y + self.z2[channel];
        self.z2[channel] = self.current.b2 * x - self.current.a2 * y;
        if self.z1[channel].abs() < 1.0e-20 { self.z1[channel] = 0.0; }
        if self.z2[channel].abs() < 1.0e-20 { self.z2[channel] = 0.0; }
        y
    }
    fn clear(&mut self) { self.z1 = [0.0; 2]; self.z2 = [0.0; 2]; }
}

const BLOCK: u32 = 32;
const Q_DB: [f32; 2] = [0.707, 0.54];

pub(super) struct UnderwaterFilter {
    control: UnderwaterControl,
    last_depth: u32,
    stages: [Stage; 2],
    cutoff: [f32; 2],
    target_cutoff: [f32; 2],
    gain: f32,
    target_gain: f32,
    gain_glide: f32,
    cutoff_glide: f32,
    // A short dry bypass fade preserves exact unfiltered JKA audio in air.
    wet: f32,
    target_wet: f32,
    wet_glide: f32,
    remaining: u32,
    channel: usize,
}
impl UnderwaterFilter {
    pub(super) fn new(control: UnderwaterControl, sample_rate: u32) -> Self {
        let sr = sample_rate.max(1) as f32;
        Self {
            control, last_depth: 0,
            stages: Q_DB.map(|q| Stage::new(Coefficients::lowpass(20_000.0, q, sr))),
            cutoff: [20_000.0; 2], target_cutoff: [20_000.0; 2],
            gain: 1.0, target_gain: 1.0,
            gain_glide: 1.0 - (-1.0 / (0.05 * sr)).exp(),
            cutoff_glide: 1.0 - (-(BLOCK as f32) / (0.04 * sr)).exp(),
            wet: 0.0, target_wet: 0.0,
            wet_glide: 1.0 - (-1.0 / (0.04 * sr)).exp(),
            remaining: 0, channel: 0,
        }
    }

    #[inline]
    pub(super) fn process(&mut self, x: f32, sample_rate: u32) -> f32 {
        let channel = self.channel;
        self.channel = (channel + 1) & 1;
        if channel == 0 {
            if self.remaining == 0 {
                let raw = self.control.load(Ordering::Relaxed);
                if raw != self.last_depth {
                    self.last_depth = raw;
                    if raw == 0 {
                        self.target_cutoff = [20_000.0; 2];
                        self.target_gain = 1.0;
                        self.target_wet = 0.0;
                    } else if raw == MILD_WATER {
                        self.target_cutoff = [2500.0, 3500.0];
                        self.target_gain = 0.8;
                        self.target_wet = 1.0;
                    } else {
                        let (f1, f2, gain) = tidewater_targets((f32::from_bits(raw) - 1.0).max(0.0));
                        self.target_cutoff = [f1, f2];
                        self.target_gain = gain;
                        self.target_wet = 1.0;
                    }
                }
                // Smooth actual cutoff in Hz like AudioParam.setTargetAtTime.
                // Recompute coefficients only every 32 stereo frames and
                // interpolate across the block, not trigonometry per sample.
                for i in 0..2 {
                    let delta = self.target_cutoff[i] - self.cutoff[i];
                    if delta != 0.0 {
                        self.cutoff[i] = if delta.abs() < 0.01 { self.target_cutoff[i] }
                            else { self.cutoff[i] + delta * self.cutoff_glide };
                        self.stages[i].target = Coefficients::lowpass(self.cutoff[i], Q_DB[i], sample_rate as f32);
                    }
                }
                self.remaining = BLOCK;
            }
            if self.target_wet == 0.0 && self.wet <= 0.00001 {
                if self.wet != 0.0 {
                    self.wet = 0.0;
                    self.gain = 1.0;
                    self.cutoff = [20_000.0; 2];
                    for i in 0..2 {
                        let stage = &mut self.stages[i];
                        stage.target = Coefficients::lowpass(20_000.0, Q_DB[i], sample_rate as f32);
                        stage.current = stage.target;
                        stage.clear();
                    }
                }
            } else {
                self.wet += (self.target_wet - self.wet) * self.wet_glide;
                self.gain += (self.target_gain - self.gain) * self.gain_glide;
                let step = 1.0 / self.remaining as f32;
                for stage in &mut self.stages { stage.current.glide(stage.target, step); }
            }
            self.remaining -= 1;
        }
        if self.wet == 0.0 && self.target_wet == 0.0 { return x; }
        let y = self.stages[0].process(x, channel);
        let y = self.stages[1].process(y, channel);
        x + (self.gain * y - x) * self.wet
    }
}

/// Music is on an unfiltered bus, but it still must stay attached when the
/// mixer temporarily has no track. the native mixer remains live while empty.
pub(super) struct DryMusicSource(MixerSource);
impl DryMusicSource {
    pub(super) fn new(inner: MixerSource) -> Self { Self(inner) }
}
impl Iterator for DryMusicSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> { Some(self.0.next().unwrap_or(0.0)) }
}
impl Source for DryMusicSource {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> crate::audio::source::ChannelCount { self.0.channels() }
    fn sample_rate(&self) -> crate::audio::source::SampleRate { self.0.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn filter(depth: Option<f32>) -> (UnderwaterControl, UnderwaterFilter) {
        let control = Arc::new(AtomicU32::new(encode_depth(depth)));
        (Arc::clone(&control), UnderwaterFilter::new(control, 48_000))
    }
    #[test]
    fn upstream_depth_targets() {
        assert_eq!(tidewater_targets(0.0), (520.0, 728.0, 0.4));
        let (f1, f2, g) = tidewater_targets(12.0);
        assert_eq!((f1, f2), (260.0, 364.0));
        assert!((g - 0.4 / 3.4).abs() < 1e-6);
        assert_eq!(tidewater_targets(24.0).0, 260.0);
        assert!(tidewater_targets(24.0).2 < g);
        assert_ne!(encode_depth(Some(0.0)), encode_depth(None));
    }
    #[test]
    fn dry_passthrough_is_exact_and_has_no_cross_channel_leak() {
        let (_, mut f) = filter(None);
        for n in 0..10_000 {
            let left = (n as f32 / 17.0).sin();
            assert_eq!(f.process(left, 48_000), left);
            assert_eq!(f.process(0.0, 48_000), 0.0);
        }
    }
    #[test]
    fn deep_water_reduces_high_frequency_and_preserves_low_frequency() {
        fn rms(freq: f32) -> f64 {
            let (_, mut f) = filter(Some(12.0));
            let mut square = 0.0_f64;
            for n in 0..96_000 {
                let x = (std::f32::consts::TAU * freq * n as f32 / 48_000.0).sin();
                let y = f.process(x, 48_000);
                f.process(x, 48_000); // feed both stereo channels
                if n >= 48_000 { square += (y * y) as f64; }
            }
            (square / 48_000.0).sqrt()
        }
        assert!(rms(8_000.0) < rms(150.0) * 0.1);
    }
    #[test]
    fn wet_dry_depth_changes_are_continuous() {
        let (control, mut f) = filter(None);
        let mut previous = 0.0;
        for n in 0..96_000 {
            if n == 4_000 { control.store(encode_depth(Some(0.0)), Ordering::Relaxed); }
            if n == 21_000 { control.store(encode_depth(Some(12.0)), Ordering::Relaxed); }
            if n == 35_000 { control.store(encode_depth(None), Ordering::Relaxed); }
            let y = f.process(0.25, 48_000);
            f.process(0.25, 48_000);
            assert!(y.is_finite());
            assert!((y - previous).abs() < 0.15, "discontinuity at {n}: {y} vs {previous}");
            previous = y;
        }
        assert!((previous - 0.25).abs() < 0.02);
    }
}
