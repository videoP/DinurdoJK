//! What vehicles sound like at the sea: ported from WakeSplashEffects `Source/WakeSounds.cs` ((c) 2026 Matt Chambers,
//! MIT, release-licenses/WakeSplashEffects-MIT.txt). A new splash sounds once, heard late by its distance; one kept up
//! feeds the hiss of the spray. The pour and the hiss are made from noise as there. Its boom is KSP's own sound, which
//! the reference does not ship: here it is Tidewater's recorded breakers.
use super::{gain, ClipDef, BANK};
use crate::audio::{AudioBackend, Listener, RegisteredSound, SoundOrigin, SoundRequest};
use crate::vehicle_fx::{WaterSound, WaterSoundKind};
use std::{collections::{HashMap, HashSet}, sync::{mpsc, Arc}, time::{Duration, Instant}};

const HISS: &str = "sound/japro/water/vehicle/hiss";
const POUR: &str = "sound/japro/water/vehicle/pour";
const SOUND_SPEED: f32 = 343.0;
const RATE: usize = 44_100;
/// Loudness (LUFS) of each at its strongest beside it, and about what the made clips have at full scale. Ours: the
/// reference sets its own against KSP's ship volume.
const BOOM_LUFS: f32 = -17.0;
const POUR_LUFS: f32 = -20.0;
const HISS_LUFS: f32 = -27.0;
const MADE_LUFS: f32 = -15.0;

struct Pending { since: Instant, origin: [f32; 3], breach: bool, volume: f32, pitch: f32, near: f32 }

pub(super) struct VehicleWaterSounds {
    /// The two pours and the hiss.
    clips: Option<[Arc<RegisteredSound>; 3]>,
    making: Option<mpsc::Receiver<Option<[Arc<RegisteredSound>; 3]>>>,
    /// A splash under way, by its vehicle and whether it is a breach.
    heard: HashMap<(u16, bool), Instant>,
    boomed: HashSet<(u16, bool)>,
    /// Each vehicle's last boom: when, how loud.
    shot: HashMap<u16, (Instant, f32)>,
    pending: Vec<Pending>,
    hiss_level: f32,
    hiss_target: f32,
    hiss_origin: [f32; 3],
    /// The loudest spray reported since the last update.
    spray: Option<(f32, [f32; 3])>,
    sprayed: Option<Instant>,
    random: u32,
}
impl Default for VehicleWaterSounds {
    fn default() -> Self {
        Self { clips: None, making: None, heard: HashMap::new(), boomed: HashSet::new(), shot: HashMap::new(), pending: Vec::new(), hiss_level: 0.0,
            hiss_target: 0.0, hiss_origin: [0.0; 3], spray: None, sprayed: None, random: 4127 }
    }
}

impl VehicleWaterSounds {
    /// Every splash forgotten and none to come.
    pub fn reset(&mut self) {
        *self = Self { clips: self.clips.take(), making: self.making.take(), random: self.random, ..Default::default() };
    }
    /// A vehicle has been at the water: its recordings are worth decoding.
    pub fn wanted(&self) -> bool { self.clips.is_some() || self.making.is_some() }

    /// `WakeSounds.Splash`.
    pub fn report(&mut self, sound: &WaterSound) {
        if !self.wanted() {
            let (send, receive) = mpsc::channel();
            if std::thread::Builder::new().name("vehicle-water-sounds".into()).spawn(move || { let _ = send.send(make_clips()); }).is_ok() {
                self.making = Some(receive);
            }
        }
        let now = Instant::now();
        let area = sound.size[0].max(0.2) * sound.size[1].max(0.2);
        let loud = (0.2 + 0.27 * ((sound.speed * sound.speed * area).max(1.0) / 50.0).log10()).clamp(0.0, 1.0);
        let hiss = loud * if sound.kind == WaterSoundKind::Spray { 0.6 } else { 0.9 };
        if self.spray.is_none_or(|(level, _)| hiss > level) { self.spray = Some((hiss, sound.origin)); }
        if sound.kind == WaterSoundKind::Spray { return; }
        let breach = sound.kind == WaterSoundKind::Breach;
        let key = (sound.vehicle, breach);
        // One sound per splash, the first time it is a real hit, until it has been quiet a moment.
        if self.heard.insert(key, now).is_none_or(|last| now.saturating_duration_since(last) > Duration::from_millis(600)) { self.boomed.remove(&key); }
        if self.boomed.contains(&key) || loud <= 0.02 || sound.speed < 3.0 { return; }
        // After one, another only once 3 s have passed or from a clearly harder hit.
        if self.shot.get(&sound.vehicle).is_some_and(|(at, last)| now.saturating_duration_since(*at) < Duration::from_secs(3) && loud < last + 0.15) { return; }
        self.shot.insert(sound.vehicle, (now, loud));
        self.boomed.insert(key);
        let size = area.sqrt();
        let pitch = (4.0 / size.max(0.5)).powf(0.17).clamp(0.55, 1.4) * (0.92 + 0.16 * unit(&mut self.random));
        self.pending.push(Pending { since: now, origin: sound.origin, breach, pitch, near: (3.0 * size).clamp(5.0, 200.0),
            volume: if breach { loud } else { (2.2 * loud).clamp(0.3, 2.0) * 0.5 } });
    }

    /// `WakeSounds.LateUpdate`. `recorded`: the clips of `BANK`.
    pub fn update(&mut self, recorded: &[Option<Arc<RegisteredSound>>], backend: &mut AudioBackend, listener: Listener, level: f32, dt: f32) {
        if let Some(made) = self.making.as_ref().and_then(|making| making.try_recv().ok()) {
            self.making = None;
            self.clips = made;
        }
        let now = Instant::now();
        let mut pending = std::mem::take(&mut self.pending);
        pending.retain(|p| {
            let (origin, metres) = placed(listener, p.origin);
            if now.saturating_duration_since(p.since).as_secs_f32() < metres / SOUND_SPEED { return true; }
            let random = unit(&mut self.random);
            let pick = if p.breach {
                self.clips.as_ref().map(|clips| (POUR, &clips[usize::from(random < 0.5)], gain(POUR_LUFS, MADE_LUFS)))
            } else { recording(recorded, random).map(|(def, clip)| (def.path, clip, gain(BOOM_LUFS, def.lufs))) };
            if let Some((path, clip, own)) = pick {
                let volume = own * p.volume * level * rolloff(p.near, metres);
                backend.play_water_shot(SoundRequest { qpath: path.into(), entity: 1023, channel: 0, origin }, Arc::clone(clip), volume, p.pitch, 4);
            }
            false
        });
        self.pending = pending;
        // The hiss: up fast, down over ~1.5 s once the spray stops. The spray is looked at 60 times a second, not every frame.
        if let Some((target, origin)) = self.spray.take() {
            (self.hiss_target, self.hiss_origin, self.sprayed) = (target, origin, Some(now));
        } else if self.sprayed.is_none_or(|at| now.saturating_duration_since(at) > Duration::from_millis(100)) { self.hiss_target = 0.0; }
        self.hiss_level = if self.hiss_target > self.hiss_level { self.hiss_level + (self.hiss_target - self.hiss_level) * (dt * 8.0).clamp(0.0, 1.0) }
            else { (self.hiss_level - dt * 0.6).max(self.hiss_target) };
        match self.clips.as_ref().filter(|_| self.hiss_level > 0.005) {
            Some([.., hiss]) => {
                let (origin, metres) = placed(listener, self.hiss_origin);
                backend.set_water_bed(HISS, origin, Arc::clone(hiss), gain(HISS_LUFS, MADE_LUFS) * self.hiss_level * level * rolloff(30.0, metres));
            }
            None => backend.stop_water_bed(HISS),
        }
        self.heard.retain(|_, last| now.saturating_duration_since(*last) < Duration::from_secs(5));
        self.shot.retain(|_, (at, _)| now.saturating_duration_since(*at) < Duration::from_secs(5));
        let heard = &self.heard;
        self.boomed.retain(|key| heard.contains_key(key));
    }
}

/// Unity's logarithmic rolloff: full up to `near` metres, then as 1 over the distance.
fn rolloff(near: f32, metres: f32) -> f32 { near / metres.max(near) }

/// The way a sound comes from, and how far off it is (m). JKA's own fade ends 37 m out, so the source is brought inside
/// its full-volume radius and `rolloff` fades it.
fn placed(listener: Listener, origin: [f32; 3]) -> (SoundOrigin, f32) {
    const NEAR: f32 = 200.0;
    let away: [f32; 3] = std::array::from_fn(|i| origin[i] - listener.origin[i]);
    let distance = away.iter().map(|v| v * v).sum::<f32>().sqrt();
    let share = (NEAR / distance.max(1.0)).min(1.0);
    (SoundOrigin::Fixed(std::array::from_fn(|i| listener.origin[i] + away[i] * share)), distance / crate::ocean::OCEAN_UNITS_PER_METER)
}

/// One of the recorded breakers, or until they are decoded a small splash.
fn recording(clips: &[Option<Arc<RegisteredSound>>], random: f32) -> Option<(&'static ClipDef, &Arc<RegisteredSound>)> {
    ["crash", "splash"].into_iter().find_map(|kind| {
        let ready: Vec<_> = BANK.iter().zip(clips).filter(|(def, _)| def.kind == kind).filter_map(|(def, clip)| Some((def, clip.as_ref()?))).collect();
        ready.get((random * ready.len() as f32) as usize).copied()
    })
}

fn unit(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / 16_777_216.0
}

fn make_clips() -> Option<[Arc<RegisteredSound>; 3]> {
    let mut random = 4127;
    let clip = |samples, peak| Some(Arc::new(RegisteredSound::from_mono(samples, RATE as u32)?.normalized(peak)));
    Some([clip(pour(&mut random, 3.5), 0.8)?, clip(pour(&mut random, 3.0), 0.8)?, clip(hiss(&mut random, 3.0), 0.5)?])
}

/// `MakePour`: band-passed noise (~300-2500 Hz) swelling over ~0.4 s, fluttering, dying over the rest.
fn pour(random: &mut u32, seconds: f32) -> Vec<f32> {
    let n = (seconds * RATE as f32) as usize;
    let (mut lo, mut hi, mut flutter, mut to) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (fade_in, fade_out) = (RATE / 100, RATE / 2);
    (0..n).map(|i| {
        let t = i as f32 / RATE as f32;
        hi += 0.30 * (unit(random) * 2.0 - 1.0 - hi);
        lo += 0.042 * (hi - lo);
        if i % 2205 == 0 { to = unit(random); }
        flutter += 0.0008 * (to - flutter);
        let envelope = (t / 0.4).min(1.0) * (-(t - 0.5).max(0.0) / 1.1).exp();
        let ends = (i as f32 / fade_in as f32).min(1.0) * ((n - 1 - i) as f32 / fade_out as f32).min(1.0);
        (hi - lo) * envelope * (0.6 + 0.8 * flutter) * ends
    }).collect()
}

/// `MakeHiss`: high-passed noise, gently wavering, its ends crossfaded so that it loops without a seam.
fn hiss(random: &mut u32, seconds: f32) -> Vec<f32> {
    let (n, over) = ((seconds * RATE as f32) as usize, RATE / 4);
    let (mut low, mut waver, mut to) = (0.0f32, 0.5f32, 0.5f32);
    let mut noise: Vec<f32> = (0..n + over).map(|i| {
        let white = unit(random) * 2.0 - 1.0;
        low += 0.15 * (white - low);
        if i % 4410 == 0 { to = 0.6 + 0.4 * unit(random); }
        waver += 0.0005 * (to - waver);
        (white - low) * waver
    }).collect();
    for i in 0..over {
        let t = i as f32 / over as f32;
        noise[i] = noise[n + i] * (1.0 - t) + noise[i] * t;
    }
    noise.truncate(n);
    noise
}
