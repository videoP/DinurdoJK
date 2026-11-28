//! Interleaved f32 PCM contract shared by the native mixer and DSP stages.
use std::{num::{NonZeroU16, NonZeroU32}, time::Duration};

pub(super) type SampleRate = NonZeroU32;
pub(super) type ChannelCount = NonZeroU16;

pub(super) trait Source: Iterator<Item = f32> {
    fn current_span_len(&self) -> Option<usize>;
    fn channels(&self) -> ChannelCount;
    fn sample_rate(&self) -> SampleRate;
    fn total_duration(&self) -> Option<Duration>;
}

#[cfg(test)]
pub(super) struct PcmSource {
    samples: std::vec::IntoIter<f32>,
    channels: ChannelCount,
    rate: SampleRate,
    duration: Duration,
}
#[cfg(test)]
impl PcmSource {
    pub(super) fn new(channels: ChannelCount, rate: SampleRate, samples: Vec<f32>) -> Self {
        let duration = Duration::from_secs_f64(samples.len() as f64 / channels.get() as f64 / rate.get() as f64);
        Self { samples: samples.into_iter(), channels, rate, duration }
    }
}
#[cfg(test)]
impl Iterator for PcmSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> { self.samples.next() }
}
#[cfg(test)]
impl Source for PcmSource {
    fn current_span_len(&self) -> Option<usize> { Some(self.samples.len()) }
    fn channels(&self) -> ChannelCount { self.channels }
    fn sample_rate(&self) -> SampleRate { self.rate }
    fn total_duration(&self) -> Option<Duration> { Some(self.duration) }
}
