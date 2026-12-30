//! Thunderstorm lightning: when strikes happen, how they flicker, the shape of their channels and when their
//! thunder arrives. No GPU or audio here: `renderer::thunderstorm` draws a `StormFrame`, the app plays `Thunder`.
//!
//! The channels (`crooked`, the branches) are ported from `web/bolts.js` of the "Tornado (three.js)" project.
//! Copyright (c) 2026 crossps. MIT License.
//!
//! The strikes' schedule, return strokes, flicker, tint and in-cloud light sources are ported from Ponlai's
//! `packages/render/weather/Lightning.ts`. Copyright (c) 2026 Hubery. MIT License. It adapts VolumetricCloudsCS1.
//! Copyright (c) 2026 Anthony Ibrahim. MIT License.
use crate::ocean::OCEAN_UNITS_PER_METER;
use glam::{DVec3, Vec3};
use std::{collections::BTreeMap, f64::consts::TAU, sync::Arc};

/// Seconds. A seeded hash decides for each slot whether a strike begins in it, and everything about it.
const SLOT: f64 = 0.5;
/// Seconds between strikes at rate 1.
const MEAN_INTERVAL: f64 = 3.5;
const MAX_DURATION: f64 = 1.8;
/// Most lightning stays in the cloud,
const SHEET_SHARE: f64 = 0.55;
/// and most of it where the viewer looks.
const AHEAD_SHARE: f64 = 0.7;
/// Channels drawn at once.
pub const MAX_BOLTS: usize = 2;
/// Light sources inside the clouds.
pub const FLASH_SOURCES: usize = 4;
/// The storm's cloud layer, metres over the datum (Ponlai's overcast row, which its storms take).
const CLOUD_BASE: f64 = 600.0;
const CLOUD_THICKNESS: f64 = 2400.0;
/// The eye stands this far over the datum, the ground the bolts reach: past the horizon from any map.
const EYE_HEIGHT: f64 = 30.0;
/// Metres per second.
const SOUND_SPEED: f64 = 343.0;
/// Thunder is not heard from farther off (metres), and fades over the last part of it.
const THUNDER_RANGE: f64 = 10_000.0;
pub const THUNDER_CLIPS: usize = 5;

/// One point of a channel, metres from the strike's anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelPoint {
    pub at: Vec3,
    /// Half-width of the core, metres.
    pub width: f32,
    pub strength: f32,
    /// Seconds into the strike at which the leader reaches it.
    pub arrive: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPath {
    pub points: Vec<ChannelPoint>,
    /// The main channel is lit by every return stroke, the branches by the first alone.
    pub main: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoltShape { pub paths: Vec<ChannelPath> }

/// A channel alight this frame.
#[derive(Clone, Debug)]
pub struct Bolt {
    pub shape: Arc<BoltShape>,
    /// The shape's origin in the renderer's frame, map units.
    pub anchor: Vec3,
    /// Map units: the channel disappears into the cloud here.
    pub cloud_base: f32,
    pub age: f32,
    pub channel: f32,
    pub branches: f32,
    /// 1 while the leader comes down, before the first return stroke.
    pub leader: f32,
    pub color: Vec3,
}

/// Light inside the cloud: a point of `reach` map units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flash { pub at: Vec3, pub reach: f32, pub color: Vec3 }

/// What the renderer draws. Present for as long as the storm runs, dark between strikes.
#[derive(Clone, Debug, Default)]
pub struct StormFrame {
    pub flashes: [Flash; FLASH_SOURCES],
    pub bolts: Vec<Bolt>,
    /// The strikes' light on the land, with their tint, and the direction most of it comes from.
    pub land: Vec3,
    pub toward: Vec3,
    /// `r_lightningFlash`: scales the light on the map and in the clouds, not the bolts.
    pub brightness: f32,
    /// Map units, the cloud layer's base.
    pub cloud_base: f32,
}

impl StormFrame {
    pub fn dark(&self) -> bool {
        self.bolts.is_empty() && self.flashes.iter().all(|flash| flash.color == Vec3::ZERO)
    }
}

/// A clap to play now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thunder {
    pub clip: usize,
    /// 0..1.
    pub volume: f32,
    /// Far thunder keeps only its low rumble.
    pub far: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormSettings {
    /// Strikes per `MEAN_INTERVAL`.
    pub rate: f32,
    /// Scales how far off the strikes are; 1 is Ponlai's 2.5 to 14 km.
    pub distance: f32,
    pub brightness: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind { Ground, Sheet }

struct Source { offset: DVec3, reach: f64, power: f64, phase: f64 }
struct Stroke { at: f64, strength: f64 }

struct Strike {
    start: f64,
    duration: f64,
    kind: Kind,
    seed: i32,
    /// The datum under the eye that first saw the strike, map units.
    anchor: Vec3,
    /// Metres from the anchor: the light inside the cloud.
    center: DVec3,
    sources: Vec<Source>,
    strokes: Vec<Stroke>,
    width: f64,
    reseed: i32,
    power: f64,
    tint: DVec3,
    shape: Arc<BoltShape>,
}

struct PendingThunder { at: f64, thunder: Thunder }

/// A storm from the moment it is switched on.
#[derive(Default)]
pub struct Storm {
    strikes: BTreeMap<i64, Strike>,
    pending: Vec<PendingThunder>,
    last_clip: usize,
    clock: f64,
}

/// Hash of an integer pair to [0, 1).
fn hash(a: i32, b: i32) -> f64 {
    let mut t = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_add(0x7F4A_7C15).wrapping_mul(0x85EB_CA6B);
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

fn mix(a: f64, b: f64, k: f64) -> f64 { a + (b - a) * k }

/// `rng` of the tornado's `lib.js`.
struct Rng(u32);
impl Rng {
    fn new(seed: u32) -> Self { Self(seed.wrapping_mul(2_654_435_761).max(1)) }
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / 4_294_967_296.0
    }
    fn centered(&mut self) -> DVec3 {
        let x = self.next() - 0.5;
        let y = self.next() - 0.5;
        DVec3::new(x, y, self.next() - 0.5)
    }
}

/// A line broken by halving: each midpoint slides along its segment and is thrown aside in proportion to its length.
fn crooked(a: DVec3, b: DVec3, levels: u32, mut amp: f64, r: &mut Rng) -> Vec<DVec3> {
    let mut points = vec![a, b];
    for _ in 0..levels {
        let mut out = Vec::with_capacity(points.len() * 2 - 1);
        out.push(points[0]);
        for pair in points.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            let length = p.distance(q);
            let along = 0.38 + r.next() * 0.24;
            out.push(p.lerp(q, along) + r.centered() * (length * amp));
            out.push(q);
        }
        points = out;
        amp *= 0.93;
    }
    points
}

/// `path` of bolts.js, with the leader's arrival from `start` over `growth` seconds.
fn channel(points: &[DVec3], width: f64, strength: f64, taper: f64, main: bool, start: f64, growth: f64) -> ChannelPath {
    let last = (points.len() - 1).max(1) as f64;
    ChannelPath {
        main,
        points: points.iter().enumerate().map(|(i, at)| {
            let u = i as f64 / last;
            ChannelPoint {
                at: at.as_vec3(),
                width: (width * (1.0 - taper * u)) as f32,
                strength: (strength * (1.0 - taper * u * 0.8)) as f32,
                arrive: (start + growth * u) as f32,
            }
        }).collect(),
    }
}

/// The far strikes of bolts.js: a main channel from `top` to `end`, its branches and theirs. `leader` seconds pass
/// before the first return stroke.
fn grow(kind: Kind, top: DVec3, end: DVec3, seed: u32, leader: f64) -> BoltShape {
    let ground = kind == Kind::Ground;
    let r = &mut Rng::new(seed);
    let main = crooked(top, end, 8, 0.30, r);
    let mut paths = vec![channel(&main, 0.62, 1.0, 0.0, true, 0.0, leader)];
    let last = (main.len() - 1) as f64;
    for _ in 0..if ground { 8 } else { 12 } {
        let root = (r.next() * (main.len() as f64 * 0.75)).floor() as usize + 4;
        let length = 45.0 + r.next() * 130.0;
        let direction = if ground {
            let x = r.next() - 0.5;
            let y = -0.25 - r.next() * 0.8;
            DVec3::new(x, y, r.next() - 0.5)
        } else {
            let x = r.next() - 0.5;
            let y = (r.next() - 0.62) * 0.8;
            DVec3::new(x, y, r.next() - 0.5)
        };
        let from = main[root];
        let branch = crooked(from, from + direction.normalize_or_zero() * length, 6, 0.34, r);
        let start = leader * root as f64 / last;
        let growth = leader * 0.5;
        paths.push(channel(&branch, 0.30, 0.42, 0.8, false, start, growth));
        if r.next() < 0.5 {
            let at = (r.next() * branch.len() as f64 * 0.7).floor() as usize;
            let from = branch[at];
            let x = (r.next() - 0.5) * 60.0;
            let y = -r.next() * 55.0;
            let to = from + DVec3::new(x, y, (r.next() - 0.5) * 60.0);
            let twig = crooked(from, to, 4, 0.36, r);
            let start = start + growth * at as f64 / (branch.len() - 1) as f64;
            paths.push(channel(&twig, 0.16, 0.22, 0.8, false, start, growth * 0.5));
        }
    }
    BoltShape { paths }
}

impl Strike {
    /// Everything about a strike from its seed, `azimuth` and `distance` (metres) from the eye.
    fn new(start: f64, kind: Kind, azimuth: f64, distance: f64, seed: i32, eye: Vec3) -> Self {
        let r = |k: i32| hash(seed, k + 16);
        let ground = DVec3::new(azimuth.cos() * distance, -1.0, azimuth.sin() * distance);
        // A channel slants a little on its way down, less than Ponlai's: these are shorter for their distance.
        let (lean, slant) = (r(0) * TAU, 40.0 + 160.0 * r(1));
        let top = DVec3::new(ground.x + lean.cos() * slant, CLOUD_BASE, ground.z + lean.sin() * slant);
        // A stroke to the ground leaves the lower part of the cloud; sheet lightning can be anywhere in it.
        let depth = if kind == Kind::Ground { mix(0.05, 0.25, r(2)) } else { mix(0.3, 0.7, r(2)) };
        let center = DVec3::new(top.x + (r(3) - 0.5) * 500.0, CLOUD_BASE + CLOUD_THICKNESS * depth, top.z + (r(4) - 0.5) * 500.0);
        // Mostly blue-white, sometimes violet, now and then a warm white.
        let (roll, v) = (r(5), r(6));
        let tint = if roll < 0.7 { DVec3::new(mix(0.72, 0.84, v), mix(0.82, 0.9, v), 1.0) }
            else if roll < 0.9 { DVec3::new(mix(0.8, 0.9, v), mix(0.72, 0.8, v), 1.0) }
            else { DVec3::new(1.0, mix(0.9, 0.96, v), mix(0.78, 0.88, v)) };
        let p = r(7);
        let power = 0.55 + 0.95 * p * p.sqrt();
        let reach = if kind == Kind::Ground { mix(1600.0, 3200.0, r(8)) } else { mix(2200.0, 4500.0, r(8)) };
        let mut sources = vec![Source { offset: DVec3::ZERO, reach, power: 1.0, phase: 0.0 }];
        let mut strokes = Vec::new();
        let mut width = 0.0;
        let duration = if kind == Kind::Ground {
            // The leader comes down in about a tenth of a second; two to four return strokes follow it up the
            // same channel, each a little weaker.
            let count = 2 + (r(9) * 3.0).floor() as i32;
            let mut at = 0.06 + 0.08 * r(10);
            let mut last = at;
            for k in 0..count {
                strokes.push(Stroke { at, strength: if k == 0 { 1.0 } else { 0.55 + 0.4 * r(11 + k) } });
                last = at;
                at += 0.04 + 0.11 * r(15 + k);
            }
            last + 0.45
        } else {
            // Mostly short, now and then a long rolling one; one to four pulses, a long one always more than one.
            // The light wanders: a second source a kilometre or two off flickers out of step with the first.
            let length = r(9);
            let duration = (14.0 + 82.0 * length * length) / 60.0;
            let roll = r(10);
            let mut count = if roll < 0.45 { 1 } else if roll < 0.75 { 2 } else if roll < 0.92 { 3 } else { 4 };
            if duration > 55.0 / 60.0 && count < 2 { count = 2; }
            let share = if count == 1 { 1.0 } else { 1.15 / f64::from(count) };
            for k in 0..count {
                strokes.push(Stroke {
                    at: (f64::from(k) + r(11 + k) * 0.45) / f64::from(count) * (1.0 - share) * duration,
                    strength: 1.0 - 0.2 * f64::from(k),
                });
            }
            width = share * duration;
            let (angle, spread) = (r(15) * TAU, 1000.0 + 2000.0 * r(16));
            sources.push(Source {
                offset: DVec3::new(angle.cos() * spread, (r(17) - 0.5) * 1200.0, angle.sin() * spread),
                reach: reach * 0.8, power: 0.4 + 0.4 * r(18), phase: 0.04 + 0.12 * r(19),
            });
            duration
        };
        // A sheet's channel crawls along the cloud base, as the tornado's cloud strikes do.
        let (from, to, leader) = if kind == Kind::Ground { (top, ground, strokes[0].at) } else {
            let along = r(21) * TAU;
            let half = 100.0 + 120.0 * r(22);
            let step = DVec3::new(along.cos() * half, 0.0, along.sin() * half);
            (top - step - DVec3::Y * (30.0 + 30.0 * r(23)), top + step - DVec3::Y * (10.0 + 25.0 * r(24)), 0.05)
        };
        let shape = Arc::new(grow(kind, from, to, (seed as u32 % 100_000) * 13 + 3, leader));
        Self {
            start, duration: duration.min(MAX_DURATION), kind, seed,
            anchor: eye - Vec3::Y * (EYE_HEIGHT as f32 * OCEAN_UNITS_PER_METER),
            center, sources, strokes, width, reseed: 2 + (r(20) * 5.0).floor() as i32, power, tint, shape,
        }
    }

    /// Brightness `age` seconds in, 0..1, before the strike's power. A flicker, drawn anew every few 60 Hz frames,
    /// rides on the envelope so that the strike dies away rather than being cut off.
    fn intensity(&self, age: f64) -> f64 {
        let mut envelope = 0.0f64;
        for stroke in &self.strokes {
            if self.kind == Kind::Ground {
                let t = age - stroke.at;
                if t < 0.0 { continue; }
                envelope = envelope.max(stroke.strength * (t / 0.008).min(1.0) * (0.7 * (-t / 0.05).exp() + 0.3 * (-t / 0.22).exp()));
            } else {
                let t = (age - stroke.at) / self.width;
                if t <= 0.0 || t >= 1.0 { continue; }
                let pulse = 6.75 * t * (t * (t - 2.0) + 1.0);
                envelope = envelope.max(pulse * pulse * stroke.strength);
            }
        }
        // The leader glows faintly at the cloud base as it comes down.
        if self.kind == Kind::Ground { envelope = envelope.max(0.08 * (age / self.strokes[0].at).clamp(0.0, 1.0)); }
        let frame = (age * 60.0).floor() as i32;
        envelope * (0.45 + 0.55 * hash(self.seed, frame.div_euclid(self.reseed) + 1000))
    }

    /// The channel this frame.
    fn bolt(&self, age: f64) -> Bolt {
        let first = self.strokes[0].at;
        let flicker = 0.75 + 0.25 * hash(self.seed, ((age * 60.0) as i32).div_euclid(self.reseed) + 2000);
        let (channel, branches, leader) = if self.kind == Kind::Ground {
            // The channel glows between its strokes a little longer than their flashes.
            let channel = self.strokes.iter().filter(|stroke| age >= stroke.at).map(|stroke| {
                let t = age - stroke.at;
                stroke.strength * (t / 0.006).min(1.0) * (0.6 * (-t / 0.06).exp() + 0.4 * (-t / 0.3).exp())
            }).fold(0.0, f64::max);
            let t = age - first;
            let branches = if t < 0.0 { 0.0 } else { self.strokes[0].strength * (t / 0.006).min(1.0) * (-t / 0.07).exp() };
            (channel, branches, if t < 0.0 { 1.0 } else { 0.0 })
        } else {
            let level = self.intensity(age);
            (level, level, 0.0)
        };
        let units = |metres: DVec3| metres.as_vec3() * OCEAN_UNITS_PER_METER;
        Bolt {
            shape: Arc::clone(&self.shape), anchor: self.anchor,
            cloud_base: self.anchor.y + units(DVec3::Y * CLOUD_BASE).y,
            age: age as f32, channel: (channel * flicker) as f32, branches: (branches * flicker) as f32, leader,
            color: (self.tint * self.power).as_vec3(),
        }
    }

    /// Its thunder at the eye, and when.
    fn thunder(&self, distance: f64, previous: usize) -> Option<PendingThunder> {
        if distance >= THUNDER_RANGE { return None; }
        let edge = ((THUNDER_RANGE - distance) / (THUNDER_RANGE * 0.3)).clamp(0.0, 1.0);
        let share = if self.kind == Kind::Ground { 1.0 } else { 0.6 };
        let volume = (1200.0 / distance.max(1200.0)).powf(0.8) * edge * share * (0.6 + 0.4 * self.power.min(1.0));
        // Never the same clip twice running.
        let clip = (previous + 1 + (hash(self.seed, 40) * (THUNDER_CLIPS - 1) as f64) as usize) % THUNDER_CLIPS;
        Some(PendingThunder {
            at: self.start + self.strokes[0].at + distance / SOUND_SPEED,
            thunder: Thunder { clip, volume: volume as f32, far: distance > 2500.0 },
        })
    }
}

impl Storm {
    /// The storm at `time` (seconds) seen from `eye` looking along `forward` (renderer's frame), and the thunder that
    /// arrives now. A jump in time, as when a demo is scrubbed, forgets every strike.
    pub fn update(&mut self, time: f64, eye: Vec3, forward: Vec3, settings: StormSettings) -> (StormFrame, Vec<Thunder>) {
        if !(0.0..2.0).contains(&(time - self.clock)) {
            self.strikes.clear();
            self.pending.clear();
        }
        self.clock = time;
        let heading = f64::from(forward.z).atan2(f64::from(forward.x));
        let chance = SLOT / MEAN_INTERVAL * f64::from(settings.rate.clamp(0.0, 10.0));
        let first = ((time - MAX_DURATION) / SLOT).floor() as i64;
        let now = (time / SLOT).floor() as i64;
        for slot in first..=now {
            let n = slot as i32;
            if self.strikes.contains_key(&slot) || hash(n, 0) >= chance { continue; }
            let start = (slot as f64 + hash(n, 1)) * SLOT;
            // Only from its beginning: a storm just switched on or a new rate starts nothing halfway through.
            if start > time || time - start > 0.1 { continue; }
            let kind = if hash(n, 2) < SHEET_SHARE { Kind::Sheet } else { Kind::Ground };
            let azimuth = if hash(n, 3) < AHEAD_SHARE { heading + (hash(n, 4) - 0.5) * 1.1 } else { hash(n, 4) * TAU };
            // Area-weighted over a ring: nearer is rarer.
            let (near, far) = if kind == Kind::Ground { (2500.0f64, 14000.0f64) } else { (3000.0, 18000.0) };
            let distance = mix(near * near, far * far, hash(n, 5)).sqrt() * f64::from(settings.distance.clamp(0.1, 2.0));
            let strike = Strike::new(start, kind, azimuth, distance, (hash(n, 6) * f64::from(i32::MAX)) as i32, eye);
            if let Some(pending) = strike.thunder(distance, self.last_clip) {
                self.last_clip = pending.thunder.clip;
                self.pending.push(pending);
            }
            self.strikes.insert(slot, strike);
        }
        self.strikes.retain(|_, strike| time < strike.start + strike.duration + SLOT);

        let mut frame = StormFrame {
            brightness: settings.brightness.clamp(0.0, 4.0),
            cloud_base: eye.y + ((CLOUD_BASE - EYE_HEIGHT) as f32) * OCEAN_UNITS_PER_METER,
            ..Default::default()
        };
        let mut lit = Vec::new();
        for strike in self.strikes.values() {
            let age = time - strike.start;
            if !(0.0..strike.duration).contains(&age) { continue; }
            for source in &strike.sources {
                let level = strike.intensity(age - source.phase) * source.power * strike.power;
                if level <= 0.0 { continue; }
                let at = strike.anchor + (strike.center + source.offset).as_vec3() * OCEAN_UNITS_PER_METER;
                let across = f64::from(((at - eye) * Vec3::new(1.0, 0.0, 1.0)).length() / OCEAN_UNITS_PER_METER);
                let land = level * source.reach / 2500.0 / (1.0 + (across / 3000.0).powi(2));
                frame.land += strike.tint.as_vec3() * land as f32;
                // A bolt lights the land as a line, from halfway up; a sheet from the cloud.
                let from = if strike.kind == Kind::Ground { at - Vec3::Y * (at.y - strike.anchor.y) * 0.5 } else { at };
                frame.toward += (from - eye).normalize_or_zero() * land as f32;
                lit.push(Flash { at, reach: source.reach as f32 * OCEAN_UNITS_PER_METER, color: (strike.tint * level).as_vec3() });
            }
            if frame.bolts.len() < MAX_BOLTS {
                let bolt = strike.bolt(age);
                if bolt.channel.max(bolt.branches).max(bolt.leader) > 0.002 { frame.bolts.push(bolt); }
            }
        }
        frame.toward = frame.toward.normalize_or(Vec3::Y);
        lit.sort_by(|a: &Flash, b: &Flash| b.color.z.total_cmp(&a.color.z));
        for (slot, flash) in frame.flashes.iter_mut().zip(lit) { *slot = flash; }

        let mut heard = Vec::new();
        self.pending.retain(|pending| {
            if pending.at > time { return true; }
            heard.push(pending.thunder);
            false
        });
        (frame, heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: StormSettings = StormSettings { rate: 1.0, distance: 0.35, brightness: 1.0 };

    fn run(seconds: f64) -> (usize, usize, usize) {
        let mut storm = Storm::default();
        let (mut lit, mut bolts, mut claps) = (0, 0, 0);
        for step in 0..(seconds * 120.0) as i64 {
            let (frame, thunder) = storm.update(1000.0 + step as f64 / 120.0, Vec3::ZERO, Vec3::X, SETTINGS);
            lit += usize::from(!frame.dark());
            bolts += frame.bolts.len();
            claps += thunder.len();
        }
        (lit, bolts, claps)
    }

    #[test]
    fn a_storm_strikes_goes_dark_and_thunders_after_the_flash() {
        let (lit, bolts, claps) = run(120.0);
        assert!(lit > 0 && lit < 120 * 120);
        assert!(bolts > 0);
        // About one strike in 3.5 s; all are within earshot at this distance, some still under way at the end.
        assert!((10..=60).contains(&claps), "{claps}");
    }

    #[test]
    fn a_ground_channel_runs_from_the_cloud_to_the_ground_with_branches() {
        let shape = grow(Kind::Ground, DVec3::new(0.0, 600.0, 0.0), DVec3::new(80.0, -1.0, 0.0), 146, 0.1);
        let main = &shape.paths[0];
        assert_eq!(main.points.len(), 257);
        assert_eq!((main.points[0].at.y, main.points[256].at.y), (600.0, -1.0));
        assert!((9..=17).contains(&shape.paths.len()));
        assert!(shape.paths.iter().flat_map(|path| &path.points).all(|point| point.at.is_finite() && point.width > 0.0));
    }
}
