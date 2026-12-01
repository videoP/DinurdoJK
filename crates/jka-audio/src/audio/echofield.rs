//! Soundscape playback shares the game mixer and native room transport.
use super::{
    connect_player, spatialize_with_attenuation, AudioBackend, EalVoiceHandle, Gains, Player,
    RegisteredSound, StereoSource, SteamAudioSource, source,
};
use crate::echo_runtime::AmbienceVoice;
use jka_echofield::{
    geometry::{from_upstream, JKA_UNITS_PER_METER},
    soundscape::{Clip, Voice, Weather},
};
use std::{
    collections::HashMap,
    sync::{atomic::Ordering, Arc},
};

const MAX_LOOPS: usize = 32;
const MAX_TRIGGERED: usize = 8;

struct Playing {
    target: Voice,
    sound: Arc<RegisteredSound>,
    dry: Player,
    wet: Option<EalVoiceHandle>,
    gains: Arc<Gains>,
    steam_audio_capable: bool,
}

impl Playing {
    fn new(backend: &AudioBackend, voice: AmbienceVoice, looping: bool) -> Self {
        let AmbienceVoice { voice, sound } = voice;
        let gains = Arc::new(Gains::new([0.0; 2]));
        gains.eal_track_position.store(true, Ordering::Release);
        gains.ambience_gain_hf.store(voice.gain_hf.max(1e-5).to_bits(), Ordering::Relaxed);
        let phase = if looping {
            (voice.id as usize) % sound.samples.len()
        } else {
            0
        };
        let fallback = || {
            let source = if looping {
                StereoSource::looping(Arc::clone(&sound), Arc::clone(&gains), phase)
            } else {
                StereoSource::new(Arc::clone(&sound), Arc::clone(&gains))
            };
            connect_player(&backend.mixer, source)
        };
        let (dry, steam_audio_capable) = if backend.steam_audio_enabled {
            if let Some(runtime) = backend.steam_audio_signal_runtime.clone() {
                let args = (Arc::clone(&sound), Arc::clone(&gains), runtime,
                    Arc::clone(&backend.steam_audio_binaural_switch),
                    Arc::clone(&backend.steam_audio_hrtf_interpolation),
                    Arc::clone(&backend.steam_audio_environmental_switch),
                    source::SampleRate::new(backend.output_sample_rate).expect("nonzero audio rate"));
                let result = if looping {
                    SteamAudioSource::looping(args.0, args.1, args.2, args.3, args.4, args.5, args.6, phase)
                } else {
                    SteamAudioSource::new(args.0, args.1, args.2, args.3, args.4, args.5, args.6)
                };
                match result {
                    Ok(mut source) => {
                        source.attach_room(Arc::clone(&backend.steam_audio_room_cell));
                        (backend.mixer.connect(source, false), true)
                    }
                    Err(error) => { eprintln!("STEAM AUDIO SOUNDSCAPE FALLBACK: {error}"); (fallback(), false) }
                }
            } else { (fallback(), false) }
        } else { (fallback(), false) };
        let mut playing = Self {
            target: voice,
            sound,
            dry,
            wet: None,
            gains,
            steam_audio_capable,
        };
        playing.respatialize(backend);
        playing.attach(backend, looping, phase);
        playing.set_paused(backend.rate == 0.0);
        playing
    }

    fn attach(&mut self, backend: &AudioBackend, looping: bool, phase: usize) {
        // Soundscape alone (no reverb owner): dry only.
        self.wet = backend.eal_bus.as_ref().filter(|_| (backend.eal_reverb || backend.vercidium) && !self.steam_audio_capable).and_then(|bus| {
            let name = match self.target.clip {
                Clip::Excitation(kind) => kind.name(),
                Clip::Emitter(..) => "echofield_emitter",
                Clip::Terrain(..) => "echofield_terrain",
            };
            bus.add_ambience(
                name,
                Arc::clone(&self.sound),
                Arc::clone(&self.gains),
                looping,
                phase,
            )
        });
        if let Some(wet) = &self.wet {
            wet.set_speed(self.target.speed);
        }
    }

    fn respatialize(&self, backend: &AudioBackend) {
        let origin = from_upstream(self.target.origin).map(|v| v as f32);
        let max_distance = (self.target.range * JKA_UNITS_PER_METER as f32).max(1.0);
        let (full, attenuation) = match self.target.clip {
            Clip::Excitation(_) => (8.0 * JKA_UNITS_PER_METER as f32, 1.0 / max_distance),
            _ => (0.0, 1.0 / max_distance),
        };
        let spatial = spatialize_with_attenuation(
            origin,
            backend.listener,
            backend.separation,
            backend.jk2_mode,
            full,
            attenuation,
            false,
        );
        let volume = self.target.gain * backend.effects_volume;
        self.gains.set(spatial.stereo.map(|gain| gain * volume));
        self.gains.set_hrtf(
            spatial.mono * volume,
            spatial.direction,
            spatial.hrtf_spatializable,
        );
        self.gains.set_environment_source(origin, true);
        self.gains
            .ambience_gain_hf
            .store(self.target.gain_hf.max(1e-5).to_bits(), Ordering::Relaxed);
        self.gains.ambience_full.store(full.to_bits(), Ordering::Relaxed);
        self.gains
            .echo_max_distance
            .store(max_distance.to_bits(), Ordering::Relaxed);
    }

    fn set_paused(&self, paused: bool) {
        self.update_speed();
        if paused {
            self.dry.pause();
        } else {
            self.dry.play();
        }
        if let Some(wet) = &self.wet {
            if paused {
                wet.pause();
            } else {
                wet.play();
            }
        }
    }

    fn update_speed(&self) {
        if self.steam_audio_capable {
            // Keep direct and convolution sends on the same mixer clock.
            self.gains.doppler.store(self.target.speed.to_bits(), Ordering::Relaxed);
        } else { self.dry.set_speed(self.target.speed); }
        if let Some(wet) = &self.wet { wet.set_speed(self.target.speed); }
    }

    fn retire(self, backend: &AudioBackend) {
        backend.retire(self.dry, self.wet, &self.gains);
    }
}

#[derive(Default)]
pub(super) struct Ambience {
    loops: HashMap<u64, Playing>,
    events: Vec<Playing>,
    pub weather: Weather,
}

impl Ambience {
    pub(super) fn steam_gains(&self) -> impl Iterator<Item = &Arc<Gains>> {
        self.loops.values().chain(&self.events).filter(|v| v.steam_audio_capable).map(|v| &v.gains)
    }

    pub fn active(&self) -> usize {
        self.loops.len() + self.events.len()
    }

    /// `s_positionalAudioDebug`: where each soundscape source plays from.
    pub fn debug_voices(&self) -> Vec<super::AudioDebugSoundscape> {
        let describe = |playing: &Playing, looping: bool| super::AudioDebugSoundscape {
            origin: from_upstream(playing.target.origin).map(|v| v as f32),
            kind: match &playing.target.clip {
                Clip::Excitation(kind) => kind.name().to_owned(),
                Clip::Emitter(category, variant) => format!("emitter {category:?} {variant}"),
                Clip::Terrain(family, variant) => format!("terrain {family:?} {variant}"),
            },
            gain: playing.gains.hrtf().0,
            source_gain: playing.target.gain,
            range: playing.target.range * JKA_UNITS_PER_METER as f32,
            looping,
        };
        self.loops.values().map(|playing| describe(playing, true))
            .chain(self.events.iter().map(|playing| describe(playing, false)))
            .collect()
    }

    pub fn set_paused(&self, paused: bool) {
        for voice in self.loops.values().chain(&self.events) {
            voice.set_paused(paused);
        }
    }

    pub fn clear(&mut self, backend: &AudioBackend) {
        for (_, voice) in self.loops.drain() {
            voice.retire(backend);
        }
        for voice in self.events.drain(..) {
            voice.retire(backend);
        }
    }

    pub fn frame(&mut self, backend: &AudioBackend) {
        let Some(status) = &backend.eal_worker_status else {
            self.clear(backend);
            return;
        };
        if !backend.eal_enabled.load(Ordering::Relaxed)
            || !backend.echo_settings.enhancements
            || !status.running.load(Ordering::Acquire)
            || self.weather.submerged
        {
            self.clear(backend);
            if let Ok(mut scene) = status.ambience.try_lock() {
                scene.loops = None;
                scene.triggered.clear();
            }
            return;
        }
        if backend.rate == 0.0 {
            return;
        }
        let (loops, events) = if let Ok(mut latest) = status.ambience.try_lock() {
            (latest.loops.take(), std::mem::take(&mut latest.triggered))
        } else {
            (None, Default::default())
        };
        if let Some(targets) = loops {
            let mut targets = targets;
            targets.truncate(MAX_LOOPS);
            for (_, voice) in self
                .loops
                .extract_if(|id, _| !targets.iter().any(|request| request.voice.id == *id))
            {
                voice.retire(backend);
            }
            for request in targets {
                let id = request.voice.id;
                if let Some(playing) = self.loops.get_mut(&id) {
                    playing.target = request.voice;
                    if playing.wet.as_ref().is_none_or(|wet| !wet.is_playing()) {
                        let phase =
                            f64::from_bits(playing.gains.eal_position.load(Ordering::Acquire));
                        playing.attach(backend, true, phase.max(0.0) as usize);
                    }
                } else {
                    self.loops.insert(id, Playing::new(backend, request, true));
                }
            }
        }
        // Do not stop a native one-shot whose final PCM is still queued.
        for voice in &mut self.events {
            if voice.dry.empty() { if let Some(wet) = voice.wet.take() { wet.detach(); } }
        }
        self.events.retain(|voice| !voice.dry.empty());
        for request in events
            .into_iter()
            .take(MAX_TRIGGERED.saturating_sub(self.events.len()))
        {
            self.events.push(Playing::new(backend, request, false));
        }
        for voice in self.loops.values().chain(&self.events) {
            voice.respatialize(backend);
            voice.update_speed();
        }
    }
}
