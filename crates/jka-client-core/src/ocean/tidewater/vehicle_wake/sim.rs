//! How a vehicle meets the water: ported from WakeSplashEffects `Source/WakeFx.cs` ((c) 2026 Matt Chambers, MIT,
//! release-licenses/WakeSplashEffects-MIT.txt). Each part's mesh is cut at the water; from the cuts come the entry's
//! crown, skirt, drop clouds, mist and jet, a hull slam, the water shed on the way out, the bow and stern foam and
//! spray of a moving hull, and the foam all of it leaves. The numbers are the reference's unless a comment says ours.
//! Metres, y up, heights from the pool's plane.
use crate::vehicle_fx::{VehicleHull, WaterSoundKind, VEHICLE_MASS_KG};
use glam::{Affine3A, Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

mod splash;

const G: f32 = 9.81;
const BINS: usize = 16;
/// The contacts are looked at this often, as the reference's are once a frame of a 60 Hz game (ours: a hull moved a
/// few centimetres by a 300 Hz frame has no measurable growth).
const TICK: f32 = 1.0 / 60.0;
const SKIRT_WINDOW: f32 = 0.7;
const SWEEP_FULL_SLOPE: f32 = 0.3;

// WakeSettings.cs, defaults.
const MIN_SPEED: f32 = 0.4;
const FULL_SPEED: f32 = 10.0;
const FOAM_ALPHA: f32 = 0.7;
const FOAM_LIFE: f32 = 12.0;
const FOAM_SPACING: f32 = 0.12;
const FOAM_SPREAD: f32 = 0.3;
const STERN_DENSITY: f32 = 6.0;
const SPRAY_MIN_SPEED: f32 = 2.5;
const SPRAY_RATE: f32 = 400.0;
const SHEET_RATE: f32 = 260.0;
const SHEET_ALPHA: f32 = 0.35;
const MIST_MIN_SPEED: f32 = 5.0;
const MIST_RATE: f32 = 110.0;
const HAZE_ALPHA: f32 = 0.15;
const MIST_ALPHA: f32 = 0.3;
const MIST_FALLOFF: f32 = 0.8;
const MIST_LIFE: f32 = 2.5;
const MIST_RISE: f32 = 0.6;
const SPLASH_MIN_SPEED: f32 = 1.0;
const SPLASH_RATE: f32 = 80.0;
const SPLASH_SHEET_SPEED: f32 = 0.45;
const SPLASH_MAX_SPEED: f32 = 80.0;
const HULL_SLAM_SPEED: f32 = 2.5;
const SUBMERGED_FADE: f32 = 0.4;
const PLANING: f32 = 0.5;
const PLANING_AREA: f32 = 0.4;
const RING_LIFE: f32 = 3.0;
const RING_WHITECAP_SPEED: f32 = 2.5;
const SPLASH_MIST_ALPHA: f32 = 0.16;
const LATE_FOAM_MAX: usize = 6000;

// Ours, all of it: the reference has nothing for a craft over the water. The air pushed down under one flying low lifts
// spray off the surface from this many of its spans up (kept within these heights, m), as it goes from slow to fast (m/s).
const SKIM_SPANS: f32 = 1.5;
const SKIM_HEIGHT: [f32; 2] = [5.0, 15.0];
const SKIM_SPEED: [f32; 2] = [5.0, 25.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind { Drops, Sheet, Skirt, Slam, Cloud, SplashMist, Mist, Haze, Foam, SplashFoam, Upwell }
pub const KINDS: [Kind; 11] = [Kind::Drops, Kind::Sheet, Kind::Skirt, Kind::Slam, Kind::Cloud, Kind::SplashMist, Kind::Mist, Kind::Haze,
    Kind::Foam, Kind::SplashFoam, Kind::Upwell];

type Keys = &'static [(f32, f32)];
/// A particle system as `Start` sets it up.
pub struct Look {
    pub cap: usize,
    /// Quadratic drag (1/m) and share of gravity.
    drag: f32,
    fall: f32,
    size: Keys,
    fade: Keys,
    /// Share of its velocity it moves at.
    speed: Keys,
    /// Length over width at rest and more by its speed (s/m); 0: not drawn out along its flight.
    pub stretch: [f32; 2],
    spin: f32,
}
const ONE: Keys = &[(0.0, 1.0)];
pub fn look(kind: Kind) -> &'static Look {
    const fn l(cap: usize, drag: f32, fall: f32, size: Keys, fade: Keys, speed: Keys, stretch: [f32; 2], spin: f32) -> Look {
        Look { cap, drag, fall, size, fade, speed, stretch, spin }
    }
    static LOOKS: [Look; 11] = [
        l(12000, 0.0, 1.0, &[(0.0, 1.0), (1.0, 1.6)], &[(0.0, 0.0), (0.02, 1.0), (0.6, 0.75), (1.0, 0.0)], ONE, [1.0, 0.02], 0.0),
        l(12000, 0.0, 1.0, &[(0.0, 0.7), (0.3, 1.3), (1.0, 2.4)], &[(0.0, 0.0), (0.04, 1.0), (0.35, 0.75), (1.0, 0.0)], ONE, [1.2, 0.012], 0.0),
        l(16000, 0.08, 1.0, &[(0.0, 0.7), (0.3, 1.15), (1.0, 1.7)], &[(0.0, 0.0), (0.03, 1.0), (0.5, 0.75), (1.0, 0.0)], ONE, [1.5, 0.035], 0.0),
        l(12000, 0.06, 1.0, &[(0.0, 0.6), (0.3, 1.1), (1.0, 1.8)], &[(0.0, 0.0), (0.03, 1.0), (0.5, 0.75), (1.0, 0.0)], ONE, [1.1, 0.01], 0.0),
        l(12000, 0.2, 0.4, &[(0.0, 0.5), (0.25, 1.1), (1.0, 2.3)], &[(0.0, 0.0), (0.03, 1.0), (0.5, 0.75), (1.0, 0.0)], ONE, [1.1, 0.01], 0.0),
        l(3000, 0.14, 0.0, &[(0.0, 0.5), (0.2, 1.3), (1.0, 2.6)], &[(0.0, 0.0), (0.12, 1.0), (0.5, 0.7), (1.0, 0.0)], ONE, [0.0; 2], 0.25),
        l(6000, 0.0, 0.0, &[(0.0, 0.5), (0.25, 1.3), (1.0, 3.5)], &[(0.0, 0.0), (0.1, 1.0), (0.5, 0.8), (1.0, 0.0)],
            &[(0.0, 1.0), (0.3, 0.35), (1.0, 0.15)], [0.0; 2], 0.0),
        l(3000, 0.5, 0.0, &[(0.0, 0.6), (0.3, 1.2), (1.0, 2.0)], &[(0.0, 0.0), (0.08, 1.0), (0.4, 0.7), (1.0, 0.0)], ONE, [0.0; 2], 0.3),
        l(24000, 0.0, 0.0, &[(0.0, 0.5), (0.15, 1.0), (1.0, 2.6)],
            &[(0.0, 0.0), (0.008, 1.0), (0.07, 0.72), (0.18, 0.34), (0.36, 0.13), (0.58, 0.04), (0.85, 0.0)],
            &[(0.0, 1.0), (0.08, 0.35), (1.0, 0.03)], [0.0; 2], 0.0),
        l(8000, 0.0, 0.0, &[(0.0, 0.7), (0.1, 1.0), (1.0, 1.4)],
            &[(0.0, 0.0), (0.01, 1.0), (0.3, 0.9), (0.6, 0.55), (0.85, 0.2), (1.0, 0.0)], &[(0.0, 1.0), (0.25, 0.5), (1.0, 0.1)], [0.0; 2], 0.0),
        l(4000, 0.0, 0.0, &[(0.0, 0.8), (0.1, 1.0), (1.0, 1.5)],
            &[(0.0, 0.0), (0.05, 1.0), (0.35, 0.95), (0.6, 0.6), (0.85, 0.2), (1.0, 0.0)], ONE, [0.0; 2], 0.0),
    ];
    &LOOKS[kind as usize]
}

/// A Unity AnimationCurve of plain keys: level at each, so eased between them.
fn eased(keys: Keys, t: f32) -> f32 { curve(keys, t, |u| u * u * (3.0 - 2.0 * u)) }
/// A Unity Gradient's alpha: straight between its keys.
fn straight(keys: Keys, t: f32) -> f32 { curve(keys, t, |u| u) }
fn curve(keys: Keys, t: f32, ease: impl Fn(f32) -> f32) -> f32 {
    let Some(next) = keys.iter().position(|key| key.0 > t) else { return keys[keys.len() - 1].1 };
    if next == 0 { return keys[0].1; }
    let ((t0, a), (t1, b)) = (keys[next - 1], keys[next]);
    a + (b - a) * ease((t - t0) / (t1 - t0))
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    size: f32,
    life: f32,
    age: f32,
    alpha: f32,
    pub angle: f32,
    spin: f32,
    pub seed: f32,
    /// A foam patch's length over its width.
    pub aspect: f32,
}
impl Particle {
    /// Share of its life gone.
    pub fn aged(&self) -> f32 { self.age / self.life }
    pub fn size(&self, look: &Look) -> f32 {
        // The drops' curve is AnimationCurve.Linear.
        self.size * if look.size.len() == 2 { straight(look.size, self.aged()) } else { eased(look.size, self.aged()) }
    }
    pub fn alpha(&self, look: &Look) -> f32 { self.alpha * straight(look.fade, self.aged()) }
}

pub(super) struct Rng(u32);
impl Rng {
    /// `seed` not 0.
    pub fn new(seed: u32) -> Self { Self(seed) }
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
    fn count(&mut self, x: f32) -> usize {
        if !(x > 0.0) { return 0; }
        x as usize + usize::from(self.unit() < x.fract())
    }
    fn in_sphere(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(self.range(-1.0, 1.0), self.range(-1.0, 1.0), self.range(-1.0, 1.0));
            if v.length_squared() <= 1.0 { return v; }
        }
    }
    pub fn in_circle(&mut self) -> Vec2 {
        let (r, a) = (self.unit().sqrt(), self.unit() * TAU);
        Vec2::from_angle(a) * r
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
fn inverse_lerp(a: f32, b: f32, v: f32) -> f32 { ((v - a) / (b - a)).clamp(0.0, 1.0) }
fn smooth(a: f32, b: f32, v: f32) -> f32 { let t = inverse_lerp(a, b, v); t * t * (3.0 - 2.0 * t) }
/// How much sheet an entry throws for its speed: as its energy, all of it from 9.4 m/s.
fn skirt_energy(u: f32) -> f32 { (u / 9.4).powi(3).clamp(0.05, 1.5) }
fn blunt(spread: f32, tilt: Vec2, eu: f32) -> f32 { (spread * (1.0 + tilt.length().min(1.0)) / eu.max(0.1) - 1.0).clamp(0.0, 1.0) }
fn big_of(d: f32) -> f32 { (d / 2.0).sqrt().clamp(0.7, 3.0) }
fn angle_of(dir: Vec3) -> f32 { dir.z.atan2(dir.x) }

/// The water about a vehicle: a plane through the queried waves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Water { pub at: Vec2, pub height: f32, pub slope: Vec2 }
impl Water {
    pub fn height(&self, p: Vec3) -> f32 { self.height + self.slope.dot(Vec2::new(p.x, p.z) - self.at) }
}

pub struct Craft<'a> {
    pub id: u16,
    pub continuity: i32,
    pub hull: &'a VehicleHull,
    /// Model space (map units) to metres.
    pub to_world: Affine3A,
    pub water: Water,
}

/// One part's waterline, in the flow's frame: x along it, y across.
#[derive(Clone)]
struct Cut {
    part: usize,
    f: [f32; 2],
    s: [f32; 2],
    draft: f32,
    top: f32,
    w: f32,
    group: usize,
    enter_t: f32,
    line: bool,
    outline: Bins,
    roof: Bins,
}
/// Points by station along x: the extent, and each station's lowest and highest y.
#[derive(Clone, Copy)]
struct Bins { x: [f32; 2], lo: [f32; BINS], hi: [f32; BINS] }
impl Bins {
    fn new(points: &[Vec2]) -> Self {
        let mut b = Self { x: [f32::MAX, f32::MIN], lo: [f32::MAX; BINS], hi: [f32::MIN; BINS] };
        for q in points { b.x = [b.x[0].min(q.x), b.x[1].max(q.x)]; }
        if points.is_empty() { return b; }
        for q in points {
            let i = b.station(q.x);
            b.lo[i] = b.lo[i].min(q.y);
            b.hi[i] = b.hi[i].max(q.y);
        }
        let (lo, hi) = (b.lo, b.hi);
        for i in 0..BINS {
            if lo[i] <= hi[i] { continue; }
            let near = (1..BINS).flat_map(|d| [i.checked_sub(d), Some(i + d).filter(|j| *j < BINS)]).flatten().find(|&j| lo[j] <= hi[j]);
            if let Some(j) = near { (b.lo[i], b.hi[i]) = (lo[j], hi[j]); }
        }
        b
    }
    fn station(&self, x: f32) -> usize {
        let span = (self.x[1] - self.x[0]).max(1e-4);
        (((x - self.x[0]) / span * BINS as f32) as i32).clamp(0, BINS as i32 - 1) as usize
    }
    fn edge(&self, x: f32, side: f32) -> f32 { let i = self.station(x); if side < 0.0 { self.lo[i] } else { self.hi[i] } }
    fn spans(&self, x: f32, margin: f32) -> bool { x >= self.x[0] - margin && x <= self.x[1] + margin }
    fn under(&self, x: f32, y: f32, margin: f32) -> bool {
        if !self.spans(x, 0.05) { return false; }
        let i = self.station(x);
        y > self.lo[i] + margin && y < self.hi[i] - margin
    }
    fn area(&self) -> f32 {
        (0..BINS).map(|i| (self.hi[i] - self.lo[i]).max(0.0)).sum::<f32>() * (self.x[1] - self.x[0]) / BINS as f32
    }
}

#[derive(Clone, Copy)]
struct Bow { x: f32, len: f32, beam: f32, w: f32, side: f32, cut: usize }

#[derive(Default)]
struct Hull { f: [f32; 2], s: [f32; 2], w: f32, draft: f32, line: bool, parts: Vec<usize>, bows: Vec<Bow> }

/// How a part goes into the water, kept from tick to tick.
#[derive(Clone, Default)]
struct Wetting {
    seen: bool,
    vol: f32,
    rate: f32,
    dry: f32,
    enter_t: Option<f32>,
    u: f32,
    un: f32,
    lb: f32,
    seal_at: f32,
    impacted: bool,
    lying: bool,
    ax: Vec3,
    lb_skirt: f32,
    skirt_area: f32,
    skirt_spread: f32,
    skirt_blunt: f32,
    spread_max: f32,
    lc_skirt: f32,
    skirt_across: f32,
    spread_across: f32,
    tilt: Vec2,
    flat: f32,
    sweep: Vec2,
    site: Vec3,
    alt0: f32,
    line: Option<Vec2>,
    grow: Vec2,
}

struct Splash {
    fc: f32, sc: f32, l: f32, b: f32, speed: f32,
    domed: bool,
    out_of: bool,
    vel: Vec3,
    own: usize,
    entry: bool,
    eu: f32, ed: f32, since: f32, keep: f32,
    wt: Wetting,
    hull: Option<HullSlam>,
}
#[derive(Clone, Copy)]
struct HullSlam { v: f32, tan: f32, fwd: f32 }

#[derive(Default)]
struct State {
    seen: f32,
    continuity: i32,
    to_world: Affine3A,
    moving: bool,
    centre: Vec3,
    parts: Vec<Wetting>,
    part_height: Vec<f32>,
    part_sink: Vec<f32>,
    heading: Vec3,
    rest: [f32; 2],
    load: Option<f32>,
    area: f32,
}

struct Impact { id: u16, part: usize, site: Vec3, alt0: f32, u: f32, d: f32, t: f32, jet_at: f32, jet: Option<Jet>, travel: f32 }
struct Jet { speed: f32, left: f32, dur: f32, strength: f32 }
struct Ring { site: Vec3, d: f32, u: f32, t: f32, delay: f32, dur: f32, amp: f32, band: f32 }
struct Hole { id: u16, r: f32, t0: f32, shift: Vec3, site: Vec3 }
struct Upwelling { id: u16, d: f32, t0: f32 }
struct LateFoam { at: f32, pos: Vec3, vel: Vec3, size: f32, life: f32, alpha: f32, aspect: f32, angle: f32 }

/// Something that shoves the water about (`river_ninja`'s impact points): which, where, how fast (m/s) and how wide.
#[derive(Clone, Copy, Debug)]
pub struct Push { pub slot: usize, pub at: Vec2, pub vel: Vec2, pub radius: f32, pub continuity: i32 }
/// What is heard: whose, which, where and how hard (`WakeSounds.Splash`).
#[derive(Clone, Copy, Debug)]
pub struct Heard { pub id: u16, pub kind: WaterSoundKind, pub at: Vec3, pub speed: f32, pub size: [f32; 2] }

pub const PUSH_PARTS: usize = 8;
pub const PUSH_CRAFT: usize = 4;
pub const PUSH_RINGS: usize = 2;
pub const PUSH_RING_POINTS: usize = 12;
pub const PUSH_SLOTS: usize = PUSH_CRAFT * PUSH_PARTS + PUSH_RINGS * PUSH_RING_POINTS;

pub struct Sim {
    clock: f32,
    since_tick: f32,
    /// r_tidewaterVehicleWake.
    amount: f32,
    rng: Rng,
    craft: HashMap<u16, State>,
    impacts: Vec<Impact>,
    rings: Vec<Ring>,
    holes: Vec<Hole>,
    upwellings: Vec<Upwelling>,
    late: Vec<LateFoam>,
    pub particles: [Vec<Particle>; KINDS.len()],
    pushes: Vec<Push>,
    /// Vehicles with a part in the water at the last tick.
    pub wet: Vec<u16>,
    /// The hardest of each vehicle and kind since the host last took them.
    pub heard: Vec<Heard>,
}

impl Default for Sim {
    fn default() -> Self {
        Self { clock: 0.0, since_tick: 0.0, amount: 1.0, rng: Rng::new(0x9e37_79b9), craft: HashMap::new(), impacts: Vec::new(), rings: Vec::new(),
            holes: Vec::new(), upwellings: Vec::new(), late: Vec::new(), particles: Default::default(), pushes: Vec::new(), wet: Vec::new(), heard: Vec::new() }
    }
}

/// What a part's cut at the water gives.
#[derive(Default)]
struct Slice {
    /// Waterline points and how fast each goes up (m/s), the part's points from above.
    line: Vec<Vec2>,
    rise: Vec<f32>,
    roof: Vec<Vec2>,
    under: Vec<(Vec2, f32)>,
    top: f32,
    low: f32,
    frac: f32,
    vol: f32,
    box_vol: f32,
}

fn submerged(h0: f32, half: Vec3) -> f32 {
    let span = ((half.x.abs() + half.y.abs() + half.z.abs()) * 0.5).max(1e-3);
    let at = |i: usize| i as f32 * 0.5 - 0.75;
    let mut sum = 0.0;
    for i in 0..4 { for j in 0..4 { for k in 0..4 {
        sum += (0.5 - (h0 + half.x * at(i) + half.y * at(j) + half.z * at(k)) / span).clamp(0.0, 1.0);
    } } }
    sum / 64.0
}

fn extent(points: impl Iterator<Item = Vec2>) -> Option<(Vec2, Vec2)> {
    points.fold(None, |e: Option<(Vec2, Vec2)>, q| Some(e.map_or((q, q), |(a, b)| (a.min(q), b.max(q)))))
}

/// The flow's frame at a vehicle.
#[derive(Clone, Copy)]
struct Flow { origin: Vec3, f: Vec3, s: Vec3, water: Water }
impl Flow {
    fn of(&self, p: Vec3) -> Vec2 { let d = p - self.origin; Vec2::new(d.dot(self.f), d.dot(self.s)) }
    /// A point on the water.
    fn at(&self, x: f32, y: f32, lift: f32) -> Vec3 {
        let mut p = self.origin + self.f * x + self.s * y;
        p.y = self.water.height(p) + lift;
        p
    }
    fn dir(&self, th: f32) -> Vec3 { self.f * th.cos() + self.s * th.sin() }
}

impl Sim {
    pub fn alive(&self) -> bool {
        !self.wet.is_empty() || !self.late.is_empty() || !self.impacts.is_empty() || !self.rings.is_empty() || self.particles.iter().any(|p| !p.is_empty())
    }

    /// What pushes the water now: carried on from the last tick, so that it moves evenly.
    pub fn pushes(&self) -> impl Iterator<Item = Push> + '_ {
        self.pushes.iter().map(|p| Push { at: p.at + p.vel * self.since_tick, ..*p })
    }

    /// One frame. `crafts`: the vehicles near the water.
    pub fn step(&mut self, dt: f32, amount: f32, crafts: &[Craft]) {
        let dt = dt.clamp(0.0, 0.1);
        self.amount = amount;
        self.clock += dt;
        self.since_tick += dt;
        self.fly(dt);
        if self.since_tick < TICK { return; }
        let dt = std::mem::take(&mut self.since_tick);
        self.pushes.clear();
        self.wet.clear();
        for (slot, craft) in crafts.iter().enumerate() { self.touch(craft, slot, dt); }
        let clock = self.clock;
        self.craft.retain(|_, state| clock - state.seen < 1.0);
        self.impacts(dt);
        self.rings(dt);
        self.upwelling(dt);
        self.lay_late_foam();
        self.holes.retain(|h| clock - h.t0 <= 3.2);
    }

    fn fly(&mut self, dt: f32) {
        for kind in KINDS {
            let look = look(kind);
            self.particles[kind as usize].retain_mut(|p| {
                p.age += dt;
                if p.age >= p.life { return false; }
                p.vel.y -= G * look.fall * dt;
                p.vel /= 1.0 + look.drag * p.vel.length() * dt;
                p.pos += p.vel * (dt * if look.speed.len() > 1 { eased(look.speed, p.aged()) } else { 1.0 });
                p.angle += p.spin * dt;
                true
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(&mut self, kind: Kind, pos: Vec3, vel: Vec3, size: f32, life: f32, alpha: f32) {
        let angle = self.rng.unit() * TAU;
        self.emit_turned(kind, pos, vel, size, life, alpha, 1.0, angle);
    }
    #[allow(clippy::too_many_arguments)]
    fn emit_turned(&mut self, kind: Kind, pos: Vec3, vel: Vec3, size: f32, life: f32, alpha: f32, aspect: f32, angle: f32) {
        let look = look(kind);
        if self.particles[kind as usize].len() >= look.cap || !(life > 0.0) || !pos.is_finite() || !vel.is_finite() { return; }
        let spin = if look.spin > 0.0 { self.rng.range(-look.spin, look.spin) } else { 0.0 };
        let seed = self.rng.unit();
        self.particles[kind as usize].push(Particle { pos, vel, size, life, age: 0.0, alpha: alpha.clamp(0.0, 1.0), angle, spin, seed, aspect });
    }
    /// The wake's foam keeps out of the clear zones.
    #[allow(clippy::too_many_arguments)]
    fn foam(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, alpha: f32, aspect: f32, angle: f32) {
        let alpha = alpha * self.hole_factor(pos, 1.3, 2.4, 0.0, true, None);
        if alpha >= 0.01 { self.emit_turned(Kind::Foam, pos, vel, size, life, alpha, aspect, angle); }
    }

    /// 0 inside the clear zones round what just went in (Apollo 15's ring of dark water), 1 outside them.
    pub fn hole_factor(&self, p: Vec3, inner: f32, outer: f32, reach: f32, full: bool, eye: Option<Vec3>) -> f32 {
        let mut f = 1.0f32;
        for h in &self.holes {
            let age = self.clock - h.t0;
            let r = h.r * if full { 1.0 } else { (age / 0.45).clamp(0.0, 1.0) } * (1.0 - ((age - 1.3) / 0.8).clamp(0.0, 1.0));
            if r < 0.01 { continue; }
            let c = self.craft.get(&h.id).map_or(h.site, |state| state.centre) + h.shift * (age / 0.45).clamp(0.0, 1.0);
            let level = |p: Vec3| Vec2::new(p.x - c.x, p.z - c.z).length();
            f = f.min(smooth(inner * r, outer * r, (level(p) - reach).max(0.0)));
            // Nor over it where the eye looks down on it.
            let Some(eye) = eye else { continue };
            let height = p.y - h.site.y;
            let ray = p - eye;
            if height > 0.0 && ray.y < -0.5 && ray.y < -0.5 * ray.length() {
                f = f.min(smooth(inner * r, outer * r, (level(p + ray * (-height / ray.y)) - reach).max(0.0)));
            }
        }
        f
    }
    /// A flying particle's opacity: with the clear zones, and the mist's by its height over the water.
    pub fn shown_alpha(&self, kind: Kind, p: &Particle, eye: Vec3) -> f32 {
        let look = look(kind);
        let alpha = p.alpha(look);
        match kind {
            Kind::Mist => alpha * (-(p.pos.y - p.aspect).max(0.0) / MIST_FALLOFF).exp(),
            Kind::Drops | Kind::Sheet | Kind::Slam => alpha,
            _ if self.holes.is_empty() => alpha,
            Kind::Haze => alpha * self.hole_factor(p.pos, 1.4, 2.6, 0.55 * p.size(look), true, None),
            Kind::Skirt => {
                let half = 0.5 * p.size(look) * (look.stretch[0] + look.stretch[1] * p.vel.length());
                alpha * self.hole_factor(p.pos, 1.25, 1.7, 0.7 * half, false, Some(eye))
            }
            _ => alpha * self.hole_factor(p.pos, 1.25, 1.7, 0.4 * p.size(look), false, Some(eye)),
        }
    }
    /// Low mist: `aspect` holds the water's height where it rose.
    fn mist(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, water: f32) {
        let angle = self.rng.unit() * TAU;
        self.emit_turned(Kind::Mist, pos, vel, size, life, MIST_ALPHA, water, angle);
    }

    fn touch(&mut self, craft: &Craft, slot: usize, dt: f32) {
        let clock = self.clock;
        let mut state = self.craft.remove(&craft.id).unwrap_or_default();
        let fresh = state.parts.len() != craft.hull.parts.len() || state.continuity != craft.continuity || clock - state.seen > 0.3;
        if fresh { state = State { continuity: craft.continuity, to_world: craft.to_world, ..Default::default() }; }
        let model_centre = (Vec3::from_array(craft.hull.mins) + Vec3::from_array(craft.hull.maxs)) * 0.5;
        // Each point's velocity from how the whole model moved.
        let rate = Affine3A { matrix3: (craft.to_world.matrix3 - state.to_world.matrix3) * (1.0 / dt),
            translation: (craft.to_world.translation - state.to_world.translation) / dt };
        let vel = rate.transform_point3(model_centre);
        if vel.length() > 400.0 { self.craft.insert(craft.id, State { seen: clock, ..Default::default() }); return; }
        state.to_world = craft.to_world;
        state.seen = clock;
        state.centre = craft.to_world.transform_point3(model_centre);
        if fresh || !state.moving {
            state.moving = true;
            state.parts = craft.hull.parts.iter().map(|_| Wetting::default()).collect();
        }

        let vh = Vec3::new(vel.x, 0.0, vel.z);
        let v = vh.length();
        let nose = craft.to_world.transform_vector3(Vec3::X);
        let level = Vec3::new(nose.x, 0.0, nose.z);
        let hd = if level.length() > 0.5 * nose.length() { level.normalize_or(Vec3::X) } else { state.heading.normalize_or(Vec3::X) };
        state.heading = hd;
        let cb = smooth(3.0, 5.0, v);
        let f = (hd * (1.0 - cb) + vh.normalize_or(hd) * cb).normalize_or(hd);
        let flow = Flow { origin: state.centre, f, s: Vec3::Y.cross(f), water: craft.water };

        let mut cuts: Vec<Cut> = Vec::new();
        let mut splashes: Vec<Splash> = Vec::new();
        state.part_height = vec![f32::MAX; craft.hull.parts.len()];
        state.part_sink = vec![0.0; craft.hull.parts.len()];
        let (mut low, mut shadow) = (f32::MAX, None);
        for (index, part) in craft.hull.parts.iter().enumerate() {
            let slice = cut_part(part, craft, &rate, &flow);
            low = low.min(slice.low);
            shadow = extent(slice.roof.iter().copied().chain(shadow.into_iter().flat_map(|(a, b)| [a, b])));
            let middle = (Vec3::from_array(part.mins) + Vec3::from_array(part.maxs)) * 0.5;
            let centre = craft.to_world.transform_point3(middle);
            let pv = rate.transform_point3(middle);
            let height = centre.y - craft.water.height(centre);
            state.part_height[index] = height;
            state.part_sink[index] = (-pv.y).max(0.0);
            let line = extent(slice.line.iter().copied());
            let mut cut = (!slice.under.is_empty() || !slice.line.is_empty()).then(|| {
                let (lo, hi) = extent(slice.line.iter().copied().chain(slice.under.iter().map(|u| u.0))).unwrap_or_default();
                let roof = Bins::new(&slice.roof);
                let outline = if line.is_some_and(|(a, b)| b.x > a.x) { Bins::new(&slice.line) }
                    else { Bins { x: [lo.x, hi.x], lo: [lo.y; BINS], hi: [hi.y; BINS] } };
                Cut { part: index, f: [lo.x, hi.x], s: [lo.y, hi.y], draft: slice.under.iter().map(|u| u.1).fold(0.0, f32::max), top: slice.top,
                    w: 1.0, group: 0, enter_t: -1.0, line: line.is_some_and(|(a, b)| b.x > a.x), outline, roof }
            });

            let wt = &mut state.parts[index];
            if !wt.seen { wt.dry = if slice.frac < 0.02 { 1.0 } else { 0.0 }; }
            else { wt.rate += ((slice.vol - wt.vol) / dt - wt.rate) * (dt / 0.08).clamp(0.0, 1.0); }
            (wt.vol, wt.seen) = (slice.vol, true);
            match line {
                Some((a, b)) => {
                    let size = b - a;
                    if let Some(last) = wt.line { let now = (size - last) / dt; wt.grow += (now - wt.grow) * (dt / 0.1).clamp(0.0, 1.0); }
                    wt.line = Some(size);
                }
                None => { wt.line = None; wt.grow = Vec2::ZERO; }
            }
            if wt.enter_t.is_none() || wt.dry > 0.3 {
                // Its long axis, where it has one: lying if near level.
                let size = Vec3::from_array(part.maxs) - Vec3::from_array(part.mins);
                let long = if size.x >= size.y.max(size.z) { Vec3::X } else if size.y >= size.z { Vec3::Y } else { Vec3::Z };
                let axis = craft.to_world.transform_vector3(long).normalize_or(Vec3::Y);
                let flat = Vec3::new(axis.x, 0.0, axis.z);
                wt.lying = flat.length() > 0.8;
                wt.ax = if wt.lying { flat.normalize() } else { f };
            }
            if let Some(impact) = enter(wt, &slice, &flow, clock, dt, pv, height) {
                let heavy = (VEHICLE_MASS_KG / craft.hull.parts.len() as f32 / (1000.0 * impact.0.powi(3)).max(1.0)).sqrt().clamp(0.3, 1.6);
                let (d, u) = impact;
                let t = clock - wt.enter_t.unwrap_or(clock);
                self.impacts.push(Impact { id: craft.id, part: index, site: wt.site, alt0: wt.alt0, u, d, t,
                    jet_at: 1.6 * (d / G).sqrt() * (1.0 + 1.2 * G * d / (u * u)), jet: None, travel: 0.0 });
                self.rings.push(Ring { site: wt.site, d, u, t, delay: 0.0, dur: 2.5 * (d / 2.5).sqrt(), amp: heavy,
                    band: ((wt.spread_max / u.max(0.1) - 1.0) / 0.5).clamp(0.0, 1.0) * ((u - 4.0) / 4.0).clamp(0.0, 1.0) });
                if self.impacts.len() > 32 { self.impacts.remove(0); }
                if self.rings.len() > 32 { self.rings.remove(0); }
            }
            if let Some(cut) = cut.as_mut() { cut.enter_t = wt.enter_t.unwrap_or(-1.0); }
            if cut.is_some() || wt.rate.abs() > 1e-3 {
                if let Some(splash) = splash_of(wt, &slice, cut.as_ref(), line, &cuts, pv, clock, craft, part, index) { splashes.push(splash); }
            }
            let Some(mut cut) = cut else { continue };
            if slice.top < 0.0 {
                cut.w = 1.0 + slice.top / SUBMERGED_FADE;
                if cut.w <= 0.0 { continue; }
            }
            cuts.push(cut);
        }
        if !cuts.is_empty() { self.wet.push(craft.id); }
        self.craft.insert(craft.id, state);
        for splash in &splashes {
            self.splash(splash, craft.id, &flow, &cuts, dt);
            let speed = match splash.hull {
                Some(hull) => hull.v,
                None if splash.since < 2.0 && splash.wt.u > 3.0 => splash.speed.max(splash.wt.u),
                None => splash.speed,
            };
            let kind = if splash.out_of { WaterSoundKind::Breach } else { WaterSoundKind::Slam };
            self.hear(Heard { id: craft.id, kind, at: flow.at(splash.fc, splash.sc, 0.0), speed, size: [splash.l, splash.b] });
        }
        if let Some(shadow) = shadow { self.skim(craft, slot, &flow, low, shadow, vh, cuts.is_empty(), dt); }
        if slot < PUSH_CRAFT {
            for cut in cuts.iter().filter(|cut| cut.line && cut.part < PUSH_PARTS) {
                let (x, y) = ((cut.f[0] + cut.f[1]) * 0.5, (cut.s[0] + cut.s[1]) * 0.5);
                let at = flow.at(x, y, 0.0);
                // As wide as it is across the flow, with some of its length.
                let radius = (0.5 * (cut.s[1] - cut.s[0]) + 0.15 * (cut.f[1] - cut.f[0])).clamp(0.3, 3.0) * cut.w;
                self.pushes.push(Push { slot: slot * PUSH_PARTS + cut.part, at: Vec2::new(at.x, at.z), vel: Vec2::new(vh.x, vh.z), radius,
                    continuity: craft.continuity ^ i32::from(craft.id) << 8 });
            }
        }
        if !cuts.is_empty() { self.run(craft.id, &flow, cuts, vh, dt); }
    }

    fn hear(&mut self, sound: Heard) {
        let force = |s: &Heard| s.speed * s.speed * s.size[0].max(0.2) * s.size[1].max(0.2);
        match self.heard.iter().position(|s| s.id == sound.id && s.kind == sound.kind) {
            Some(i) => if force(&sound) > force(&self.heard[i]) { self.heard[i] = sound; },
            None if self.heard.len() < 64 => self.heard.push(sound),
            None => {}
        }
    }

    /// The spray off the water under a craft flying low over it (see `SKIM_SPANS`): thrown out to both sides behind it,
    /// in the kinds and at the angles of a hull's bow spray, more the lower and the faster it goes. `low`: its lowest
    /// point over the water; `shadow`: its extent seen from above; `dry`: nothing of it is in the water.
    #[allow(clippy::too_many_arguments)]
    fn skim(&mut self, craft: &Craft, slot: usize, flow: &Flow, low: f32, shadow: (Vec2, Vec2), vh: Vec3, dry: bool, dt: f32) {
        let (from, to) = shadow;
        let (length, span) = (to.x - from.x, to.y - from.y);
        let near = 1.0 - low.max(0.0) / (SKIM_SPANS * span).clamp(SKIM_HEIGHT[0], SKIM_HEIGHT[1]);
        let v = vh.length();
        let strength = near.clamp(0.0, 1.0).powf(1.5) * smooth(SKIM_SPEED[0], SKIM_SPEED[1], v);
        // Not from a craft that is mostly under: its hull does the rest.
        if strength < 0.01 || flow.origin.y < craft.water.height(flow.origin) { return; }
        let low = low.max(0.0);
        self.hear(Heard { id: craft.id, kind: WaterSoundKind::Spray, at: flow.at(from.x, 0.5 * (from.y + to.y), 0.0), speed: v * strength,
            size: [length, 0.5 * span] });
        let much = dt * strength * 0.25 * span.clamp(1.0, 12.0) * self.amount;
        for side in [-1.0f32, 1.0] {
            // The air takes a moment to come down, by when the craft is further on, and spreads as it does.
            let middle = 0.5 * (from.y + to.y);
            let place = |r: &mut Rng, lift: f32| flow.at(from.x + 0.35 * length * r.unit() - 0.5 * low,
                middle + side * (0.5 * span * r.range(0.55, 1.05) + 0.3 * low * r.unit()), lift) - vh * dt * r.unit();
            for _ in 0..self.rng.count(much * SPRAY_RATE) {
                let r = &mut self.rng;
                let pos = place(r, 0.02);
                let vel = flow.s * side * v * r.range(0.06, 0.2) + Vec3::Y * v * r.range(0.05, 0.18) + flow.f * v * r.range(0.05, 0.3) + r.in_sphere() * 0.5;
                let (size, life) = (r.range(0.06, 0.14), r.range(0.5, 1.2));
                self.emit(Kind::Drops, pos, vel, size, life, 0.65);
            }
            for _ in 0..self.rng.count(much * SHEET_RATE * 0.5) {
                let r = &mut self.rng;
                let pos = place(r, 0.05);
                let vel = flow.s * side * v * r.range(0.06, 0.18) + Vec3::Y * v * r.range(0.06, 0.16) + flow.f * v * r.range(0.05, 0.25) + r.in_sphere() * 0.3;
                let (size, life) = (r.range(0.15, 0.35), r.range(0.6, 1.2));
                self.emit(Kind::Sheet, pos, vel, size, life, SHEET_ALPHA * 0.8);
            }
            for _ in 0..self.rng.count(much * MIST_RATE) {
                let r = &mut self.rng;
                let ground = place(r, 0.0);
                let vel = flow.s * side * v * r.range(0.04, 0.14) + Vec3::Y * MIST_RISE * r.range(0.4, 1.6) + flow.f * v * r.range(0.1, 0.35);
                let (lift, size, life) = (r.range(0.0, 0.4), r.range(0.8, 1.6), MIST_LIFE * r.range(0.6, 1.1));
                self.mist(ground + Vec3::Y * lift, vel, size, life, ground.y);
            }
            for _ in 0..self.rng.count(much * MIST_RATE * 0.25) {
                let r = &mut self.rng;
                let pos = place(r, 0.5);
                let vel = flow.s * side * v * r.range(0.04, 0.12) + Vec3::Y * v * r.range(0.02, 0.07) + flow.f * v * r.range(0.1, 0.3);
                let (size, life) = (r.range(1.2, 2.4), r.range(1.2, 2.4));
                self.emit(Kind::SplashMist, pos, vel, size, life, SPLASH_MIST_ALPHA);
            }
            // And presses on the water itself, once it is low enough.
            if dry && near > 0.25 && slot < PUSH_CRAFT {
                let at = flow.at(0.5 * (from.x + to.x), middle + side * 0.35 * span, 0.0);
                self.pushes.push(Push { slot: slot * PUSH_PARTS + usize::from(side > 0.0), at: Vec2::new(at.x, at.z), vel: Vec2::new(vh.x, vh.z),
                    radius: (0.15 * span * near).clamp(0.2, 1.2), continuity: !(craft.continuity ^ i32::from(craft.id) << 8) });
            }
        }
    }

    /// The wake of a hull running through the water: foam off its bows and stern, spray, mist.
    fn run(&mut self, id: u16, flow: &Flow, mut cuts: Vec<Cut>, vh: Vec3, dt: f32) {
        let v = vh.length();
        let n = cuts.len();
        for i in 0..n { cuts[i].group = i; }
        for i in 0..n { for j in i + 1..n {
            let (a, b) = (&cuts[i], &cuts[j]);
            let across = a.s[0] < b.s[1] + 0.05 && b.s[0] < a.s[1] + 0.05;
            let along = a.f[0] < b.f[1] + 0.5 && b.f[0] < a.f[1] + 0.5;
            if across && along {
                let (from, to) = (cuts[j].group, cuts[i].group);
                for cut in &mut cuts { if cut.group == from { cut.group = to; } }
            }
        } }
        let mut hulls: Vec<Hull> = (0..n).map(|_| Hull { f: [f32::MAX, f32::MIN], s: [f32::MAX, f32::MIN], ..Default::default() }).collect();
        let (mut draft_max, mut area_all) = (0.0f32, 0.0);
        for (i, c) in cuts.iter().enumerate() {
            let h = &mut hulls[c.group];
            h.f = [h.f[0].min(c.f[0]), h.f[1].max(c.f[1])];
            h.s = [h.s[0].min(c.s[0]), h.s[1].max(c.s[1])];
            h.draft = h.draft.max(c.draft);
            h.w = h.w.max(c.w);
            h.line |= c.line;
            if c.line { h.parts.push(i); area_all += c.outline.area(); }
            draft_max = draft_max.max(c.draft);
        }
        for (i, c) in cuts.iter().enumerate() {
            if !c.line && hulls[c.group].line { continue; }
            let o = &c.outline;
            let x0 = o.x[1];
            for side in [-1.0f32, 1.0] {
                let y0 = o.edge(x0 - 0.1 * (o.x[1] - o.x[0]), side);
                let mut exposure = f32::MAX;
                let mut blocked = hidden(&cuts, x0 - 0.1, c.roof.edge(x0 - 0.1, side) + side * 0.3, c.part);
                for (j, other) in cuts.iter().enumerate() {
                    if j == i { continue; }
                    let q = &other.outline;
                    if q.spans(x0, 0.3) {
                        let (lo, hi) = (q.edge(x0, -1.0), q.edge(x0, 1.0));
                        blocked |= if side > 0.0 { hi > y0 + 0.2 && lo < y0 + 1.0 } else { lo < y0 - 0.2 && hi > y0 - 1.0 };
                    }
                    if q.x[1] > x0 + 0.3 && q.x[0] <= x0 + 0.5 && other.s[1] >= c.s[0] - 0.05 && other.s[0] <= c.s[1] + 0.05 {
                        exposure = exposure.min((y0 - q.edge(x0.clamp(q.x[0], q.x[1]), side)) * side);
                    }
                }
                let w = if blocked { 0.0 } else if exposure == f32::MAX { 1.0 } else { exposure.clamp(0.0, 1.0) };
                if w > 0.05 {
                    hulls[c.group].bows.push(Bow { x: x0, side, cut: i, len: (o.x[1] - o.x[0]).max(0.1), w: w * c.w,
                        beam: (o.hi[BINS - 1] - o.lo[BINS - 1] + 0.3 * (c.s[1] - c.s[0])).max(0.1) });
                }
            }
        }
        // The hull's load on the water: a vehicle never floats at rest here, so against the deepest it has been.
        let Some(state) = self.craft.get_mut(&id) else { return };
        state.rest = [state.rest[0].max(draft_max), state.rest[1].max(area_all)];
        let now = if state.rest[0] > 1e-3 { (draft_max / state.rest[0]).clamp(0.0, 1.0) } else { 1.0 };
        let k = (dt / 0.3).clamp(0.0, 1.0);
        let load = state.load.map_or(now, |load| load + (now - load) * k);
        state.load = Some(load);
        state.area += (area_all - state.area) * k;
        let vr = v / FULL_SPEED;
        let planing = PLANING * (state.area / state.rest[1].max(1e-3) * vr * vr / PLANING_AREA).clamp(0.0, 1.0);
        let strength = (load * load).max(planing) * self.amount;
        if v < MIN_SPEED || strength <= 0.0 { return; }

        let intensity = self.amount;
        let k = ((v - MIN_SPEED) / (FULL_SPEED - MIN_SPEED)).clamp(0.0, 1.0);
        let dist = v * dt;
        let foam_strength = lerp(0.25, 1.0, strength);
        let (f, s) = (flow.f, flow.s);
        for h in hulls.iter().filter(|h| h.w > 0.0) {
            let (l, b) = ((h.f[1] - h.f[0]).max(0.1), (h.s[1] - h.s[0]).max(0.1));
            let a = FOAM_ALPHA * lerp(0.3, 1.0, k) * foam_strength;
            for bow in &h.bows {
                let outline = cuts[bow.cut].outline;
                let ps = (bow.beam * h.draft.max(0.05).max(bow.beam)).sqrt().clamp(0.3, 5.0);
                for _ in 0..self.rng.count(dist / FOAM_SPACING * 0.6 / ps * intensity.min(1.0) * h.w * bow.w) {
                    let x = bow.x - self.rng.unit() * 0.15 * bow.len;
                    let pv = s * bow.side * v * FOAM_SPREAD * self.rng.range(0.6, 1.1) + f * v * self.rng.range(0.0, 0.08);
                    let pos = flow.at(x, outline.edge(x, bow.side), 0.0) - vh * dt * self.rng.unit();
                    let angle = angle_of(s * bow.side * FOAM_SPREAD - f) + self.rng.range(-12.0, 12.0).to_radians();
                    let (size, life) = (ps * self.rng.range(0.9, 1.6), FOAM_LIFE * self.rng.range(0.7, 1.2));
                    self.foam(pos, pv, size, life, a, 1.8, angle);
                }
            }
            let ps = (0.8 * b).clamp(0.3, 2.2);
            for _ in 0..self.rng.count(dist * STERN_DENSITY * 0.36 * b / (ps * ps) * intensity.min(1.0) * h.w) {
                let u = self.rng.unit();
                let y = h.s[0] + b * u;
                let aft = h.parts.iter().filter_map(|&i| {
                    let o = &cuts[i].outline;
                    let span = (o.x[1] - o.x[0]) / BINS as f32;
                    (0..BINS).find(|&i| y >= o.lo[i] && y <= o.hi[i]).map(|i| o.x[0] + i as f32 * span)
                }).reduce(f32::min);
                let Some(x) = aft.or(h.parts.is_empty().then_some(h.f[0])) else { continue };
                let jit = self.rng.in_circle() * 0.3 * k;
                let pv = s * ((u - 0.5) * 2.0 * v * 0.06 + jit.x) + f * jit.y;
                let pos = flow.at(x + self.rng.unit() * 0.1 * l.min(2.0 * b), y, 0.0) - vh * dt * self.rng.unit();
                let angle = angle_of(f) + self.rng.range(-10.0, 10.0).to_radians();
                let (size, life) = (ps * self.rng.range(1.0, 1.8), FOAM_LIFE * self.rng.range(0.9, 1.4));
                self.foam(pos, pv, size, life, (a * 1.2).min(1.0), 1.8, angle);
            }
            let froude = (G * l).sqrt();
            let (spray_from, mist_from) = (SPRAY_MIN_SPEED.max(0.2 * froude), MIST_MIN_SPEED.max(0.25 * froude));
            if v > spray_from {
                let sp = ((v - spray_from) / 10.0).min(1.5) * strength * h.w;
                self.hear(Heard { id, kind: WaterSoundKind::Spray, at: flow.at(h.f[1], 0.5 * (h.s[0] + h.s[1]), 0.0), speed: v * strength.min(1.0), size: [l, b] });
                for bow in &h.bows {
                    let c = &cuts[bow.cut];
                    let (q, size) = (sp * bow.w * (bow.beam + 0.2), (bow.beam + 0.3).sqrt());
                    for sheet in [false, true] {
                        for _ in 0..self.rng.count(dt * q * if sheet { SHEET_RATE } else { SPRAY_RATE }) {
                            let x = bow.x - self.rng.unit() * self.rng.unit() * 0.25 * bow.len;
                            if hidden(&cuts, x, c.roof.edge(x, bow.side) + bow.side * 0.3, c.part) { continue; }
                            let from = flow.at(x, c.outline.edge(x, bow.side), if sheet { 0.05 } else { 0.02 }) - vh * dt * self.rng.unit();
                            let r = &mut self.rng;
                            if sheet {
                                let pv = s * bow.side * v * r.range(0.08, 0.22) + Vec3::Y * v * r.range(0.1, 0.24) + f * v * r.range(0.0, 0.25)
                                    + r.in_sphere() * 0.3;
                                let (size, life) = (r.range(0.2, 0.5) * size, r.range(0.7, 1.5));
                                self.emit(Kind::Sheet, from, pv, size, life, SHEET_ALPHA);
                            } else {
                                let pv = s * bow.side * v * r.range(0.1, 0.3) + Vec3::Y * v * r.range(0.05, 0.2) + f * v * r.range(-0.05, 0.2)
                                    + r.in_sphere() * 0.4;
                                let (size, life) = (r.range(0.08, 0.2) * size, r.range(0.5, 1.2));
                                self.emit(Kind::Drops, from, pv, size, life, 0.75);
                            }
                        }
                    }
                }
            }
            if v > mist_from {
                let mp = ((v - mist_from) / 10.0).min(1.5) * strength * h.w;
                for bow in &h.bows {
                    let c = &cuts[bow.cut];
                    for _ in 0..self.rng.count(dt * MIST_RATE * mp * bow.w * (bow.beam + 0.2)) {
                        let r = &mut self.rng;
                        let (back, out_by, lift) = (r.unit() * 0.25 * bow.len, r.range(0.0, 0.4), r.range(0.0, 0.4));
                        let x = bow.x - back;
                        if hidden(&cuts, x, c.roof.edge(x, bow.side) + bow.side * 0.3, c.part) { continue; }
                        let pv = f * v * r.range(0.2, 0.5) + s * bow.side * v * r.range(0.03, 0.12) + Vec3::Y * MIST_RISE * r.range(0.4, 1.6);
                        let (size, life) = (r.range(1.0, 2.0) * (bow.beam + 0.3).sqrt(), MIST_LIFE * r.range(0.7, 1.3));
                        let ground = flow.at(x, c.outline.edge(x, bow.side) + bow.side * out_by, 0.0) - vh * dt * r.unit();
                        self.mist(ground + Vec3::Y * lift, pv, size, life, ground.y);
                    }
                }
            }
        }
    }
}

/// Under another wet part, seen from above.
fn hidden(cuts: &[Cut], x: f32, y: f32, own: usize) -> bool { cuts.iter().any(|c| c.part != own && c.roof.under(x, y, 0.1)) }

fn cut_part(part: &crate::vehicle_fx::HullPart, craft: &Craft, rate: &Affine3A, flow: &Flow) -> Slice {
    let mut out = Slice { top: f32::MIN, low: f32::MAX, ..Default::default() };
    let points: Vec<(Vec2, f32, f32)> = part.vertices.iter().map(|&v| {
        let v = Vec3::from_array(v);
        let p = craft.to_world.transform_point3(v);
        (flow.of(p), p.y - craft.water.height(p), rate.transform_point3(v).y)
    }).collect();
    for &(q, h, _) in &points {
        out.roof.push(q);
        (out.top, out.low) = (out.top.max(h), out.low.min(h));
        if h < 0.0 { out.under.push((q, -h)); }
    }
    for t in &part.triangles {
        for e in 0..3 {
            let (Some(a), Some(b)) = (points.get(t[e] as usize), points.get(t[(e + 1) % 3] as usize)) else { continue };
            if a.1 * b.1 >= 0.0 { continue; }
            let u = a.1 / (a.1 - b.1);
            out.line.push(a.0.lerp(b.0, u));
            out.rise.push(a.2 + (b.2 - a.2) * u);
        }
    }
    // Its box's volume under the water: the height is linear across it.
    let (lo, hi) = (Vec3::from_array(part.mins), Vec3::from_array(part.maxs));
    let half = (hi - lo) * 0.5;
    let m = craft.to_world.matrix3;
    let [ax, ay, az] = [m.x_axis * half.x, m.y_axis * half.y, m.z_axis * half.z];
    out.box_vol = 8.0 * ax.length() * ay.length() * az.length();
    let centre = craft.to_world.transform_point3((lo + hi) * 0.5);
    out.frac = submerged(centre.y - craft.water.height(centre), Vec3::new(ax.y, ay.y, az.y));
    out.vol = out.box_vol * out.frac;
    out
}

/// A part's entry (`Entry`): dry for 0.3 s, then wet. Its size and speed (D, U) once its first 0.1 s is measured.
fn enter(wt: &mut Wetting, slice: &Slice, flow: &Flow, clock: f32, dt: f32, pv: Vec3, height: f32) -> Option<(f32, f32)> {
    let was_dry = wt.dry > 0.3;
    wt.dry = if slice.frac < 0.02 { wt.dry + dt } else { 0.0 };
    (wt.skirt_area, wt.skirt_spread, wt.skirt_blunt, wt.skirt_across) = (0.0, 0.0, 0.0, 0.0);
    if slice.frac < 0.02 { return None; }
    let un = (-pv.y).max(0.0);
    wt.un = un;
    if was_dry {
        let mid = if slice.line.is_empty() { Vec2::ZERO } else { slice.line.iter().sum::<Vec2>() / slice.line.len() as f32 };
        let mut tilt = Vec2::ZERO;
        if let Some((a, b)) = extent(slice.roof.iter().copied()).filter(|_| !slice.line.is_empty()) {
            let half = 0.25 * ((b.x - a.x) + (b.y - a.y));
            if half > 0.05 { tilt = ((mid - (a + b) * 0.5) * (1.3 / half)).clamp_length_max(1.0); }
        }
        *wt = Wetting { enter_t: Some(clock), u: un, seal_at: f32::MAX, alt0: height, tilt, site: flow.at(mid.x, mid.y, 0.0), ..wt.clone() };
        wt.impacted = false;
        (wt.lb, wt.lb_skirt, wt.spread_max, wt.lc_skirt, wt.spread_across, wt.flat) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        wt.sweep = Vec2::ZERO;
    }
    let enter_t = wt.enter_t?;
    let ax = if wt.lying { Vec2::new(wt.ax.dot(flow.f), wt.ax.dot(flow.s)) } else { Vec2::X };
    let turned = |q: &Vec2| Vec2::new(ax.dot(*q), ax.x * q.y - ax.y * q.x);
    let size = extent(slice.line.iter().map(turned)).map(|(a, b)| b - a);
    if clock - enter_t < SKIRT_WINDOW && slice.line.len() > 1 {
        let size = size.unwrap_or_default();
        grow(wt, slice, size, dt.max(0.02), wt.u.max(un).min(SPLASH_MAX_SPEED), ax);
    }
    if wt.impacted { return None; }
    wt.u = wt.u.max(un);
    if let Some(size) = size { wt.lb = wt.lb.max(size.x * size.y); }
    if clock - enter_t < 0.1 { return None; }
    wt.impacted = true;
    let (u, d) = (wt.u.min(SPLASH_MAX_SPEED), wt.lb.sqrt().max(0.2));
    let fr = u * u / (G * d);
    wt.seal_at = if fr > 11.0 { 5.75 * d / u.max(0.1) } else { f32::MAX };
    (u >= 3.0 && fr >= 1.0).then_some((d, u))
}

/// `Grow`: the waterline spreading while a part goes in, which throws the skirt.
fn grow(wt: &mut Wetting, slice: &Slice, size: Vec2, over: f32, eu: f32, ax: Vec2) {
    let (lb, across) = (size.x * size.y, (size.y - wt.lc_skirt).max(0.0) * 0.5 / over);
    wt.lc_skirt = wt.lc_skirt.max(size.y);
    wt.spread_across = wt.spread_across.max(across);
    if lb <= wt.lb_skirt { return; }
    let (da, spread) = (lb - wt.lb_skirt, (lb.sqrt() - wt.lb_skirt.sqrt()) * 0.5 / over);
    wt.skirt_spread = (wt.skirt_spread * wt.skirt_area + spread * da) / (wt.skirt_area + da);
    wt.skirt_across = (wt.skirt_across * wt.skirt_area + across * da) / (wt.skirt_area + da);
    wt.skirt_area += da;
    wt.skirt_blunt += da * blunt(spread, wt.tilt, eu);
    wt.lb_skirt = lb;
    wt.spread_max = wt.spread_max.max(spread);
    let slow = |spread: f32| (wt.u / (2.0 * spread).max(0.1) / SWEEP_FULL_SLOPE).clamp(0.0, 1.0);
    wt.sweep = if wt.lying {
        let cx = Vec2::new(-ax.y, ax.x);
        -(ax * wt.tilt.dot(ax) * slow(wt.spread_max) + cx * wt.tilt.dot(cx) * slow(wt.spread_across))
    } else { -wt.tilt * slow(wt.spread_max) };
    // Flat: its points under the water at one depth across their spread.
    let across_axis = if wt.lying { Vec2::new(-ax.y, ax.x) } else { Vec2::Y };
    let Some((a, b)) = extent(slice.under.iter().map(|u| u.0)) else { return };
    let half = if wt.lying { let c = slice.under.iter().map(|u| u.0.dot(across_axis)); 0.5 * (c.clone().fold(f32::MIN, f32::max) - c.fold(f32::MAX, f32::min)) }
        else { 0.25 * ((b.x - a.x) + (b.y - a.y)) };
    let depths = slice.under.iter().map(|u| u.1);
    let (hi, lo) = (depths.clone().fold(f32::MIN, f32::max), depths.fold(f32::MAX, f32::min));
    if half > 0.05 { wt.flat = wt.flat.max(1.0 - (((hi - lo) / half - 0.03) / 0.1).clamp(0.0, 1.0)); }
}

/// The splash a part makes this tick, if it goes in or out fast enough.
#[allow(clippy::too_many_arguments)]
fn splash_of(wt: &Wetting, slice: &Slice, cut: Option<&Cut>, line: Option<(Vec2, Vec2)>, others: &[Cut], pv: Vec3, clock: f32, craft: &Craft,
    part: &crate::vehicle_fx::HullPart, index: usize) -> Option<Splash> {
    let (lo, hi) = line.or(cut.map(|c| (Vec2::new(c.f[0], c.s[0]), Vec2::new(c.f[1], c.s[1]))))?;
    let (l, b) = (hi.x - lo.x, hi.y - lo.y);
    let area = (0.785 * l * b).max(0.3 * slice.box_vol.powf(2.0 / 3.0)).max(1e-3);
    let mut speed = wt.rate.abs() / area;
    let slam = SPLASH_MIN_SPEED.max(0.5 * (G * cut.map_or(0.0, |c| c.draft)).sqrt());
    let mid = (lo + hi) * 0.5;
    let since = wt.enter_t.map_or(f32::MAX, |t| clock - t);
    let air_entry = since < 2.0 && wt.u > 3.0;
    // A hull slamming down, or rising, by its own motion: as its waterline's fastest point does.
    let sign = if wt.rate > 0.0 { -1.0 } else { 1.0 };
    let (mut hull_v, mut hx) = (0.0f32, 0.0);
    let (mut h0, mut h1) = (f32::MAX, f32::MIN);
    if line.is_some() && !air_entry && wt.rate.abs() > 1e-3 {
        for (q, rise) in slice.line.iter().zip(&slice.rise) { if sign * rise > hull_v { hull_v = sign * rise; hx = q.x; } }
        for (q, rise) in slice.line.iter().zip(&slice.rise) { if sign * rise > 0.6 * hull_v { h0 = h0.min(q.x); h1 = h1.max(q.x); } }
    }
    let hull_slam = hull_v > HULL_SLAM_SPEED.max(SPLASH_MIN_SPEED + 0.5) && h1 >= h0;
    let (mut hl, mut hfc, mut aft) = (l, mid.x, 0.0);
    if hull_slam {
        aft = if hx > mid.x { -1.0 } else { 1.0 };
        hl = 1.4 * b;
        hfc = if aft < 0.0 { hi.x } else { lo.x } + aft * 0.5 * b;
    }
    let skirting = since < SKIRT_WINDOW && wt.rate >= 0.0;
    if skirting && air_entry && wt.skirt_area > 0.0 { speed = speed.max(wt.un); }
    if !(speed > slam || hull_slam) || wt.rate < 0.0 && pv.y < 0.3 || !skirting && hidden(others, mid.x, mid.y, index) { return None; }
    let over = speed - (slam - SPLASH_MIN_SPEED);
    let long = Vec3::from_array(part.maxs) - Vec3::from_array(part.mins);
    let axis = craft.to_world.transform_vector3(if long.y >= long.x.max(long.z) { Vec3::Y } else if long.x >= long.z { Vec3::X } else { Vec3::Z });
    Some(Splash {
        fc: hfc, sc: mid.y, l: hl.max(0.2), b: b.max(0.2), speed: if hull_slam { hull_v.max(over) } else { over },
        domed: since < f32::MAX && since > wt.seal_at, out_of: wt.rate < 0.0, vel: Vec3::new(pv.x, 0.0, pv.z), own: index,
        entry: air_entry && wt.rate >= 0.0, eu: wt.u.min(SPLASH_MAX_SPEED), ed: wt.lb.sqrt().max(0.2), since,
        keep: if wt.u > 0.1 { (wt.un / wt.u).clamp(0.0, 1.0) } else { 1.0 }, wt: wt.clone(),
        hull: hull_slam.then(|| HullSlam { v: hull_v, tan: axis.normalize_or(Vec3::X).y.abs().clamp(0.0, 0.999).asin().tan(), fwd: -aft }),
    })
}

