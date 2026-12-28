//! Shared packet decoder for game assets, streaming music and Studio media.
//! Decode with the same Symphonia codec family formerly used indirectly.
use std::{io::ErrorKind, sync::OnceLock, num::{NonZeroU16, NonZeroU32}};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{CodecRegistry, Decoder, DecoderOptions, CODEC_TYPE_NULL},
    errors::Error,
    formats::{FormatOptions, FormatReader},
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    probe::Hint,
};

/// Symphonia's enabled codecs plus Opus (libopus), which 0.5 has no decoder for.
fn codecs() -> &'static CodecRegistry {
    static CODECS: OnceLock<CodecRegistry> = OnceLock::new();
    CODECS.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_all::<symphonia_adapter_libopus::OpusDecoder>();
        registry
    })
}

/// Pull decoded interleaved f32 PCM a packet at a time. No resampling or gain.
/// Rate and channel count must remain constant for a single audio asset.
pub struct PcmDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    rate: NonZeroU32,
    channels: NonZeroU16,
    buffer: Option<SampleBuffer<f32>>,
    cursor: usize,
    eof: bool,
}

impl PcmDecoder {
    pub fn open(source: impl MediaSource + 'static, extension: Option<&str>, gapless: bool) -> Result<Self, String> {
        let mut hint = Hint::new();
        if let Some(extension) = extension { hint.with_extension(extension); }
        let stream = MediaSourceStream::new(Box::new(source), Default::default());
        let options = FormatOptions { enable_gapless: gapless, ..Default::default() };
        let format = symphonia::default::get_probe().format(&hint, stream, &options, &MetadataOptions::default())
            .map_err(|e| e.to_string())?.format;
        let track = format.default_track().filter(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or("no supported audio track")?;
        let track_id = track.id;
        let decoder = codecs().make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;
        let mut result = Self {
            format, decoder, track: track_id,
            rate: NonZeroU32::new(1).unwrap(), channels: NonZeroU16::new(1).unwrap(),
            buffer: None, cursor: 0, eof: false,
        };
        // Some demuxers do not expose a complete signal spec before decoding.
        // Prime the first nonempty packet without discarding its samples.
        if !result.fill()? { return Err("empty sound".into()); }
        Ok(result)
    }

    pub fn sample_rate(&self) -> NonZeroU32 { self.rate }
    pub fn channels(&self) -> NonZeroU16 { self.channels }

    /// Start near the requested frame for a faded excerpt. Packet accuracy is
    /// sufficient here and avoids decoding minutes of earlier Vorbis packets.
    pub(super) fn seek_near(&mut self, frame: u64) -> Result<(), String> {
        use symphonia::core::formats::{SeekMode, SeekTo};
        self.format.seek(SeekMode::Coarse, SeekTo::TimeStamp { ts: frame, track_id: self.track })
            .map_err(|e| e.to_string())?;
        self.decoder.reset();
        self.buffer = None;
        self.cursor = 0;
        self.eof = false;
        Ok(())
    }

    fn fill(&mut self) -> Result<bool, String> {
        if self.eof { return Ok(false); }
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    self.eof = true;
                    return Ok(false);
                }
                Err(e) => { self.eof = true; return Err(e.to_string()); }
            };
            if packet.track_id() != self.track { continue; }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // A corrupt packet need not make the remainder of a music track unplayable.
                Err(Error::DecodeError(_)) => continue,
                Err(e) => { self.eof = true; return Err(e.to_string()); }
            };
            let spec = *decoded.spec();
            let rate = NonZeroU32::new(spec.rate).ok_or("invalid audio sample rate")?;
            let channels = NonZeroU16::new(spec.channels.count() as u16).ok_or("invalid audio channel count")?;
            if channels.get() > 2 { return Err("audio must be mono or stereo".into()); }
            if self.buffer.is_some() && (self.rate != rate || self.channels != channels) {
                self.eof = true;
                return Err("audio signal format changed midstream".into());
            }
            self.rate = rate;
            self.channels = channels;
            let needed = decoded.capacity() * usize::from(channels.get());
            if self.buffer.as_ref().is_none_or(|b| b.capacity() < needed) {
                self.buffer = Some(SampleBuffer::new(decoded.capacity() as u64, spec));
            }
            let buffer = self.buffer.as_mut().unwrap();
            buffer.copy_interleaved_ref(decoded);
            self.cursor = 0;
            if !buffer.samples().is_empty() { return Ok(true); }
        }
    }

    pub fn next_sample(&mut self) -> Result<Option<f32>, String> {
        if self.buffer.as_ref().is_none_or(|b| self.cursor >= b.samples().len()) && !self.fill()? {
            return Ok(None);
        }
        let value = self.buffer.as_ref().unwrap().samples()[self.cursor];
        self.cursor += 1;
        Ok(Some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn pcm_wav_preserves_stereo_frames_and_native_rate() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&44u32.to_le_bytes()); // 36 + 8 bytes of PCM
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&22_050u32.to_le_bytes());
        wav.extend_from_slice(&88_200u32.to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&8u32.to_le_bytes());
        for sample in [8192i16, -8192, 16384, -16384] {
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        let mut decoder = PcmDecoder::open(Cursor::new(wav), Some("wav"), false).unwrap();
        assert_eq!(decoder.sample_rate().get(), 22_050);
        assert_eq!(decoder.channels().get(), 2);
        let mut pcm = Vec::new();
        while let Some(sample) = decoder.next_sample().unwrap() { pcm.push(sample); }
        assert_eq!(pcm, vec![0.25, -0.25, 0.5, -0.5]);
        assert_eq!(decoder.next_sample().unwrap(), None);
    }
}
