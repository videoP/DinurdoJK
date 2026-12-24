//! Weapon impacts as a shared wake source: the japro `sailing` branch's
//! dynamic-wave explosion and projectile ripples (cg_sailing.c
//! `CG_SailingExplosionEvent`, `CG_SailingTrackProjectile`; renderer
//! tr_sailing_fft.cpp `ApplyExplosion` / `ApplyInteraction`).
//!
//! Japro injects these into its own height-field sim. The shared Ninja wake
//! paints velocity only from tracked motion, so here each ripple is a set of
//! short-lived tracked points whose motion carries the japro impulse. The
//! client decides acceptance, surface height and strength (japro's event
//! logic); each field (river, Ocean2, Coast, lake, lava) then applies its own
//! contact test and mesh / normal response, exactly as for actors.
//!
//! Strength mapping: japro's player wake (`ApplyInteraction` with the
//! player's raw horizontal velocity, amplitude 0.20 x 10, surface coupling
//! 0.65) is the reference, because our wake already turns a player's real
//! velocity into strokes. An impulse is converted to the player speed that
//! produces the same japro force, then rescaled so its time integral over
//! our `RIPPLE_MS` equals japro's over its own lifetime.
use super::{ActorKind, ActorSample, MAX_TRACKS};
use std::sync::atomic::{AtomicU32, Ordering};

/// cg_waterImpactStrength: host scale on every weapon ripple (1 = japro).
static STRENGTH_BITS: AtomicU32 = AtomicU32::new(0x3f80_0000);
pub fn set_impact_strength(scale: f32) {
    let scale = if scale.is_finite() { scale.clamp(0.0, 4.0) } else { 1.0 };
    STRENGTH_BITS.store(scale.to_bits(), Ordering::Relaxed);
}
pub fn impact_strength() -> f32 { f32::from_bits(STRENGTH_BITS.load(Ordering::Relaxed)) }

/// japro MAX_SAILING_RENDER_EXPLOSION_RIPPLES / _PROJECTILE_RIPPLES.
pub const EXPLOSION_SLOTS: usize = 8;
pub const PROJECTILE_SLOTS: usize = 8;
pub const RING_POINTS: usize = 8;
/// Tracked ids reserved after the protocol entity namespace.
pub const IMPACT_TRACKS: usize = EXPLOSION_SLOTS * RING_POINTS + PROJECTILE_SLOTS;
const EXPLOSION_ID_BASE: usize = MAX_TRACKS;
const PROJECTILE_ID_BASE: usize = MAX_TRACKS + EXPLOSION_SLOTS * RING_POINTS;
/// Host ripple duration (japro: explosion 120 ms, projectile 100 ms). Longer
/// so the fixed-step fields consume several strokes; the impulse is
/// rescaled to keep japro's integrated push.
const RIPPLE_MS: i32 = 240;
const EXPLOSION_LIFETIME_MS: f32 = 120.0;
const PROJECTILE_LIFETIME_MS: f32 = 100.0;

/// japro player wake reference: waveAmplitudeScale 0.20 * STRENGTH_SCALE 10,
/// SURFACE_COUPLING 0.65, ApplyInteraction's 1.65 gain, vertical 0.35.
const PLAYER_AMPLITUDE: f32 = 0.20 * 10.0 * 0.65;
const PLAYER_FORCE_GAIN: f32 = 1.65;
const PLAYER_VERTICAL: f32 = 0.35;
/// japro projectile descriptor: radius 18, horizontal velocity * 0.12
/// (clamped to 1600 in the shader), vertical * 0.08, amplitude scale * 5,
/// immersion 1 (the ripple sits at the base height).
pub const PROJECTILE_RADIUS: f32 = 18.0;
const PROJECTILE_HORIZONTAL: f32 = 0.12;
const PROJECTILE_HORIZONTAL_CLAMP: f32 = 1600.0;
const PROJECTILE_VERTICAL: f32 = 0.08;
const PROJECTILE_STRENGTH_SCALE: f32 = 5.0;
/// japro ApplyExplosion: Laplacian-of-Gaussian, sigma = 0.40 * radius.
const EXPLOSION_SIGMA: f32 = 0.40;

/// How long one ripple lives: a body that keeps displacing water renews it at this interval.
pub const DISPLACEMENT_MS: i32 = RIPPLE_MS;

const _: () = assert!(PROJECTILE_ID_BASE + PROJECTILE_SLOTS <= u16::MAX as usize);
const _: () = assert!(jka_ninja::WAKE_MAX_TRACKS >= MAX_TRACKS + 64 * 12 + IMPACT_TRACKS);

#[derive(Clone, Copy)]
struct Explosion {
    surface: [f32; 3],
    radius: f32,
    /// Ring speed (map units/s, japro-equivalent) and vertical sign.
    speed: f32,
    sign: f32,
    band: f32,
    start_ms: i32,
    continuity: i32,
    phase: f32,
}

#[derive(Clone, Copy)]
struct Projectile {
    entry: [f32; 3],
    velocity: [f32; 3],
    band: f32,
    start_ms: i32,
    continuity: i32,
}

/// A projectile's japro ripple impulse as the player-wake-equivalent
/// velocity (map units/s) our wake and the river bodies consume. `None` when
/// the scale is off or the input is unusable.
pub fn projectile_wake_velocity(velocity_map_s: [f32; 3], amplitude: f32) -> Option<[f32; 3]> {
    if !velocity_map_s.iter().all(|v| v.is_finite()) || !(amplitude > 0.0 && amplitude.is_finite()) { return None; }
    // Shader descriptor, then the player speed with the same force.
    let mut horizontal = [velocity_map_s[0] * PROJECTILE_HORIZONTAL, velocity_map_s[1] * PROJECTILE_HORIZONTAL];
    let speed = horizontal[0].hypot(horizontal[1]);
    if speed > PROJECTILE_HORIZONTAL_CLAMP { horizontal = horizontal.map(|v| v * PROJECTILE_HORIZONTAL_CLAMP / speed); }
    let gain = amplitude * PROJECTILE_STRENGTH_SCALE / PLAYER_AMPLITUDE
        * (PROJECTILE_LIFETIME_MS / RIPPLE_MS as f32) * impact_strength();
    if !(gain > 0.0) { return None; }
    let vertical = velocity_map_s[2] * PROJECTILE_VERTICAL / PLAYER_VERTICAL;
    Some([horizontal[0] * gain, horizontal[1] * gain, vertical * gain])
}

/// Active ripples on one timeline. Owned by the session; emits tracked
/// samples into the same actor list the Ninja fields consume.
#[derive(Default)]
pub struct WakeImpacts {
    explosions: [Option<Explosion>; EXPLOSION_SLOTS],
    projectiles: [Option<Projectile>; PROJECTILE_SLOTS],
    generation: i32,
}

fn free_or_oldest<T: Copy>(slots: &[Option<T>], start: impl Fn(&T) -> i32) -> usize {
    slots.iter().position(Option::is_none).unwrap_or_else(|| {
        (0..slots.len()).min_by_key(|&s| slots[s].as_ref().map_or(i32::MIN, &start)).unwrap_or(0)
    })
}

impl WakeImpacts {
    pub fn clear(&mut self) {
        self.explosions = [None; EXPLOSION_SLOTS];
        self.projectiles = [None; PROJECTILE_SLOTS];
    }

    fn next_continuity(&mut self) -> i32 {
        // A fresh continuity per ripple: a reused slot id never connects to
        // the previous ripple in ActorHistory or a field's stroke history.
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    /// CG_SailingAddExplosionRipple. `surface_map` is the impact column on the
    /// water surface; `strength` is japro's attenuated, signed strength
    /// (negative above the surface). `band_map` is the contact half-height.
    pub fn push_explosion(&mut self, surface_map: [f32; 3], radius_map: f32, strength: f32, band_map: f32, time_ms: i32) {
        self.push_explosion_ring(surface_map, radius_map, strength, strength.signum(), band_map, time_ms);
    }

    /// An explosion with no CPU-visible liquid surface (river water exists
    /// only in the river sim). Sent at the explosion height with its vertical
    /// reach as the band, so each field's own contact decides; without a
    /// surface there is no japro fade or sign.
    pub fn push_unresolved_explosion(&mut self, origin_map: [f32; 3], radius_map: f32, strength: f32, reach_map: f32, time_ms: i32) {
        self.push_explosion_ring(origin_map, radius_map, strength.abs(), 0.0, reach_map, time_ms);
    }

    /// Water a body displaces while it moves vertically through the surface (host, not japro): the
    /// fields are 2D and see no stroke from that motion. The ring starts at the footprint's edge and
    /// runs outward while the body sinks (`speed_map_s` > 0), inward while it rises.
    pub fn push_displacement(&mut self, surface_map: [f32; 3], footprint_map: f32, speed_map_s: f32, band_map: f32, time_ms: i32) {
        if !surface_map.iter().all(|v| v.is_finite()) || !(footprint_map > 0.0 && footprint_map.is_finite())
            || !speed_map_s.is_finite() || speed_map_s == 0.0 || !(band_map > 0.0) { return; }
        // A wide body renews its ring four times a second: at its own speed (the sunken_palace crane
        // drops a 10 m stone at 150 units/s) that fills the whole field with foam.
        // Small ones keep their speed.
        let max_speed = (12_000.0 / footprint_map).clamp(60.0, 1000.0);
        // Inward, the ring must not cross the centre within its life.
        let speed = speed_map_s.clamp(-max_speed.min(2.0 * footprint_map), max_speed);
        let slot = free_or_oldest(&self.explosions, |e| e.start_ms);
        let continuity = self.next_continuity();
        self.explosions[slot] = Some(Explosion { surface: surface_map,
            radius: footprint_map / (std::f32::consts::SQRT_2 * EXPLOSION_SIGMA), speed, sign: 0.0, band: band_map,
            start_ms: time_ms, continuity, phase: 0.0 });
    }

    fn push_explosion_ring(&mut self, surface_map: [f32; 3], radius_map: f32, strength: f32, sign: f32, band_map: f32, time_ms: i32) {
        if !surface_map.iter().all(|v| v.is_finite()) || !(radius_map > 0.0 && radius_map.is_finite())
            || !strength.is_finite() || strength == 0.0 || !(band_map > 0.0) { return; }
        // Peak of ApplyExplosion's source (strength * LoG(0)) expressed as the
        // player speed with the same ApplyInteraction force.
        let speed = strength.abs() / (PLAYER_AMPLITUDE * PLAYER_FORCE_GAIN)
            * (EXPLOSION_LIFETIME_MS / RIPPLE_MS as f32) * impact_strength();
        if !(speed > 0.0) { return; }
        let slot = free_or_oldest(&self.explosions, |e| e.start_ms);
        let continuity = self.next_continuity();
        let hash = (continuity as u32).wrapping_mul(0x9E37_79B1);
        let phase = hash as f32 / u32::MAX as f32 * std::f32::consts::TAU / RING_POINTS as f32;
        self.explosions[slot] = Some(Explosion { surface: surface_map, radius: radius_map, speed,
            sign, band: band_map, start_ms: time_ms, continuity, phase });
    }

    /// CG_SailingAddProjectileRipple. `velocity_map_s` is the projectile's
    /// velocity relative to the water at the entry time; `amplitude` is
    /// CG_SailingProjectileRippleScale.
    pub fn push_projectile(&mut self, entry_map: [f32; 3], velocity_map_s: [f32; 3], amplitude: f32, band_map: f32, time_ms: i32) {
        if !entry_map.iter().all(|v| v.is_finite()) || !(band_map > 0.0) { return; }
        let Some(velocity) = projectile_wake_velocity(velocity_map_s, amplitude) else { return };
        let slot = free_or_oldest(&self.projectiles, |p| p.start_ms);
        let continuity = self.next_continuity();
        self.projectiles[slot] = Some(Projectile { entry: entry_map, velocity, band: band_map, start_ms: time_ms, continuity });
    }

    /// Append this frame's ripple points (sampled at `now_ms`, the same clock
    /// as the actor samples) and retire finished ripples.
    pub fn append_samples(&mut self, now_ms: i32, out: &mut Vec<ActorSample>) {
        let age_of = |start: i32| {
            let age = i64::from(now_ms) - i64::from(start);
            // Finished, or the timeline jumped back past it (demo seek).
            if age > i64::from(RIPPLE_MS) || age < -1000 { None } else { Some(age) }
        };
        let sample = |id: usize, continuity, p: [f32; 3], half: f32, z: f32, band: f32, velocity| ActorSample {
            id: id as u16, kind: ActorKind::Impact, continuity, time_ms: now_ms, origin_map: p,
            mins_map: [p[0] - half, p[1] - half, z - band], maxs_map: [p[0] + half, p[1] + half, z + band],
            velocity_map_s: Some(velocity), grounded: false, river_bones: None,
        };
        for (slot, entry) in self.explosions.iter_mut().enumerate() {
            let Some(e) = *entry else { continue };
            let Some(age) = age_of(e.start_ms) else { *entry = None; continue };
            if age < 0 { continue; }
            let t = age as f32 * 0.001;
            // The ring starts at the LoG zero crossing (sqrt(2) sigma), where
            // japro's central impulse meets its opposing annulus, and carries
            // the impulse outward. The signed vertical part is japro's own.
            let r = std::f32::consts::SQRT_2 * EXPLOSION_SIGMA * e.radius + e.speed * t;
            let half = (std::f32::consts::TAU * r / RING_POINTS as f32 * 0.6).max(EXPLOSION_SIGMA * e.radius * 0.5);
            let [ox, oy, oz] = e.surface;
            for k in 0..RING_POINTS {
                let (s, c) = (e.phase + k as f32 * std::f32::consts::TAU / RING_POINTS as f32).sin_cos();
                let p = [ox + c * r, oy + s * r, oz + e.sign * e.speed * t];
                out.push(sample(EXPLOSION_ID_BASE + slot * RING_POINTS + k, e.continuity, p, half, oz, e.band,
                    [c * e.speed, s * e.speed, e.sign * e.speed]));
            }
        }
        for (slot, entry) in self.projectiles.iter_mut().enumerate() {
            let Some(p) = *entry else { continue };
            let Some(age) = age_of(p.start_ms) else { *entry = None; continue };
            if age < 0 { continue; }
            let t = age as f32 * 0.001;
            let at = std::array::from_fn(|i| p.entry[i] + p.velocity[i] * t);
            out.push(sample(PROJECTILE_ID_BASE + slot, p.continuity, at, PROJECTILE_RADIUS, p.entry[2], p.band, p.velocity));
        }
    }
}
