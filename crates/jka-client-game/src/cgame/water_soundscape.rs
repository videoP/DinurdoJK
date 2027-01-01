//! Water and marine wildlife recordings and soundscape envelopes. The audio backend owns
//! playback; this module only selects clips and submits bounded control updates.
//! Adapted from Tidewater SoundScape.js / soundBank.js (MIT; see
//! tidewater-water-soundscape.LICENSE). The open-sea ocean and wind beds are
//! GodotOceanWaves' (MIT; see tidewater-open-sea.LICENSE).
#[path = "vehicle_water_sounds.rs"]
mod vehicle;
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
    // Decoded only once a Tidewater sea asks for them (`poll`).
    ClipDef { kind: "ocean_loop", path: OCEAN, lufs: -34.9 },
    ClipDef { kind: "wind_loop", path: WIND, lufs: -27.7 },
    // And these once a vehicle has been at its water.
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_01.ogg", lufs: -13.0 },
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_02.ogg", lufs: -13.4 },
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_03.ogg", lufs: -14.1 },
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_04.ogg", lufs: -17.0 },
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_05.ogg", lufs: -13.0 },
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_06.ogg", lufs: -14.0 },
    ClipDef { kind: "crash", path: "sound/japro/water/surf/surf_crash_07.ogg", lufs: -12.7 },
];
const OPEN_SEA_CLIPS: usize = 2;
const VEHICLE_CLIPS: usize = 7;
const OCEAN: &str = crate::audio::OPEN_SEA_LOOPS[0];
const WIND: &str = crate::audio::OPEN_SEA_LOOPS[1];
const BUBBLES: ClipDef = ClipDef {
    kind: "bubbles", path: crate::audio::UNDERWATER_LOOP, lufs: -35.0,
};
const FAR: &str = "sound/japro/water/ambience/surf_far.ogg";
const LAP: &str = "sound/japro/water/ambience/pier_lap.ogg";
fn db(v: f32) -> f32 { 10.0_f32.powf(v / 20.0) }
fn gain(target: f32, lufs: f32) -> f32 { db(target - lufs) }
/// GodotOceanWaves main.gd `_physics_process`: the ocean and wind players' `volume_db`
/// over the wind speed summed across the wave spectra, here one speed for each.
fn open_sea_db(winds: [f32; 2]) -> [f32; 2] {
    let [ocean, wind] = winds.map(|speed| (speed / 15.0).min(1.0));
    [-30.0 + 45.0 * ocean, 5.0 - 35.0 * wind]
}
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
    levels: [f32; 5],
    /// Wind speeds (m/s) of the Tidewater sea's ocean and wind loops; none without one.
    pub sea_winds: Option<[f32; 2]>,
    /// Promoted water (JKA minimum, maximum, height), largest first.
    pub sea_pools: Vec<([f32;3], [f32;3], f32)>,
    /// How much open sea surrounds the listener, 0..1.
    sea: f32,
    transitions: HashMap<u16, (Instant, bool)>,
    shore: Option<([f32;3], f32, f32)>,
    /// The lake heard (`nearest_lake`), and where its lapping last came from.
    lake: Option<Lake>,
    lap_origin: [f32;3],
    vehicle: vehicle::VehicleWaterSounds,
    last_vehicle: Option<Instant>,
}
impl Default for WaterSoundscape {
    fn default() -> Self { Self { settings: Default::default(), marine: Default::default(), bed_origin: None, clips: vec![None; BANK.len()], next: 0, pending: None, serial: 0, previous: None, last_shore: None, last_bed: None, levels: [0.0;5], sea_winds: None, sea_pools: Vec::new(), sea: 0.0, transitions: HashMap::new(), shore: None, lake: None, lap_origin: [0.0;3], vehicle: Default::default(), last_vehicle: None } }
}
impl WaterSoundscape {
    pub fn reset(&mut self) { self.marine = Default::default(); self.bed_origin = None; self.previous = None; self.last_shore = None; self.last_bed = None; self.levels = [0.0;5]; self.sea = 0.0; self.transitions.clear(); self.shore = None; self.lake = None; self.vehicle.reset(); }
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
        let vehicles = BANK.len() - VEHICLE_CLIPS;
        if self.next >= BANK.len() || (self.next >= vehicles - OPEN_SEA_CLIPS && self.sea_winds.is_none())
            || (self.next >= vehicles && !self.vehicle.wanted()) { return; }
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
    pub fn report_vehicles(&mut self, sounds: &[crate::vehicle_fx::WaterSound]) {
        if self.settings.enabled { for sound in sounds { self.vehicle.report(sound); } }
    }
    pub fn update(&mut self, assets: &mut SoundAssets, backend: &mut AudioBackend, listener: Listener,
        depth: Option<f32>, oceans: &[([f32;3], [f32;3], f32)], mut collision: Option<&mut CollisionWorld>) {
        if !self.settings.enabled { return; }
        self.poll(assets);
        if backend.rate() == 0.0 { return; }
        let wet = depth.is_some();
        if !wet && self.previous.is_some_and(|(_, _, was_wet)| was_wet) {
            backend.stop_marine_shots();
        }
        self.marine.poll(assets, backend, self.settings, wet);
        let seconds = self.last_vehicle.replace(Instant::now()).map_or(0.0, |last| last.elapsed().as_secs_f32().min(0.1));
        if self.vehicle.wanted() { self.vehicle.update(&self.clips, backend, listener, self.settings.movement, seconds); }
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
                collision.as_deref_mut().and_then(|world| nearest_shore(world, oceans, true, listener.origin))
            } else { None };
            self.sea = if self.sea_winds.is_some() && self.settings.ocean > 0.0 {
                collision.as_deref_mut().map_or(0.0, |world| open_sea(world, oceans, true, listener.origin)
                    .max(open_sea(world, &self.sea_pools, false, listener.origin)))
            } else { 0.0 };
            self.lake = if self.settings.surf > 0.0 {
                collision.and_then(|world| nearest_lake(world, &self.sea_pools, listener.origin))
            } else { None };
        }
        // Godot plays both beds head-locked; they fade out only as the sea is left behind.
        let beds = self.sea_winds.map_or([0.0; 2], |winds| open_sea_db(winds)
            .map(|level| db(level) * self.sea * self.settings.ocean));
        for (i, (path, target)) in [OCEAN, WIND].into_iter().zip(beds).enumerate() {
            let level = &mut self.levels[3 + i];
            *level += (target - *level) * (1.0 - (-dt/0.5).exp());
            let level = *level;
            self.bed(backend, path, SoundOrigin::Local, level);
        }
        // Upstream pier loop: a quiet lap at an authored ocean's shallow coast, and over
        // the whole of a lake. A pool the open-sea beds already fill does not lap as well.
        let coast = self.shore.map_or(0.0, |(_, metres, shallow)| shallow * (1.0-metres/12.0).clamp(0.0,1.0));
        let lake = self.lake.map_or(0.0, |lake| (1.0-lake.metres/LAKE_RANGE).clamp(0.0,1.0) * (1.0-self.sea));
        if let Some(lake) = self.lake.filter(|_| lake > coast) {
            // Over the water it sounds from straight below, so it follows the listener.
            self.lap_origin = lake.bank.unwrap_or([listener.origin[0], listener.origin[1], lake.height]);
        } else if let Some((p, ..)) = self.shore.filter(|_| coast > 0.0) {
            self.lap_origin = p;
        }
        let lap = gain(-32.0,-30.7) * coast.max(lake) * self.settings.surf;
        self.levels[2] += (lap-self.levels[2]) * (1.0-(-dt/0.6).exp());
        let p = self.lap_origin;
        self.bed(backend, LAP, SoundOrigin::Fixed([p[0],p[1],p[2]+0.1*unit]), self.levels[2]);
        if let Some((p, metres, _)) = self.shore {
            let d = distance(p, listener.origin).max(1.0);
            let origin: [f32; 3] = std::array::from_fn(|i| listener.origin[i] + (p[i]-listener.origin[i]) * (40.0 * unit / d).min(1.0));
            // Source is above the surface, even when the listener is submerged.
            let origin = SoundOrigin::Fixed([origin[0], origin[1], p[2]+0.1*unit]);
            let far = gain(-31.0, -23.0) * 1.25 / (1.0 + metres/200.0) * self.settings.ocean;
            self.levels[1] += (far - self.levels[1]) * (1.0 - (-dt/0.5).exp());
            self.bed(backend, FAR, origin, self.levels[1]);
        } else {
            self.levels[1] = 0.0;
            backend.stop_water_bed(FAR);
        }
    }
}

/// Whether an ocean's surface is open water at (x, y): BSP water, or, for an authored
/// ocean (`boxed`), anywhere inside its bounds that is not solid.
fn open_water(world: &mut CollisionWorld, (lo, hi, z): ([f32;3], [f32;3], f32), boxed: bool, x: f32, y: f32) -> bool {
    let contents = world.point_contents([x,y,z-0.2*crate::ocean::OCEAN_UNITS_PER_METER], ENTITY_NONE);
    (contents & 1 == 0) && (contents & 4 != 0 || (boxed && x>=lo[0] && x<=hi[0] && y>=lo[1] && y<=hi[1]))
}

/// How much open sea the listener hears, 0..1: all of it over the water, fading out at the
/// shore search's 200 m. The demo's sea is endless; a pool narrower than its longest wave
/// tile (88 m) counts by its width, so a pond does not roar.
fn open_sea(world: &mut CollisionWorld, oceans: &[([f32;3], [f32;3], f32)], boxed: bool, eye: [f32;3]) -> f32 {
    let u = crate::ocean::OCEAN_UNITS_PER_METER;
    oceans.iter().take(4).map(|ocean| {
        let (lo, hi, z) = *ocean;
        // Metres outside its bounds: other water at the same height is not this sea.
        let outside = [0, 1].map(|i| (lo[i]-eye[i]).max(eye[i]-hi[i]).max(0.0)/u);
        let outside = outside[0].hypot(outside[1]);
        let metres = if outside == 0.0 && open_water(world, *ocean, boxed, eye[0], eye[1]) { (eye[2]-z).max(0.0)/u }
            else { nearest_shore(world, std::slice::from_ref(ocean), boxed, eye).map_or(200.0, |(_, metres, _)| metres.max(outside)) };
        let width = (hi[0]-lo[0]).min(hi[1]-lo[1])/u;
        (width/88.0).clamp(0.0,1.0) * (1.0-metres/200.0).max(0.0)
    }).fold(0.0, f32::max)
}

/// Metres from a lake at which its lapping has faded out.
const LAKE_RANGE: f32 = 25.0;

#[derive(Clone, Copy)]
struct Lake {
    height: f32,
    /// The nearest bank; none while the listener is over (or in) the water.
    bank: Option<[f32;3]>,
    metres: f32,
}

/// The nearest promoted pool within `LAKE_RANGE`. Rivers are not among the pools.
fn nearest_lake(world: &mut CollisionWorld, pools: &[([f32;3], [f32;3], f32)], eye: [f32;3]) -> Option<Lake> {
    let u = crate::ocean::OCEAN_UNITS_PER_METER;
    pools.iter().filter_map(|pool| {
        let (lo, hi, height) = *pool;
        let outside = [0, 1].map(|i| (lo[i]-eye[i]).max(eye[i]-hi[i]).max(0.0)/u);
        let outside = outside[0].hypot(outside[1]);
        let above = (eye[2]-height).max(0.0)/u;
        if outside.max(above) >= LAKE_RANGE { return None; }
        if outside == 0.0 && open_water(world, *pool, false, eye[0], eye[1]) {
            return Some(Lake { height, bank: None, metres: above });
        }
        let (bank, metres, _) = nearest_shore(world, std::slice::from_ref(pool), false, eye)?;
        // Other water at the same height is not this lake.
        let metres = metres.max(outside);
        (metres < LAKE_RANGE).then_some(Lake { height, bank: Some(bank), metres })
    }).min_by(|a, b| a.metres.total_cmp(&b.metres))
}

/// A bounded approximation for authored/promoted oceans: search eight rays
/// for wet/dry transitions in the collision world and ocean footprint. No collision work on the audio callback.
fn nearest_shore(world: &mut CollisionWorld, oceans: &[([f32;3], [f32;3], f32)], boxed: bool, eye: [f32;3]) -> Option<([f32;3], f32, f32)> {
    let u = crate::ocean::OCEAN_UNITS_PER_METER;
    let mut best: Option<([f32;3], f32, f32)> = None;
    for &(lo, hi, z) in oceans.iter().filter(|(lo, hi, z)| {
        eye[0] >= lo[0]-200.0*u && eye[0] <= hi[0]+200.0*u && eye[1] >= lo[1]-200.0*u && eye[1] <= hi[1]+200.0*u && (eye[2]-*z).abs() < 200.0*u
    }).take(4) {
        let wet = |w: &mut CollisionWorld, x: f32, y: f32| open_water(w, (lo, hi, z), boxed, x, y);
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
