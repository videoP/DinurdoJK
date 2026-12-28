//! Positional wildlife. Decode short effects once through the SFX cache. Long
//! group recordings use a different 15 s window for each encounter.
use super::water_soundscape::WaterSoundSettings;
use crate::audio::{AudioBackend, RegisteredSound, SoundAssets, SoundDecodeResult, SoundOrigin, SoundRequest};
use crate::renderer::{MarineCue, MarineSound};
use std::sync::{mpsc, Arc};

#[derive(Clone, Copy)]
struct Recording {
    path: &'static str,
    lufs: f32,
    long: bool,
}

fn clip(path: &'static str, lufs: f32) -> Recording {
    Recording { path, lufs, long: false }
}

fn excerpt(path: &'static str, lufs: f32) -> Recording {
    Recording { path, lufs, long: true }
}

// Integrated LUFS measured on the packed mono Vorbis recordings.
fn choose(cue: MarineCue, random: u32, last: &str) -> Recording {
    use MarineCue::*;
    let choices: &[Recording] = match cue {
        Dash => &[
            clip("sound/marine/ch_genericmedium_headfast_layer1__s4-891.ogg", -32.9),
        ],
        Turtle => &[
            clip("sound/marine/ch_turtle_roll__s4-867.ogg", -24.7),
        ],
        SquidSpray => &[
            clip("sound/marine/ch_vampiresquid_spray__s4-951.ogg", -16.4),
        ],
        Wake => &[
            clip("sound/marine/crtr_body_medium_wakelayer__s4-819.ogg", -30.1),
        ],
        Octopus => &[
            clip("sound/marine/crtr_octopus_flee__s8-153.ogg", -35.3),
        ],
        Splash => &[
            clip("sound/marine/crtr_singlesplash_light__s2-197.ogg", -37.3),
        ],
        WhaleSquid => &[
            clip("sound/marine/crtr_whale_squid_collision__s10-267.ogg", -16.5),
        ],
        Dolphin => &[
            clip("sound/marine/dolphin_clicks__s7-95.ogg", -44.6),
            excerpt("sound/marine/dolphin_group1__s4-824.ogg", -34.8),
            excerpt("sound/marine/dolphin_group2__res-2013.ogg", -30.8),
        ],
        Humpback => &[
            clip("sound/marine/humpback_noise__res-2050.ogg", -12.5),
            excerpt("sound/marine/humpback_song1__res-2064.ogg", -15.6),
            excerpt("sound/marine/humpback_song1wav__s4-723.ogg", -17.8),
            excerpt("sound/marine/humpback_song2__res-1996.ogg", -16.1),
            excerpt("sound/marine/humpback_song3__res-1995.ogg", -14.9),
            excerpt("sound/marine/humpback_song4__res-2014.ogg", -16.4),
            excerpt("sound/marine/humpback_song5__res-2061.ogg", -19.8),
            excerpt("sound/marine/humpback_song6__res-2018.ogg", -17.4),
            excerpt("sound/marine/humpback_song7__res-2016.ogg", -13.3),
            clip("sound/marine/sfx-009_humpback_c__s8-196.ogg", -30.1),
            excerpt("sound/marine/whalec_deep__s4-879.ogg", -13.1),
        ],
        GiantSquid => &[
            clip("sound/marine/moment_giantsquid_surprise__s10-252.ogg", -17.4),
        ],
        Orca => &[
            excerpt("sound/marine/orca_group1__res-2012.ogg", -14.9),
            clip("sound/marine/orca_solo1__res-2009.ogg", -32.7),
        ],
        SpermWhale => &[
            clip("sound/marine/sfx-006_sperm_whale_male_alt__s10-270.ogg", -13.3),
            clip("sound/marine/sfx-p05_sperm_whale_b_low_pass_filter__s8-173.ogg", -26.8),
            clip("sound/marine/sfx-p06_sperm_whale_a_low_pass_filter__s4-703.ogg", -24.8),
            clip("sound/marine/sperm_whale_phrases_0__s10-302.ogg", -17.7),
            clip("sound/marine/sperm_whale_phrases_10__s4-994.ogg", -12.3),
            clip("sound/marine/sperm_whale_phrases_11__s4-789.ogg", -12.7),
            clip("sound/marine/sperm_whale_phrases_12__s4-683.ogg", -12.2),
            clip("sound/marine/sperm_whale_phrases_13__s4-752.ogg", -13.5),
            clip("sound/marine/sperm_whale_phrases_14__s4-909.ogg", -12.0),
            clip("sound/marine/sperm_whale_phrases_15__s4-775.ogg", -13.2),
            clip("sound/marine/sperm_whale_phrases_16__s4-802.ogg", -12.7),
            clip("sound/marine/sperm_whale_phrases_2__s10-269.ogg", -13.9),
            clip("sound/marine/sperm_whale_phrases_6__s10-247.ogg", -13.6),
            clip("sound/marine/sperm_whale_phrases_8__s4-944.ogg", -12.0),
            clip("sound/marine/sperm_whale_phrases_9__s4-964.ogg", -13.3),
            clip("sound/marine/spermwhale_buzz1__res-2033.ogg", -36.1),
            clip("sound/marine/spermwhale_buzz2__s10-282.ogg", -34.5),
            excerpt("sound/marine/spermwhale_clicks1__res-2006.ogg", -28.1),
            clip("sound/marine/spermwhale_clicks2__res-2034.ogg", -28.1),
            excerpt("sound/marine/spermwhale_clicks3__s10-256.ogg", -35.2),
            excerpt("sound/marine/spermwhale_clicks3__s7-89.ogg", -25.7),
            clip("sound/marine/spermwhale_clicks4__s7-85.ogg", -26.1),
            excerpt("sound/marine/spermwhale_coda1__s4-714.ogg", -29.5),
            excerpt("sound/marine/spermwhale_coda1__s4-946.ogg", -36.8),
            clip("sound/marine/spermwhale_coda2__s4-727.ogg", -21.5),
            excerpt("sound/marine/spermwhale_coda3__res-2067.ogg", -23.1),
            excerpt("sound/marine/spermwhale_codagroup1__res-2024.ogg", -25.3),
            clip("sound/marine/spermwhale_playback__s7-40.ogg", -26.4),
        ],
        CalfDive => &[
            excerpt("sound/marine/spermwhale_babydive__s4-912.ogg", -31.7),
        ],
    };
    let mut i = random as usize % choices.len();
    if choices[i].path == last { i = (i + 1) % choices.len(); }
    choices[i]
}

enum Decoded {
    Short(SoundDecodeResult),
    Window(Result<Arc<RegisteredSound>, String>),
}

struct Pending {
    event: MarineSound,
    recording: Recording,
    rx: mpsc::Receiver<Decoded>,
}

#[derive(Default)]
pub(super) struct MarineAudio {
    pending: Option<Pending>,
    serial: u32,
    last_call: &'static str,
}

fn level(settings: WaterSoundSettings, cue: MarineCue) -> (f32, f32) {
    use MarineCue::*;
    match cue {
        Dolphin | Humpback | SpermWhale | CalfDive | Orca => (settings.underwater, -37.0),
        Wake | Dash | Turtle => (settings.movement, -40.0),
        _ => (settings.movement, -36.0),
    }
}

impl MarineAudio {
    pub fn request(&mut self, assets: &mut SoundAssets, backend: &mut AudioBackend,
        settings: WaterSoundSettings, event: MarineSound) {
        if self.pending.is_some() || backend.rate() == 0.0 || level(settings, event.cue).0 <= 0.0 { return; }
        self.serial = self.serial.wrapping_mul(1664525).wrapping_add(1013904223);
        let variant = self.serial;
        let recording = choose(event.cue, variant >> 8, self.last_call);
        if matches!(event.cue, MarineCue::Dolphin | MarineCue::Humpback | MarineCue::SpermWhale | MarineCue::Orca) {
            self.last_call = recording.path;
        }
        let job = if recording.long { assets.stage_marine_excerpt(recording.path) }
            else { assets.stage_decode(recording.path) };
        if let Some(job) = job {
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new().name("marine-audio".into()).spawn(move || {
                let decoded = if recording.long {
                    Decoded::Window(job.marine_excerpt(variant))
                } else { Decoded::Short(job.decode()) };
                let _ = tx.send(decoded);
            }).is_ok() {
                self.pending = Some(Pending { event, recording, rx });
            }
        } else if !recording.long {
            if let Ok(sound) = assets.register(recording.path) {
                play(backend, settings, event, recording, sound);
            }
        }
    }

    pub fn poll(&mut self, assets: &mut SoundAssets, backend: &mut AudioBackend,
        settings: WaterSoundSettings, wet: bool) {
        let Some(pending) = self.pending.take() else { return };
        let sound = match pending.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => { self.pending = Some(pending); return; }
            Err(mpsc::TryRecvError::Disconnected) => return,
            Ok(Decoded::Short(result)) => {
                assets.queue_predecoded([result]);
                assets.register(pending.recording.path)
            }
            Ok(Decoded::Window(sound)) => sound,
        };
        if let Ok(sound) = sound {
            if wet || pending.event.cue == MarineCue::Splash {
                play(backend, settings, pending.event, pending.recording, sound);
            }
        }
    }
}

fn play(backend: &mut AudioBackend, settings: WaterSoundSettings, event: MarineSound,
    recording: Recording, sound: Arc<RegisteredSound>) {
    let (slider, target) = level(settings, event.cue);
    let volume = 10.0_f32.powf((target - recording.lufs) / 20.0).min(1.0)
        * slider * event.strength.clamp(0.0, 1.0);
    if volume <= 0.0001 { return; }
    let request = SoundRequest {
        qpath: recording.path.into(), entity: 1023, channel: 0, origin: SoundOrigin::Fixed(event.origin),
    };
    backend.play_water_shot(request, sound, volume, 1.0, 2);
}
