//! Water and marine wildlife recordings and soundscape envelopes. The audio backend owns
//! playback; this module only selects clips and submits bounded control updates.
//! Adapted from Tidewater SoundScape.js / soundBank.js (MIT; see
//! tidewater-water-soundscape.LICENSE).
use crate::audio::{AudioBackend, Listener, RegisteredSound, SoundAssets, SoundDecodeResult, SoundOrigin, SoundRequest};
use jka_movement::{CollisionWorld, TraceWorld, ENTITY_NONE};
use std::{collections::HashMap, sync::{Arc, mpsc}, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterSoundSettings {
    pub enabled: bool,
    pub ocean: f32,
    pub underwater: f32,
    pub movement: f32,
    pub surf: f32,
}
impl Default for WaterSoundSettings {
    fn default() -> Self { Self { enabled: true, ocean: 1.0, underwater: 1.0, movement: 1.0, surf: 1.0 } }
}
struct ClipDef { kind: &'static str, path: &'static str, lufs: f32 }
const BANK: &[ClipDef] = &[
    BUBBLES,
    ClipDef { kind: "surf_far", path: "sound/japro/water/ambience/surf_far.ogg", lufs: -23.0 },
    ClipDef { kind: "pier_lap", path: "sound/japro/water/ambience/pier_lap.ogg", lufs: -30.7 },
    ClipDef { kind: "step_water", path: "sound/japro/water/wading/step_water_01.ogg", lufs: -17.5 },
    ClipDef { kind: "step_water", path: "sound/japro/water/wading/step_water_02.ogg", lufs: -16.0 },
    ClipDef { kind: "step_water", path: "sound/japro/water/wading/step_water_03.ogg", lufs: -19.5 },
    ClipDef { kind: "step_water", path: "sound/japro/water/wading/step_water_04.ogg", lufs: -23.0 },
    ClipDef { kind: "step_water", path: "sound/japro/water/wading/step_water_05.ogg", lufs: -14.9 },
    ClipDef { kind: "swim", path: "sound/japro/water/swimming/swim_01.ogg", lufs: -18.5 },
    ClipDef { kind: "swim", path: "sound/japro/water/swimming/swim_02.ogg", lufs: -21.2 },
    ClipDef { kind: "swim", path: "sound/japro/water/swimming/swim_03.ogg", lufs: -15.6 },
    ClipDef { kind: "swim", path: "sound/japro/water/swimming/swim_04.ogg", lufs: -23.2 },
    ClipDef { kind: "uw_swim", path: "sound/japro/water/underwater/uw_swim_01.ogg", lufs: -16.0 },
    ClipDef { kind: "uw_swim", path: "sound/japro/water/underwater/uw_swim_02.ogg", lufs: -23.9 },
    ClipDef { kind: "uw_swim", path: "sound/japro/water/underwater/uw_swim_03.ogg", lufs: -25.6 },
    ClipDef { kind: "uw_swim", path: "sound/japro/water/underwater/uw_swim_04.ogg", lufs: -18.6 },
    ClipDef { kind: "submerge", path: "sound/japro/water/transitions/submerge_01.ogg", lufs: -24.7 },
    ClipDef { kind: "submerge", path: "sound/japro/water/transitions/submerge_02.ogg", lufs: -26.6 },
    ClipDef { kind: "emerge", path: "sound/japro/water/transitions/emerge_01.ogg", lufs: -18.8 },
    ClipDef { kind: "splash", path: "sound/japro/water/splash/splash_01.ogg", lufs: -19.0 },
    ClipDef { kind: "splash", path: "sound/japro/water/splash/splash_02.ogg", lufs: -18.0 },
    ClipDef { kind: "splash", path: "sound/japro/water/splash/splash_03.ogg", lufs: -14.1 },
    ClipDef { kind: "splash", path: "sound/japro/water/splash/splash_04.ogg", lufs: -15.5 },
];
const BUBBLES: ClipDef = ClipDef {
    kind: "bubbles", path: crate::audio::UNDERWATER_LOOP, lufs: -35.0,
};
const FAR: &str = "sound/japro/water/ambience/surf_far.ogg";
const LAP: &str = "sound/japro/water/ambience/pier_lap.ogg";
fn db(v: f32) -> f32 { 10.0_f32.powf(v / 20.0) }
fn gain(target: f32, lufs: f32) -> f32 { db(target - lufs) }
fn distance(a: [f32;3], b: [f32;3]) -> f32 { a.iter().zip(b).map(|(a,b)| (a-b).powi(2)).sum::<f32>().sqrt() }

pub(super) struct WaterSoundscape {
    pub settings: WaterSoundSettings,
    pub marine: super::marine_audio::MarineAudio,
    bed_origin: Option<(u16, [f32; 3])>,
    clips: Vec<Option<Arc<RegisteredSound>>>,
    next: usize,
    pending: Option<(usize, mpsc::Receiver<SoundDecodeResult>)>,
    serial: u32,
    previous: Option<(u16, [f32;3], bool)>,
    last_shore: Option<Instant>,
    last_bed: Option<Instant>,
    levels: [f32; 3],
    transitions: HashMap<u16, (Instant, bool)>,
    shore: Option<([f32;3], f32, f32)>,
}
impl Default for WaterSoundscape {
    fn default() -> Self { Self { settings: Default::default(), marine: Default::default(), bed_origin: None, clips: vec![None; BANK.len()], next: 0, pending: None, serial: 0, previous: None, last_shore: None, last_bed: None, levels: [0.0;3], transitions: HashMap::new(), shore: None } }
}
impl WaterSoundscape {
    pub fn reset(&mut self) { self.marine = Default::default(); self.bed_origin = None; self.previous = None; self.last_shore = None; self.last_bed = None; self.levels = [0.0;3]; self.transitions.clear(); self.shore = None; }
    pub fn retry(&mut self) { self.next = 0; self.pending = None; self.clips.fill(None); self.reset(); }
    pub fn ready(&self, kind: &str) -> bool {
        BANK.iter().zip(&self.clips).any(|(def, clip)| def.kind == kind && clip.is_some())
    }
    fn poll(&mut self, assets: &mut SoundAssets) {
        if let Some((i, rx)) = self.pending.take() {
            match rx.try_recv() {
                Ok(result) => { assets.queue_predecoded([result]); self.clips[i] = assets.register(BANK[i].path).ok(); }
                Err(mpsc::TryRecvError::Empty) => { self.pending = Some((i, rx)); return; }
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
        if self.next >= BANK.len() { return; }
        let i = self.next;
        self.next += 1;
        if let Some(job) = assets.stage_decode(BANK[i].path) {
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new().name("water-sound-decode".into()).spawn(move || { let _ = tx.send(job.decode()); }).is_ok() {
                self.pending = Some((i, rx));
            }
        } else { self.clips[i] = assets.register(BANK[i].path).ok(); }
    }
    fn bed(&self, backend: &mut AudioBackend, path: &str, origin: SoundOrigin, volume: f32) {
        if volume <= 0.0001 { backend.stop_water_bed(path); return; }
        if let Some((_, Some(sound))) = BANK.iter().zip(&self.clips).find(|(def, _)| def.path == path) {
            backend.set_water_bed(path, origin, Arc::clone(sound), volume);
        }
    }
    pub fn shot(&mut self, backend: &mut AudioBackend, kind: &str, entity: u16, origin: SoundOrigin, strength: f32) -> bool {
        let bank_kind = if kind == "soft_splash" { "swim" } else { kind };
        if !self.settings.enabled || !self.ready(bank_kind) { return false; }
        if matches!(kind, "submerge" | "emerge") {
            let entering = kind == "submerge";
            let now = Instant::now();
            if self.transitions.get(&entity).is_some_and(|(last, was_entering)| *was_entering == entering && now.saturating_duration_since(*last) < Duration::from_millis(350)) { return true; }
            // Entity numbers are bounded by the protocol. Camera and server
            // water events share this gate so they cannot double-play a transition.
            if entity < 1024 { self.transitions.insert(entity, (now, entering)); }
        }
        if self.settings.movement <= 0.0 { return true; }
        // Stable inexpensive pseudo-random sequence, independent of frame rate.
        self.serial = self.serial.wrapping_add(1);
        let mut x = self.serial.wrapping_mul(0x9e3779b9) ^ u32::from(entity).wrapping_mul(0x85ebca6b);
        x ^= x >> 16; x = x.wrapping_mul(0x7feb352d); x ^= x >> 15;
        let n = BANK.iter().zip(&self.clips).filter(|(d,s)| d.kind == bank_kind && s.is_some()).count();
        let Some((def, Some(sound))) = BANK.iter().zip(&self.clips).filter(|(d,s)| d.kind == bank_kind && s.is_some()).nth(x as usize % n) else { return false; };
        let random = (x >> 8 & 255) as f32 / 255.0;
        let jitter = (random - 0.5) * 3.0;
        let s = strength.clamp(0.0, 1.0);
        let (target, pitch, limit) = match kind {
            "step_water" => (-56.0 + jitter, 0.94 + random * 0.12, 3),
            "uw_swim" => (-43.0 + jitter, 0.90 + random * 0.20, 2),
            "soft_splash" => (-38.0 + s * 6.0, 0.90 + random * 0.10, 3),
            "swim" => (-43.0 + jitter, 0.92 + random * 0.16, 2),
            "splash" => (-30.0 - (1.0 - s) * 8.0, 0.95 + random * 0.10, 3),
            "submerge" => (-36.0, 0.95 + random * 0.10, 2),
            "emerge" => (-38.0, 0.95 + random * 0.10, 2),
            _ => return false,
        };
        // Tidewater compensates mono -> stereo by -3 dB; preserve the
        // recorded LUFS relationship while respecting the game's effects gain.
        let volume = gain(target - 3.0, def.lufs) * self.settings.movement;
        backend.play_water_shot(SoundRequest { qpath: def.path.into(), entity, channel: 0, origin }, Arc::clone(sound), volume, pitch, limit);
        true
    }
    pub fn update(&mut self, assets: &mut SoundAssets, backend: &mut AudioBackend, listener: Listener,
        depth: Option<f32>, oceans: &[([f32;3], [f32;3], f32)], collision: Option<&mut CollisionWorld>) {
        if !self.settings.enabled { return; }
        self.poll(assets);
        if backend.rate() == 0.0 { return; }
        let wet = depth.is_some();
        if !wet && self.previous.is_some_and(|(_, _, was_wet)| was_wet) {
            backend.stop_marine_shots();
        }
        self.marine.poll(assets, backend, self.settings, wet);
        let deep = (depth.unwrap_or(0.0) / 12.0).clamp(0.0, 1.0);
        let unit = crate::ocean::OCEAN_UNITS_PER_METER;
        if let Some((entity, origin, was_wet)) = self.previous {
            if entity == listener.entity && distance(origin, listener.origin) < 10.0 * unit && wet != was_wet {
                self.shot(backend, if wet { "submerge" } else { "emerge" }, entity, SoundOrigin::Local, 1.0);
            }
        }
        self.previous = Some((listener.entity, listener.origin, wet));
        let now = Instant::now();
        let dt = self.last_bed.map_or(0.05, |t| now.saturating_duration_since(t).as_secs_f32());
        if dt < 0.05 { return; }
        self.last_bed = Some(now);
        // Measure movement at the bed update cadence. Ignore view changes,
        // teleports and the first sample after entering water.
        let swim = self.bed_origin.filter(|(id, _)| *id == listener.entity)
            .map(|(_, p)| distance(p, listener.origin) / (dt * unit))
            .filter(|speed| *speed < 18.0).unwrap_or(0.0);
        self.bed_origin = wet.then_some((listener.entity, listener.origin));
        let moving = ((swim - 0.3) / 3.0).clamp(0.0, 1.0) * self.settings.movement;
        let target = if wet {
            gain(-46.0 + deep * 2.0 + moving * 6.0, BUBBLES.lufs) * self.settings.underwater
        } else { 0.0 };
        // Upstream beds use a half-second envelope; avoid restarting at each
        // tiny wave crossing and do not ramp the recorded loop itself twice.
        self.levels[0] += (target - self.levels[0]) * (1.0 - (-dt / 0.5).exp());
        self.bed(backend, BUBBLES.path, SoundOrigin::Local, self.levels[0]);
        // The original island has an authored shore distance and a pier.
        // For arbitrary maps, sample the existing ocean footprint + BSP at
        // 2 Hz rather than inventing a fixed beach or GPU readback.
        if self.last_shore.is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(500)) {
            self.last_shore = Some(now);
            self.shore = if self.settings.ocean > 0.0 || self.settings.surf > 0.0 {
                collision.and_then(|world| nearest_shore(world, oceans, listener.origin))
            } else { None };
        }
        if let Some((p, metres, shallow)) = self.shore {
            let d = distance(p, listener.origin).max(1.0);
            let origin: [f32; 3] = std::array::from_fn(|i| listener.origin[i] + (p[i]-listener.origin[i]) * (40.0 * unit / d).min(1.0));
            // Source is above the surface, even when the listener is submerged.
            let origin = SoundOrigin::Fixed([origin[0], origin[1], p[2]+0.1*unit]);
            let far = gain(-31.0, -23.0) * 1.25 / (1.0 + metres/200.0) * self.settings.ocean;
            self.levels[1] += (far - self.levels[1]) * (1.0 - (-dt/0.5).exp());
            self.bed(backend, FAR, origin, self.levels[1]);
            // Upstream pier loop, used here only as a quiet generic shallow
            // coast lap; arbitrary maps do not have Tidewater's pier metadata.
            let lap = gain(-32.0,-30.7) * shallow * (1.0-metres/12.0).clamp(0.0,1.0) * self.settings.surf;
            self.levels[2] += (lap-self.levels[2]) * (1.0-(-dt/0.6).exp());
            self.bed(backend, LAP, SoundOrigin::Fixed([p[0],p[1],p[2]+0.1*unit]), self.levels[2]);
        } else {
            self.levels[1] = 0.0; self.levels[2] = 0.0;
            backend.stop_water_bed(FAR); backend.stop_water_bed(LAP);
        }
    }
}

/// A bounded approximation for authored/promoted oceans: search eight rays
/// for wet/dry transitions in the collision world and ocean footprint. No collision work on the audio callback.
fn nearest_shore(world: &mut CollisionWorld, oceans: &[([f32;3], [f32;3], f32)], eye: [f32;3]) -> Option<([f32;3], f32, f32)> {
    let u = crate::ocean::OCEAN_UNITS_PER_METER;
    let mut best: Option<([f32;3], f32, f32)> = None;
    for &(lo, hi, z) in oceans.iter().filter(|(lo, hi, z)| {
        eye[0] >= lo[0]-200.0*u && eye[0] <= hi[0]+200.0*u && eye[1] >= lo[1]-200.0*u && eye[1] <= hi[1]+200.0*u && (eye[2]-*z).abs() < 200.0*u
    }).take(4) {
        let wet = |w: &mut CollisionWorld, x: f32, y: f32| {
            let contents = w.point_contents([x,y,z-0.2*u], ENTITY_NONE);
            (contents & 1 == 0) && (contents & 4 != 0 || (x>=lo[0] && x<=hi[0] && y>=lo[1] && y<=hi[1]))
        };
        for i in 0..8 {
            let theta = i as f32 * std::f32::consts::TAU/8.0;
            let (dy,dx) = theta.sin_cos();
            let mut last = 0.0;
            let mut prev = wet(world,eye[0],eye[1]);
            for r in [3.0, 10.0, 25.0, 60.0, 120.0, 200.0] {
                let x=eye[0]+dx*r*u; let y=eye[1]+dy*r*u;
                let next=wet(world,x,y);
                if next != prev {
                    let (mut a,mut b)=(last,r);
                    for _ in 0..6 { let m=(a+b)*0.5; if wet(world,eye[0]+dx*m*u,eye[1]+dy*m*u)==prev {a=m;} else {b=m;} }
                    let m=(a+b)*0.5;
                    let p=[eye[0]+dx*m*u,eye[1]+dy*m*u,z];
                    let d=distance(p,eye)/u;
                    if best.is_none_or(|(_,old,_)| d<old) {
                        let water_side=if prev {a} else {b};
                        let px=eye[0]+dx*water_side*u;let py=eye[1]+dy*water_side*u;
                        let shallow=if world.point_contents([px,py,z-2.0*u],ENTITY_NONE)&1!=0 {1.0} else {0.3};
                        best=Some((p,d,shallow));
                    }
                    break;
                }
                prev=next; last=r;
            }
        }
    }
    best
}
