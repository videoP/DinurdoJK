//! OpenJK CG_Missile (cg_ents.c), the missile/impact visuals registered by
//! CG_RegisterWeapon (cg_weaponinit.c) and fx_*.c, and the effect-playing
//! entity events: EV_MISSILE_HIT/MISS/MISS_METAL and EV_PLAY_EFFECT[_ID].
//! Vanilla branches only (JA+/JAPRO "tribes" substitutions are not ported).

use super::impact_saber_definition;
mod storm;
pub use storm::StormScene;
use super::{
    bleeding::{is_bloodless_target, HitBlood},
    custom_saber_rgb, event_presenter::EventDispatchResult, ClientGameState, PresentationEvent,
    PresentedEntity, SABER_BLACK,
};
use super::footsteps::{self, FootstepImpact, FootstepStages};
use super::media_plan;
use super::player_presenter::PlayerFxRequest;
use super::saber_melt::SaberMelt;
use crate::{
    fx::{
        system::{EffectId, FxBlade, FxClass, FxDraw, FxFrame, FxLight, FxModel, FxLightKind, FxLightSegment, FxSound, FxStats, FxSystem, FxAutoLightCandidate, FxDecalSpawn},
        template::{Rng, PrimType},
    },
    ui::{FootprintMode, SaberMarkMode},
};
use jka_assets::{
    pk3::AssetSearchPath,
    vehicle::{load_vehicle_definitions, VehicleDefinitions, VehicleWeaponTable},
    saber::{load_saber_definitions, SaberDefinitions},
    siege::SiegeClassVisual,
};
use jka_protocol::entity_event::EntityEvent;
use jka_movement::{CollisionWorld, TraceQuery, TraceWorld, ENTITY_WORLD};
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc,
    thread::{self, JoinHandle},
};

// Live, non-archived console cvar. Never require a shell environment variable
// or a renderer restart to time client-side FX assembly.
static FX_CPU_TRACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn fx_cpu_trace_enabled() -> bool {
    FX_CPU_TRACE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_fx_cpu_trace(enabled: bool) {
    FX_CPU_TRACE.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

const WP_SABER: i32 = 3;
const WP_BRYAR_PISTOL: i32 = 4;
const WP_BLASTER: i32 = 5;
const WP_DISRUPTOR: i32 = 6;
const WP_BOWCASTER: i32 = 7;
const WP_REPEATER: i32 = 8;
const WP_DEMP2: i32 = 9;
// effectTypes_t, not the weapon enum (the numeric values happen to coincide).
const EFFECT_EXPLOSION_DEMP2ALT: i32 = 9;
pub(super) const DEMP2_SHELL_MODEL: &str = "models/items/sphere.md3";
pub(super) const DEMP2_SHELL_SHADER: &str = "gfx/effects/demp2shell";
const DEMP2_SHELL_LIFE_MS: i32 = 800;
const MAX_FADE_SCALE_MODELS: usize = 2048;
const WP_FLECHETTE: i32 = 10;
const WP_ROCKET_LAUNCHER: i32 = 11;
const WP_THERMAL: i32 = 12;
const WP_TRIP_MINE: i32 = 13;
const EF_FIRING: i32 = 1 << 9;
const FP_SEE: i32 = 14;
const WP_DET_PACK: i32 = 14;
const WP_CONCUSSION: i32 = 15;
const WP_BRYAR_OLD: i32 = 16;
// TaystJK bg_public.h weaponstate_t (0 = WEAPON_READY).
const WEAPON_CHARGING: i32 = 4;
const WEAPON_CHARGING_ALT: i32 = 5;

/// cg_weapons.c CG_AddPlayerWeapon: charge effect shader and scale. The
/// client/server clock is milliseconds; full charge visuals take one second.
/// These states come from playerState.weaponstate or entityState.modelindex2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponCharge {
    shader: &'static str,
    progress: f32,
    scale: f32,
}

pub fn weapon_charge(
    weapon: i32, weapon_state: i32, charge_start_ms: i32, now_ms: i32,
) -> Option<WeaponCharge> {
    let (shader, scale) = match (weapon, weapon_state) {
        (WP_BRYAR_PISTOL | WP_BRYAR_OLD, WEAPON_CHARGING_ALT) =>
            ("gfx/effects/bryarFrontFlash", 1.0),
        (WP_BOWCASTER, WEAPON_CHARGING) => ("gfx/effects/greenFrontFlash", 1.0),
        (WP_DEMP2, WEAPON_CHARGING_ALT) => ("gfx/misc/lightningFlash", 1.75),
        _ => return None,
    };
    Some(WeaponCharge {
        shader,
        progress: ((now_ms as i64 - charge_start_ms as i64) as f32 * 0.001).clamp(0.0, 1.0),
        scale,
    })
}

/// TaystJK's `CGCam_Shake` during charging, only at cg_screenShake >= 2.
/// Never call for another player's weapon (the caller owns the viewer gate).
pub fn weapon_charge_shake(
    weapon: i32, weapon_state: i32, charge_start_ms: i32, now_ms: i32,
) -> Option<f32> {
    weapon_charge(weapon, weapon_state, charge_start_ms, now_ms).map(|charge| {
        if charge.progress >= 1.0 { 0.2 } else { charge.progress * charge.progress * 0.6 }
    })
}
const WP_EMPLACED_GUN: i32 = 17;
const WP_TURRET: i32 = 18;
const G2_MODEL_PART: i32 = 50;

const EF_ALT_FIRING: i32 = 1 << 10;
const EF_JETPACK_ACTIVE: i32 = 1 << 11;
const EF_MISSILE_STICK: i32 = 1 << 22;


/// A single local missile-flight model shared by jaPRO cosmetic rockets and
/// speculative self-knockback. Collision is only requested by knockback;
/// normal projectile presentation stays collision-free.
pub const RACE_ROCKET_SPEED: f32 = 900.0;
pub const RACE_ROCKET_PRESTEP_MS: i32 = 50;

#[derive(Clone, Copy, Debug)]
pub struct LocalMissileFlight {
    pub origin: [f32; 3],
    pub velocity: [f32; 3],
    pub start_time: i32,
    pub gravity: bool,
}

impl LocalMissileFlight {
    pub fn new(origin: [f32; 3], direction: [f32; 3], speed: f32, start_time: i32, gravity: bool) -> Self {
        Self { origin, velocity: direction.map(|axis| axis * speed), start_time, gravity }
    }

    /// Quake3 SnapVector truncates to integers when serializing the missile
    /// trajectory. Preserve parity for the specific race rocket that uses it.
    pub fn snapped_to_network(mut self) -> Self {
        for coordinate in &mut self.origin { *coordinate = coordinate.trunc(); }
        for component in &mut self.velocity { *component = component.trunc(); }
        self
    }

    pub fn position(self, now: i32) -> [f32; 3] {
        let dt = now.saturating_sub(self.start_time).max(0) as f32 * 0.001;
        let mut point = self.origin;
        for (coordinate, speed) in point.iter_mut().zip(self.velocity) {
            *coordinate += speed * dt;
        }
        if self.gravity { point[2] -= 400.0 * dt * dt; }
        point
    }

    pub fn direction(self, now: i32) -> [f32; 3] {
        let mut velocity = self.velocity;
        if self.gravity {
            velocity[2] -= 800.0 * now.saturating_sub(self.start_time).max(0) as f32 * 0.001;
        }
        normalize_or_up(velocity)
    }
}

/// TaystJK CG_GetMuzzlePoint. Race rockets use a centered muzzle; the
/// ordinary local missile presentation keeps its existing per-weapon offsets.
pub fn local_projectile_muzzle(
    origin: [f32; 3], angles: [f32; 3], view_height: f32,
    weapon: i32, center_muzzle: bool,
) -> ([f32; 3], [f32; 3]) {
    let axis = angles_to_axis(angles);
    let mut muzzle = origin;
    for i in 0..3 { muzzle[i] += 12.0 * axis[0][i]; }
    muzzle[2] += view_height;
    if !center_muzzle {
        // AngleVectors' `right` corresponds to -axis[1].
        let (right, up): (f32, f32) = match weapon {
            WP_BRYAR_PISTOL | WP_BLASTER | WP_DEMP2 | WP_FLECHETTE
            | WP_CONCUSSION | WP_BRYAR_OLD => (6.0, -6.0),
            WP_BOWCASTER => (2.0, -6.0),
            WP_REPEATER => (4.0, -6.0),
            WP_ROCKET_LAUNCHER => (8.0, -4.0),
            WP_THERMAL => (0.0, -4.0),
            WP_TRIP_MINE => (0.0, -10.0),
            _ => (0.0, 0.0),
        };
        for i in 0..3 {
            muzzle[i] -= right * axis[1][i];
            muzzle[i] += up * axis[2][i];
        }
    }
    (muzzle, axis[0])
}

/// Purely cosmetic. No collision, damage, or server entity is created.
#[derive(Clone, Copy, Debug)]
struct SimulatedProjectile {
    id: u16,
    weapon: i32,
    alt: bool,
    owner: i32,
    start_time: i32,
    end_time: i32,
    origin: [f32; 3],
    velocity: [f32; 3],
    gravity: bool,
    match_radius: f32,
    last_fx_time: i32,
}

impl SimulatedProjectile {
    fn flight(self) -> LocalMissileFlight {
        LocalMissileFlight {
            origin: self.origin, velocity: self.velocity,
            start_time: self.start_time, gravity: self.gravity,
        }
    }
    fn position(self, now: i32) -> [f32; 3] { self.flight().position(now) }
    fn direction(self, now: i32) -> [f32; 3] { self.flight().direction(now) }
}

/// TaystJK `CG_GetBulletSpeed` plus Tribes substitutions.
fn simulated_projectile_speed(weapon: i32, alt: bool, tribes: bool, sniper: bool) -> Option<f32> {
    Some(match (weapon, alt) {
        (WP_BRYAR_PISTOL, _) if !tribes => 1600.0, // WT_TRIBES Colt is hitscan
        (WP_BRYAR_OLD, _) => if tribes { 10440.0 } else { 1600.0 }, // server WP_FireBryarPistol
        (WP_BLASTER, _) => if tribes { 10440.0 } else { 2300.0 },
        (WP_DISRUPTOR, _) if sniper => if tribes { 32000.0 } else { 9000.0 },
        (WP_BOWCASTER, _) => if tribes { 3040.0 } else { 1300.0 },
        (WP_REPEATER, false) => if tribes { 10440.0 } else { 1600.0 },
        (WP_REPEATER, true) => if tribes { 2000.0 } else { 1100.0 },
        (WP_DEMP2, false) => 1800.0,
        (WP_FLECHETTE, false) => 3500.0,
        (WP_FLECHETTE, true) => if tribes { 2000.0 } else { 1050.0 },
        (WP_ROCKET_LAUNCHER, _) if tribes => 3040.0,
        (WP_ROCKET_LAUNCHER, false) => RACE_ROCKET_SPEED,
        (WP_ROCKET_LAUNCHER, true) => 450.0,
        (WP_THERMAL, _) => if tribes { 1800.0 } else { 550.0 },
        (WP_TRIP_MINE, _) => 550.0,
        (WP_CONCUSSION, false) => if tribes { 3040.0 } else { 3000.0 },
        (WP_CONCUSSION, true) if tribes => 1000.0, // spinfusor alt; normal alt is hitscan
        _ => return None, // beam / hitscan / stun / saber / unsupported alt modes
    })
}

fn simulated_projectile_gravity(weapon: i32, alt: bool, tribes: bool, sniper: bool) -> bool {
    matches!((weapon, alt), (WP_REPEATER, true) | (WP_FLECHETTE, true) | (WP_TRIP_MINE, _))
        || (weapon == WP_DISRUPTOR && sniper)
        || (weapon == WP_BOWCASTER && tribes)
        || (weapon == WP_ROCKET_LAUNCHER && tribes)
}

/// Quake Q_random / Q_crandom, bit-exact 69069 LCG from q_shared.c.
fn simulated_random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(69069).wrapping_add(1);
    (*seed & 0xffff) as f32 / 65536.0
}

const TR_STATIONARY: i32 = 0;
const TR_INTERPOLATE: i32 = 1;

/// TaystJK overloads EF_JETPACK_ACTIVE specifically for vehicle missiles.
/// Their otherEntityNum2 is a .vwp index, never CS_EFFECTS.
fn is_vehicle_projectile(flags: i32, other_entity_num2: i32) -> bool {
    other_entity_num2 > 0 && flags & EF_JETPACK_ACTIVE != 0
}


const MAX_EFX_BYTES: usize = 65536;
const CONTINUOUS_FX_BACKFILL_MAX_MS: i32 = 250;
// bg_public.h ET_FX states, carried in entityState.modelindex2.
const FX_STATE_OFF: i32 = 0;
const FX_STATE_ONE_SHOT_LIMIT: i32 = 10;

// OpenJK MASK_SOLID is CONTENTS_SOLID|CONTENTS_TERRAIN. Saber contact is kept
// on the presentation collision clone so it never mutates gameplay/prediction.
const CONTENTS_SOLID: i32 = 0x0000_0001;
const CONTENTS_TERRAIN: i32 = 0x0000_1000;
const SABER_CONTACT_MASK: i32 = CONTENTS_SOLID | CONTENTS_TERRAIN;
const SURF_NOIMPACT: i32 = 0x0008_0000;
const SURF_NOMARKS: i32 = 0x0010_0000;
// OpenJK cg_marks.cpp: MARK_TOTAL_TIME=10000, MARK_FADE_TIME=1000.
// CG_CreateSaberMarks backdates the glow by 8500 ms, giving it 1500 ms total
// (500 ms full intensity + the final 1000 ms fade). Keep Legacy exact.
const SABER_MARK_LIFETIME_MS: i32 = 10_000;
const SABER_MARK_FADE_MS: i32 = 1_000;
const SABER_GLOW_LIFETIME_MS: i32 = 1_500;
const SABER_MARK_MAX: usize = 768;
/// Enhanced mode: minimum spacing of the stock contact spark burst per blade.
const ENHANCED_SPARK_INTERVAL_MS: i32 = 110;
const MAX_SABER_BLADES: usize = 8;

// Enhanced marks deliberately remain presentation-only. Rapier is a rigid-body
// solver, not a viscous/soft-body surface solver; using it for attached melt
// would produce detached beads/chunks rather than a coherent molten wall. If
// cooled slag later breaks free, those detached pieces can become Rapier bodies.

/// The authored ET_FX delay is a game-time cadence, not a render-frame
/// callback. A zero-delay runner is sampled no faster than cg_fxFPS when
/// fixed-rate FX is active; nonzero authored delays are preserved.
fn fx_runner_cadence_ms(authored_delay: i32, fx_fps: u32) -> i32 {
    if authored_delay == 0 && fx_fps != crate::fx::FX_FPS_LEGACY_JKA {
        (1000 / fx_fps.max(1)).max(1) as i32
    } else {
        authored_delay.max(1)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct EntityFxState { next_time: i32, one_shot_sequence: i32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MissileFxGeneration {
    trajectory_time: i32,
    weapon: i32,
    custom_effect: i32,
    alt_fire: bool,
}

#[derive(Clone, Debug)]
struct MissileFxState {
    generation: MissileFxGeneration,
    last_time: i32,
    last_origin: [f32; 3],
    next_sample_time: f64,
}

#[derive(Clone, Copy, Debug)]
struct ForceFxCadence {
    name: &'static str,
    last_seen_time: i32,
    next_sample_time: f64,
}

/// Preserve 0 = stock render-frame spawning. A fixed rate samples each Force
/// user separately, avoiding cross-player starvation and repeated-frame piles.
fn force_fx_sample_due(
    active: &mut HashMap<u16, ForceFxCadence>, entity_num: u16,
    name: &'static str, time: i32, fps: u32,
) -> bool {
    if fps == crate::fx::FX_FPS_LEGACY_JKA { return true; }
    let period = 1000.0 / f64::from(fps.max(1));
    use std::collections::hash_map::Entry;
    let state = match active.entry(entity_num) {
        Entry::Vacant(slot) => {
            slot.insert(ForceFxCadence {
                name, last_seen_time: time, next_sample_time: f64::from(time) + period,
            });
            return true;
        }
        Entry::Occupied(slot) => slot.into_mut(),
    };
    if state.name != name || time < state.last_seen_time
        || time > state.last_seen_time.saturating_add(200) {
        *state = ForceFxCadence {
            name, last_seen_time: time, next_sample_time: f64::from(time) + period,
        };
        return true;
    }
    state.last_seen_time = time;
    if f64::from(time) + 1.0e-6 < state.next_sample_time { return false; }
    let missed = ((f64::from(time) - state.next_sample_time) / period).floor().max(0.0);
    state.next_sample_time += (missed + 1.0) * period;
    true
}

enum FxWorkerCommand {
    AdjustTime(i32),
    ResetTime(i32),
    /// `fx_physics` mode (see `crate::fx::FX_PHYSICS_*`).
    SetPhysics(u32),
    SetGpuStaging(bool),
    SetGpuOwned(std::collections::HashSet<u64>),
    SetHiddenCombatOwners(u32),
    /// `fx_lod` mode and `fx_countScale` (see `crate::fx::FX_LOD_*`).
    SetLod { mode: u32, count_scale: f32, lod_scale: f32 },
    /// Render view for LOD: origin and projected pixels per unit at depth 1.
    SetLodView { origin: [f32; 3], px_per_unit: f32 },
    /// Worker-owned clone of the map CM world for FX particle traces.
    SetCollision(Option<CollisionWorld>),
    /// Immutable promotion metadata prepared by the map worker.
    SetLightPromotionCatalog(std::sync::Arc<crate::fx::light_promotion::FxLightPromotionCatalog>),
    PlayDir { name: String, origin: [f32; 3], dir: [f32; 3], owners: u32 },
    PlayDirClass { name: String, origin: [f32; 3], dir: [f32; 3], class: FxClass, owners: u32 },
    PlayAxis { name: String, origin: [f32; 3], axis: [[f32; 3]; 3], owners: u32 },
    WaterBreath { player: u16, start: bool, origin: [f32; 3], axis: [[f32; 3]; 3], owners: u32 },
    Frame { saber_impact_fx: bool, runner_culling: bool, rate_limited: bool, reply: mpsc::SyncSender<(FxFrame, FxStats, f64)> },
    /// `effects` register first and in order; whole `effect_prefixes` families
    /// only fill the capacity left over.
    Preload { effects: Vec<String>, effect_prefixes: Vec<String>, sound_prefixes: Vec<String>, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>, reply: mpsc::SyncSender<CombatMedia> },
    RefreshAssets { reply: mpsc::SyncSender<Result<usize, String>> },
    Shutdown,
}

#[derive(Default)]
pub struct CombatMedia {
    pub shaders: std::collections::BTreeSet<String>,
    pub models: std::collections::BTreeSet<String>,
    pub sounds: std::collections::BTreeSet<String>,
    pub effects_registered: usize,
}

struct FxWorker {
    fx: FxSystem, assets: AssetSearchPath, ids: HashMap<String, EffectId>,
    missing: HashSet<String>, last_sample_time: Option<i32>,
}

/// The effect pinned MVSDK CGame plays where the JKA CGame plays `name`.
/// Every other weapon, explosion, spawn and Force effect has the same path.
fn jk2_effect_name(name: &str) -> &str {
    let stem = name.strip_suffix(".efx").unwrap_or(name);
    match stem {
        // EV_SABER_HIT on a person / CG_SaberCompWork: one blood_sparks set.
        "saber/blood_sparks_mp" | "saber/blood_sparks_25_mp" | "saber/blood_sparks_50_mp" => "saber/blood_sparks.efx",
        // EV_SABER_HIT on anything else, and saber-on-world trace sparks.
        "saber/saber_cut" | "sparks/spark_nosnd" => "saber/spark.efx",
        // EFFECT_SPARK_EXPLOSION.
        "sparks/spark_explosion" => "spark_explosion.efx",
        _ => name,
    }
}

impl FxWorker {
    fn effect(&mut self, name: &str) -> EffectId {
        if let Some(id) = self.ids.get(name) { return *id; }
        let name_in = name;
        let name = if self.assets.jk2_version().is_some() { jk2_effect_name(name) } else { name };
        let assets = &mut self.assets;
        let id = self.fx.register(name, &mut |path| assets.read(path, MAX_EFX_BYTES).ok().flatten().map(|a| a.bytes));
        let name = name_in;
        if id == 0 && self.missing.insert(name.to_ascii_lowercase()) { println!("FX: effect {name} unavailable"); }
        self.ids.insert(name.to_owned(), id);
        id
    }
}

/// Visual-only interpolation of authored particle samples. It never moves
/// simulated state, repeats one-shot events, or modifies sabers/beam geometry.
/// Missing IDs represent births/deaths, not reordered draw indices.
fn fx_particle_fade(draw: &mut FxDraw, opacity: f32) {
    match draw {
        FxDraw::Sprite { rgba, .. } | FxDraw::OrientedQuad { rgba, .. } => {
            rgba[3] = (f32::from(rgba[3]) * opacity.clamp(0.0, 1.0)).round() as u8;
        }
        _ => {}
    }
}

fn fx_particle_interpolate(dst: &mut FxDraw, old: &FxDraw, t: f32) -> bool {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    let color = |a: [u8; 4], b: [u8; 4]| -> [u8; 4] {
        std::array::from_fn(|i| lerp(f32::from(a[i]), f32::from(b[i])).round().clamp(0.0, 255.0) as u8)
    };
    match (old, dst) {
        (FxDraw::Sprite { origin: a_pos, radius: a_radius, rotation: a_rotation, rgba: a_rgba, shader: a_shader, .. },
         FxDraw::Sprite { origin: b_pos, radius: b_radius, rotation: b_rotation, rgba: b_rgba, shader: b_shader, .. }) if a_shader == b_shader => {
            for i in 0..3 { b_pos[i] = lerp(a_pos[i], b_pos[i]); }
            *b_radius = lerp(*a_radius, *b_radius);
            *b_rotation = lerp(*a_rotation, *b_rotation);
            *b_rgba = color(*a_rgba, *b_rgba);
            true
        }
        (FxDraw::OrientedQuad { origin: a_pos, radius: a_radius, rotation: a_rotation, rgba: a_rgba, shader: a_shader, .. },
         FxDraw::OrientedQuad { origin: b_pos, radius: b_radius, rotation: b_rotation, rgba: b_rgba, shader: b_shader, .. }) if a_shader == b_shader => {
            for i in 0..3 { b_pos[i] = lerp(a_pos[i], b_pos[i]); }
            *b_radius = lerp(*a_radius, *b_radius);
            *b_rotation = lerp(*a_rotation, *b_rotation);
            *b_rgba = color(*a_rgba, *b_rgba);
            true
        }
        _ => false,
    }
}

/// Smooth a fully published particle snapshot over the next simulation tick.
/// A one-tick visual lag keeps interpolation bounded (no physics extrapolation).
fn interpolate_fx_particles(
    frame: &mut FxFrame, shared: &[FxDraw], previous: &HashMap<u64, FxDraw>, t: f32,
) {
    if previous.is_empty() { return; }
    let t = t.clamp(0.0, 1.0);
    let mut present = HashSet::with_capacity(frame.particle_draw_ids.len());
    for &(index, id) in &frame.particle_draw_ids {
        present.insert(id);
        let Some(draw) = shared.get(index) else { continue; };
        // Only particle sprites are copied for interpolation. Large line and
        // electricity populations remain in the shared immutable worker frame.
        let mut draw = draw.clone();
        if let Some(old) = previous.get(&id) {
            if !fx_particle_interpolate(&mut draw, old, t) {
                fx_particle_fade(&mut draw, t);
            }
        } else {
            fx_particle_fade(&mut draw, t);
        }
        frame.draw_overrides.push((index, draw));
    }
    // Stable worker draw indices are sorted by original draw index, as built
    // by FxSystem::frame_impl; lookup in FxDrawStream is logarithmic.
    if t < 1.0 {
        for (&id, old) in previous {
            if !present.contains(&id) {
                let mut draw = old.clone();
                fx_particle_fade(&mut draw, 1.0 - t);
                frame.draws.push(draw);
            }
        }
    }
}

/// Attached emitter models get the same one-tick interpolation as particles.
/// Births appear at their first sample; deaths have already shrunk or landed.
fn interpolate_fx_models(models: &mut [FxModel], previous: &[FxModel], t: f32) {
    if t >= 1.0 || previous.is_empty() { return; }
    let previous: HashMap<u64, &FxModel> = previous.iter().map(|model| (model.id, model)).collect();
    for model in models {
        let Some(old) = previous.get(&model.id) else { continue; };
        let lerp = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
        model.origin = lerp(old.origin, model.origin);
        model.axis = std::array::from_fn(|row| lerp(old.axis[row], model.axis[row]));
    }
}

fn fx_worker_loop(rx: mpsc::Receiver<FxWorkerCommand>, assets: AssetSearchPath) {
    crate::ninja_fire_debug::clear_effect_geometry();
    let mut worker = FxWorker {
        fx: FxSystem::new(), assets, ids: HashMap::new(),
        missing: HashSet::new(), last_sample_time: None,
    };
    while let Ok(command) = rx.recv() {
        match command {
            FxWorkerCommand::AdjustTime(time) => worker.fx.adjust_time(time),
            FxWorkerCommand::ResetTime(time) => {
                worker.fx.reset_time(time);
                worker.last_sample_time = None;
            },
            FxWorkerCommand::SetPhysics(mode) => worker.fx.set_physics_mode(mode),
            FxWorkerCommand::SetGpuStaging(enabled) => worker.fx.set_gpu_staging(enabled),
            FxWorkerCommand::SetGpuOwned(ids) => worker.fx.set_gpu_owned(ids),
            FxWorkerCommand::SetHiddenCombatOwners(hidden) => worker.fx.set_hidden_combat_owners(hidden),
            FxWorkerCommand::SetLod { mode, count_scale, lod_scale } => worker.fx.set_lod(mode, count_scale, lod_scale),
            FxWorkerCommand::SetLodView { origin, px_per_unit } => worker.fx.set_lod_view(origin, px_per_unit),
            FxWorkerCommand::SetCollision(world) => {
                worker.fx.set_collision(world.map(|world| Box::new(world) as Box<dyn TraceWorld + Send>));
            }
            FxWorkerCommand::SetLightPromotionCatalog(catalog) => {
                worker.fx.set_light_promotion_catalog(catalog);
            }
            FxWorkerCommand::PlayDir { name, origin, dir, owners } => {
                worker.fx.set_combat_scope(owners);
                if !crate::fx::simulation_enabled() { continue; }
                // Async FX frames are sampled at cg_fxFPS, but AdjustTime is
                // still sent at render FPS. A repeated integer-millisecond
                // AdjustTime can set frame_time to zero just before PlayEffect;
                // CFxScheduler::CreateEffect then discards the entire emitter.
                // Restore elapsed simulation time since the last FX tick for
                // FX event creation, without advancing the actual FX clock.
                if let Some(previous_tick) = worker.last_sample_time {
                    worker.fx.set_tick_span(Some(previous_tick));
                }
                let started = crate::fx::diagnostics::enabled().then(std::time::Instant::now);
                let id = worker.effect(&name);
                if id != 0 { worker.fx.play_effect_dir(id, origin, dir); }
                if let Some(started) = started {
                    use crate::fx::diagnostics as diag;
                    diag::add(diag::FX_PLAY_US, diag::micros(started.elapsed()));
                    diag::add(diag::FX_PLAY_CALLS, 1);
                }
            }
            FxWorkerCommand::PlayDirClass { name, origin, dir, class, owners } => {
                worker.fx.set_combat_scope(owners);
                if !crate::fx::simulation_enabled() { continue; }
                if let Some(previous_tick) = worker.last_sample_time {
                    worker.fx.set_tick_span(Some(previous_tick));
                }
                let id = worker.effect(&name);
                if id != 0 { worker.fx.play_effect_dir_class(id, origin, dir, class); }
            }
            FxWorkerCommand::PlayAxis { name, origin, axis, owners } => {
                worker.fx.set_combat_scope(owners);
                if !crate::fx::simulation_enabled() { continue; }
                if let Some(previous_tick) = worker.last_sample_time {
                    worker.fx.set_tick_span(Some(previous_tick));
                }
                let id = worker.effect(&name);
                if id != 0 { worker.fx.play_effect(id, origin, axis); }
            }
            FxWorkerCommand::WaterBreath { player, start, origin, axis, owners } => {
                if !crate::fx::simulation_enabled() { continue; }
                worker.fx.set_combat_scope(owners);
                let id = start.then(|| worker.effect("misc/waterbreath")).filter(|&id| id != 0);
                worker.fx.water_breath(player, id, origin, axis);
            }
            FxWorkerCommand::Frame { saber_impact_fx, runner_culling, rate_limited, reply } => {
                let started = std::time::Instant::now();
                if rate_limited {
                    // AdjustTime still accompanies individual PlayEffect events
                    // at their original game times. Just before the actual FX
                    // simulation, restore a delta measured from the last worker
                    // tick, not from the most recent high-FPS display frame.
                    worker.fx.set_tick_span(worker.last_sample_time);
                    worker.last_sample_time = Some(worker.fx.time_ms());
                } else {
                    worker.last_sample_time = None;
                }
                let frame = if runner_culling {
                worker.fx.frame_with_runner_tracking(saber_impact_fx)
            } else { worker.fx.frame_with_visibility(saber_impact_fx) };
                let elapsed = started.elapsed();
                if crate::fx::diagnostics::enabled() {
                    use crate::fx::diagnostics as diag;
                    diag::add(diag::WORKER_US, diag::micros(elapsed));
                    diag::add(diag::WORKER_CALLS, 1);
                }
                let worker_ms = elapsed.as_secs_f64() * 1000.0;
                let _ = reply.send((frame, worker.fx.stats(), worker_ms));
            }
            FxWorkerCommand::Preload { effects, effect_prefixes, sound_prefixes, cancel, reply } => {
                // Effect slots left for names that first appear in play.
                const NAMED_RESERVE: usize = 16;
                const FAMILY_RESERVE: usize = 64;
                let mut media = CombatMedia::default();
                // Use the active VFS, including mod overrides. Prefixes are
                // selected by weapon/power, never the entire effects tree.
                let mut optional = Vec::new();
                let scan = !effect_prefixes.is_empty() || !sound_prefixes.is_empty();
                for path in scan.then(|| worker.assets.names()).into_iter().flatten() {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) { break; }
                    if let Some(effect) = path.strip_prefix("effects/").and_then(|p| p.strip_suffix(".efx")) {
                        if effect_prefixes.iter().any(|prefix| effect.starts_with(prefix)) {
                            optional.push(effect.to_owned());
                        }
                    }
                    if (path.ends_with(".wav") || path.ends_with(".mp3") || path.ends_with(".ogg"))
                        && sound_prefixes.iter().any(|prefix| path.starts_with(prefix)) {
                        media.sounds.insert(path.to_owned());
                    }
                }
                optional.sort_unstable();
                let mut seen = HashSet::new();
                let mut roots = Vec::new();
                let named = effects.into_iter().map(|name| (name, NAMED_RESERVE));
                for (name, reserve) in named.chain(optional.into_iter().map(|name| (name, FAMILY_RESERVE))) {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) { break; }
                    let name = name.replace('\\', "/");
                    let name = name.strip_prefix("effects/").unwrap_or(&name);
                    let name = name.strip_suffix(".efx").unwrap_or(name);
                    if !seen.insert(name.to_ascii_lowercase()) { continue; }
                    if !worker.fx.can_preload_more(reserve) { break; }
                    let id = worker.effect(name);
                    if id != 0 { roots.push(id); }
                }
                media.effects_registered = roots.iter().copied().collect::<HashSet<_>>().len();
                for (kind, name) in worker.fx.preload_media(&roots) {
                    if name.is_empty() { continue; }
                    if kind == PrimType::Sound {
                        media.sounds.insert(name);
                    } else if name.to_ascii_lowercase().ends_with(".md3") || name.to_ascii_lowercase().ends_with(".glm") {
                        media.models.insert(name);
                    } else if !matches!(kind, PrimType::Light | PrimType::CameraShake | PrimType::FxRunner) {
                        media.shaders.insert(name);
                    }
                }
                let _ = reply.send(media);
            }
            FxWorkerCommand::RefreshAssets { reply } => {
                let retried = worker.missing.len();
                let result = worker
                    .assets
                    .refresh()
                    .map(|()| {
                        // Existing FX instances/templates may finish naturally.
                        // Future effect lookups re-register through the refreshed
                        // VFS, including names that previously resolved missing.
                        worker.ids.clear();
                        worker.missing.clear();
                        // Keep geometry for FxSystem templates that survive VFS refresh.
                        retried
                    })
                    .map_err(|error| format!("FX ASSET REFRESH ERROR: {error}"));
                let _ = reply.send(result);
            }
            FxWorkerCommand::Shutdown => break,
        }
    }
}

fn saber_shaders(color: i32) -> (&'static str, &'static str) {
    if custom_saber_rgb(color).is_some() {
        // jaPRO's tintable white glow/core (assets/japro sbRGB.shader); the
        // entity presenter falls back to desaturated stock images without it.
        return ("gfx/effects/sabers/RGBglow1", "gfx/effects/sabers/RGBcore1");
    }
    match color {
        0 => ("gfx/effects/sabers/red_glow", "gfx/effects/sabers/red_line"),
        1 => ("gfx/effects/sabers/orange_glow", "gfx/effects/sabers/orange_line"),
        2 => ("gfx/effects/sabers/yellow_glow", "gfx/effects/sabers/yellow_line"),
        3 => ("gfx/effects/sabers/green_glow", "gfx/effects/sabers/green_line"),
        4 => ("gfx/effects/sabers/blue_glow", "gfx/effects/sabers/blue_line"),
        5 => ("gfx/effects/sabers/purple_glow", "gfx/effects/sabers/purple_line"),
        SABER_BLACK => ("gfx/effects/sabers/blackglow", "gfx/effects/sabers/blackcore"),
        _ => ("gfx/effects/sabers/blue_glow", "gfx/effects/sabers/blue_line"),
    }
}

/// OpenJK CG_RGBForSaberColor. Keep this separate from the authored glow
/// shader lookup because the dynamic-light tint intentionally uses softened
/// channel values (for example blue = 0.2, 0.4, 1.0).
fn saber_light_rgb(color: i32) -> Option<[f32; 3]> {
    if let Some(rgb) = custom_saber_rgb(color) {
        return Some(rgb.map(|c| f32::from(c) / 255.0));
    }
    Some(match color {
        0 => [1.0, 0.2, 0.2],
        1 => [1.0, 0.5, 0.1],
        2 => [1.0, 1.0, 0.2],
        3 => [0.2, 1.0, 0.2],
        4 => [0.2, 0.4, 1.0],
        5 => [0.9, 0.2, 1.0],
        SABER_BLACK => [1.0, 1.0, 1.0],
        _ => return None,
    })
}

/// Vertex colour of a glow/halo draw: white for the stock colours (their
/// textures carry the hue), the blade RGB for jaPRO custom colours.
fn saber_glow_rgba(color: i32, intensity: u8) -> [u8; 4] {
    let rgb = custom_saber_rgb(color).unwrap_or([255; 3]);
    let scaled = rgb.map(|c| (f32::from(c) * f32::from(intensity) / 255.0).round() as u8);
    [scaled[0], scaled[1], scaled[2], 255]
}

/// CG_DoSaber's per-frame blade flicker. Returns `(glow_radius, core_radius)`.
/// `glow_rand` / `core_rand` are `Q_flrand(-1, 1)` rolls: the glow radius is
/// `radius * 0.925 +/- 7.5%`, the hot core `radius / 3 +/- 7.5% of radius`, and
/// both are widened by `1 + 2 / length` while the blade is shorter than
/// `lengthMax` (the ignition halo).
fn saber_flicker_radii(
    radius: f32,
    length: f32,
    length_max: f32,
    glow_rand: f32,
    core_rand: f32,
) -> (f32, f32) {
    let radius_range = radius * 0.075;
    let radius_mult = if length < length_max { 1.0 + 2.0 / length } else { 1.0 };
    (
        (radius - radius_range + glow_rand * radius_range) * radius_mult,
        (radius / 3.0 + core_rand * radius_range) * radius_mult,
    )
}

/// The blade of the modern saber path. `modern` is the r_modernSabers value (1 or more) and
/// sets the thickness and reach of the glow. Ignition widens the blade like CG_DoSaber.
#[allow(clippy::too_many_arguments)]
fn saber_beam(
    origin: [f32; 3], direction: [f32; 3], length: f32, length_max: f32,
    radius: f32, color: i32, entity_alpha: f32, seed: f32, modern: u8,
) -> FxDraw {
    let index = usize::from(modern).clamp(1, crate::fx::system::SABER_STYLES.len()) - 1;
    let style = &crate::fx::system::SABER_STYLES[index];
    let radius = radius * if length < length_max { 1.0 + 2.0 / length } else { 1.0 };
    let core_radius = radius * style.core;
    FxDraw::SaberBeam {
        // Both rounded ends stay within the blade's length.
        base: madd3(origin, direction, (core_radius * 0.5).min(length * 0.5)),
        tip: madd3(origin, direction, (length - core_radius).max(0.1)),
        core_radius,
        halo_radius: core_radius * style.reach,
        rgb: saber_trail_rgb(color),
        alpha: entity_alpha,
        black: color == SABER_BLACK,
        seed,
        style: index as u8,
    }
}

/// Intended TaystJK `sbak` core: a second RT_LINE with independent,
/// time-based width, not another submission of the ordinary `saber` core.
/// Equivalent to `fabs(sinf(cg.time / 400.0f)) * 0.1f + 0.8f`.
fn sbak_core_radius(time_ms: i32) -> f32 {
    0.8 + (time_ms as f32 / 400.0).sin().abs() * 0.1
}

fn sbak_core_draw(
    tip: [f32; 3], base: [f32; 3], shader: &str, rgba: [u8; 4], time_ms: i32,
) -> FxDraw {
    FxDraw::Line {
        start: tip,
        end: base,
        width: sbak_core_radius(time_ms),
        rgba,
        shader: shader.into(),
    }
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 1.0e-6 {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [1.0, 0.0, 0.0]
    }
}

fn madd3(origin: [f32; 3], direction: [f32; 3], distance: f32) -> [f32; 3] {
    [
        origin[0] + direction[0] * distance,
        origin[1] + direction[1] * distance,
        origin[2] + direction[2] * distance,
    ]
}

/// Profile-only blade geometry using the exact authored OpenJK saber
/// glow/core shaders. This deliberately skips world contact, marks, trails and
/// dynamic-light state; those belong to live gameplay, not the isolated menu.
pub fn profile_saber_blade_draws(
    origin: [f32; 3],
    direction: [f32; 3],
    length: f32,
    length_max: f32,
    radius: f32,
    color: i32,
    entity_alpha: f32,
    modern_sabers: u8,
    saber_core_mode: u32,
    time_ms: i32,
    rng: &mut Rng,
) -> Vec<FxDraw> {
    if length < 0.5 || radius <= 0.0 {
        return Vec::new();
    }
    // Same per-frame CG_DoSaber flicker as the in-game blade.
    let glow_rand = rng.flrand(-1.0, 1.0);
    let core_rand = rng.flrand(-1.0, 1.0);
    let steady_radius = radius;
    let flicker = crate::fx::system::saber_flicker();
    let (radius, core_radius) = saber_flicker_radii(radius, length, length_max, glow_rand * flicker, core_rand * flicker);
    let direction = normalize3(direction);
    let tip = madd3(origin, direction, length);
    let line_base = madd3(origin, direction, -1.0);
    let (glow_shader, line_shader) = saber_shaders(color);
    let intensity = (entity_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let white = [intensity, intensity, intensity, 255];
    let glow_full = saber_glow_rgba(color, intensity);
    let mut draws = Vec::new();

    if modern_sabers > 0 {
        // The whole blade, core included. It pulses in the shader, not with the frame rate.
        return vec![saber_beam(origin, direction, length, length_max, steady_radius, color, entity_alpha, 0.0, modern_sabers)];
    }
    // UI_DoSaber submits one RT_SABER_GLOW. Its renderer-side hilt pulse
    // is Q_flrand(0, 1) * 0.25 on top of 5.5 units.
    draws.push(FxDraw::SaberGlow {
        origin,
        direction,
        length,
        radius,
        hilt_radius: 5.5 + rng.flrand(0.0, 1.0) * 0.25,
        rgba: glow_full,
        shader: glow_shader.into(),
    });
    if matches!(saber_core_mode, 0 | 2) {
        draws.push(FxDraw::Line {
            start: tip,
            end: line_base,
            width: core_radius,
            rgba: white,
            shader: line_shader.into(),
        });
    }
    if matches!(saber_core_mode, 1 | 2) {
        draws.push(sbak_core_draw(tip, line_base, line_shader, white, time_ms));
    }
    draws
}

/// The Profile has a separate CPU-tessellated saber pass. Route its blade
/// submission through the same `no_blade` decision as live WeaponFx, instead
/// of discarding that flag when unpacking the PlayerFxRequest.
/// `noBlade` is deliberately independent of `noDlight`: a hidden single blade
/// can still illuminate its surroundings in TaystJK.
pub fn profile_saber_blade_draws_for_request(
    request: &PlayerFxRequest,
    modern_sabers: u8,
    saber_core_mode: u32,
    time_ms: i32,
    rng: &mut Rng,
) -> Vec<FxDraw> {
    let PlayerFxRequest::SaberBlade {
        origin, direction, length, length_max, radius, color,
        entity_alpha, no_blade, ..
    } = request else { return Vec::new(); };
    if *no_blade { return Vec::new(); }
    profile_saber_blade_draws(
        *origin, *direction, *length, *length_max, *radius, *color,
        *entity_alpha, modern_sabers, saber_core_mode, time_ms, rng,
    )
}

/// The Profile's CPU vertex light is only a menu approximation of the actual
/// CG_DoSaber light. Honor the exact suppressors used by the gameplay effect
/// path (including black single blades and fully hidden 3+ blade sabers).
pub fn profile_saber_light_allowed(request: &PlayerFxRequest) -> bool {
    let PlayerFxRequest::SaberBlade {
        length, no_dlight, no_blade, num_blades, color, ..
    } = request else { return false; };
    *length >= 0.5 && !*no_dlight && !(*no_blade && *num_blades >= 3)
        && (*num_blades >= 3 || *color != SABER_BLACK)
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale3(v: [f32; 3], scale: f32) -> [f32; 3] {
    [v[0] * scale, v[1] * scale, v[2] * scale]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

/// Geometry of one OpenJK CG_CreateSaberMarks slash, before projection.
struct SaberMarkFrame {
    /// `originalPoints[4]` in the engine's winding: start-a1-a2, end+a1-a2,
    /// end+a1+a2, start-a1+a2 with axis1 along the slash and axis2 = axis1 x normal.
    quad: [[f32; 3]; 4],
    mid: [f32; 3],
    tangent: [f32; 3],
    side: [f32; 3],
}

fn saber_mark_frame(start: [f32; 3], end: [f32; 3], normal: [f32; 3], half_width: f32) -> Option<SaberMarkFrame> {
    let delta = sub3(end, start);
    let distance = length3(delta);
    if distance < 1.0e-4 {
        return None;
    }
    let tangent = scale3(delta, 1.0 / distance);
    let side_raw = cross3(tangent, normal);
    let side_length = length3(side_raw);
    if side_length < 1.0e-4 {
        return None;
    }
    let side = scale3(side_raw, 1.0 / side_length);
    let tangent_cap = scale3(tangent, half_width);
    let side_cap = scale3(side, half_width);
    let start_cap = sub3(start, tangent_cap);
    let end_cap = add3(end, tangent_cap);
    Some(SaberMarkFrame {
        quad: [
            sub3(start_cap, side_cap),
            sub3(end_cap, side_cap),
            add3(end_cap, side_cap),
            add3(start_cap, side_cap),
        ],
        mid: scale3(add3(start, end), 0.5),
        tangent,
        side,
    })
}

/// CG_CreateSaberMarks texture projection. The stock rivet/glow images are
/// authored around UV 0.5,0.5; mapping a slash to 0..1 made short sampled
/// segments look like isolated dots. OpenJK randomizes the scales within
/// 0.05..0.08 and 0.15..0.20; midpoints keep the same visual frequency without
/// frame-rate RNG.
fn saber_mark_uv(frame: &SaberMarkFrame, point: [f32; 3]) -> [f32; 2] {
    const U_SCALE: f32 = 0.065;
    const V_SCALE: f32 = 0.175;
    let d = sub3(point, frame.mid);
    [0.5 + dot3(d, frame.tangent) * U_SCALE, 0.5 + dot3(d, frame.side) * V_SCALE]
}

/// The small normal lift substitutes for q3 polygonOffset in the transient FX path.
const SABER_MARK_LIFT: f32 = 0.24;

/// Same world orientation for authored `.vwp` projectile models and ordinary
/// model-carrying missiles (`CG_Missile`).
fn missile_axis(state: &jka_protocol::gamestate::EntityState, time: i32, forward: [f32; 3]) -> [[f32; 3]; 3] {
    let e_flags = state.field_i32("eFlags").unwrap_or(0);
    if state.field_i32("apos.trType").unwrap_or(0) != TR_INTERPOLATE {
        let stick = e_flags & EF_MISSILE_STICK != 0;
        let yaw = if state.field_i32("pos.trType").unwrap_or(0) != TR_STATIONARY {
            time as f32 * if stick { 0.5 } else { 0.25 }
        } else if stick {
            state.field_i32("pos.trTime").unwrap_or(0) as f32 * 0.5
        } else {
            state.field_i32("time").unwrap_or(0) as f32
        };
        // BG_EvaluateTrajectoryDelta for JKA TR_GRAVITY (6).
        let forward = if !jka_assets::pk3::active_jk2().is_some() && state.field_i32("pos.trType") == Some(6) {
            let mut velocity = super::entity_vec3(state, "pos.trDelta").unwrap_or(forward);
            velocity[2] -= 800.0 * (time - state.field_i32("pos.trTime").unwrap_or(time)) as f32 * 0.001;
            normalize_or_up(velocity)
        } else { forward };
        jka_movement::rotate_around_direction(forward, yaw)
    } else {
        angles_to_axis(super::entity_vec3(state, "angles").unwrap_or([0.0; 3]))
    }
}

/// The refEntity CG_Missile submits for a model-carrying missile.
#[derive(Clone, Debug, PartialEq)]
pub struct MissileModel {
    pub qpath: String,
    pub origin: [f32; 3],
    pub axis: [[f32; 3]; 3],
}

/// weaponInfo_t missileTrailFunc effect (and its alt-fire twin).
fn trail_effect(weapon: i32, alt: bool) -> Option<&'static str> {
    Some(match (weapon, alt) {
        (WP_BRYAR_PISTOL | WP_BRYAR_OLD, _) => "bryar/shot",
        (WP_BLASTER | WP_EMPLACED_GUN, _) => "blaster/shot",
        (WP_BOWCASTER, _) => "bowcaster/shot",
        (WP_REPEATER, false) => "repeater/projectile",
        (WP_REPEATER, true) => "repeater/alt_projectile",
        (WP_DEMP2, false) => "demp2/projectile",
        (WP_FLECHETTE, false) => "flechette/shot",
        (WP_FLECHETTE, true) => "flechette/alt_shot",
        (WP_ROCKET_LAUNCHER, _) => "rocket/shot",
        (WP_CONCUSSION, _) => "concussion/shot",
        (WP_TURRET, _) => "turret/shot",
        _ => return None,
    })
}

/// weaponInfo_t missileModel / altMissileModel.
fn missile_model(weapon: i32, alt: bool) -> Option<&'static str> {
    Some(match (weapon, alt) {
        (WP_FLECHETTE, false) => "models/weapons2/golan_arms/projectileMain.md3",
        (WP_FLECHETTE, true) => "models/weapons2/golan_arms/projectile.md3",
        (WP_ROCKET_LAUNCHER, _) => "models/weapons2/merr_sonn/projectile.md3",
        (WP_THERMAL, _) => "models/weapons2/thermal/thermal_proj.md3",
        (WP_DET_PACK, _) => "models/weapons2/detpack/det_pack.md3",
        _ => return None,
    })
}

/// CG_MissileHitWall -> FX_*HitWall. The second field marks effects that
/// play along world up instead of the impact normal.
fn wall_impacts(weapon: i32, alt: bool, charge: i32) -> &'static [(&'static str, bool)] {
    match (weapon, alt) {
        (WP_BRYAR_PISTOL | WP_BRYAR_OLD, true) => match charge {
            4 | 5 => &[("bryar/wall_impact3", false)],
            2 | 3 => &[("bryar/wall_impact2", false)],
            _ => &[("bryar/wall_impact", false)],
        },
        (WP_BRYAR_PISTOL | WP_BRYAR_OLD | WP_TURRET, _) => &[("bryar/wall_impact", false)],
        (WP_CONCUSSION, _) => &[("concussion/explosion", false)],
        (WP_BLASTER | WP_EMPLACED_GUN, _) => &[("blaster/wall_impact", false)],
        (WP_DISRUPTOR, _) => &[("disruptor/alt_miss", false)],
        (WP_BOWCASTER, _) => &[("bowcaster/explosion", false)],
        (WP_REPEATER, true) => &[("repeater/concussion", false)],
        (WP_REPEATER, false) => &[("repeater/wall_impact", false)],
        (WP_DEMP2, true) => &[("demp2/altDetonate", false)],
        (WP_DEMP2, false) => &[("demp2/wall_impact", false)],
        (WP_FLECHETTE, false) => &[("flechette/wall_impact", false)],
        (WP_ROCKET_LAUNCHER, _) => &[("rocket/explosion", false)],
        (WP_THERMAL, _) => &[("thermal/explosion", false), ("thermal/shockwave", true)],
        _ => &[],
    }
}

/// CG_MissileHitPlayer -> FX_*HitPlayer (humanoid targets).
fn player_impacts(weapon: i32, alt: bool) -> &'static [(&'static str, bool)] {
    match (weapon, alt) {
        (WP_BRYAR_PISTOL | WP_BRYAR_OLD | WP_TURRET, _) => &[("bryar/flesh_impact", false)],
        (WP_CONCUSSION, _) => &[("concussion/explosion", false)],
        (WP_BLASTER | WP_EMPLACED_GUN, _) => &[("blaster/flesh_impact", false)],
        (WP_DISRUPTOR, _) => &[("disruptor/alt_hit", false)],
        (WP_BOWCASTER, _) => &[("bowcaster/explosion", false)],
        (WP_REPEATER, true) => &[("repeater/concussion", false)],
        (WP_REPEATER, false) => &[("repeater/flesh_impact", false)],
        (WP_DEMP2, true) => &[("demp2/altDetonate", false)],
        (WP_DEMP2, false) => &[("demp2/flesh_impact", false)],
        (WP_FLECHETTE, _) => &[("flechette/flesh_impact", false)],
        (WP_ROCKET_LAUNCHER, _) => &[("rocket/explosion", false)],
        (WP_THERMAL, _) => &[("thermal/explosion", false), ("thermal/shockwave", true)],
        _ => &[],
    }
}

/// Only armed and firing mines emit a standing beam; bolt2 selects the
/// authored glow-only variation. Taken from TaystJK CG_General.
fn armed_tripmine_effect(time: i32, weapon: i32, flags: i32, bolt2: i32) -> Option<&'static str> {
    if time != -1 || weapon != WP_TRIP_MINE || flags & EF_FIRING == 0 {
        None
    } else if bolt2 == 1 {
        Some("tripMine/glowbit")
    } else {
        Some("tripMine/laserMP")
    }
}

/// Effect names of these `CS_EFFECTS` indices, without `*` weather commands.
fn server_effects(game: &ClientGameState, indices: impl IntoIterator<Item = i32>) -> Vec<String> {
    indices.into_iter().filter_map(|index| game.effect_qpath(index))
        .filter(|name| !name.is_empty() && !name.starts_with('*')).collect()
}

/// EV_PLAY_EFFECT's effectTypes_t table (cgs.effects registrations).
fn play_effect_type(parm: i32) -> Option<&'static str> {
    Some(match parm {
        1 => "emplaced/dead_smoke",
        2 => "emplaced/explode",
        3 | 10 => "turret/explode",
        4 => "sparks/spark_explosion",
        5 => "tripMine/explosion",
        6 => "detpack/explosion",
        7 => "flechette/alt_blow",
        8 => "stunBaton/flesh_impact",
        EFFECT_EXPLOSION_DEMP2ALT => "demp2/altDetonate",
        11 => "sparks/spark_exp_nosnd",
        12 => "env/water_impact",
        13 => "env/acid_splash",
        14 => "env/lava_splash",
        15 => "materials/mud_large",
        16 => "materials/sand_large",
        17 => "materials/dirt_large",
        18 => "materials/snow_large",
        19 => "materials/gravel_large",
        _ => return None,
    })
}

/// cg_localents.c LE_PUFF: a sprite drifting on TR_LINEAR that fades and
/// grows over its life.
/// State of `sabermarktest`.
#[derive(Clone, Copy, Debug)]
struct MeltTest {
    eye: [f32; 3],
    centre: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    started: i32,
    duration_ms: i32,
}

impl MeltTest {
    /// Offset on the wall, units right and up: the rising arc of the Episode I
    /// blast door for the first 70 %, then a held blade under it.
    fn path(t: f32) -> [f32; 2] {
        const ARC: f32 = 0.70;
        if t < ARC {
            let a = (1.0 - t / ARC) * 1.35;
            [15.0 - 36.0 * a.sin(), 7.0 - 30.0 * (1.0 - a.cos())]
        } else {
            [6.0 + (t - ARC) * 5.0, -13.0]
        }
    }
}

/// Stable per-blade id for the melt simulation's contact strokes.
fn melt_stroke_id(key: SaberTrailKey) -> u32 {
    (u32::from(key.entity_num) << 16) | (u32::from(key.saber_num) << 8) | u32::from(key.blade_num)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SaberTrailKey {
    entity_num: u16,
    saber_num: u8,
    blade_num: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SaberLightKey {
    entity_num: u16,
    saber_num: u8,
}

/// Per-frame OpenJK CG_DoSaberLight accumulator for sabers with 3+ blades.
/// Fixed storage avoids a per-frame heap allocation for staff lights.
#[derive(Clone, Copy, Debug)]
struct SaberLightAggregate {
    segments: [FxLightSegment; MAX_SABER_BLADES],
    tips: [[f32; 3]; MAX_SABER_BLADES],
    count: usize,
    first_midpoint: [f32; 3],
    first_rgb: [f32; 3],
    weighted_rgb: [f32; 3],
    total_length: f32,
    diameter: f32,
}

impl Default for SaberLightAggregate {
    fn default() -> Self {
        Self {
            segments: [FxLightSegment::default(); MAX_SABER_BLADES],
            tips: [[0.0; 3]; MAX_SABER_BLADES],
            count: 0,
            first_midpoint: [0.0; 3],
            first_rgb: [0.0; 3],
            weighted_rgb: [0.0; 3],
            total_length: 0.0,
            diameter: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct SaberTrailHistory {
    base: [f32; 3],
    tip: [f32; 3],
    last_time: i32,
}

#[derive(Clone, Debug)]
struct SaberTrailSegment {
    start_time: i32,
    end_time: i32,
    positions: [[f32; 3]; 4],
    start_uvs: [[f32; 2]; 4],
    rgba: [u8; 4],
    shader: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct SaberContactHistory {
    /// Previous emitted wall-mark sample. Under the default scope this is the
    /// previous presentation-frame contact, matching OpenJK. Under the extended
    /// cg_fxFPSScope it advances only on fixed-rate samples.
    have_old_pos: bool,
    old_pos: [f32; 3],
    /// Previous presentation-frame contact used to interpolate fixed-rate
    /// samples even when cg_fxFPS is higher than the render rate.
    last_contact_pos: [f32; 3],
    last_contact_normal: [f32; 3],
    last_time: i32,
    next_fx_sample_time: f64,
    last_spark_time: i32,
}

impl Default for SaberContactHistory {
    fn default() -> Self {
        Self {
            have_old_pos: false,
            old_pos: [0.0; 3],
            last_contact_pos: [0.0; 3],
            last_contact_normal: [0.0, 1.0, 0.0],
            last_time: i32::MIN / 2,
            next_fx_sample_time: f64::NEG_INFINITY,
            last_spark_time: i32::MIN / 2,
        }
    }
}

#[derive(Clone, Debug)]
struct SaberWallMark {
    start_time: i32,
    end_time: i32,
    /// Triangle-fan fragments clipped onto the drawn world surfaces (or one
    /// quad when no surface index is available), already lifted off the surface.
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    normal: [f32; 3],
}

/// One CG_ImpactMark footprint, already projected onto the world.
#[derive(Clone, Debug)]
struct FootMark {
    end_time: i32,
    /// Blood marks reuse the original foot projection/UVs, but carry
    /// transferred pigment and a shorter, step-dependent fade.
    blood_strength: Option<f32>,
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    /// `footstep_heavy_*` (a run step) rather than `footstep_*`.
    heavy: bool,
    snow: bool,
}

/// The prints kept at once; the oldest give way.
const FOOT_MARK_MAX: usize = 512;

/// World-space EFX Decal, projected and clipped only once on spawn.
/// One mark retains its fragments as an indexed mesh so the count limit
/// measures actual mark instances rather than renderer triangles.
#[derive(Clone, Debug)]
struct EfxWorldMark {
    born: i32,
    end: i32,
    shader: String,
    rgba: [u8; 4],
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}


#[derive(Clone, Debug)]
struct Puff {
    start_time: i32,
    end_time: i32,
    base: [f32; 3],
    delta: [f32; 3],
    radius: f32,
    rotation: f32,
    color: [f32; 3],
    shader: &'static str,
}

/// A `trap->FX_AddLine` beam: width `size1 -> size2` and alpha `alpha1 -> 0`
/// linearly over `kill_time` (FX_SIZE_LINEAR | FX_ALPHA_LINEAR).
#[derive(Clone, Debug)]
pub struct BeamSpec {
    start: [f32; 3],
    end: [f32; 3],
    size1: f32,
    size2: f32,
    kill_time: i32,
    rgb: [f32; 3],
    shader: &'static str,
}

#[derive(Clone, Debug)]
struct Beam {
    spec: BeamSpec,
    start_time: i32,
}

/// One `CG_Chunks` LE_FRAGMENT before it is added to the scene.
#[derive(Clone, Debug)]
pub struct ChunkSpec {
    pub qpath: String,
    pub dynamic_gib: Option<super::player_presenter::DynamicGib>,
    pub origin: [f32; 3],
    pub velocity: [f32; 3],
    pub angles: [f32; 3],
    pub angle_velocity: [f32; 3],
    pub life_ms: i32,
    pub bounce_factor: f32,
    pub scale: f32,
}

/// A live fragment: `pos` is TR_GRAVITY from (`base`, `trajectory_time`) until it
/// comes to rest.
#[derive(Clone, Debug)]
struct Chunk {
    spec: ChunkSpec,
    /// Event-owned fragments may be promoted to Rapier, independently for gibs
    /// and world debris. Never promote unrelated local entities.
    physics_candidate: Option<ChunkPhysicsKind>,
    start_time: i32,
    end_time: i32,
    base: [f32; 3],
    velocity: [f32; 3],
    trajectory_time: i32,
    origin: [f32; 3],
    axis: [[f32; 3]; 3],
    last_time: i32,
    stationary: bool,
    /// Survives Rapier fallback, which clears physics_candidate on rejection.
    is_gib: bool,
    next_blood_ms: i32,
    next_smear_ms: i32,
    last_smear_origin: Option<([f32; 3], i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChunkPhysicsKind { Debris, Gib }

/// The refEntity a fragment submits this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkModel {
    pub qpath: String,
    pub dynamic_gib: Option<super::player_presenter::DynamicGib>,
    pub origin: [f32; 3],
    /// Axis rows already multiplied by the fragment's scale (ScaleModelAxis).
    pub axis: [[f32; 3]; 3],
    pub alpha: f32,
}

/// OpenJK LE_FADE_SCALE_MODEL, independent of the authored EFX scheduler.
#[derive(Clone, Copy, Debug)]
struct FadeScaleModel {
    origin: [f32; 3],
    size: f32,
    start_time: i32,
}

impl FadeScaleModel {
    /// CG_AddFadeScaleModel: cubic expansion, half-height, and cubic RGB fade.
    /// The reference stores RGB in shaderRGBA bytes before RF_VOLUMETRIC.
    fn pose(self, time: i32) -> Option<FadeScaleModelDraw> {
        let age = time.saturating_sub(self.start_time);
        if !(0..DEMP2_SHELL_LIFE_MS).contains(&age) || self.size <= 0.0 {
            return None;
        }
        let t = age as f32 / DEMP2_SHELL_LIFE_MS as f32;
        let frac = t * t * t;
        let scale = self.size * frac;
        let red = (255.0 * (1.0 - frac)) as u8;
        Some(FadeScaleModelDraw {
            origin: self.origin,
            axis: [[scale, 0.0, 0.0], [0.0, scale, 0.0], [0.0, 0.0, scale * 0.5]],
            red,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FadeScaleModelDraw {
    pub origin: [f32; 3],
    pub axis: [[f32; 3]; 3],
    pub red: u8,
}

const DEFAULT_GRAVITY: f32 = 800.0;
const MAX_CHUNKS: usize = 96;
/// cg_localents.c SINK_TIME: stationary fragments fade over the last 2 * SINK_TIME.
const CHUNK_FADE_MS: i32 = 2000;

/// Enough randomness for debris; deterministic per event so replays match.
struct SmallRng(u32);

impl SmallRng {
    fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B1) | 1)
    }

    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    fn irand(&mut self, low: i32, high: i32) -> i32 {
        low + (self.unit() * (high - low + 1) as f32) as i32
    }
}

/// One glass shard from `CG_DoGlassQuad` (an FX_AddPoly with FX_APPLY_PHYSICS).
#[derive(Clone, Debug)]
pub struct ShardSpec {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub velocity: [f32; 3],
    pub accel_z: f32,
    /// Degrees per second, pitch and yaw only.
    pub rotation: [f32; 2],
    pub bounce: f32,
    /// Ticks the shard stays put before it starts to move.
    pub delay_ms: i32,
}

#[derive(Clone, Debug)]
struct Shard {
    spec: ShardSpec,
    /// Index into the current frame's pending glass specs, if eligible.
    physics_candidate: Option<usize>,
    centre0: [f32; 3],
    centre: [f32; 3],
    velocity: [f32; 3],
    angles: [f32; 2],
    start_time: i32,
    last_time: i32,
    stationary: bool,
}

// Armed tripmines are continuously presented, but their .efx emission must
// follow cg_fxFPS rather than spawning fresh 50ms lines on every render frame.
// The actual visible lines remain owned by the FX scheduler.
#[derive(Clone, Debug)]
struct TripmineLaserCadence {
    last_seen_time: i32,
    next_sample_time: f64,
    effect: &'static str,
    start: [f32; 3],
    direction: [f32; 3],
}

fn tripmine_sample_due(
    states: &mut HashMap<u16, TripmineLaserCadence>,
    entity_number: u16,
    time: i32,
    fx_fps: u32,
    effect: &'static str,
    start: [f32; 3],
    direction: [f32; 3],
) -> bool {
    // Explicit 0 retains the game's original per-presentation-frame density.
    if fx_fps == crate::fx::FX_FPS_LEGACY_JKA { return true; }
    let period = 1000.0 / f64::from(fx_fps.max(1));
    use std::collections::hash_map::Entry;
    let state = match states.entry(entity_number) {
        Entry::Vacant(slot) => {
            slot.insert(TripmineLaserCadence {
                last_seen_time: time, next_sample_time: f64::from(time) + period,
                effect, start, direction,
            });
            return true;
        }
        Entry::Occupied(slot) => slot.into_mut(),
    };
    // Entity-number reuse, rearming, map/demo seeks and moved/rotated mines
    // start a new cadence at their current pose (never backfill old beams).
    if time < state.last_seen_time
        || time > state.last_seen_time.saturating_add(CONTINUOUS_FX_BACKFILL_MAX_MS * 4)
        || state.effect != effect
        || state.start.iter().zip(start)
            .map(|(a, b)| (*a - b) * (*a - b)).sum::<f32>() > 32.0 * 32.0
        || state.direction.iter().zip(direction)
            .map(|(a, b)| *a * b).sum::<f32>() < 0.90
    {
        *state = TripmineLaserCadence {
            last_seen_time: time, next_sample_time: f64::from(time) + period,
            effect, start, direction,
        };
        return true;
    }
    state.last_seen_time = time;
    state.start = start;
    state.direction = direction;
    if f64::from(time) + 1.0e-6 < state.next_sample_time { return false; }
    // One EFX play at most per presentation frame; advance the fixed-rate
    // phase past 'time' without queuing bursts after slow frames.
    let missed = ((f64::from(time) - state.next_sample_time) / period).floor().max(0.0);
    state.next_sample_time += (missed + 1.0) * period;
    true
}

const SHARD_LIFE_MS: i32 = 6000;
const MAX_SHARDS: usize = 1024;

#[derive(Clone, Copy, Debug)]
struct Plum {
    start_time: i32,
    base: [f32; 3],
    score: i32,
}

#[derive(Clone, Copy, Debug)]
struct SaberClashFlareState {
    flash_time: i32,
    position: [f32; 3],
}

/// OpenJK CG_SaberClashFlare output after its visibility trace/projection.
/// Coordinates remain in the original 640x480 CGame virtual space.
#[derive(Clone, Copy, Debug)]
pub struct SaberClashFlare {
    pub rect: [f32; 4],
    pub color: [f32; 4],
}

/// Owner of the 100 ms wall-scrape sound cooldown.
/// MVSDK cg_players.c keeps it on the player (`cent->saberHitWallSoundDebounceTime`),
/// so in JK2 mode every contact probe of one player shares it. TaystJK/OpenJK
/// keep it per blade (`client->saber[s].blade[b].hitWallDebounceTime`).
fn saber_wall_sound_debounce_key(key: SaberTrailKey, jk2: bool) -> SaberTrailKey {
    if jk2 {
        SaberTrailKey { entity_num: key.entity_num, saber_num: 0, blade_num: 0 }
    } else {
        key
    }
}

/// `cg.time - debounce >= 100`; a rewound clock stays quiet until it catches up.
fn saber_wall_sound_due(last_by_key: &mut HashMap<SaberTrailKey, i32>, key: SaberTrailKey, time: i32) -> bool {
    if last_by_key.get(&key).is_some_and(|&last| {
        time < last || time.saturating_sub(last) < 100
    }) {
        return false;
    }
    last_by_key.insert(key, time);
    true
}

/// MVSDK and TaystJK cg_players.c both use
/// `S_StartSound(trace.endpos, -1, CHAN_WEAPON, saberhitwall%i)`. The shared
/// non-entity CHAN_WEAPON makes every wall hit stomp the previous one in the
/// software mixer, so only one plays at a time; CHAN_AUTO would stack copies.
/// 1023 (ENTITYNUM_NONE) stands in for -1; EV_SABER_CLASHFLARE uses the same pair.
fn saber_wall_contact_sound(origin: [f32; 3], variant: i32) -> FxSound {
    let mut sound = FxSound::auto(origin, format!("sound/weapons/saber/saberhitwall{variant}.wav"));
    sound.channel = 2; // CHAN_WEAPON
    sound
}

pub struct WeaponFx {
    /// The in-game Profile stands its own preview character where this
    /// player is; that player's sabers (blade, trail, light) are not drawn.
    hidden_saber_entity: Option<u16>,
    ninja_blood: crate::ninja_blood::BloodEvents,
    duel_scope: Option<(i32, i32)>,
    hidden_combat_owners: u32,
    combat_scope: u32,
    ninja_blood_velocities: HashMap<u16, [f32; 3]>,
    saber_definitions: SaberDefinitions,
    vehicle_definitions: VehicleDefinitions,
    /// Lazily populated `g_vehWeaponInfo` indices, 1-based; tied to the map's
    /// CS_MODELS vehicle registrations (not indexes in CS_EFFECTS).
    vehicle_weapon_table: VehicleWeaponTable,
    reported_vehicle_weapon_missing: HashSet<i32>,
    worker_tx: mpsc::Sender<FxWorkerCommand>,
    worker: Option<JoinHandle<()>>,
    cached_stats: FxStats,
    last_worker_wait_ms: f64,
    last_worker_update_ms: f64,
    last_snapshot_clone_ms: f64,
    /// Last traced end_frame subphases: worker tick, persistent marks, immediate extras.
    last_end_frame_cpu_ms: [f64; 3],
    /// One in-flight FX worker tick at most. Frames are published complete;
    /// normal rendering never waits for a worker that's still preparing one.
    pending_fx_tick: Option<mpsc::Receiver<(FxFrame, FxStats, f64)>>,
    /// Worker output is reusable visual state. Transient sound/decal/GPU
    /// commands are drained once on first presentation, never replayed.
    cached_fx_tick: FxFrame,
    /// Worker draw geometry is immutable until the next cg_fxFPS tick; the
    /// presenter and renderer borrow this Arc across arbitrarily many frames.
    cached_fx_draws: std::sync::Arc<Vec<FxDraw>>,
    /// Previous sample's authored particle draws only; avoids cloning tens
    /// of thousands of lines each tick merely to interpolate smoke sprites.
    previous_fx_particles: HashMap<u64, FxDraw>,
    previous_fx_models: Vec<FxModel>,
    next_fx_tick_time: Option<f64>,
    published_fx_tick_time: i32,
    fx_tick_submitted_at: i32,
    fx_ticks_published: u64,
    fx_ticks_deferred: u64,
    async_fx_enabled: bool,
    fx_was_disabled: bool,
    entity_fx: HashMap<u16, EntityFxState>,
    missile_fx: HashMap<u16, MissileFxState>,
    simulated_projectiles_enabled: bool,
    simulated_projectiles: Vec<SimulatedProjectile>,
    next_simulated_projectile_id: u16,
    /// Presentation-only DestroHook-inspired rope shape per networked grapple.
    grapple_ropes: HashMap<u16, super::grapple::GrappleRopeState>,
    tripmine_fx: HashMap<u16, TripmineLaserCadence>,
    force_fx_cadence: HashMap<u16, ForceFxCadence>,
    /// `0` is stock JKA: invoke continuous projectile FX every presentation
    /// frame. Non-zero values sample them at a fixed rate independent of FPS.
    continuous_fx_fps: u32,
    fx_fps_scope: u32,
    jk2_assets: bool,
    /// Mirrors the worker's `fx_physics` mode (worker starts at the default).
    fx_physics: u32,
    gpu_staging: bool,
    gpu_owned: std::collections::HashSet<u64>,
    /// Mirrors the worker's `fx_lod` mode and `fx_countScale`.
    fx_lod: (u32, f32, f32),
    runner_rng: Rng,
    /// RT_SABER_GLOW is expanded by the renderer, not CGame. Keep its hilt
    /// pulse RNG separate so it cannot perturb CG_DoSaber's blade/core/light
    /// random sequence for this blade or the next one.
    saber_renderer_rng: Rng,
    puffs: Vec<Puff>,
    beams: Vec<Beam>,
    chunks: Vec<Chunk>,
    fade_scale_models: Vec<FadeScaleModel>,
    /// EV_DEBRIS spawn specifications queued for the shared Rapier world.
    pending_debris: Vec<ChunkSpec>,
    pending_gibs: Vec<ChunkSpec>,
    dynamic_gib_requests: Vec<DynamicGibRequest>,
    /// Local-only /testgib requests wait for the next FX frame, so the
    /// standard EV_GIB_PLAYER fallback / Rapier promotion runs unchanged.
    test_gib_spawns: Vec<ChunkSpec>,
    test_gib_seed: u32,
    pending_glass: Vec<ShardSpec>,
    plums: Vec<Plum>,
    last_plum_z: f32,
    score_plums: bool,
    blood_mode: u8,
    shards: Vec<Shard>,
    /// `(mins, maxs)` per inline model, for glass tessellation.
    inline_model_bounds: std::sync::Arc<[([f32; 3], [f32; 3])]>,
    inline_model_glass_faces: std::sync::Arc<[Option<[[f32; 3]; 4]>]>,
    /// Per-frame presentation primitives that do not live in the FX scheduler
    /// (notably CG_DoSaber's RT_SABER_GLOW / RT_LINE submissions).
    immediate_draws: Vec<FxDraw>,
    immediate_sounds: Vec<FxSound>,
    immediate_lights: Vec<FxLight>,
    /// One current interpolated position per visible missile; consumed at the
    /// presentation seam by the aggressive FX promoter, never per fx tick.
    projectile_light_requests: Vec<(String, [f32; 3], [f32; 3])>,
    fx_light_promotion_level: u8,
    immediate_blades: Vec<FxBlade>,
    /// OpenJK combines 3+ blade sabers into one dynamic light per saber.
    saber_multi_lights: HashMap<SaberLightKey, SaberLightAggregate>,
    modern_sabers: u8,
    /// Live-toggleable legacy core composition (0 normal, 1 sbak, 2 both, 3 none).
    saber_core_mode: u32,
    rt_lighting: bool,
    /// Presentation-only A/B switch for authored EV_SABER_HIT /
    /// saber-on-saber EV_SABER_BLOCK EFX. Existing tagged primitives remain
    /// alive so a paused demo can hide/show the exact same population.
    saber_impact_fx: bool,
    runner_culling: bool,
    saber_marks: SaberMarkMode,
    collision_world: Option<CollisionWorld>,
    /// Drawn, markable world surfaces (R_MarkFragments). `None` keeps the plain
    /// collision-plane mark, which is what source-.map previews use.
    mark_surfaces: Option<std::sync::Arc<jka_assets::bsp::MarkSurfaces>>,
    saber_contact_history: HashMap<SaberTrailKey, SaberContactHistory>,
    /// Wall-hit sound cooldowns: per player in JK2 (MVSDK), per blade in JKA.
    saber_wall_sound_debounce: HashMap<SaberTrailKey, i32>,
    saber_wall_marks: Vec<SaberWallMark>,
    /// Footprints (`_PlayerFootStep`'s CG_ImpactMark) and how they are styled.
    foot_marks: Vec<FootMark>,
    efx_world_marks: Vec<EfxWorldMark>,
    mark_count: usize,
    footprints: FootprintMode,
    melt: SaberMelt,
    melt_scene: Option<std::sync::Arc<crate::saber_melt::MeltScene>>,
    melt_test: Option<MeltTest>,
    /// OpenJK cg_saberTrail: 0=off, 1=normal, 2=high-frequency/special mode.
    /// WGPU currently renders value 2 with the normal authored blur material
    /// rather than the legacy stencil-refraction path.
    saber_trail: i32,
    saber_trail_history: HashMap<SaberTrailKey, SaberTrailHistory>,
    saber_trail_segments: Vec<SaberTrailSegment>,
    /// OpenJK cg_saberFlashTime / cg_saberFlashPos. This is a 2D CGame flare,
    /// not an FX world sprite, so it is projected after the final camera is known.
    saber_clash_flare: Option<SaberClashFlareState>,
    time: i32,
    /// True when the current presentation frame runs at the same FX time as the
    /// previous one (paused demo, or >1000 fps within one millisecond). Per-frame
    /// spawns whose lifetime is measured in FX time must not repeat on such a
    /// frame or they pile up and never expire while the clock is frozen.
    repeated_time: bool,
    /// The next `begin_frame` follows a seek and is a fresh frame even though
    /// `reset_for_seek` already stored its time.
    fresh_time: bool,
    /// cg.refdef.vieworg / viewaxis[1] of the last rendered view.
    view_origin: [f32; 3],
    view_left: [f32; 3],
}

impl WeaponFx {
    pub fn new(mut assets: AssetSearchPath) -> Self {
        let saber_definitions = load_saber_definitions(&mut assets).unwrap_or_else(|error| {
            eprintln!("FX SABER DEFINITIONS UNAVAILABLE (stock impact FX only): {error}");
            SaberDefinitions::default()
        });
        let vehicle_definitions = load_vehicle_definitions(&mut assets).unwrap_or_else(|error| {
            eprintln!("FX VEHICLE DEFINITIONS UNAVAILABLE: {error}");
            VehicleDefinitions::default()
        });
        let jk2_assets = assets.jk2_version().is_some();
        let (worker_tx, rx) = mpsc::channel();
        let worker = thread::Builder::new().name("jka-fx".to_owned()).spawn(move || fx_worker_loop(rx, assets)).expect("failed to start JKA FX worker");
        Self {
            ninja_blood: Default::default(),
            duel_scope: None,
            hidden_combat_owners: 0,
            combat_scope: 0,
            ninja_blood_velocities: HashMap::new(),
            hidden_saber_entity: None,
            saber_definitions,
            vehicle_definitions,
            vehicle_weapon_table: VehicleWeaponTable::default(),
            reported_vehicle_weapon_missing: HashSet::new(),
            worker_tx,
            worker: Some(worker),
            cached_stats: FxStats::default(),
            last_worker_wait_ms: 0.0,
            last_worker_update_ms: 0.0,
            last_snapshot_clone_ms: 0.0,
            last_end_frame_cpu_ms: [0.0; 3],
            pending_fx_tick: None,
            cached_fx_tick: FxFrame::default(),
            cached_fx_draws: std::sync::Arc::new(Vec::new()),
            previous_fx_particles: HashMap::new(),
            previous_fx_models: Vec::new(),
            next_fx_tick_time: None,
            published_fx_tick_time: 0,
            fx_tick_submitted_at: 0,
            fx_ticks_published: 0,
            fx_ticks_deferred: 0,
            // Standalone presenters and tests retain exact synchronous FX.
            // App enables async sampling explicitly for interactive sessions.
            async_fx_enabled: false,
            fx_was_disabled: false,
            entity_fx: HashMap::new(),
            missile_fx: HashMap::new(),
            simulated_projectiles_enabled: false,
            simulated_projectiles: Vec::new(),
            next_simulated_projectile_id: 50_000,
            grapple_ropes: HashMap::new(),
            tripmine_fx: HashMap::new(),
            force_fx_cadence: HashMap::new(),
            continuous_fx_fps: crate::fx::FX_FPS_DEFAULT,
            fx_fps_scope: crate::fx::FX_FPS_SCOPE_DEFAULT,
            jk2_assets,
            fx_physics: crate::fx::FX_PHYSICS_DEFAULT,
            gpu_staging: false,
            gpu_owned: std::collections::HashSet::new(),
            fx_lod: (crate::fx::FX_LOD_DEFAULT, 1.0, crate::fx::LOD_SCALE_DEFAULT),
            runner_rng: Rng::new(0x4658_5255_4E4E_4552),
            saber_renderer_rng: Rng::new(0x5341_4245_525F_474C),
            puffs: Vec::new(),
            beams: Vec::new(),
            chunks: Vec::new(),
            fade_scale_models: Vec::new(),
            pending_debris: Vec::new(),
            pending_gibs: Vec::new(),
            dynamic_gib_requests: Vec::new(),
            test_gib_spawns: Vec::new(),
            test_gib_seed: 0,
            pending_glass: Vec::new(),
            plums: Vec::new(),
            last_plum_z: 0.0,
            score_plums: true,
            blood_mode: 0,
            shards: Vec::new(),
            inline_model_bounds: std::sync::Arc::from(Vec::new()),
            inline_model_glass_faces: std::sync::Arc::from(Vec::new()),
            immediate_draws: Vec::new(),
            immediate_sounds: Vec::new(),
            immediate_lights: Vec::new(),
            projectile_light_requests: Vec::new(),
            fx_light_promotion_level: 0,
            immediate_blades: Vec::new(),
            saber_multi_lights: HashMap::new(),
            modern_sabers: 0,
            saber_core_mode: 0,
            rt_lighting: false,
            saber_impact_fx: true,
            runner_culling: false,
            saber_marks: SaberMarkMode::Legacy,
            collision_world: None,
            saber_contact_history: HashMap::new(),
            saber_wall_sound_debounce: HashMap::new(),
            saber_wall_marks: Vec::new(),
            foot_marks: Vec::new(),
            efx_world_marks: Vec::new(),
            mark_count: 100,
            footprints: FootprintMode::default(),
            mark_surfaces: None,
            melt: SaberMelt::new(),
            melt_scene: None,
            melt_test: None,
            saber_trail: 1,
            saber_trail_history: HashMap::new(),
            saber_trail_segments: Vec::new(),
            saber_clash_flare: None,
            time: 0,
            repeated_time: false,
            fresh_time: true,
            view_origin: [0.0; 3],
            view_left: [0.0, 1.0, 0.0],
        }
    }

    /// Register into the same worker/cache that plays effects during combat.
    /// Server rules only choose preload roots; runtime lookups are unchanged.
    pub fn preload_combat(&mut self, game: &ClientGameState, weapons: &[i32], force_mask: u32,
        flipkick: bool, flesh_marks: bool, drain_style: i32, sabers: &[jka_assets::saber::SaberDefinition],
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) -> (CombatMedia, mpsc::Receiver<CombatMedia>) {
        // Server effects and the fixed table come first, so weapon families
        // cannot crowd out what the map itself plays.
        let mut effects = server_effects(game, 1..64);
        let mut effect_prefixes = Vec::<String>::new();
        let mut sound_prefixes = Vec::<String>::new();
        let mut media = CombatMedia::default();
        effects.extend(media_plan::fixed_effects(self.jk2_assets).iter().map(|name| (*name).to_owned()));
        if !self.jk2_assets {
            effects.extend(media_plan::PLAY_EFFECT_TYPES.filter_map(play_effect_type).map(str::to_owned));
        }
        media.shaders.extend(media_plan::fixed_shaders(self.jk2_assets).iter().map(|name| (*name).to_owned()));
        media.sounds.extend(media_plan::fixed_sounds(self.jk2_assets));
        let (chunks, break_sounds) = media_plan::break_media(game);
        media.models.extend(chunks);
        media.sounds.extend(break_sounds);
        if !self.jk2_assets { media.models.extend(media_plan::gib_models(self.blood_mode)); }
        for vehicle in game.vehicle_registration_order() {
            effects.extend(self.vehicle_weapon_media(vehicle, &mut media));
        }
        for &weapon in weapons {
            let (fx, sound) = match weapon {
                1 => ("stunbaton", "baton"), 2 => ("melee", "melee"),
                WP_BRYAR_PISTOL | WP_BRYAR_OLD => ("bryar", "bryar"),
                WP_BLASTER => ("blaster", "blaster"), WP_DISRUPTOR => ("disruptor", "disruptor"),
                WP_BOWCASTER => ("bowcaster", "bowcaster"), WP_REPEATER => ("repeater", "repeater"),
                WP_DEMP2 => ("demp2", "demp2"), WP_FLECHETTE => ("flechette", "flechette"),
                WP_ROCKET_LAUNCHER => ("rocket", "rocket"), WP_THERMAL => ("thermal", "thermal"),
                WP_TRIP_MINE => ("tripmine", "laser_trap"), WP_DET_PACK => ("detpack", "detpack"),
                WP_CONCUSSION => ("concussion", "concussion"), WP_EMPLACED_GUN => ("emplaced", "emplaced"),
                WP_TURRET => ("turret", "turret"), _ => ("", ""),
            };
            if !fx.is_empty() { effect_prefixes.push(format!("{fx}/")); }
            // Effects played outside the missile/impact tables.
            effects.extend(match weapon {
                1 => &["stunBaton/flesh_impact"][..],
                WP_BRYAR_PISTOL | WP_BRYAR_OLD => &["bryar/crackleShot"],
                WP_TRIP_MINE => &["tripMine/glowbit", "tripMine/laserMP", "tripMine/explosion"],
                WP_DET_PACK => &["detpack/explosion"],
                WP_FLECHETTE => &["flechette/alt_blow"],
                WP_EMPLACED_GUN => &["emplaced/dead_smoke", "emplaced/explode"],
                WP_TURRET => &["turret/muzzle_flash", "turret/explode"],
                _ => &[],
            }.iter().map(|name| (*name).to_owned()));
            if !sound.is_empty() { sound_prefixes.push(format!("sound/weapons/{sound}/")); }
            for alt in [false, true] {
                effects.extend(trail_effect(weapon, alt).map(str::to_owned));
                media.models.extend(missile_model(weapon, alt).map(str::to_owned));
                for charge in [0, 2, 4] {
                    effects.extend(wall_impacts(weapon, alt, charge).iter().map(|(name, _)| (*name).to_owned()));
                }
                effects.extend(player_impacts(weapon, alt).iter().map(|(name, _)| (*name).to_owned()));
            }
            for state in [WEAPON_CHARGING, WEAPON_CHARGING_ALT] {
                media.shaders.extend(weapon_charge(weapon, state, 0, 0).map(|charge| charge.shader.to_owned()));
            }
            let sounds = if self.jk2_assets { super::sound_tables::jk2_weapon_sounds(weapon) } else { super::sound_tables::weapon_sounds(weapon) };
            media.sounds.extend([sounds.select, sounds.flash, sounds.alt_flash, sounds.charge, sounds.alt_charge, sounds.missile, sounds.alt_missile].into_iter().flatten().map(str::to_owned));
            if weapon == WP_DEMP2 && !self.jk2_assets {
                media.models.insert(DEMP2_SHELL_MODEL.to_owned());
                media.shaders.insert(DEMP2_SHELL_SHADER.to_owned());
            }
            if weapon == WP_DISRUPTOR || weapon == WP_CONCUSSION {
                media.shaders.extend(["gfx/effects/redLine", "gfx/effects/blueLine", "gfx/misc/whiteline2"].map(str::to_owned));
            }
        }
        if weapons.contains(&WP_SABER) {
            // Stock blood_sparks is the normal saber-hit effect even with cg_blood off.
            if self.saber_impact_fx {
                effects.extend(["saber/blood_sparks_mp", "saber/blood_sparks_25_mp", "saber/blood_sparks_50_mp", "saber/saber_cut", "saber/saber_block"].map(str::to_owned));
            }
            sound_prefixes.push("sound/weapons/saber/".into());
            for color in (0..=5).chain([SABER_BLACK]) {
                let (glow, core) = saber_shaders(color);
                media.shaders.extend([glow, core].map(str::to_owned));
            }
            media.shaders.extend(["gfx/effects/sabers/RGBglow1", "gfx/effects/sabers/RGBcore1", "gfx/effects/sabers/yellow_glow2", "gfx/effects/sabers/saberBlur", "gfx/effects/sabers/swordTrail", "gfx/effects/sabers/blacktrail", "gfx/effects/saberFlare"].map(str::to_owned));
            if !matches!(self.saber_marks, SaberMarkMode::Off) {
                effects.push("sparks/spark_nosnd".into());
                media.shaders.extend(["gfx/damage/rivetmark", "gfx/effects/saberDamageGlow"].map(str::to_owned));
            }
            if flesh_marks { media.shaders.insert("gfx/damage/saberglowmark".into()); }
            effects.extend(self.saber_definition_media(sabers, flesh_marks, &mut media));
        }
        if flipkick || weapons.contains(&2) {
            effect_prefixes.push("melee/".into());
            sound_prefixes.extend(["sound/weapons/melee/", "sound/player/punch", "sound/player/kick"].map(str::to_owned));
        }
        // JKA forcePowers_t order; individual bits select authored families.
        let powers: &[(u32, &[&str], &[&str], &[&str])] = &[
            (0, &["force/heal"], &["heal"], &["powerups/ysalimarishell"]),
            (1, &[], &["jump"], &[]), (2, &["force/speed"], &["speed"], &[]),
            (3, &["force/push"], &["push"], &["gfx/effects/forcePush"]),
            (4, &["force/pull"], &["pull"], &["gfx/effects/forcePush"]),
            (5, &["force/mindtrick"], &["mindtrick", "distract"], &[]),
            (6, &["force/grip"], &["grip"], &["gfx/effects/forcePush", "gfx/effects/sabers/red_glow"]),
            (7, &["force/lightning"], &["lightning"], &["gfx/misc/fullbodyelectric", "gfx/misc/fullbodyelectric2"]),
            (8, &["force/rage"], &["rage"], &[]),
            (9, &["force/protect"], &["protect"], &["gfx/misc/forceprotect"]),
            (10, &["force/absorb"], &["absorb"], &["gfx/misc/personalshield"]),
            (11, &[], &["teamheal"], &["powerups/ysalimarishell"]),
            (12, &[], &["teamforce"], &["powerups/ysalimarishell"]),
            (13, &["force/drain"], &["drain"], &["powerups/ysalimarishell"]),
            (14, &["force/see"], &["see", "sight"], &["powerups/sightshell", "gfx/misc/sightbubble"]),
        ];
        for &(power, fx, sounds, shaders) in powers {
            if force_mask & (1 << power) != 0 { continue; }
            effect_prefixes.extend(fx.iter().map(|name| (*name).to_owned()));
            sound_prefixes.extend(sounds.iter().map(|name| format!("sound/weapons/force/{name}")));
            media.shaders.extend(shaders.iter().map(|name| (*name).to_owned()));
        }
        if force_mask & (1 << 7) == 0 { effects.extend(["force/lightning", "force/lightningwide"].map(str::to_owned)); }
        if force_mask & (1 << 13) == 0 && drain_style != 0 {
            effects.extend(if drain_style == 1 { ["mp/drain", "mp/drainwide"] } else { ["mp/drain_japro", "mp/drainwide_japro"] }.map(str::to_owned));
        }
        let (reply, rx) = mpsc::sync_channel(1);
        let _ = self.worker_tx.send(FxWorkerCommand::Preload { effects, effect_prefixes, sound_prefixes, cancel, reply });
        (media, rx)
    }

    /// The same registration for names that arrive in play: `CS_EFFECTS`
    /// indices, vehicles and sabers from changed configstrings. `None` when
    /// there is no effect to register.
    pub fn preload_registrations(&mut self, game: &ClientGameState, effects: impl IntoIterator<Item = i32>,
        vehicles: &[String], sabers: &[jka_assets::saber::SaberDefinition], flesh_marks: bool,
        media: &mut CombatMedia, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>)
        -> Option<mpsc::Receiver<CombatMedia>> {
        let mut effects = server_effects(game, effects);
        if !effects.is_empty() {
            let (chunks, break_sounds) = media_plan::break_media(game);
            media.models.extend(chunks);
            media.sounds.extend(break_sounds);
        }
        for vehicle in vehicles { effects.extend(self.vehicle_weapon_media(vehicle, media)); }
        effects.extend(self.saber_definition_media(sabers, flesh_marks, media));
        if effects.is_empty() { return None; }
        let (reply, rx) = mpsc::sync_channel(1);
        let _ = self.worker_tx.send(FxWorkerCommand::Preload { effects, effect_prefixes: Vec::new(),
            sound_prefixes: Vec::new(), cancel, reply });
        Some(rx)
    }

    /// Media of authored `.sab` overrides; returns their effects.
    fn saber_definition_media(&self, sabers: &[jka_assets::saber::SaberDefinition], flesh_marks: bool,
        media: &mut CombatMedia) -> Vec<String> {
        let mut effects = Vec::new();
        for saber in sabers {
            media.sounds.extend([&saber.sound_on, &saber.sound_off, &saber.sound_loop].into_iter().filter(|name| !name.is_empty()).cloned());
            for group in [&saber.swing_sounds, &saber.hit_sounds, &saber.hit2_sounds, &saber.block_sounds, &saber.block2_sounds] {
                media.sounds.extend(group.iter().flatten().cloned());
            }
            effects.extend([&saber.blade_effect, &saber.blade_effect2].into_iter().filter_map(|name| name.clone()));
            if self.saber_impact_fx {
                effects.extend([&saber.block_effect, &saber.block_effect2, &saber.hit_person_effect, &saber.hit_person_effect2, &saber.hit_other_effect, &saber.hit_other_effect2].into_iter().filter_map(|name| name.clone()));
            }
            if flesh_marks { media.shaders.extend([&saber.g2_marks_shader, &saber.g2_marks_shader2].into_iter().filter_map(|name| name.clone())); }
        }
        effects
    }

    /// The `.vwp` media of every weapon a vehicle registers; returns its effects.
    fn vehicle_weapon_media(&self, vehicle: &str, media: &mut CombatMedia) -> Vec<String> {
        let mut effects = Vec::new();
        let mut names = Vec::new();
        self.vehicle_definitions.register_weapons_for_vehicle(vehicle, &mut names);
        for weapon in names.iter().filter_map(|name| self.vehicle_definitions.weapon_definition(name)) {
            effects.extend([&weapon.muzzle_fx, &weapon.shot_fx, &weapon.impact_fx].into_iter().flatten().cloned());
            media.models.extend(weapon.model.clone());
            media.sounds.extend(weapon.loop_sound.clone());
            media.shaders.extend(weapon.g2_mark_shader.clone());
        }
        effects
    }

    pub fn retry_failed_assets(&mut self) -> Result<usize, String> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.worker_tx
            .send(FxWorkerCommand::RefreshAssets { reply: reply_tx })
            .map_err(|_| "FX ASSET REFRESH ERROR: worker is unavailable".to_owned())?;
        reply_rx
            .recv()
            .map_err(|_| "FX ASSET REFRESH ERROR: worker did not reply".to_owned())?
    }

    pub fn stats(&self) -> crate::fx::system::FxStats {
        self.cached_stats
    }

    pub fn event_assets(&self) -> FxEventAssets<'_> {
        FxEventAssets {
            sabers: &self.saber_definitions,
            vehicles: (!self.jk2_assets).then_some(&self.vehicle_definitions),
        }
    }

    /// Select the optional continuous-ribbon saber presentation. The legacy
    /// path remains OpenJK-compatible and is the default.
    pub fn set_modern_sabers(&mut self, style: u8) {
        self.modern_sabers = style;
    }

    pub fn set_saber_core_mode(&mut self, mode: u32) {
        self.saber_core_mode = mode.min(3);
    }

    pub fn set_rt_lighting(&mut self, enabled: bool) {
        self.rt_lighting = enabled;
    }

    pub fn set_runner_culling(&mut self, enabled: bool) {
        if self.runner_culling != enabled {
            self.runner_culling = enabled;
            self.pending_fx_tick = None;
            // Refresh visibility even if the demo is paused.
            self.next_fx_tick_time = Some(f64::from(self.time));
        }
    }

    pub fn set_saber_impact_fx(&mut self, enabled: bool) {
        if self.saber_impact_fx != enabled {
            self.saber_impact_fx = enabled;
            self.pending_fx_tick = None;
            self.next_fx_tick_time = Some(f64::from(self.time));
        }
    }

    pub fn set_saber_marks(&mut self, mode: SaberMarkMode) {
        if self.saber_marks != mode {
            self.saber_marks = mode;
            self.saber_contact_history.clear();
            self.saber_wall_sound_debounce.clear();
            if !matches!(mode, SaberMarkMode::Legacy) {
                self.saber_wall_marks.clear();
            }
            if !matches!(mode, SaberMarkMode::Enhanced) {
                self.melt.clear();
                self.melt_test = None;
            }
        }
    }

    /// Presentation-only collision clone used by the saber/world contact pass.
    /// The map's collision world and surface index, for the session's
    /// liquid queries (presentation thread).
    pub fn liquid_queries(&mut self) -> (Option<&mut CollisionWorld>, Option<&jka_assets::bsp::MarkSurfaces>) {
        (self.collision_world.as_mut(), self.mark_surfaces.as_deref())
    }

    pub fn set_collision_world(&mut self, world: Option<CollisionWorld>) {
        // The FX thread traces `fx_physics` particles against its own clone.
        let _ = self.worker_tx.send(FxWorkerCommand::SetCollision(world.clone()));
        self.collision_world = world;
        self.saber_contact_history.clear();
        self.saber_wall_sound_debounce.clear();
        self.saber_wall_marks.clear();
        self.melt.clear();
        self.melt_test = None;
    }

    pub fn set_mark_surfaces(&mut self, surfaces: Option<std::sync::Arc<jka_assets::bsp::MarkSurfaces>>) {
        let changed = match (&self.mark_surfaces, &surfaces) {
            (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        self.mark_surfaces = surfaces;
        if changed { self.ninja_blood.clear(); }
        self.saber_wall_marks.clear();
        self.foot_marks.clear();
        self.efx_world_marks.clear();
    }

    /// TaystJK r_markcount defaults to 100. This limits persistent EFX wall
    /// decals, and a setting of zero disables them without disabling impact FX.
    pub fn set_mark_count(&mut self, count: usize) {
        self.mark_count = count.min(4096);
        if self.mark_count == 0 {
            self.efx_world_marks.clear();
        } else if self.efx_world_marks.len() > self.mark_count {
            let excess = self.efx_world_marks.len() - self.mark_count;
            self.efx_world_marks.drain(..excess);
        }
    }

    pub fn set_saber_trail(&mut self, value: i32) {
        self.saber_trail = value.clamp(0, 2);
    }

    /// Install the EFX light-promotion catalog produced by map preparation.
    /// The command channel is ordered, so any later Play/Frame command observes
    /// the new metadata without synchronizing with the render/presentation loop.
    pub fn set_light_promotion_catalog(
        &mut self,
        catalog: std::sync::Arc<crate::fx::light_promotion::FxLightPromotionCatalog>,
    ) {
        let _ = self
            .worker_tx
            .send(FxWorkerCommand::SetLightPromotionCatalog(catalog));
    }

    /// Enable spawn-time GPU candidates. Normal CPU rendering is preserved
    /// until the material resolver accepts a candidate for GPU submission.
    pub fn set_gpu_staging(&mut self, enabled: bool) {
        if self.gpu_staging != enabled {
            self.gpu_staging = enabled;
            self.gpu_owned.clear();
            let _ = self.worker_tx.send(FxWorkerCommand::SetGpuStaging(enabled));
        }
    }

    /// Called after the Unified renderer's material and compiled-pipeline
    /// gates. Send only changes, not an entire ID set every presentation tick.
    pub fn set_gpu_owned(&mut self, ids: std::collections::HashSet<u64>) {
        if self.gpu_owned != ids {
            self.gpu_owned = ids.clone();
            let _ = self.worker_tx.send(FxWorkerCommand::SetGpuOwned(ids));
        }
    }

    /// `fx_physics`: stock TaystJK particle physics on the CM world.
    pub fn set_fx_physics(&mut self, mode: u32) {
        let mode = mode.min(crate::fx::FX_PHYSICS_ALL);
        if self.fx_physics != mode {
            self.fx_physics = mode;
            let _ = self.worker_tx.send(FxWorkerCommand::SetPhysics(mode));
        }
    }

    /// `fx_lod` and stock `fx_countScale`: spawn-time EFX density control.
    pub fn set_fx_lod(&mut self, mode: u32, count_scale: f32, lod_scale: f32) {
        let value = (
            mode.min(crate::fx::FX_LOD_ADAPTIVE),
            count_scale.clamp(0.0, 1.0),
            lod_scale.clamp(crate::fx::LOD_SCALE_MIN, crate::fx::LOD_SCALE_MAX),
        );
        if self.fx_lod != value {
            self.fx_lod = value;
            let _ = self.worker_tx.send(FxWorkerCommand::SetLod { mode: value.0, count_scale: value.1, lod_scale: value.2 });
        }
    }

    /// `r_fxSmokeDurationScale` controls the persistence of promoted EFX smoke.
    /// Authored EFX smoke, including the stock smoke kept beside promoted
    /// fires, always keeps its authored lifetime.
    pub fn set_fx_smoke_duration_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() {
            scale.clamp(crate::fx::SMOKE_DURATION_SCALE_MIN, crate::fx::SMOKE_DURATION_SCALE_MAX)
        } else { crate::fx::SMOKE_DURATION_SCALE_DEFAULT };
        crate::ninja_fire_debug::set_smoke_lifetime(scale);
    }

    /// Final render view for LOD (`px_per_unit` = viewport height / (2 tan(fov_y / 2))).
    pub fn set_lod_view(&mut self, origin: [f32; 3], px_per_unit: f32) {
        if self.fx_lod.0 != crate::fx::FX_LOD_OFF {
            let _ = self.worker_tx.send(FxWorkerCommand::SetLodView { origin, px_per_unit });
        }
    }

    /// Resolve the archived preference against this session's asset game,
    /// not the global game selector (demo and speculative sessions may differ).
    pub fn set_fx_fps_settings(&mut self, fps: u32, scope: u32, game: u32) {
        let enabled = crate::fx::fx_fps_game_enabled(game, self.jk2_assets);
        self.set_continuous_fx_fps(if enabled { fps } else { crate::fx::FX_FPS_LEGACY_JKA });
        self.set_fx_fps_scope(scope);
    }

    pub fn set_continuous_fx_fps(&mut self, value: u32) {
        let value = if value == crate::fx::FX_FPS_LEGACY_JKA {
            crate::fx::FX_FPS_LEGACY_JKA
        } else {
            value.clamp(crate::fx::FX_FPS_MIN, crate::fx::FX_FPS_MAX)
        };
        crate::fx::system::set_force_fx_sample_fps(value);
        if self.continuous_fx_fps != value {
            self.continuous_fx_fps = value;
            // A mode/rate switch starts a fresh cadence. Any previously
            // queued frame remains ordered on the worker channel, but is no
            // longer a valid published visual snapshot.
            self.pending_fx_tick = None;
            self.cached_fx_tick = FxFrame::default();
            self.cached_fx_draws = std::sync::Arc::new(Vec::new());
            self.previous_fx_particles.clear();
            self.previous_fx_models.clear();
            self.next_fx_tick_time = None;
            // Start the new cadence from the next presented sample instead of
            // inheriting phase from the previous rate/mode.
            self.missile_fx.clear();
            self.grapple_ropes.clear();
            self.tripmine_fx.clear();
            self.force_fx_cadence.clear();
            self.saber_contact_history.clear();
            self.saber_wall_sound_debounce.clear();
        }
    }

    /// Offline video export must use the exact frame at the capture timestamp;
    /// regular live/demo presentation may sample the EFX worker at cg_fxFPS.
    pub fn set_async_fx_enabled(&mut self, enabled: bool) {
        if self.async_fx_enabled != enabled {
            self.async_fx_enabled = enabled;
            self.pending_fx_tick = None;
            self.cached_fx_tick = FxFrame::default();
            self.cached_fx_draws = std::sync::Arc::new(Vec::new());
            self.previous_fx_particles.clear();
            self.previous_fx_models.clear();
            self.next_fx_tick_time = None;
        }
    }

    /// Diagnostics: completed worker ticks, deferred ticks, last snapshot age.
    pub fn worker_cadence_stats(&self) -> (u64, u64, i32, bool, f64) {
        (self.fx_ticks_published, self.fx_ticks_deferred,
         (self.time - self.published_fx_tick_time).max(0),
         self.pending_fx_tick.is_some(), self.last_snapshot_clone_ms)
    }

    pub fn set_fx_fps_scope(&mut self, value: u32) {
        let value = value.min(crate::fx::FX_FPS_SCOPE_FRAME_DRIVEN);
        if self.fx_fps_scope != value {
            self.fx_fps_scope = value;
            // Do not connect a newly fixed-rate stroke to history accumulated
            // under presentation-frame cadence (or vice versa).
            self.saber_contact_history.clear();
            self.saber_wall_sound_debounce.clear();
        }
    }

    pub fn ninja_blood_scene(&self) -> Option<crate::ninja_blood::BloodScene> {
        self.ninja_blood.scene()
    }

    pub fn install_spurt_clip(&mut self, clip: crate::ninja_blood_air::spurt::Clip) {
        if !self.jk2_assets && self.blood_mode_enabled() && crate::ninja_blood::enabled() {
            self.ninja_blood.install_spurt_clip(clip);
        }
    }

    pub fn reload_blood_assets(&mut self, base: &std::path::Path, game: Option<&std::path::Path>) -> Result<(), String> {
        if self.jk2_assets || !crate::ninja_blood::enabled() {
            self.ninja_blood.disable();
            self.ninja_blood_velocities.clear();
            self.foot_marks.retain(|mark| mark.blood_strength.is_none());
            return Ok(());
        }
        self.ninja_blood.load_spurt(base, game)
    }

    pub fn stop_local_ninja_blood(&mut self) -> bool {
        self.ninja_blood.local_started_ms = None;
        self.ninja_blood.local_emit_ms.take().is_some()
    }

    pub fn start_local_ninja_blood(&mut self, _origin: [f32; 3], style: crate::ninja_blood::BleedStyle) {
        self.ninja_blood.begin_frame(self.time);
        // Keep the emitter independent from ground deposits; an airborne
        // droplet must trace a real surface before injecting Ninja density.
        self.ninja_blood.local_style = style;
        self.ninja_blood.local_started_ms = Some(self.time);
        self.ninja_blood.local_emit_ms = Some(self.time);
    }

    pub fn update_local_ninja_blood(&mut self, actor: Option<&PresentedEntity>) {
        let Some(next) = self.ninja_blood.local_emit_ms else { return; };
        if self.time < next { return; }
        if let Some(actor) = actor.filter(|actor| actor.entity_type == super::ET_PLAYER
            && actor.state.field_i32("eFlags").unwrap_or(0) & super::EF_DEAD == 0)
        {
            let mut position = actor.origin;
            // Spawn from above the feet, not on the floor or inside the BSP.
            position[2] += 12.0;
            let velocity = super::entity_vec3(&actor.state, "pos.trDelta").unwrap_or([0.0; 3]);
            let yaw = actor.angles[1].to_radians();
            let forward = [yaw.cos(), yaw.sin(), 0.0];
            let catchup = (self.time.saturating_sub(next) / crate::ninja_blood::EMIT_INTERVAL_MS + 1).clamp(1,4);
            for sample in 0..catchup {
                let scheduled = next.saturating_add(sample * crate::ninja_blood::EMIT_INTERVAL_MS);
                let pulse = if self.ninja_blood.local_style == crate::ninja_blood::BleedStyle::Gush {
                    crate::ninja_blood::gush_heartbeat(scheduled.saturating_sub(
                        self.ninja_blood.local_started_ms.unwrap_or(scheduled)))
                } else { 1.0 };
                self.ninja_blood.bleed_pulsed(position, velocity, forward, self.ninja_blood.local_style, pulse);
            }
            self.ninja_blood.local_emit_ms = Some(self.time.saturating_add(crate::ninja_blood::EMIT_INTERVAL_MS));
        }
    }

    pub fn test_ninja_blood_surface(&mut self, origin: [f32; 3], direction: [f32; 3]) -> bool {
        if self.jk2_assets || !crate::ninja_blood::enabled() || !crate::fx::simulation_enabled() { return false; }
        let (Some(world), Some(surfaces)) = (self.collision_world.as_mut(), self.mark_surfaces.as_deref()) else { return false; };
        let Some(dir) = glam::Vec3::from_array(direction).try_normalize() else { return false; };
        let end = (glam::Vec3::from_array(origin) + dir * 2048.0).to_array();
        let hit = world.trace(TraceQuery { start: origin, end, mins: [0.0;3], maxs: [0.0;3], pass_entity: -1, mask: CONTENTS_SOLID });
        self.ninja_blood.impact_segment(world, surfaces, origin, end, hit, dir * 100.0,
            crate::ninja_blood::POINT_SIZE_CM, self.time)
    }

    pub fn test_ninja_blood_spurt(&mut self, eye: [f32; 3], direction: [f32; 3]) -> bool {
        let Some(world) = self.collision_world.as_mut() else { return false; };
        let Some(direction) = glam::Vec3::from_array(direction).try_normalize() else { return false; };
        let eye_pos = glam::Vec3::from_array(eye);
        let clearance = world.trace(TraceQuery { start: eye, end: (eye_pos + direction * 48.0).to_array(),
            mins: [0.0; 3], maxs: [0.0; 3], pass_entity: -1, mask: CONTENTS_SOLID });
        if clearance.start_solid != 0 || self.mark_surfaces.is_none() { return false; }
        let distance = if clearance.fraction < 1.0 { (48.0 * clearance.fraction - 2.0).max(0.0) } else { 48.0 };
        self.ninja_blood.preview_spurt(eye_pos + direction * distance, direction, self.time)
    }

    /// Grounded movement drives fluid displacement. Animated footfalls also
    /// transfer pigment onto the soles for the footprint pass.
    pub fn disturb_ninja_blood<'a>(&mut self, players: impl Iterator<Item = &'a PresentedEntity>) {
        self.ninja_blood_velocities.clear();
        if !self.ninja_blood.has_pools() { return; }
        for player in players {
            if player.entity_type != super::ET_PLAYER
                || player.state.field_i32("groundEntityNum") != Some(ENTITY_WORLD)
                || player.state.field_i32("eFlags").unwrap_or(0) & super::EF_DEAD != 0
                || player.state.field_i32("m_iVehicleNum").unwrap_or(0) != 0
            { continue; }
            if let Some(velocity) = super::entity_vec3(&player.state, "pos.trDelta") {
                self.ninja_blood_velocities.insert(player.number, velocity);
                let [x, y, z] = player.origin;
                // DEFAULT_MINS_2 is the bottom of the stock JKA player hull.
                self.ninja_blood.disturb([x, y, z - 24.0], velocity);
            }
        }
    }

    pub fn set_combat_scope(&mut self, owners: u32) {
        self.combat_scope = owners;
    }

    pub fn set_hidden_combat_owners(&mut self, hidden: u32) -> bool {
        if hidden == self.hidden_combat_owners { return false; }
        let newly_hidden = hidden & !self.hidden_combat_owners != 0;
        self.hidden_combat_owners = hidden;
        let _ = self.worker_tx.send(FxWorkerCommand::SetHiddenCombatOwners(hidden));
        // Old async snapshots may contain effects retired by this command.
        // Discard them and request a fresh tick, not a full scheduler reset.
        self.pending_fx_tick = None;
        self.cached_fx_tick = FxFrame::default();
        self.cached_fx_draws = std::sync::Arc::new(Vec::new());
        self.previous_fx_particles.clear();
        self.previous_fx_models.clear();
        self.next_fx_tick_time = None;
        if newly_hidden { self.clear_mixed_combat_blood(); }
        newly_hidden
    }

    /// Mixed blood pools cannot retain their individual actor ownership.
    /// Discard them at a duel boundary, preserving registered meshes and world FX.
    pub fn sync_duel_scope(&mut self, duel: Option<(i32, i32)>) -> bool {
        let scope = duel.map(|(a, b)| (a.min(b), a.max(b)));
        if self.duel_scope == scope { return false; }
        self.duel_scope = scope;
        self.clear_mixed_combat_blood();
        true
    }

    fn clear_mixed_combat_blood(&mut self) {
        self.ninja_blood.clear();
        self.ninja_blood_velocities.clear();
        self.foot_marks.retain(|mark| mark.blood_strength.is_none());
        self.chunks.retain(|chunk| !chunk.is_gib);
        self.pending_gibs.clear();
        self.dynamic_gib_requests.clear();
    }

    /// Clear time-dependent presentation while retaining registered effect assets.
    /// Used by demo seeking so replayed events do not leak across the seek boundary.
    pub fn reset_for_seek(&mut self, time: i32) {
        self.ninja_blood.clear();
        self.ninja_blood_velocities.clear();
        // Discard completed and in-flight frames. Old replies have their own
        // receivers and cannot be mistaken for post-seek output.
        self.pending_fx_tick = None;
        self.cached_fx_tick = FxFrame::default();
        self.cached_fx_draws = std::sync::Arc::new(Vec::new());
        self.previous_fx_particles.clear();
        self.previous_fx_models.clear();
        self.next_fx_tick_time = None;
        self.published_fx_tick_time = time;
        self.last_worker_update_ms = 0.0;
        self.last_snapshot_clone_ms = 0.0;
        let _ = self.worker_tx.send(FxWorkerCommand::ResetTime(time));
        self.entity_fx.clear();
        self.missile_fx.clear();
        self.simulated_projectiles.clear();
        self.grapple_ropes.clear();
        self.tripmine_fx.clear();
        self.force_fx_cadence.clear();
        self.vehicle_weapon_table = VehicleWeaponTable::default();
        self.reported_vehicle_weapon_missing.clear();
        self.puffs.clear();
        self.beams.clear();
        self.chunks.clear();
        self.fade_scale_models.clear();
        self.pending_debris.clear();
        self.pending_gibs.clear();
        self.dynamic_gib_requests.clear();
        self.test_gib_spawns.clear();
        self.pending_glass.clear();
        self.foot_marks.clear();
        self.efx_world_marks.clear();
        self.plums.clear();
        self.shards.clear();
        self.immediate_draws.clear();
        self.immediate_sounds.clear();
        self.immediate_lights.clear();
        self.projectile_light_requests.clear();
        self.immediate_blades.clear();
        self.saber_multi_lights.clear();
        self.saber_trail_history.clear();
        self.saber_trail_segments.clear();
        self.saber_clash_flare = None;
        self.saber_contact_history.clear();
        self.saber_wall_sound_debounce.clear();
        self.saber_wall_marks.clear();
        self.melt.clear();
        self.melt_test = None;
        self.time = time;
        self.fresh_time = true;
    }

    /// FX_AdjustTime for this presentation frame (`cg.time`).
    pub fn begin_frame(&mut self, time: i32) {
        self.ninja_blood.begin_frame(time);
        let disabled = !crate::fx::simulation_enabled();
        if disabled != self.fx_was_disabled {
            // Clear worker and local transient state once at each transition.
            // The worker processes ResetTime in-order with prior Play commands.
            self.reset_for_seek(time);
            self.fx_was_disabled = disabled;
        }
        if disabled {
            // Keep the presentation clock current, but do not schedule/update
            // any FX or submit per-frame worker jobs in the full-off mode.
            self.time = time;
            self.repeated_time = false;
            return;
        }
        self.projectile_light_requests.clear();
        self.immediate_draws.clear();
        self.immediate_sounds.clear();
        self.immediate_lights.clear();
        self.immediate_blades.clear();
        self.saber_multi_lights.clear();
        if time < self.time {
            // The worker also clears its scheduled population on time rewind.
            // Never show the pre-rewind FX snapshot while the new one builds.
            self.pending_fx_tick = None;
            self.cached_fx_tick = FxFrame::default();
            self.cached_fx_draws = std::sync::Arc::new(Vec::new());
            self.previous_fx_particles.clear();
            self.previous_fx_models.clear();
            self.next_fx_tick_time = None;
            self.published_fx_tick_time = time;
            self.puffs.clear();
            self.beams.clear();
            self.chunks.clear();
            self.fade_scale_models.clear();
            self.pending_debris.clear();
            self.pending_gibs.clear();
            self.dynamic_gib_requests.clear();
            self.test_gib_spawns.clear();
            self.pending_glass.clear();
            self.entity_fx.clear();
            self.missile_fx.clear();
            self.simulated_projectiles.clear();
            self.grapple_ropes.clear();
            self.tripmine_fx.clear();
            self.saber_trail_history.clear();
            self.saber_trail_segments.clear();
            self.saber_clash_flare = None;
            self.saber_contact_history.clear();
            self.saber_wall_sound_debounce.clear();
            self.saber_wall_marks.clear();
            self.efx_world_marks.clear();
            self.melt.clear();
            self.melt_test = None;
        }
        self.missile_fx.retain(|_, state| {
            time <= state.last_time.saturating_add(CONTINUOUS_FX_BACKFILL_MAX_MS * 4)
        });
        self.tripmine_fx.retain(|_, state| {
            time <= state.last_seen_time.saturating_add(CONTINUOUS_FX_BACKFILL_MAX_MS * 4)
        });
        self.fade_scale_models.retain(|model| {
            time.saturating_sub(model.start_time) < DEMP2_SHELL_LIFE_MS
        });
        self.repeated_time = time == self.time && !self.fresh_time;
        self.fresh_time = false;
        self.time = time;
        if crate::ninja_blood::enabled() {
            if let (Some(world), Some(surfaces)) = (self.collision_world.as_mut(), self.mark_surfaces.as_deref()) {
                self.ninja_blood.update(time, world, surfaces);
            }
        }
        // Execute local /testgib only after the presentation time has been
        // advanced. This shares exactly the event-owned chunk and Rapier paths
        // without introducing a networked EV_GIB_PLAYER or changing the avatar.
        if !self.test_gib_spawns.is_empty() {
            let specs = std::mem::take(&mut self.test_gib_spawns);
            self.pending_gibs.extend(specs.iter().cloned());
            self.add_chunks_with_kind(&specs, Some(ChunkPhysicsKind::Gib));
        }
        let _ = self.worker_tx.send(FxWorkerCommand::AdjustTime(time));
    }

    /// The view used for puff drift and near-kill (previous render frame).
    pub fn set_view(&mut self, origin: [f32; 3], left: [f32; 3]) {
        self.view_origin = origin;
        self.view_left = left;
    }

    /// Port of OpenJK codemp/cgame/cg_draw.c CG_SaberClashFlare. The event
    /// owns only time/position; visibility and projection use the final CGame
    /// view so third-person/demo cameras match the stock client.
    pub fn saber_clash_flare(
        &mut self,
        view: &crate::fx::draw::FxView,
        fov_x_degrees: f32,
        fov_y_degrees: f32,
    ) -> Option<SaberClashFlare> {
        const MAX_TIME: i32 = 150;
        let flare = self.saber_clash_flare?;
        let t = self.time - flare.flash_time;
        if t <= 0 || t >= MAX_TIME {
            return None;
        }

        let dif = sub3(flare.position, view.origin);
        let z = dot3(dif, view.axis[0]);
        // OpenJK first rejects anything behind/at the camera with a slightly
        // stronger 0.2 forward-dot threshold than the projection's 0.001.
        if z < 0.2 {
            return None;
        }

        let world = self.collision_world.as_mut()?;
        let trace = world.trace(TraceQuery {
            start: view.origin,
            mins: [0.0; 3],
            maxs: [0.0; 3],
            end: flare.position,
            pass_entity: -1,
            // CG_SaberClashFlare uses CONTENTS_SOLID, not MASK_SOLID.
            mask: CONTENTS_SOLID,
        });
        if trace.fraction < 1.0 {
            return None;
        }

        let len = length3(dif);
        if len > 1200.0 {
            return None;
        }
        let mut v = (1.0 - t as f32 / MAX_TIME as f32)
            * ((1.0 - len / 800.0) * 2.0 + 0.35);
        if v < 0.001 {
            v = 0.001;
        }

        let px = (fov_x_degrees.to_radians() * 0.5).tan();
        let py = (fov_y_degrees.to_radians() * 0.5).tan();
        if px.abs() <= f32::EPSILON || py.abs() <= f32::EPSILON || z <= 0.001 {
            return None;
        }
        let x = 320.0 - dot3(dif, view.axis[1]) * 320.0 / (z * px);
        let y = 240.0 - dot3(dif, view.axis[2]) * 240.0 / (z * py);
        let size = v * 600.0;
        Some(SaberClashFlare {
            rect: [x - v * 300.0, y - v * 300.0, size, size],
            color: [0.8, 0.8, 0.8, 1.0],
        })
    }

    pub fn set_score_plums(&mut self, enabled: bool) {
        self.score_plums = enabled;
    }

    /// `CG_ScorePlum`: a floating score number (4 s) at `origin`.
    pub fn add_score_plum(&mut self, origin: [f32; 3], score: i32) {
        if !self.score_plums || self.repeated_time {
            return;
        }
        let mut base = origin;
        // Successive plums at the same height are stacked 20 units apart.
        if origin[2] >= self.last_plum_z - 20.0 && origin[2] <= self.last_plum_z + 20.0 {
            base[2] -= 20.0;
        }
        self.last_plum_z = origin[2];
        if self.plums.len() >= 16 {
            self.plums.remove(0);
        }
        self.plums.push(Plum { start_time: self.time, base, score });
    }

    /// CG_AddScorePlum for every live plum.
    fn append_score_plums(&mut self, frame: &mut FxFrame) {
        const NUMBER_SIZE: f32 = 8.0;
        const LIFE_MS: i32 = 4000;
        const NAMES: [&str; 11] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "minus"];
        let time = self.time;
        let view = self.view_origin;
        self.plums.retain(|plum| time - plum.start_time < LIFE_MS && time >= plum.start_time);
        for plum in &self.plums {
            let c = (LIFE_MS - (time - plum.start_time)) as f32 / LIFE_MS as f32;
            let score = plum.score;
            let rgb: [u8; 3] = if score < 0 {
                [0xff, 0x11, 0x11]
            } else if score >= 50 {
                [0xff, 0, 0xff]
            } else if score >= 20 {
                [0, 0, 0xff]
            } else if score >= 10 {
                [0xff, 0xff, 0]
            } else if score >= 2 {
                [0, 0xff, 0]
            } else {
                [0xff; 3]
            };
            let alpha = if c < 0.25 { (255.0 * 4.0 * c) as u8 } else { 255 };
            let mut origin = plum.base;
            origin[2] += 110.0 - c * 100.0;
            let dir = sub3(view, origin);
            let side = normalize3(cross3(dir, [0.0, 0.0, 1.0]));
            origin = madd3(origin, side, -10.0 + 20.0 * (c * 2.0 * std::f32::consts::PI).sin());
            if length3(sub3(origin, view)) < 20.0 {
                continue; // the view would sit inside the sprite
            }
            let mut digits: Vec<usize> = Vec::new();
            let mut value = score.unsigned_abs();
            loop {
                digits.push((value % 10) as usize);
                value /= 10;
                if value == 0 {
                    break;
                }
            }
            if score < 0 {
                digits.push(10);
            }
            let count = digits.len();
            for i in 0..count {
                let position = madd3(origin, side, (count as f32 / 2.0 - i as f32) * NUMBER_SIZE);
                frame.draws.push(FxDraw::Sprite { shader_time: 0.0,
                    origin: position,
                    radius: NUMBER_SIZE / 2.0,
                    rotation: 0.0,
                    rgba: [rgb[0], rgb[1], rgb[2], alpha],
                    shader: format!("gfx/2d/numbers/{}", NAMES[digits[count - 1 - i]]).into(),
                });
            }
        }
    }

    pub fn set_blood_mode(&mut self, mode: u8) {
        self.blood_mode = mode.min(3);
        if self.blood_mode != 3 { self.dynamic_gib_requests.clear(); }
    }

    pub fn blood_mode_enabled(&self) -> bool {
        self.blood_mode != 0 && !self.jk2_assets
            && crate::ninja_blood::enabled() && crate::fx::simulation_enabled()
    }

    pub fn blood_gibs_enabled(&self) -> bool {
        self.blood_mode >= 2 && !self.jk2_assets
            && crate::ninja_blood::enabled() && crate::fx::simulation_enabled()
    }

    /// Rapier gibs supply occasional fresh Ninja ink *and* the original
    /// fluid-displacement contact brush. Existing aerial leaks remain intact.
    pub fn smear_physics_gibs(&mut self, samples: &[crate::ninja_blood::BloodDragSample]) {
        if !self.blood_gibs_enabled() { return; }
        let Some(world) = self.collision_world.as_mut() else { return; };
        let surfaces = self.mark_surfaces.as_deref();
        for &(start, end, elapsed_ms, deposit_cm) in samples {
            self.ninja_blood.disturb_ground_motion(
                start, end, elapsed_ms, deposit_cm, world, surfaces, self.time,
            );
        }
    }

    /// Only *dead* ragdoll contacts supply blood; living Force Grip bodies
    /// are excluded at the physics sampler. Works with cg_blood 1 and 2.
    pub fn smear_physics_corpses(&mut self, samples: &[crate::ninja_blood::BloodDragSample]) {
        if !self.blood_mode_enabled() { return; }
        let Some(world) = self.collision_world.as_mut() else { return; };
        let surfaces = self.mark_surfaces.as_deref();
        for &(start, end, elapsed_ms, deposit_cm) in samples {
            self.ninja_blood.disturb_ground_motion(
                start, end, elapsed_ms, deposit_cm, world, surfaces, self.time,
            );
        }
    }

    /// Rapier-owned gib particles use the same fluid blood emitter as the
    /// legacy (non-promoted) chunks; no stock bloodTrail/bloodMark shaders.
    pub fn bleed_physics_gibs(&mut self, sources: &[([f32; 3], [f32; 3])]) {
        if self.blood_mode < 2 || self.jk2_assets
            || !crate::ninja_blood::enabled() || !crate::fx::simulation_enabled()
        { return; }
        for &(origin, velocity) in sources {
            self.ninja_blood.bleed(origin, velocity, [0.0; 3], crate::ninja_blood::BleedStyle::Leak);
        }
    }

    /// A speared fish, `length` metres long: the spray of the hit. In water it becomes a cloud like any other blood.
    pub fn wound_fish(&mut self, origin: [f32; 3], direction: [f32; 3], length: f32) {
        if !self.blood_mode_enabled() { return; }
        let scale = (0.25 + length * 0.4).min(1.0);
        self.ninja_blood.note_wound(self.time, origin, direction, if length > 0.6 { 2 } else { 1 }, scale);
    }

    /// What a speared fish loses while it is on the line.
    pub fn bleed_fish(&mut self, origin: [f32; 3], velocity: [f32; 3]) {
        // While a solo game is paused the drops would pile up where they are.
        if self.repeated_time { return; }
        if !self.blood_mode_enabled() { return; }
        self.ninja_blood.bleed_lingering(origin, velocity);
    }

    fn add_chunks(&mut self, specs: &[ChunkSpec]) {
        self.add_chunks_with_kind(specs, None);
    }

    fn add_chunks_with_kind(&mut self, specs: &[ChunkSpec], kind: Option<ChunkPhysicsKind>) {
        for spec in specs {
            if self.chunks.len() >= MAX_CHUNKS {
                self.chunks.remove(0);
            }
            self.chunks.push(Chunk {
                start_time: self.time,
                end_time: self.time + spec.life_ms,
                base: spec.origin,
                velocity: spec.velocity,
                trajectory_time: self.time,
                origin: spec.origin,
                axis: scale_axis(angles_to_axis(spec.angles), spec.scale),
                last_time: self.time,
                stationary: false,
                is_gib: kind == Some(ChunkPhysicsKind::Gib),
                next_blood_ms: self.time,
                next_smear_ms: self.time,
                last_smear_origin: None,
                physics_candidate: kind,
                spec: spec.clone(),
            });
        }
    }

    /// Take the server-derived spawn specs without deleting legacy models until
    /// the shared Rapier world explicitly accepts the corresponding event.
    pub fn take_debris_spawns(&mut self) -> Vec<ChunkSpec> {
        std::mem::take(&mut self.pending_debris)
    }

    /// Stage a full TaystJK gib burst at the local player, without changing
    /// health, animation, entity state, or the server. The app owns VFS lookup;
    /// return the requested paths so it can diagnose missing assets.
    pub fn queue_test_gib_burst(&mut self, origin: [f32; 3]) -> (usize, Vec<String>) {
        self.test_gib_seed = self.test_gib_seed.wrapping_add(1);
        let seed = (self.time as u32).rotate_left(11) ^ self.test_gib_seed;
        let specs = gib_specs(origin, seed, 2);
        let paths = specs.iter().map(|spec| spec.qpath.clone()).collect();
        let count = specs.len();
        self.test_gib_spawns.extend(specs);
        (count, paths)
    }

    pub fn queue_test_dynamic_gib(&mut self, entity: u16, origin: [f32; 3]) {
        self.test_gib_seed = self.test_gib_seed.wrapping_add(1);
        let seed = (self.time as u32).rotate_left(11) ^ self.test_gib_seed;
        self.dynamic_gib_requests.push(DynamicGibRequest { entity, origin, seed, time: self.time });
    }

    pub fn take_dynamic_gib_requests(&mut self) -> Vec<DynamicGibRequest> {
        std::mem::take(&mut self.dynamic_gib_requests)
    }

    pub fn retry_dynamic_gib(&mut self, request: DynamicGibRequest) {
        self.dynamic_gib_requests.push(request);
    }

    pub fn add_dynamic_gibs(&mut self, specs: Vec<ChunkSpec>) {
        self.pending_gibs.extend(specs.iter().cloned());
        self.add_chunks_with_kind(&specs, Some(ChunkPhysicsKind::Gib));
    }

    pub fn take_gib_spawns(&mut self) -> Vec<ChunkSpec> {
        std::mem::take(&mut self.pending_gibs)
    }

    pub fn take_glass_spawns(&mut self) -> Vec<ShardSpec> {
        std::mem::take(&mut self.pending_glass)
    }

    fn resolve_chunk_promotion(&mut self, kind: ChunkPhysicsKind, promoted: bool) {
        if promoted {
            self.chunks.retain(|chunk| chunk.physics_candidate != Some(kind));
        }
        for chunk in &mut self.chunks {
            if chunk.physics_candidate == Some(kind) {
                chunk.physics_candidate = None;
            }
        }
    }

    pub fn resolve_debris_promotion(&mut self, promoted: bool) {
        self.resolve_chunk_promotion(ChunkPhysicsKind::Debris, promoted);
    }

    pub fn resolve_gib_promotion(&mut self, promoted: bool) {
        self.resolve_chunk_promotion(ChunkPhysicsKind::Gib, promoted);
    }

    /// Rapier can accept a subset of very large panes. Every remaining quad
    /// continues down the unchanged legacy trajectory instead of vanishing.
    pub fn resolve_glass_promotion(&mut self, promoted_count: usize) {
        self.shards.retain(|shard| !shard.physics_candidate.is_some_and(|i| i < promoted_count));
        for shard in &mut self.shards {
            shard.physics_candidate = None;
        }
    }

    pub fn set_inline_model_bounds(&mut self, bounds: std::sync::Arc<[([f32; 3], [f32; 3])]>) {
        self.inline_model_bounds = bounds;
    }

    pub fn inline_model_bounds(&self, model: usize) -> Option<([f32; 3], [f32; 3])> {
        self.inline_model_bounds.get(model).copied()
    }

    pub fn set_inline_model_glass_faces(&mut self, faces: std::sync::Arc<[Option<[[f32; 3]; 4]>]>) {
        self.inline_model_glass_faces = faces;
    }

    /// Glass shards are FX polys: advance them (delayed start, gravity, tumble,
    /// bounce) and append their quads to this frame's draws.
    fn append_glass_shards(&mut self, frame: &mut FxFrame) {
        let time = self.time;
        self.shards.retain(|shard| time - shard.start_time < SHARD_LIFE_MS && time >= shard.start_time);
        let mut world = self.collision_world.take();
        for shard in &mut self.shards {
            if time > shard.last_time && !shard.stationary {
                let dt = (time - shard.last_time) as f32 * 0.001;
                shard.last_time = time;
                shard.velocity[2] += shard.spec.accel_z * dt;
                let target: [f32; 3] = std::array::from_fn(|i| shard.centre[i] + shard.velocity[i] * dt);
                let trace = world.as_mut().map(|world| {
                    world.trace(TraceQuery {
                        start: shard.centre,
                        mins: [0.0; 3],
                        maxs: [0.0; 3],
                        end: target,
                        pass_entity: -1,
                        mask: CONTENTS_SOLID,
                    })
                });
                match trace.filter(|trace| trace.fraction < 1.0) {
                    None => {
                        shard.centre = target;
                        shard.angles[0] += shard.spec.rotation[0] * dt;
                        shard.angles[1] += shard.spec.rotation[1] * dt;
                    }
                    Some(trace) => {
                        let v = shard.velocity;
                        let dot = v[0] * trace.normal[0] + v[1] * trace.normal[1] + v[2] * trace.normal[2];
                        shard.velocity = std::array::from_fn(|i| (v[i] - 2.0 * dot * trace.normal[i]) * shard.spec.bounce);
                        shard.centre = trace.end;
                        let speed = (shard.velocity[0].powi(2) + shard.velocity[1].powi(2) + shard.velocity[2].powi(2)).sqrt();
                        if trace.all_solid != 0 || speed < 10.0 {
                            shard.stationary = true;
                        }
                    }
                }
            }
            // FX_ALPHA_NONLINEAR with alphaParm 85: hold 0.15 until 85% of life, then fade out.
            let life = (time - shard.start_time) as f32 / SHARD_LIFE_MS as f32;
            let alpha = if life < 0.85 { 0.15 } else { 0.15 * (1.0 - (life - 0.85) / 0.15) };
            if alpha <= 0.0 {
                continue;
            }
            let axis = angles_to_axis([shard.angles[0], shard.angles[1], 0.0]);
            let positions = shard.spec.positions.map(|point| {
                let rel: [f32; 3] = std::array::from_fn(|i| point[i] - shard.centre0[i]);
                std::array::from_fn(|i| {
                    shard.centre[i] + axis[0][i] * rel[0] + axis[1][i] * rel[1] + axis[2][i] * rel[2]
                })
            });
            frame.draws.push(FxDraw::Quad {
                positions,
                uvs: shard.spec.uvs,
                rgba: [255, 255, 255, (alpha * 255.0) as u8],
                shader: "gfx/misc/test_crackle".into(),
            });
        }
        self.collision_world = world;
    }

    /// Local shell presentation is evaluated at the CGame clock, not FX tick FPS.
    pub(super) fn fade_scale_models(&self) -> impl Iterator<Item = FadeScaleModelDraw> + '_ {
        self.fade_scale_models.iter().filter_map(|model| model.pose(self.time))
    }

    /// CG_AddLocalEntities for LE_FRAGMENT: advance every live chunk to this
    /// frame's time (gravity, bounce off solids, fade once at rest) and return
    /// the models to submit.
    pub fn chunk_models(&mut self) -> Vec<ChunkModel> {
        let time = self.time;
        self.chunks.retain(|chunk| time < chunk.end_time && time >= chunk.start_time);
        let mut models = Vec::with_capacity(self.chunks.len());
        let mut world = self.collision_world.take();
        let use_ninja_gib_blood = self.blood_mode >= 2 && !self.jk2_assets
            && crate::ninja_blood::enabled() && crate::fx::simulation_enabled();
        let surfaces = self.mark_surfaces.as_deref();
        for chunk in &mut self.chunks {
            if chunk.stationary {
                let remaining = chunk.end_time - time;
                let alpha = if remaining < CHUNK_FADE_MS {
                    (((remaining as f32 / CHUNK_FADE_MS as f32) * 255.0) as i32).clamp(1, 255) as f32 / 255.0
                } else {
                    1.0
                };
                models.push(ChunkModel { dynamic_gib: chunk.spec.dynamic_gib.clone(), qpath: chunk.spec.qpath.clone(), origin: chunk.origin, axis: chunk.axis, alpha });
                continue;
            }
            let dt = (time - chunk.trajectory_time) as f32 * 0.001;
            let mut new_origin: [f32; 3] = std::array::from_fn(|i| chunk.base[i] + chunk.velocity[i] * dt);
            new_origin[2] -= 0.5 * DEFAULT_GRAVITY * dt * dt;
            let trace = world.as_mut().map(|world| {
                world.trace(TraceQuery {
                    start: chunk.origin,
                    mins: [0.0; 3],
                    maxs: [0.0; 3],
                    end: new_origin,
                    pass_entity: -1,
                    mask: CONTENTS_SOLID,
                })
            });
            let frame_ms = (time - chunk.last_time).max(0) as f32;
            match trace.filter(|trace| trace.fraction < 1.0) {
                None => {
                    chunk.origin = new_origin;
                    // LEF_TUMBLE: angles are a linear trajectory from the spawn time.
                    let elapsed = (time - chunk.start_time) as f32 * 0.001;
                    let angles = std::array::from_fn(|i| chunk.spec.angles[i] + chunk.spec.angle_velocity[i] * elapsed);
                    chunk.axis = scale_axis(angles_to_axis(angles), chunk.spec.scale);
                }
                Some(trace) if trace.start_solid == 0 => {
                    let hit_time = chunk.last_time as f32 + frame_ms * trace.fraction;
                    let mut velocity = chunk.velocity;
                    velocity[2] -= DEFAULT_GRAVITY * (hit_time - chunk.trajectory_time as f32) * 0.001;
                    // CG_ReflectVelocity. Replace TaystJK's LEMT_BLOOD with
                    // the existing Ninja surface mark using impact velocity.
                    if use_ninja_gib_blood && chunk.is_gib {
                        if let (Some(world), Some(surfaces)) = (world.as_mut(), surfaces) {
                            self.ninja_blood.impact_segment(
                                world, surfaces, chunk.origin, new_origin, trace, glam::Vec3::from_array(velocity),
                                crate::ninja_blood::POINT_SIZE_CM * 0.5, time,
                            );
                        }
                    }
                    let dot = velocity[0] * trace.normal[0] + velocity[1] * trace.normal[1] + velocity[2] * trace.normal[2];
                    chunk.velocity = std::array::from_fn(|i| (velocity[i] - 2.0 * dot * trace.normal[i]) * chunk.spec.bounce_factor);
                    chunk.base = trace.end;
                    chunk.trajectory_time = time;
                    if trace.all_solid != 0
                        || (trace.normal[2] > 0.0
                            && (chunk.velocity[2] < 40.0 || chunk.velocity[2] < -frame_ms * chunk.velocity[2]))
                    {
                        chunk.stationary = true;
                    }
                }
                Some(_) => {} // starts inside a solid: leave it where it is
            }
            chunk.last_time = time;
            if use_ninja_gib_blood && chunk.is_gib && time >= chunk.next_smear_ms {
                chunk.next_smear_ms = time.saturating_add(GIB_SMEAR_INTERVAL_MS);
                let old = chunk.last_smear_origin.replace((chunk.origin, time));
                if let (Some((start, sampled_at)), Some(world)) = (old, world.as_mut()) {
                    let age = time.saturating_sub(chunk.start_time);
                    let width_cm = ground_deposit_size_cm(age, GIB_GROUND_BLEED_DURATION_MS, GIB_SMEAR_WIDTH_CM);
                    self.ninja_blood.disturb_ground_motion(
                        start, chunk.origin, time.saturating_sub(sampled_at), width_cm,
                        world, surfaces, time,
                    );
                }
            }
            if use_ninja_gib_blood && chunk.is_gib && time >= chunk.next_blood_ms
                && time < chunk.start_time.saturating_add(GIB_BLEED_DURATION_MS)
            {
                chunk.next_blood_ms = time.saturating_add(GIB_BLEED_INTERVAL_MS);
                self.ninja_blood.bleed(chunk.origin, chunk.velocity, [0.0; 3], crate::ninja_blood::BleedStyle::Leak);
            }
            models.push(ChunkModel { dynamic_gib: chunk.spec.dynamic_gib.clone(), qpath: chunk.spec.qpath.clone(), origin: chunk.origin, axis: chunk.axis, alpha: 1.0 });
        }
        self.collision_world = world;
        models
    }

    /// Only affects inferred lights from directly drawn beams; never EFX visuals.
    pub fn set_fx_light_promotion_level(&mut self, level: u8) {
        self.fx_light_promotion_level = level;
    }

    /// The wait includes queued worker commands and FX update/serialization;
    /// update measures only FX simulation/output generation on the worker.
    pub fn worker_frame_timings_ms(&self) -> (f64, f64) {
        (self.last_worker_wait_ms, self.last_worker_update_ms)
    }

    /// Per-phase costs are populated only while r_fxCpuTrace is enabled.
    pub fn end_frame_cpu_ms(&self) -> [f64; 3] {
        self.last_end_frame_cpu_ms
    }

    /// Original serial path: exact FX state for offline capture and cg_fxFPS 0.
    fn end_sync_fx_tick(&mut self) -> FxFrame {
        let (reply, recv) = mpsc::sync_channel(1);
        let started = std::time::Instant::now();
        self.last_snapshot_clone_ms = 0.0;
        self.last_worker_update_ms = 0.0;
        let frame = if self.worker_tx.send(FxWorkerCommand::Frame {
            saber_impact_fx: self.saber_impact_fx, runner_culling: self.runner_culling,
            rate_limited: false, reply
        }).is_ok() {
            match recv.recv() {
                Ok((frame, stats, worker_ms)) => {
                    self.cached_stats = stats;
                    self.last_worker_update_ms = worker_ms;
                    frame
                }
                Err(_) => FxFrame::default(),
            }
        } else { FxFrame::default() };
        self.last_worker_wait_ms = started.elapsed().as_secs_f64() * 1000.0;
        if crate::fx::diagnostics::enabled() {
            use crate::fx::diagnostics as diag;
            diag::add(diag::FX_END_FRAMES, 1);
            diag::add(diag::WORKER_WAIT_US, diag::micros(started.elapsed()));
        }
        frame
    }

    /// Consume any completed snapshot without blocking and submit one new tick
    /// when its simulation-time cadence permits. One in-flight frame bounds
    /// memory/backlog even when the FX worker needs longer than its period.
    fn end_async_fx_tick(&mut self, storm: Option<StormScene<'_>>) -> FxFrame {
        self.last_worker_wait_ms = 0.0;
        // Preserve the last *completed* worker update time for r_perfTrace;
        // most render frames intentionally do not complete a new FX tick.
        if let Some(receiver) = self.pending_fx_tick.as_ref() {
            match receiver.try_recv() {
                Ok((frame, stats, elapsed)) => {
                    self.cached_stats = stats;
                    self.last_worker_update_ms = elapsed;
                    self.published_fx_tick_time = self.fx_tick_submitted_at;
                    self.fx_ticks_published = self.fx_ticks_published.wrapping_add(1);
                    self.previous_fx_models = std::mem::take(&mut self.cached_fx_tick.models);
                    self.previous_fx_particles.clear();
                    for &(idx, id) in &self.cached_fx_tick.particle_draw_ids {
                        if let Some(draw) = self.cached_fx_draws.get(idx) {
                            self.previous_fx_particles.insert(id, draw.clone());
                        }
                    }
                    let mut frame = frame;
                    if let Some(scene) = storm { self.resolve_storm(&mut frame.draws, scene); }
                    self.cached_fx_draws = std::sync::Arc::new(std::mem::take(&mut frame.draws));
                    self.cached_fx_tick = frame;
                    self.pending_fx_tick = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending_fx_tick = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let period = 1000.0 / f64::from(self.continuous_fx_fps.max(1));
        let now = f64::from(self.time);
        let due = self.next_fx_tick_time.unwrap_or(now);
        if now + 1.0e-6 >= due {
            if self.pending_fx_tick.is_none() {
                let (reply, recv) = mpsc::sync_channel(1);
                if self.worker_tx.send(FxWorkerCommand::Frame {
                    saber_impact_fx: self.saber_impact_fx,
                    runner_culling: self.runner_culling,
                    rate_limited: true,
                    reply,
                }).is_ok() {
                    self.pending_fx_tick = Some(recv);
                    self.fx_tick_submitted_at = self.time;
                }
            } else {
                self.fx_ticks_deferred = self.fx_ticks_deferred.wrapping_add(1);
            }
            // Skip missed *presentation* deadlines, never create a backlog of
            // FX frames. The worker's FX_AdjustTime uses authoritative game time
            // and advances scheduled effects through the elapsed interval.
            let skipped = ((now - due) / period).floor().max(0.0);
            self.next_fx_tick_time = Some(due + (skipped + 1.0) * period);
        }
        // Cache continuous visuals, but move event-like outputs out before
        // cloning: sounds, decals and GPU spawns must be consumed exactly once
        // and do not need to be allocated/cloned on this presentation frame.
        let cloned_at = std::time::Instant::now();
        let sounds = std::mem::take(&mut self.cached_fx_tick.sounds);
        let shakes = std::mem::take(&mut self.cached_fx_tick.shakes);
        let decals = std::mem::take(&mut self.cached_fx_tick.decals);
        let ghoul2_decals = std::mem::take(&mut self.cached_fx_tick.ghoul2_decals);
        let gpu_sparks = self.cached_fx_tick.gpu_sparks.take();
        // Line shader paths are interned Arc<str>: cloning a large electricity
        // geometry vector no longer allocates a String per line segment.
        let mut frame = self.cached_fx_tick.clone();
        frame.sounds = sounds;
        frame.shakes = shakes;
        frame.decals = decals;
        frame.ghoul2_decals = ghoul2_decals;
        frame.gpu_sparks = gpu_sparks;
        frame.shared_draws = Some(std::sync::Arc::clone(&self.cached_fx_draws));
        if !self.previous_fx_particles.is_empty() || !self.previous_fx_models.is_empty() {
            let tick_period = 1000.0 / self.continuous_fx_fps.max(1) as f32;
            let t = (self.time.saturating_sub(self.published_fx_tick_time) as f32 / tick_period)
                .clamp(0.0, 1.0);
            interpolate_fx_particles(&mut frame, &self.cached_fx_draws, &self.previous_fx_particles, t);
            interpolate_fx_models(&mut frame.models, &self.previous_fx_models, t);
        }
        self.last_snapshot_clone_ms = cloned_at.elapsed().as_secs_f64() * 1000.0;
        frame
    }

    /// FX_AddScheduledEffects + FX_Add, then CG_AddLocalEntities' puffs.
    pub fn end_frame(&mut self) -> FxFrame {
        self.end_frame_in_scene(None)
    }

    pub fn end_frame_in_scene(&mut self, storm: Option<StormScene<'_>>) -> FxFrame {
        let trace = fx_cpu_trace_enabled();
        self.last_end_frame_cpu_ms = [0.0; 3];
        let mut phase_start = if trace { Some(std::time::Instant::now()) } else { None };
        if !crate::fx::simulation_enabled() {
            self.last_worker_wait_ms = 0.0;
            self.last_worker_update_ms = 0.0;
            return FxFrame::default();
        }
        let async_mode = self.async_fx_enabled
            && self.continuous_fx_fps != crate::fx::FX_FPS_LEGACY_JKA;
        // In the asynchronous mode the worker advances only at cg_fxFPS,
        // publishes whole snapshots, and never holds up the render frame.
        // The legacy (0 FPS) and offline-export paths stay synchronous.
        let mut frame = if async_mode {
            self.end_async_fx_tick(storm)
        } else {
            let mut frame = self.end_sync_fx_tick();
            if let Some(scene) = storm { self.resolve_storm(&mut frame.draws, scene); }
            frame
        };
        if let Some(start) = phase_start.as_mut() {
            self.last_end_frame_cpu_ms[0] = start.elapsed().as_secs_f64() * 1000.0;
            *start = std::time::Instant::now();
        }
        let time = self.time;
        // One Mesh per trail shader rather than one Quad per live segment:
        // no per-segment String or shader lookup at high presentation rates.
        // FX tessellation batches by shader in draw order, so the triangles
        // and their order within each shader batch are unchanged.
        let live = self.saber_trail_segments.len();
        let mut trail_meshes: Vec<(&'static str, FxDraw)> = Vec::new();
        self.saber_trail_segments.retain(|segment| {
            if time >= segment.end_time {
                return false;
            }
            let index = trail_meshes.iter().position(|(shader, _)| *shader == segment.shader)
                .unwrap_or_else(|| {
                    trail_meshes.push((segment.shader, FxDraw::Mesh {
                        positions: Vec::with_capacity(live * 4),
                        uvs: Vec::with_capacity(live * 4),
                        rgba: Vec::with_capacity(live * 4),
                        indices: Vec::with_capacity(live * 12),
                        shader: segment.shader.into(),
                    }));
                    trail_meshes.len() - 1
                });
            let FxDraw::Mesh { positions, uvs, rgba, indices, .. } = &mut trail_meshes[index].1 else {
                unreachable!();
            };
            // OpenJK CTrail::Update linearly advances each vertex ST toward
            // destST (which CG_AddSaberBlade sets to start U + 1), clamping
            // U at 1.0. Preserve that texture sweep over the segment life.
            let life = (segment.end_time - segment.start_time).max(1) as f32;
            let progress = ((time - segment.start_time).max(0) as f32 / life).clamp(0.0, 1.0);
            let base = positions.len() as u32;
            positions.extend_from_slice(&segment.positions);
            uvs.extend(segment.start_uvs.map(|uv| [(uv[0] + progress).min(1.0), uv[1]]));
            rgba.extend([segment.rgba; 4]);
            // RB_AddQuadStamp (v0,v1,v3),(v3,v1,v2) plus the reverse winding
            // the Quad path emits for cull-twosided FX shaders.
            indices.extend([0, 1, 3, 3, 1, 2, 3, 1, 0, 2, 1, 3].map(|i| base + i));
            true
        });
        frame.draws.extend(trail_meshes.into_iter().map(|(_, mesh)| mesh));
        // Histories only need to bridge nearby samples; discard entities that
        // have not submitted a blade for several seconds.
        self.saber_trail_history
            .retain(|_, history| time <= history.last_time.saturating_add(2500));
        self.saber_contact_history
            .retain(|_, history| time <= history.last_time.saturating_add(2500));
        // New Decal{} primitives travel worker -> presenter once, then live in
        // an r_markcount-bounded buffer until their authored lifetime expires.
        for decal in std::mem::take(&mut frame.decals) {
            if decal.ghoul2 { frame.ghoul2_decals.push(decal.clone()); }
            self.spawn_efx_mark(decal);
        }
        self.append_efx_marks(&mut frame);
        self.append_saber_wall_marks(&mut frame);
        self.append_foot_marks(&mut frame);
        self.append_glass_shards(&mut frame);
        // Airborne presentation consumes the existing event and droplet state.
        if crate::ninja_blood::enabled() && crate::fx::simulation_enabled() {
            self.ninja_blood.emit_hits();
            self.ninja_blood.append_air(&mut frame, time);
        }
        self.append_score_plums(&mut frame);
        if matches!(self.saber_marks, SaberMarkMode::Enhanced) {
            self.append_enhanced_melt(&mut frame);
        } else {
            self.melt_scene = None;
        }
        if let Some(start) = phase_start.as_mut() {
            self.last_end_frame_cpu_ms[1] = start.elapsed().as_secs_f64() * 1000.0;
            *start = std::time::Instant::now();
        }
        self.flush_saber_multi_lights();
        frame.draws.append(&mut self.immediate_draws);
        frame.sounds.append(&mut self.immediate_sounds);
        frame.lights.append(&mut self.immediate_lights);
        frame.blades.append(&mut self.immediate_blades);
        let promote_beams = self.fx_light_promotion_level == 2;
        self.beams.retain(|beam| {
            let life = beam.spec.kill_time.max(1);
            let age = time - beam.start_time;
            if age > life {
                return false;
            }
            let t = (age.max(0) as f32 / life as f32).clamp(0.0, 1.0);
            let spec = &beam.spec;
            // No FX_USE_ALPHA: alpha fades the colour and the alpha byte stays 0
            // (these shaders are GL_ONE GL_ONE with rgbGen vertex).
            let fade = 1.0 - t;
            let byte = |v: f32| (v * fade * 255.0).clamp(0.0, 255.0) as u8;
            frame.draws.push(FxDraw::Line {
                start: spec.start,
                end: spec.end,
                width: spec.size1 + (spec.size2 - spec.size1) * t,
                rgba: [byte(spec.rgb[0]), byte(spec.rgb[1]), byte(spec.rgb[2]), 0],
                shader: spec.shader.into(),
            });
            if promote_beams {
                // Direct trap_FX_AddLine beams bypass .efx primitive spawn;
                // feed them through the SAME material classifier and merging
                // pass, rather than introducing a parallel light renderer.
                let length2 = spec.start.iter().zip(spec.end).map(|(a, b)| (*a - b) * (*a - b)).sum::<f32>();
                // FX_AddLine does not impose a 4u minimum line length.
                // Aggressive promotion projects all finite non-degenerate beams.
                if length2.is_finite() && length2 > 1.0e-8 {
                    let effect = spec.shader.bytes().fold(2166136261_u32, |h, b| h.wrapping_mul(16777619) ^ u32::from(b));
                    frame.auto_light_candidates.push(FxAutoLightCandidate {
                        effect, class: FxClass::DirectBeam, score: 3, kind: PrimType::Line,
                        origin: spec.start,
                        radius: spec.size1 + (spec.size2 - spec.size1) * t,
                        rgba: [byte(spec.rgb[0]), byte(spec.rgb[1]), byte(spec.rgb[2]), 255],
                        shader: spec.shader.into(),
                        life_ms: life,
                        spot: None,
                        segment: Some([spec.start, spec.end]),
                    });
                }
            }
            true
        });
        let view = self.view_origin;
        self.puffs.retain(|puff| {
            if time >= puff.end_time {
                return false;
            }
            // CG_AddPuff.
            let c = (puff.end_time - time) as f32 / (puff.end_time - puff.start_time) as f32;
            let seconds = (time - puff.start_time) as f32 * 0.001;
            let origin = std::array::from_fn(|i| puff.base[i] + puff.delta[i] * seconds);
            let offset: [f32; 3] = std::array::from_fn(|i| origin[i] - view[i]);
            if (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt() < puff.radius {
                return false; // the view is inside the sprite
            }
            let rgb = puff.color.map(|value| (value * c).clamp(0.0, 255.0) as u8);
            frame.draws.push(FxDraw::Sprite { shader_time: 0.0,
                origin,
                radius: puff.radius * (1.0 - c) + 8.0,
                rotation: puff.rotation,
                rgba: [rgb[0], rgb[1], rgb[2], 0],
                shader: puff.shader.into(),
            });
            true
        });
        if let Some(start) = phase_start {
            self.last_end_frame_cpu_ms[2] = start.elapsed().as_secs_f64() * 1000.0;
        }
        frame
    }

    /// How footprints are drawn (`r_footprints`): off, or 2D prints, which the
    /// 3D mode also leaves everywhere its snow field cannot.
    pub fn set_footprint_mode(&mut self, mode: FootprintMode) {
        if self.footprints != mode {
            self.footprints = mode;
            if mode == FootprintMode::Off {
                self.foot_marks.clear();
            } else if mode == FootprintMode::NinjaComposite {
                self.foot_marks.retain(|mark| !mark.snow);
            }
        }
    }

    /// The effect and print halves of `_PlayerFootStep` for one footfall; the
    /// sound is the caller's. `snowflow_owner` marks a player whose snow the
    /// Snowflow field deforms in 3D mode, where a flat print would hover over
    /// the dent.
    pub fn footstep(&mut self, impact: &FootstepImpact, stages: FootstepStages, snowflow_owner: bool) {
        // Reuse the exact foot bolt, projection and mirrored foot UVs. Blood
        // transfer is an FX feature, independent of terrain r_footprints.
        let blood = if !self.repeated_time && crate::fx::simulation_enabled() {
            let velocity = self.ninja_blood_velocities.get(&impact.entity).copied().unwrap_or([0.0; 3]);
            self.ninja_blood.footfall(impact.entity, impact.foot.right_foot(), impact.position, impact.normal, velocity, self.time)
        } else { None };
        let step = footsteps::material_step(impact.material);
        if stages.effects {
            if let Some(effect) = step.effect {
                // FX_PlayEffectID(effect, trace.endpos, trace.plane.normal)
                self.play(effect, impact.position, normalize_or_up(impact.normal));
            }
        }
        if let Some(strength) = blood {
            // A stained sole leaves a sequence of progressively fainter prints
            // even on concrete; drawing a normal footprint beneath it is wrong.
            self.push_footprint(impact, Some(strength));
            return;
        }
        if !stages.marks || !step.mark || self.footprints == FootprintMode::Off || self.repeated_time {
            return;
        }
        let snow = impact.material & 0x1f == footsteps::MATERIAL_SNOW;
        if snow && (self.footprints == FootprintMode::NinjaComposite || (snowflow_owner && self.footprints == FootprintMode::ThreeD)) {
            return;
        }
        self.push_footprint(impact, None);
    }

    /// CG_ImpactMark(footMarkShader, pos, normal, yaw, 1, 1, 1, 1, qfalse, 6, qfalse):
    /// a 12 unit square around the step, its `footstep_*` image turned to the
    /// legs' yaw and projected onto the drawn world surfaces below it.
    fn push_footprint(&mut self, impact: &FootstepImpact, blood_strength: Option<f32>) -> bool {
        let axis0 = normalize3(impact.normal);
        if impact.normal.iter().all(|&c| c == 0.0) {
            return false;
        }
        // PerpendicularVector, then RotatePointAroundVector(axis[2], axis[0], axis[1], orientation).
        let axis2 = rotate_about3(perpendicular3(axis0), axis0, impact.yaw);
        let axis1 = cross3(axis0, axis2);
        let radius = footsteps::FOOTPRINT_RADIUS;
        let corner = |a: f32, b: f32| add3(impact.position, add3(scale3(axis1, a * radius), scale3(axis2, b * radius)));
        let quad = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        // The `_l` shaders are the `_r` image mirrored across u (`tcMod transform -1 0 0 1 1 0`).
        let mirror = !impact.foot.right_foot();
        let texcoord_scale = 0.5 / radius;
        let uv_of = |point: [f32; 3]| {
            let delta = sub3(point, impact.position);
            let u = 0.5 + dot3(delta, axis1) * texcoord_scale;
            [if mirror { 1.0 - u } else { u }, 0.5 + dot3(delta, axis2) * texcoord_scale]
        };
        let lift = scale3(axis0, SABER_MARK_LIFT);
        let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(surfaces) = &self.mark_surfaces {
            let mut projected = jka_assets::bsp::MarkBuffer::default();
            surfaces.project(&quad, scale3(axis0, -20.0), &mut projected);
            for (fragment, _) in projected.iter() {
                let base = positions.len() as u32;
                for point in fragment {
                    uvs.push(uv_of(*point));
                    positions.push(add3(*point, lift));
                }
                for i in 1..fragment.len() as u32 - 1 {
                    indices.extend_from_slice(&[base, base + i, base + i + 1]);
                }
            }
            if positions.is_empty() {
                return false;
            }
        } else {
            for point in quad {
                uvs.push(uv_of(point));
                positions.push(add3(point, lift));
            }
            indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        }
        self.foot_marks.push(FootMark {
            end_time: self.time + if blood_strength.is_some() { 5_000 } else { SABER_MARK_LIFETIME_MS },
            blood_strength,
            positions,
            uvs,
            indices,
            heavy: impact.foot.heavy(),
            snow: impact.material & 0x1f == footsteps::MATERIAL_SNOW,
        });
        if self.foot_marks.len() > FOOT_MARK_MAX {
            let excess = self.foot_marks.len() - FOOT_MARK_MAX;
            self.foot_marks.drain(..excess);
        }
        true
    }

    /// Batch light and heavy prints separately, with their own batches for blood.
    fn append_foot_marks(&mut self, frame: &mut FxFrame) {
        #[derive(Default)]
        struct Batch {
            positions: Vec<[f32; 3]>,
            uvs: Vec<[f32; 2]>,
            rgba: Vec<[u8; 4]>,
            indices: Vec<u32>,
        }
        let time = self.time;
        let mut light = Batch::default();
        let mut heavy = Batch::default();
        let mut blood_light = Batch::default();
        let mut blood_heavy = Batch::default();
        self.foot_marks.retain(|mark| {
            if time >= mark.end_time {
                return false;
            }
            let remaining = mark.end_time - time;
            let fade = if remaining < SABER_MARK_FADE_MS {
                remaining as f32 / SABER_MARK_FADE_MS as f32
            } else {
                1.0
            };
            let (batch, rgba) = if let Some(strength) = mark.blood_strength {
                // Distinct concepts: pigment fades over successive FOOTFALLS,
                // while an individual print holds its color until the final
                // second of its 5 s life. The old code applied both an age
                // ramp and the last-second fade, washing out fresh tracks.
                let pigment = |c: f32| (c * strength * fade.clamp(0.0, 1.0)).round() as u8;
                (if mark.heavy { &mut blood_heavy } else { &mut blood_light },
                    // Keep the user's stock footstep texture/UV, but remove
                    // the grey/pink channels from the blood tint entirely.
                    // The alpha comes from the authored footprint material.
                    [pigment(185.0), 0, 0, 255])
            } else {
                // TaystJK CG_AddMarks writes normalized RGB straight into byte
                // modulate. White becomes 1, truncating to 0 in the last second.
                let channel = fade as u8;
                (if mark.heavy { &mut heavy } else { &mut light }, [channel, channel, channel, 255])
            };
            let base = batch.positions.len() as u32;
            batch.positions.extend_from_slice(&mark.positions);
            batch.uvs.extend_from_slice(&mark.uvs);
            batch.rgba.resize(batch.positions.len(), rgba);
            batch.indices.extend(mark.indices.iter().map(|index| base + index));
            true
        });
        for (batch, shader) in [
            (light, "footstep_r"), (heavy, "footstep_heavy_r"),
            (blood_light, "$blood_footstep_r"), (blood_heavy, "$blood_footstep_heavy_r"),
        ] {
            if !batch.indices.is_empty() {
                frame.draws.push(FxDraw::Mesh {
                    positions: batch.positions,
                    uvs: batch.uvs,
                    rgba: batch.rgba,
                    indices: batch.indices,
                    shader: shader.into(),
                });
            }
        }
    }

    /// CG_Item's `FX_PlayEffectID(cgs.effects.itemCone, origin, up)` under a
    /// placed weapon or powerup. The stock client replays the 50 ms effect every
    /// frame; outside legacy mode it is sampled at the continuous-FX rate, which
    /// keeps its additive brightness independent of the frame rate.
    pub fn item_cone(&mut self, entity_number: u16, origin: [f32; 3]) {
        if self.repeated_time {
            return;
        }
        if self.continuous_fx_fps != crate::fx::FX_FPS_LEGACY_JKA {
            let period = (1000 / self.continuous_fx_fps.max(1)).max(1) as i32;
            let runtime = self.entity_fx.entry(entity_number).or_default();
            if runtime.next_time > self.time {
                return;
            }
            runtime.next_time = self.time.saturating_add(period);
        }
        self.play("mp/itemcone", origin, [0.0, 0.0, 1.0]);
    }

    /// TaystJK TurretClientRun: server fireflag transitions play the muzzle
    /// effect at Ghoul2's *flash02 bolt, along its NEGATIVE_X direction.
    pub fn turret_muzzle(&mut self, origin: [f32; 3], direction: [f32; 3]) {
        self.play("turret/muzzle_flash", origin, direction);
    }

    /// OpenJK CG_FX: consume the fx_runner state carried by an ET_FX snapshot.
    pub fn entity_fx(&mut self, entity: &PresentedEntity, game: &ClientGameState) {
        let state = &entity.state;
        let fx_state = state.field_i32("modelindex2").unwrap_or(FX_STATE_OFF);
        if fx_state == FX_STATE_OFF { return; }
        // Keep this orientation identical to the FX worker PlayDirClass,
        // which constructs [forward, right, up] via make_normal_vectors.
        let mut dir = crate::fx::system::angles_to_axis(
            super::entity_vec3(state, "angles").unwrap_or([0.0; 3]))[0];
        if dir == [0.0; 3] { dir[1] = 1.0; }
        let (right, up) = crate::fx::system::make_normal_vectors(dir);
        if state.field_i32("pos.trType").unwrap_or(TR_STATIONARY) == TR_STATIONARY {
            let effect_index = state.field_i32("modelindex").unwrap_or(0);
            if let Some(name) = game.effect_qpath(effect_index) {
                crate::ninja_fire_debug::observe_runner(
                    entity.number, &name, entity.origin, [dir, right, up], self.time,
                    fx_state >= FX_STATE_ONE_SHOT_LIMIT);
            }
        }
        crate::ninja_fire_reactions::runner_seen(entity.number, self.time);
        // During a paused demo, never replay the authored EFX births.
        if self.repeated_time { return; }
        {
            let runtime = self.entity_fx.entry(entity.number).or_default();
            if runtime.next_time > self.time { return; }
            if fx_state < FX_STATE_ONE_SHOT_LIMIT {
                if runtime.one_shot_sequence == fx_state { return; }
                runtime.one_shot_sequence = fx_state;
            }
        }
        let delay = state.field_f32("speed").unwrap_or(0.0).max(0.0) as i32;
        let random = state.field_i32("time").unwrap_or(0).max(0);
        let jitter = (self.runner_rng.flrand(0.0, 1.0) * random as f32) as i32;
        // Authored zero-delay continuous runners must not replay at the
        // *presentation* FPS in fixed-rate mode (including hundreds of times
        // between FX worker ticks). Legacy mode keeps its original semantics
        // for advancing game timestamps; paused snapshots are guarded above.
        let cadence = fx_runner_cadence_ms(delay, self.continuous_fx_fps);
        self.entity_fx.entry(entity.number).or_default().next_time = self.time.saturating_add(cadence).saturating_add(jitter);
        let effect_index = state.field_i32("modelindex").unwrap_or(0);
        let Some(name) = game.effect_qpath(effect_index) else { return; };
        if state.field_i32("pos.trType").unwrap_or(TR_STATIONARY) == TR_STATIONARY {
            crate::ninja_fire_reactions::runner_played(entity.number, &name, entity.origin, [dir, right, up], self.time);
            let _ = self.worker_tx.send(FxWorkerCommand::PlayDirClass {
                name, origin: entity.origin, dir, class: FxClass::MapRunner(entity.number), owners: 0,
            });
        } else {
            let _ = self.play(&name, entity.origin, dir);
        }
    }

    /// OpenJK CG_DoSaber / CG_DoSaberLight dynamic-light submission. Sabers
    /// with fewer than three blades emit one light per visible blade; staffs
    /// and other 3+ blade sabers accumulate into one light for the whole saber.
    fn saber_dynamic_light(
        &mut self,
        key: SaberTrailKey,
        origin: [f32; 3],
        direction: [f32; 3],
        visible_length: f32,
        authored_length: f32,
        color: i32,
        num_blades: u8,
        no_dlight: bool,
    ) {
        // CG_DoSaber disables the per-blade light for black sabers. TaystJK's
        // separate 3+ blade CG_DoSaberLight path still includes black as white
        // when it builds the combined multiblade light, so keep that distinction.
        if no_dlight || (num_blades < 3 && color == SABER_BLACK) {
            return;
        }

        let direction = normalize3(direction);
        if num_blades < 3 {
            if visible_length < 0.5 {
                return;
            }
            // CG_DoSaber initializes rgb to white before CG_RGBForSaberColor.
            let rgb = saber_light_rgb(color).unwrap_or([1.0; 3]);
            // OpenJK CG_DoSaber: midpoint of the actually rendered/clipped
            // blade, radius = length * 1.4 + Q_flrand(0, 1) * 3.
            let midpoint = madd3(origin, direction, visible_length * 0.5);
            let radius = visible_length * 1.4 + self.runner_rng.flrand(0.0, 1.0) * 3.0;
            self.immediate_lights.push(FxLight {
                kind: FxLightKind::Saber,
                origin: midpoint, radius, source_radius: 0.0, rgb, spot: None,
                segment: Some([origin, madd3(origin, direction, visible_length)]),
                blade_segments: None,
            });
            return;
        }

        // OpenJK CG_DoSaberLight reads saberInfo_t blade lengths/bolts rather
        // than CG_AddSaberBlade's wall-clipped local saberLen. Mirror that for
        // 3+ blade sabers and combine them once at end_frame.
        let length = authored_length.max(0.0);
        if length < 0.5 {
            return;
        }
        // CG_DoSaberLight's rgbs array is zero-initialized before the helper,
        // so an unknown color remains black there (unlike CG_DoSaber above).
        let rgb = saber_light_rgb(color).unwrap_or([0.0; 3]);
        let tip = madd3(origin, direction, length);
        let light_key = SaberLightKey { entity_num: key.entity_num, saber_num: key.saber_num };
        let aggregate = self.saber_multi_lights.entry(light_key).or_default();
        if aggregate.count >= MAX_SABER_BLADES {
            return;
        }
        if aggregate.count == 0 {
            aggregate.first_midpoint = madd3(origin, direction, length * 0.5);
            aggregate.first_rgb = rgb;
        }
        aggregate.tips[aggregate.count] = tip;
        if self.rt_lighting {
            aggregate.segments[aggregate.count] = FxLightSegment {
                endpoints: [origin, madd3(origin, direction, visible_length.max(0.0))],
                rgb,
                weight: length,
            };
        }
        aggregate.count += 1;
        aggregate.total_length += length;
        for channel in 0..3 {
            aggregate.weighted_rgb[channel] += rgb[channel] * length;
        }
        aggregate.diameter = aggregate.diameter.max(length * 2.0);
    }

    fn flush_saber_multi_lights(&mut self) {
        // Drain rather than replace the map so staff-heavy scenes retain the
        // small allocation across frames instead of churning the heap.
        let lights = &mut self.immediate_lights;
        let rng = &mut self.runner_rng;
        for (_, aggregate) in self.saber_multi_lights.drain() {
            if aggregate.count == 0 || aggregate.total_length <= 0.0 {
                continue;
            }

            let (origin, rgb) = if aggregate.count == 1 {
                (aggregate.first_midpoint, aggregate.first_rgb)
            } else {
                let mut midpoint = [0.0; 3];
                for tip in &aggregate.tips[..aggregate.count] {
                    midpoint = add3(midpoint, *tip);
                }
                let inv_count = 1.0 / aggregate.count as f32;
                midpoint = midpoint.map(|component| component * inv_count);
                let inv_length = 1.0 / aggregate.total_length;
                let rgb = aggregate.weighted_rgb.map(|component| component * inv_length);
                (midpoint, rgb)
            };

            // OpenJK starts with the longest blade diameter, then expands to
            // the farthest pair of blade tips.
            let mut diameter = aggregate.diameter;
            for i in 0..aggregate.count {
                for j in 0..aggregate.count {
                    diameter = diameter.max(length3(sub3(aggregate.tips[i], aggregate.tips[j])));
                }
            }
            let radius = diameter + rng.flrand(0.0, 1.0) * 8.0;
            let blade_segments = self.rt_lighting.then(|| {
                aggregate.segments[..aggregate.count].iter().copied().map(|mut blade| {
                    blade.weight /= aggregate.total_length;
                    // Clipped/hidden blades emit no RT light; do not redistribute
                    // their energy to the remaining blades.
                    if length3(sub3(blade.endpoints[1], blade.endpoints[0])) < 0.5 {
                        blade.weight = 0.0;
                    }
                    blade
                }).collect::<Vec<_>>().into()
            });
            lights.push(FxLight { kind: FxLightKind::Saber, origin, radius, source_radius: 0.0, rgb, spot: None, segment: None, blade_segments });
        }
    }

    /// TaystJK CG_AddPlayerWeapon charge sprite: exact authored shader, one-second
    /// ramp, 0..0.5 radius jitter, 0..360 rotation, and constant 0.7 alpha.
    /// Called only when the weapon is charging, with its actual muzzle tag/bolt.
    /// An immediate FX draw avoids a worker round trip on every render frame.
    pub fn weapon_charge_sprite(
        &mut self, origin: [f32; 3], weapon: i32, state: i32, start_ms: i32,
    ) {
        let Some(charge) = weapon_charge(weapon, state, start_ms, self.time) else {
            return;
        };
        let size = 3.0 * (charge.progress + self.runner_rng.flrand(0.0, 1.0) * 0.5)
            * charge.scale;
        let rotation = self.runner_rng.flrand(0.0, 1.0) * 360.0;
        self.immediate_draws.push(FxDraw::Sprite {
            shader_time: 0.0,
            origin,
            radius: size,
            rotation,
            rgba: [255, 255, 255, 179],
            shader: charge.shader.into(),
        });
    }

    pub fn set_hidden_saber_entity(&mut self, entity: Option<u16>) {
        if self.hidden_saber_entity != entity {
            self.hidden_saber_entity = entity;
            if let Some(entity) = entity {
                self.saber_trail_history.retain(|key, _| key.entity_num != entity);
            }
        }
    }

    /// Force-power visuals requested by CG_Player.
    pub fn player_fx(&mut self, request: &PlayerFxRequest) {
        if let PlayerFxRequest::SaberBlade { entity_num, .. } = request {
            if self.hidden_saber_entity == Some(*entity_num) {
                return;
            }
        }
        match request {
            PlayerFxRequest::RagdollBlood { calves } => {
                if crate::ninja_blood::enabled()
                    && self.ninja_blood.ragdoll_emit_ms.is_none_or(|next| self.time >= next)
                {
                    self.ninja_blood.ragdoll_emit_ms = Some(self.time.saturating_add(crate::ninja_blood::RAGDOLL_INTERVAL_MS));
                    for [x, y, z] in calves.iter().copied().flatten() {
                        self.ninja_blood.bleed([x, y, z + 4.0], [0.0; 3], [0.0; 3], crate::ninja_blood::BleedStyle::Leak);
                    }
                }
            }
            PlayerFxRequest::PowerupLight { origin, rgb } => {
                // jaPRO CG_PlayerPowerups: 200 + (rand() & 31).
                let radius = 200.0 + self.runner_rng.irand(0, 31) as f32;
                self.immediate_lights.push(FxLight {
                    kind: FxLightKind::PlayerPowerup,
                    origin: *origin,
                    radius,
                    source_radius: 0.0,
                    rgb: *rgb,
                    spot: None,
                    segment: None,
                    blade_segments: None,
                });
            }
            PlayerFxRequest::Effect { name, origin, axis } => {
                let _ = self.worker_tx.send(FxWorkerCommand::PlayAxis { name: (*name).to_owned(), origin: *origin, axis: *axis, owners: self.combat_scope });
            }
            PlayerFxRequest::WaterBreath { entity_num, start, origin, axis } => {
                let _ = self.worker_tx.send(FxWorkerCommand::WaterBreath {
                    player: *entity_num, start: *start, origin: *origin, axis: *axis, owners: self.combat_scope,
                });
            }
            PlayerFxRequest::ForceEffect { entity_num, name, origin, axis } => {
                if force_fx_sample_due(&mut self.force_fx_cadence, *entity_num,
                    name, self.time, self.continuous_fx_fps) {
                    let _ = self.worker_tx.send(FxWorkerCommand::PlayAxis {
                        name: (*name).to_owned(), origin: *origin, axis: *axis,
                        owners: if usize::from(*entity_num) < 32 { 1u32 << *entity_num } else { 0 },
                    });
                }
            }
            PlayerFxRequest::EffectDir { name, origin, dir } => {
                let _ = self.worker_tx.send(FxWorkerCommand::PlayDir { name: name.clone(), origin: *origin, dir: *dir, owners: self.combat_scope });
            }
            PlayerFxRequest::AuthoredBladeEffect { name, origin, axis } => {
                let _ = self.worker_tx.send(FxWorkerCommand::PlayAxis {
                    name: name.clone(), origin: *origin, axis: *axis, owners: self.combat_scope,
                });
            }
            PlayerFxRequest::SaberBlade {
                origin,
                direction,
                length,
                length_max,
                radius,
                color,
                entity_alpha,
                entity_num,
                saber_num,
                blade_num,
                saber_move,
                torso_anim,
                saber_in_flight,
                trail_style,
                num_blades,
                no_dlight,
                no_blade,
                no_wall_marks,
            } => {
                let key = SaberTrailKey {
                    entity_num: *entity_num,
                    saber_num: *saber_num,
                    blade_num: *blade_num,
                };
                let clipped_length = self.saber_world_contact(
                    key,
                    *origin,
                    *direction,
                    *length,
                    *no_wall_marks,
                );
                if crate::renderer::collision_world_only() {
                    // Shitter: one opaque untextured blade. The dedicated FX
                    // tessellation draws a square hilt end and a four-vertex
                    // rounded tip in one depth-writing batch, with no glow,
                    // additive blending, texture sampling or trail.
                    self.saber_trail_history.remove(&key);
                    if !*no_blade && clipped_length >= 0.5 && *radius > 0.0 {
                        let color = saber_trail_rgb(*color);
                        self.immediate_draws.push(FxDraw::Line {
                            start: *origin,
                            end: madd3(*origin, normalize3(*direction), clipped_length),
                            width: (*radius * 0.32).max(0.35),
                            rgba: [color[0], color[1], color[2], 255],
                            shader: "$shitter_blade".into(),
                        });
                    }
                } else {
                    self.saber_dynamic_light(
                        key,
                        *origin,
                        *direction,
                        clipped_length,
                        *length,
                        *color,
                        *num_blades,
                        *no_dlight || (*no_blade && *num_blades >= 3),
                    );
                    self.saber_trail(
                        key,
                        *origin,
                        *direction,
                        clipped_length,
                        *color,
                        *entity_alpha,
                        *saber_move,
                        *torso_anim,
                        *saber_in_flight,
                        *trail_style,
                    );
                    if !*no_blade {
                        self.saber_blade(
                            *origin,
                            *direction,
                            clipped_length,
                            *length_max,
                            *radius,
                            *color,
                            *entity_alpha,
                            // Sets the plasma of blades apart.
                            (*entity_num as f32 * 1.7 + *saber_num as f32 * 5.3 + *blade_num as f32 * 2.9) % 40.0,
                        );
                    }
                }
            }
            PlayerFxRequest::WeaponCharge { origin, weapon, state, start_ms } => {
                self.weapon_charge_sprite(*origin, *weapon, *state, *start_ms);
            }
            PlayerFxRequest::PushPuffs { origin } => {
                // CG_ForcePushBlur (LE_PUFF path).
                self.puff(*origin, 55.0, 0.0, [24.0, 32.0, 40.0], "gfx/effects/forcePush");
                self.puff(*origin, -55.0, 180.0, [24.0, 32.0, 40.0], "gfx/effects/forcePush");
            }
            PlayerFxRequest::HeadSprite { origin, shader } => {
                // CG_PlayerFloatSprite: RT_SPRITE, radius 10, opaque white.
                self.immediate_draws.push(FxDraw::Sprite { shader_time: 0.0,
                    origin: *origin,
                    radius: 10.0,
                    rotation: 0.0,
                    rgba: [255; 4],
                    shader: (*shader).into(),
                });
            }
            PlayerFxRequest::GripPuffs { origin } => {
                // CG_ForceGripEffect.
                let wv = (self.time as f32 * 0.004).sin() * 0.08 + 0.1;
                self.puff(*origin, 55.0, 0.0, [(200.0 + wv * 255.0).min(255.0), 0.0, 0.0], "gfx/effects/forcePush");
                self.puff(*origin, -55.0, 180.0, [255.0; 3], "gfx/effects/sabers/red_glow");
            }
        }
    }

    fn finish_melt_stroke(&mut self, key: SaberTrailKey) {
        self.melt.end_stroke(melt_stroke_id(key));
    }

    /// Sound timing is independent of the render/EFX sampling cadence; the
    /// cooldown owner follows the active game's cgame (see the key helper).
    fn play_saber_wall_contact_if_due(&mut self, key: SaberTrailKey, origin: [f32; 3]) {
        let jk2 = jka_assets::pk3::active_jk2().is_some();
        let debounce_key = saber_wall_sound_debounce_key(key, jk2);
        if !saber_wall_sound_due(&mut self.saber_wall_sound_debounce, debounce_key, self.time) {
            return;
        }
        let variant = self.runner_rng.irand(1, 3);
        self.immediate_sounds.push(saber_wall_contact_sound(origin, variant));
    }

    fn saber_world_contact(
        &mut self,
        key: SaberTrailKey,
        origin: [f32; 3],
        direction: [f32; 3],
        length: f32,
        no_wall_marks: bool,
    ) -> f32 {
        if matches!(self.saber_marks, SaberMarkMode::Off) || length < 0.5 {
            self.saber_contact_history.remove(&key);
            self.finish_melt_stroke(key);
            return length;
        }
        let direction = normalize3(direction);
        let end = madd3(origin, direction, length + 1.0);
        let Some(world) = self.collision_world.as_mut() else {
            self.finish_melt_stroke(key);
            return length;
        };
        let hit = world.trace(TraceQuery {
            start: origin,
            mins: [0.0; 3],
            maxs: [0.0; 3],
            end,
            pass_entity: i32::from(key.entity_num),
            mask: SABER_CONTACT_MASK,
        });
        if hit.fraction >= 1.0 {
            if let Some(history) = self.saber_contact_history.get_mut(&key) {
                history.have_old_pos = false;
                history.last_time = self.time;
                history.next_fx_sample_time = f64::NEG_INFINITY;
            }
            self.finish_melt_stroke(key);
            return length;
        }

        let clipped_length = (length * hit.fraction).max(0.1);
        let hit_normal = normalize3(hit.normal);
        let can_impact = hit.surface_flags & SURF_NOIMPACT == 0;
        let can_mark = can_impact
            && hit.surface_flags & SURF_NOMARKS == 0
            && hit.entity == ENTITY_WORLD
            && !no_wall_marks;
        let previous = self.saber_contact_history.get(&key).copied().unwrap_or_default();
        let mut next = previous;
        next.last_time = self.time;

        // Extended scope: preserve OpenJK's geometry/contact semantics, but
        // sample the presentation-frame-driven legacy saber sparks/marks at the
        // same fixed cadence as continuous EFX. Interpolate between consecutive
        // render-frame contacts so 90/120/250 Hz remains spatially continuous
        // even when the renderer itself is presenting more slowly. Authored EFX
        // timing is not rewritten.
        let fixed_legacy_contact = self.fx_fps_scope == crate::fx::FX_FPS_SCOPE_FRAME_DRIVEN
            && self.continuous_fx_fps != crate::fx::FX_FPS_LEGACY_JKA
            && matches!(self.saber_marks, SaberMarkMode::Legacy);
        if fixed_legacy_contact {
            let now = f64::from(self.time);
            let period = 1000.0 / f64::from(self.continuous_fx_fps.max(1));
            let continuous = previous.last_time > i32::MIN / 4
                && self.time >= previous.last_time
                && self.time.saturating_sub(previous.last_time) <= CONTINUOUS_FX_BACKFILL_MAX_MS;

            if !continuous || !previous.next_fx_sample_time.is_finite() {
                // First contact arms the sample history immediately, just like
                // OpenJK arms trail.haveOldPos on its first touching frame.
                if !no_wall_marks && can_impact {
                    self.play("sparks/spark_nosnd", hit.end, hit_normal);
                    next.last_spark_time = self.time;
                }
                next.have_old_pos = can_mark;
                next.old_pos = hit.end;
                next.next_fx_sample_time = now + period;
            } else {
                let frame_dt = f64::from((self.time - previous.last_time).max(1));
                let mut sample_time = previous.next_fx_sample_time;
                let mut emitted = 0usize;
                while sample_time <= now + f64::EPSILON && emitted < 64 {
                    let t = ((sample_time - f64::from(previous.last_time)) / frame_dt)
                        .clamp(0.0, 1.0) as f32;
                    let sample_pos = [
                        previous.last_contact_pos[0] + (hit.end[0] - previous.last_contact_pos[0]) * t,
                        previous.last_contact_pos[1] + (hit.end[1] - previous.last_contact_pos[1]) * t,
                        previous.last_contact_pos[2] + (hit.end[2] - previous.last_contact_pos[2]) * t,
                    ];
                    let sample_normal = normalize3([
                        previous.last_contact_normal[0] + (hit_normal[0] - previous.last_contact_normal[0]) * t,
                        previous.last_contact_normal[1] + (hit_normal[1] - previous.last_contact_normal[1]) * t,
                        previous.last_contact_normal[2] + (hit_normal[2] - previous.last_contact_normal[2]) * t,
                    ]);
                    if !no_wall_marks && can_impact {
                        self.play("sparks/spark_nosnd", sample_pos, sample_normal);
                        next.last_spark_time = self.time;
                    }
                    if can_mark && next.have_old_pos
                        && length3(sub3(sample_pos, next.old_pos)) > 1.0e-4
                    {
                        self.push_legacy_saber_wall_mark(next.old_pos, sample_pos, sample_normal);
                    }
                    if can_mark {
                        next.old_pos = sample_pos;
                        next.have_old_pos = true;
                    } else {
                        next.have_old_pos = false;
                    }
                    sample_time += period;
                    emitted += 1;
                }
                // A hitch should not cause an unbounded burst. If the safety
                // cap was reached, resume from the first future sample.
                if sample_time <= now {
                    let skipped = ((now - sample_time) / period).floor() + 1.0;
                    sample_time += skipped * period;
                }
                next.next_fx_sample_time = sample_time;

                // Audio is not an EFX density artifact. Keep OpenJK's 100 ms
                // wall-hit debounce independent of the visual sampling rate.
                if can_mark && previous.have_old_pos {
                    self.play_saber_wall_contact_if_due(key, hit.end);
                }
            }
            next.last_contact_pos = hit.end;
            next.last_contact_normal = hit_normal;
            if !can_mark {
                next.have_old_pos = false;
            }
            self.saber_contact_history.insert(key, next);
            return clipped_length;
        }

        // OpenJK performs saber/world contact once per presentation frame. The
        // cg_fxFPS knob is for scheduled/continuous .efx emitters, not marks.
        // Legacy keeps the stock burst every frame. Enhanced lets the melt carry
        // the scene (glow, bubbling, dripping) and only fires an occasional spark.
        if !no_wall_marks && can_impact {
            let enhanced = matches!(self.saber_marks, SaberMarkMode::Enhanced);
            if !enhanced || self.time.saturating_sub(previous.last_spark_time) >= ENHANCED_SPARK_INTERVAL_MS {
                self.play("sparks/spark_nosnd", hit.end, hit_normal);
                next.last_spark_time = self.time;
            }
        }

        match self.saber_marks {
            SaberMarkMode::Legacy => {
                self.finish_melt_stroke(key);
                if can_mark && previous.have_old_pos {
                    if length3(sub3(hit.end, previous.old_pos)) > 1.0e-4 {
                        self.push_legacy_saber_wall_mark(previous.old_pos, hit.end, hit_normal);
                    }
                    // Per player in JK2 (MVSDK), per blade in JKA (TaystJK).
                    self.play_saber_wall_contact_if_due(key, hit.end);
                }
            }
            SaberMarkMode::Enhanced => {
                // The melt only builds on surfaces the stock mark projector would
                // also mark (not nomarks/noimpact/fog, not compiled-in model soup).
                let markable = self
                    .mark_surfaces
                    .as_ref()
                    .is_some_and(|surfaces| surfaces.has_markable_surface(hit.end, hit_normal));
                if can_mark && markable {
                    // Sample only at the contact point (not on the main
                    // render path). Colors are cached in touched melt chunks.
                    let wall_color = self.mark_surfaces.as_ref()
                        .and_then(|surfaces| surfaces.sample_base_color(hit.end, hit_normal));
                    let heat = self.melt.contact(
                        melt_stroke_id(key),
                        hit.end,
                        hit_normal,
                        self.time,
                        self.mark_surfaces.as_deref(),
                        wall_color,
                    );
                    if previous.have_old_pos {
                        self.play_saber_wall_contact_if_due(key, hit.end);
                    }
                    let flicker = 0.94 + (self.time as f32 * 0.029).sin() * 0.06;
                    let heat01 = (heat / 1.25).clamp(0.0, 1.0);
                    self.immediate_lights.push(FxLight {
                        kind: FxLightKind::SaberMark,
                        origin: madd3(hit.end, hit_normal, 1.1),
                        spot: None,
                        segment: None,
                        blade_segments: None,
                        radius: 48.0 + 72.0 * heat01,
                        source_radius: 0.0,
                        rgb: [1.0 * flicker, (0.24 + 0.24 * heat01) * flicker, (0.025 + 0.055 * heat01) * flicker],
                    });
                } else {
                    self.finish_melt_stroke(key);
                }
            }
            SaberMarkMode::Off => {}
        }

        next.have_old_pos = can_mark;
        next.old_pos = hit.end;
        next.last_contact_pos = hit.end;
        next.last_contact_normal = hit_normal;
        self.saber_contact_history.insert(key, next);
        clipped_length
    }

    /// OpenJK CG_CreateSaberMarks. The slash quad is projected onto the drawn world
    /// surfaces by R_MarkFragments: nothing is produced on nomarks/noimpact/fog
    /// shaders, on compiled-in model triangle soup, or where no world surface is
    /// drawn (a hidden clip brush, an entity model's hull).
    fn push_legacy_saber_wall_mark(&mut self, start: [f32; 3], end: [f32; 3], normal: [f32; 3]) -> bool {
        let Some(frame) = saber_mark_frame(start, end, normal, 0.65) else {
            return false;
        };
        let lift = scale3(normal, SABER_MARK_LIFT);
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        if let Some(surfaces) = &self.mark_surfaces {
            let mut projected = jka_assets::bsp::MarkBuffer::default();
            surfaces.project(&frame.quad, scale3(normal, -1.0), &mut projected);
            for (fragment, _) in projected.iter() {
                let base = positions.len() as u32;
                for point in fragment {
                    uvs.push(saber_mark_uv(&frame, *point));
                    positions.push(add3(*point, lift));
                }
                for i in 1..fragment.len() as u32 - 1 {
                    indices.extend_from_slice(&[base, base + i, base + i + 1]);
                }
            }
            if positions.is_empty() {
                return false;
            }
        } else {
            for point in frame.quad {
                uvs.push(saber_mark_uv(&frame, point));
                positions.push(add3(point, lift));
            }
            indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        }
        self.saber_wall_marks.push(SaberWallMark {
            start_time: self.time,
            end_time: self.time + SABER_MARK_LIFETIME_MS,
            positions,
            uvs,
            indices,
            normal,
        });
        if self.saber_wall_marks.len() > SABER_MARK_MAX {
            let excess = self.saber_wall_marks.len() - SABER_MARK_MAX;
            self.saber_wall_marks.drain(..excess);
        }
        true
    }

    /// CG_ImpactMark / R_MarkFragments for an authored EFX Decal{}.
    fn spawn_efx_mark(&mut self, decal: FxDecalSpawn) {
        if self.mark_count == 0 || decal.radius <= 0.0 || decal.shader.is_empty() {
            return;
        }
        let Some(surfaces) = &self.mark_surfaces else { return; };
        let normal = normalize3(decal.normal);
        let tang0 = perpendicular3(normal);
        let tang1 = rotate_about3(tang0, normal, decal.rotation);
        let tang0 = cross3(normal, tang1);
        let radius = decal.radius;
        let corner = |x: f32, y: f32| {
            add3(decal.origin, add3(scale3(tang0, x * radius), scale3(tang1, y * radius)))
        };
        let quad = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        let mut projected = jka_assets::bsp::MarkBuffer::default();
        surfaces.project(&quad, scale3(normal, -20.0), &mut projected);
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        for (fragment, face_normal) in projected.iter() {
            if fragment.len() < 3 { continue; }
            let base = positions.len() as u32;
            for point in fragment {
                let delta = sub3(*point, decal.origin);
                uvs.push([0.5 + dot3(delta, tang0) / (2.0 * radius),
                          0.5 + dot3(delta, tang1) / (2.0 * radius)]);
                positions.push(add3(*point, scale3(face_normal, 0.04)));
            }
            for i in 1..fragment.len() as u32 - 1 {
                indices.extend_from_slice(&[base, base + i, base + i + 1]);
            }
        }
        if indices.is_empty() { return; }
        if self.efx_world_marks.len() >= self.mark_count {
            self.efx_world_marks.remove(0);
        }
        self.efx_world_marks.push(EfxWorldMark {
            born: self.time,
            end: self.time.saturating_add(decal.life_ms.max(1)),
            shader: decal.shader,
            rgba: decal.rgba,
            positions,
            uvs,
            indices,
        });
    }

    fn append_efx_marks(&mut self, frame: &mut FxFrame) {
        let now = self.time;
        // Batch per shader to keep hundreds of wall hits at O(materials) draws.
        let mut batches: HashMap<String, (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[u8; 4]>, Vec<u32>)> = HashMap::new();
        self.efx_world_marks.retain(|mark| {
            if now >= mark.end || now < mark.born { return false; }
            let remaining = mark.end - now;
            let fade = if remaining < 1000 { remaining as f32 / 1000.0 } else { 1.0 };
            // FX Scheduler requests alphaFade=true; retain RGB and fade alpha.
            let rgba = [
                mark.rgba[0], mark.rgba[1], mark.rgba[2],
                (mark.rgba[3] as f32 * fade) as u8,
            ];
            let batch = batches.entry(mark.shader.clone()).or_default();
            let start = batch.0.len() as u32;
            batch.0.extend_from_slice(&mark.positions);
            batch.1.extend_from_slice(&mark.uvs);
            batch.2.resize(batch.0.len(), rgba);
            batch.3.extend(mark.indices.iter().map(|i| start + i));
            true
        });
        for (shader, (positions, uvs, rgba, indices)) in batches {
            frame.draws.push(FxDraw::Mesh { positions, uvs, rgba, indices, shader: shader.into() });
        }
    }

    /// Every live mark is folded into two meshes (burn, then glow) with per-vertex
    /// fade, so a long saber fight costs two draws however many marks it left.
    fn append_saber_wall_marks(&mut self, frame: &mut FxFrame) {
        #[derive(Default)]
        struct Batch {
            positions: Vec<[f32; 3]>,
            uvs: Vec<[f32; 2]>,
            rgba: Vec<[u8; 4]>,
            indices: Vec<u32>,
        }
        impl Batch {
            fn push(&mut self, positions: impl Iterator<Item = [f32; 3]>, mark: &SaberWallMark, rgba: [u8; 4]) {
                let base = self.positions.len() as u32;
                self.positions.extend(positions);
                self.uvs.extend_from_slice(&mark.uvs);
                self.rgba.resize(self.positions.len(), rgba);
                self.indices.extend(mark.indices.iter().map(|index| base + index));
            }
        }
        let time = self.time;
        let mut burn_batch = Batch::default();
        let mut glow_batch = Batch::default();
        self.saber_wall_marks.retain(|mark| {
            if time >= mark.end_time {
                return false;
            }
            let remaining = mark.end_time - time;
            let burn_fade = if remaining < SABER_MARK_FADE_MS {
                remaining as f32 / SABER_MARK_FADE_MS as f32
            } else {
                1.0
            };
            let burn = (255.0 * burn_fade.clamp(0.0, 1.0)).round() as u8;
            burn_batch.push(mark.positions.iter().copied(), mark, [burn, burn, burn, burn]);

            let age = (time - mark.start_time).max(0);
            if age < SABER_GLOW_LIFETIME_MS {
                let fade = if age <= 500 {
                    1.0
                } else {
                    1.0 - (age - 500) as f32 / (SABER_GLOW_LIFETIME_MS - 500) as f32
                };
                let lift = scale3(mark.normal, 0.035);
                glow_batch.push(
                    mark.positions.iter().map(|point| add3(*point, lift)),
                    mark,
                    [(235.0 * fade.max(0.0)) as u8, (118.0 * fade.max(0.0)) as u8, (12.0 * fade.max(0.0)) as u8, 255],
                );
            }
            true
        });
        for (batch, shader) in [(burn_batch, "gfx/damage/rivetmark"), (glow_batch, "gfx/effects/saberDamageGlow")] {
            if !batch.indices.is_empty() {
                frame.draws.push(FxDraw::Mesh {
                    positions: batch.positions,
                    uvs: batch.uvs,
                    rgba: batch.rgba,
                    indices: batch.indices,
                    shader: shader.into(),
                });
            }
        }
    }

    fn append_enhanced_melt(&mut self, frame: &mut FxFrame) {
        let time = self.time;
        self.advance_saber_mark_test();
        self.melt.update(time, self.mark_surfaces.as_deref());
        self.melt.emit(time, self.view_origin, &mut frame.draws, &mut self.immediate_lights);
        self.melt_scene = Some(std::sync::Arc::new(self.melt.scene(time, self.view_origin)));
    }

    /// Enhanced saber marks for the renderer; `None` while the mode is off.
    pub fn saber_melt_scene(&self) -> Option<std::sync::Arc<crate::saber_melt::MeltScene>> {
        self.melt_scene.clone()
    }

    /// `sabermarktest`: a scripted blade cuts an arc into the surface the view
    /// faces, then holds below it, through the same contact path as a saber.
    /// Returns whether there is a surface to cut.
    pub fn start_saber_mark_test(&mut self, eye: [f32; 3], forward: [f32; 3], seconds: f32) -> bool {
        let Some(world) = self.collision_world.as_mut() else { return false };
        let forward = normalize3(forward);
        let hit = world.trace(TraceQuery {
            start: eye, end: madd3(eye, forward, 1024.0), mins: [0.0; 3], maxs: [0.0; 3],
            pass_entity: -1, mask: SABER_CONTACT_MASK,
        });
        if hit.fraction >= 1.0 { return false; }
        let right = normalize3(cross3(forward, [0.0, 0.0, 1.0]));
        self.melt_test = Some(MeltTest {
            eye, centre: hit.end, right, up: cross3(right, forward),
            started: self.time, duration_ms: (seconds.clamp(0.1, 60.0) * 1000.0) as i32,
        });
        true
    }

    fn advance_saber_mark_test(&mut self) {
        let Some(test) = self.melt_test else { return };
        let key = SaberTrailKey { entity_num: 1023, saber_num: 0, blade_num: 0 }; // ENTITYNUM_NONE
        let t = self.time.saturating_sub(test.started) as f32 / test.duration_ms as f32;
        if !(0.0..1.0).contains(&t) {
            self.finish_melt_stroke(key);
            self.saber_contact_history.remove(&key);
            self.melt_test = None;
            return;
        }
        let [x, y] = MeltTest::path(t);
        let target = madd3(madd3(test.centre, test.right, x), test.up, y);
        let ray = sub3(target, test.eye);
        self.saber_world_contact(key, test.eye, ray, length3(ray) + 16.0, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn saber_trail(
        &mut self,
        key: SaberTrailKey,
        origin: [f32; 3],
        direction: [f32; 3],
        length: f32,
        color: i32,
        entity_alpha: f32,
        saber_move: i32,
        torso_anim: i32,
        saber_in_flight: bool,
        trail_style: i32,
    ) {
        if self.saber_trail == 0 || trail_style > 1 || self.repeated_time {
            return;
        }
        // A blade that is off (holstered staff/dual blade, or still ramping up)
        // is CG_AddSaberBlade's dontDraw case: no quad, but base/tip/lastTime
        // are still stored every sample. Skipping that leaves the position from
        // when the blade went out, and relighting it mid-swing would stretch a
        // trail quad from there to the current blade.
        let blade_off = length < 0.5;

        let direction = normalize3(direction);
        let tip = madd3(origin, direction, length + 3.0);
        let now = self.time;
        let previous = self.saber_trail_history.get(&key).copied();
        let sample_due = previous
            .map(|history| self.saber_trail == 2 || now > history.last_time.saturating_add(2))
            .unwrap_or(true);
        if !sample_due {
            return;
        }

        if let Some(history) = previous.filter(|_| !blade_off) {
            let move_trail_length = jka_movement::saber_move_trail_length(saber_move);
            let super_break = jka_movement::super_break_win_anim(torso_anim);
            let active = super_break || move_trail_length > 0 || saber_in_flight;
            let fresh = now < history.last_time.saturating_add(2000);
            let diff = now.saturating_sub(history.last_time);
            if active && fresh && diff <= 10_000 {
                // OpenJK: duration = saberMoveData[].trailLength / 5, with a
                // 150 ms super-break fallback and SABER_TRAIL_TIME (40 ms)
                // otherwise. trailStyle 1 uses swordTrail for twice as long.
                let mut duration = if move_trail_length > 0 {
                    move_trail_length as f32 / 5.0
                } else if super_break {
                    150.0
                } else {
                    40.0
                };
                let (shader, rgb) = if trail_style == 1 {
                    duration *= 2.0;
                    ("gfx/effects/sabers/swordTrail", [32u8, 32, 32])
                } else if color == SABER_BLACK {
                    ("gfx/effects/sabers/blacktrail", saber_trail_rgb(color))
                } else {
                    ("gfx/effects/sabers/saberBlur", saber_trail_rgb(color))
                };
                let duration = duration.max(1.0);
                // Exact CG_AddSaberBlade winding/UV progression: new base,
                // new tip, old tip, old base. clampmap handles U beyond 1.
                let old_u = diff as f32 / duration;
                let intensity = entity_alpha.clamp(0.0, 1.0);
                let rgb = rgb.map(|c| (f32::from(c) * intensity).round().clamp(0.0, 255.0) as u8);
                self.saber_trail_segments.push(SaberTrailSegment {
                    start_time: now,
                    end_time: now.saturating_add(duration.round() as i32),
                    positions: [origin, tip, history.tip, history.base],
                    start_uvs: [[0.0, 1.0], [0.0, 0.0], [old_u, 0.0], [old_u, 1.0]],
                    rgba: [rgb[0], rgb[1], rgb[2], 255],
                    shader,
                });
            }
        }

        // OpenJK stores the newest base/tip even when the current move does
        // not draw a trail, so the next attack connects from a fresh sample.
        self.saber_trail_history.insert(
            key,
            SaberTrailHistory {
                base: origin,
                tip,
                last_time: now,
            },
        );
    }

    fn saber_blade(
        &mut self,
        origin: [f32; 3],
        direction: [f32; 3],
        length: f32,
        length_max: f32,
        radius: f32,
        color: i32,
        entity_alpha: f32,
        seed: f32,
    ) {
        if length < 0.5 || radius <= 0.0 {
            return;
        }
        // Rolled per frame like CG_DoSaber, so the glow and core shimmer. The
        // lighting-side blade keeps the steady authored radius.
        let glow_rand = self.runner_rng.flrand(-1.0, 1.0);
        let core_rand = self.runner_rng.flrand(-1.0, 1.0);
        let flicker = crate::fx::system::saber_flicker();
        let (flicker_radius, core_radius) =
            saber_flicker_radii(radius, length, length_max, glow_rand * flicker, core_rand * flicker);
        let steady_radius = radius;
        let radius = flicker_radius;
        let direction = normalize3(direction);
        let tip = madd3(origin, direction, length);
        let line_base = madd3(origin, direction, -1.0);
        let (glow_shader, line_shader) = saber_shaders(color);
        // GL_ONE GL_ONE has no source-alpha weighting. RF_FORCE_ENT_ALPHA-like
        // fades therefore scale vertex RGB, which is what rgbGen vertex uses.
        let intensity = (entity_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let white = [intensity, intensity, intensity, 255];
        let glow_full = saber_glow_rgba(color, intensity);
        if intensity >= 8 {
            self.immediate_blades.push(FxBlade { start: line_base, end: tip, radius: steady_radius });
        }

        if self.modern_sabers > 0 {
            // One emissive capsule, core included. It pulses in the shader, not with the frame rate.
            self.immediate_draws.push(saber_beam(
                origin, direction, length, length_max, steady_radius, color, entity_alpha, seed, self.modern_sabers));
            return;
        }
        // CG_DoSaber submits exactly one RT_SABER_GLOW. The renderer owns
        // the bead-chain expansion and its independent 5.5..5.75 hilt
        // pulse, matching TaystJK RB_SurfaceSaberGlow instead of flattening
        // the entity into generic CGame sprites here.
        let hilt_radius = 5.5 + self.saber_renderer_rng.flrand(0.0, 1.0) * 0.25;
        self.immediate_draws.push(FxDraw::SaberGlow {
            origin,
            direction,
            length,
            radius,
            hilt_radius,
            rgba: glow_full,
            shader: glow_shader.into(),
        });

        // OpenJK CG_DoSaber uses an RT_LINE from blade tip to one unit behind
        // the hilt origin, at radius / 3 (flickered), with the color-specific
        // line shader.
        if matches!(self.saber_core_mode, 0 | 2) {
            self.immediate_draws.push(FxDraw::Line {
                start: tip,
                end: line_base,
                width: core_radius,
                rgba: white,
                shader: line_shader.into(),
            });
        }
        // An independent thin core, not an accidental second submission
        // of the ordinary core. Both core choices leave the legacy glow intact.
        if matches!(self.saber_core_mode, 1 | 2) {
            self.immediate_draws.push(sbak_core_draw(
                tip, line_base, line_shader, white, self.time,
            ));
        }
    }

    fn puff(&mut self, origin: [f32; 3], speed: f32, rotation: f32, color: [f32; 3], shader: &'static str) {
        // Puffs live 120 ms of FX time. A frame at an unchanged time (paused
        // demo) would add another copy every frame that can never expire.
        if self.repeated_time {
            return;
        }
        self.puffs.push(Puff {
            start_time: self.time,
            end_time: self.time + 120,
            base: origin,
            delta: self.view_left.map(|v| v * speed),
            radius: 2.0,
            rotation,
            color,
            shader,
        });
    }

    /// `trap->FX_PlayEffectID` issued by predicted BG code (vehicle impacts).
    pub fn play_predicted_effect(&mut self, name: &str, origin: [f32; 3], dir: [f32; 3]) -> bool {
        self.play(name, origin, dir)
    }

    fn play(&mut self, name: &str, origin: [f32; 3], dir: [f32; 3]) -> bool {
        self.worker_tx
            .send(FxWorkerCommand::PlayDir { name: name.to_owned(), origin, dir, owners: self.combat_scope })
            .is_ok()
    }

    /// A flame jet gets an owner, so that its sprites can give way to the Fluid Ninja jet.
    fn play_event_effect(&mut self, name: &str, origin: [f32; 3], dir: [f32; 3]) -> bool {
        let (right, up) = crate::fx::system::make_normal_vectors(dir);
        match crate::ninja_fire_reactions::event_played(name, origin, [dir, right, up], self.time) {
            Some(owner) => self.worker_tx.send(FxWorkerCommand::PlayDirClass {
                name: name.to_owned(), origin, dir, class: FxClass::MapRunner(owner), owners: self.combat_scope,
            }).is_ok(),
            None => self.play(name, origin, dir),
        }
    }

    /// TaystJK CG_General: armed tripmines continuously emit authored .efx.
    /// cg_fxFPS resamples the *emissions*, rather than starting a new 50ms
    /// effect on every presentation frame. Rendering and FX promotion are
    /// independent, and Force Sight's extra visuals remain supported.
    pub fn tripmine_laser(&mut self, entity: &PresentedEntity, game: &ClientGameState) {
        let state = &entity.state;
        let Some(effect) = armed_tripmine_effect(
            state.field_i32("time").unwrap_or(0),
            state.field_i32("weapon").unwrap_or(0),
            state.field_i32("eFlags").unwrap_or(0),
            state.field_i32("bolt2").unwrap_or(0),
        ) else {
            self.tripmine_fx.remove(&entity.number);
            return;
        };
        if self.repeated_time { return; }
        // ent.origin + 6.6 * ent.axis[0], preserving CG_General's angles.
        let angles = entity.angles;
        let (sp, cp) = angles[0].to_radians().sin_cos();
        let (sy, cy) = angles[1].to_radians().sin_cos();
        let forward = [cp * cy, cp * sy, -sp];
        let start: [f32; 3] = std::array::from_fn(|i| entity.origin[i] + 6.6 * forward[i]);
        let Some(delta) = super::entity_vec3(state, "pos.trDelta") else { return; };
        if !delta.iter().all(|v| v.is_finite()) { return; }
        let len2: f32 = delta.iter().map(|v| v * v).sum();
        if len2 < 1.0e-10 { return; }
        let inv_len = len2.sqrt().recip();
        let direction = delta.map(|v| v * inv_len);
        if !tripmine_sample_due(
            &mut self.tripmine_fx, entity.number, self.time,
            self.continuous_fx_fps, effect, start, direction,
        ) { return; }
        // Force Sight boosts visibility exactly as CG_General: 2 extra plays
        // per active force level plus the baseline single play.
        let sight_level = if effect == "tripMine/laserMP" {
            game.presentation_player_state().map_or(0, |ps| {
                let active = ps.field_i32("fd.forcePowersActive").unwrap_or(0);
                if active & (1 << FP_SEE) != 0 {
                    ps.field_i32("fd.forcePowerLevel[FP_SEE]").unwrap_or(0).clamp(0, 3)
                } else { 0 }
            })
        } else { 0 };
        for _ in 0..(1 + sight_level * 2) {
            crate::fx::diagnostics::add(crate::fx::diagnostics::TRIPMINE_PLAYS, 1);
            self.play(effect, start, direction);
        }
    }

    fn play_saber_impact(&mut self, name: &str, origin: [f32; 3], dir: [f32; 3]) -> bool {
        self.worker_tx
            .send(FxWorkerCommand::PlayDirClass {
                name: name.to_owned(),
                origin,
                dir,
                class: FxClass::SaberImpact, owners: self.combat_scope,
            })
            .is_ok()
    }

    fn missile_fx_samples(
        &mut self,
        entity_number: u16,
        generation: MissileFxGeneration,
        time: i32,
        origin: [f32; 3],
    ) -> Vec<[f32; 3]> {
        if self.continuous_fx_fps == crate::fx::FX_FPS_LEGACY_JKA {
            return vec![origin];
        }

        let period = 1000.0 / f64::from(self.continuous_fx_fps.max(1));
        use std::collections::hash_map::Entry;
        let state = match self.missile_fx.entry(entity_number) {
            Entry::Vacant(entry) => {
                entry.insert(MissileFxState {
                    generation,
                    last_time: time,
                    last_origin: origin,
                    next_sample_time: f64::from(time) + period,
                });
                return vec![origin];
            }
            Entry::Occupied(entry) => entry.into_mut(),
        };

        let elapsed = time.saturating_sub(state.last_time);
        if state.generation != generation
            || time < state.last_time
            || elapsed > CONTINUOUS_FX_BACKFILL_MAX_MS
        {
            *state = MissileFxState {
                generation,
                last_time: time,
                last_origin: origin,
                next_sample_time: f64::from(time) + period,
            };
            return vec![origin];
        }

        if time == state.last_time {
            state.last_origin = origin;
            return Vec::new();
        }

        let start_time = f64::from(state.last_time);
        let end_time = f64::from(time);
        let duration = end_time - start_time;
        let previous_origin = state.last_origin;
        let mut samples = Vec::new();
        while state.next_sample_time <= end_time + 1.0e-6 {
            let alpha = ((state.next_sample_time - start_time) / duration).clamp(0.0, 1.0) as f32;
            let sample: [f32; 3] = std::array::from_fn(|axis| {
                previous_origin[axis] + (origin[axis] - previous_origin[axis]) * alpha
            });
            samples.push(sample);
            state.next_sample_time += period;
        }
        state.last_time = time;
        state.last_origin = origin;
        samples
    }

    /// Current projectile emitters; workers only precompute material profiles.
    /// Returning the current frame's positions avoids jerky or expired
    /// particle-based lights when cg_fxFPS is lower than the render rate.
    pub fn take_projectile_light_requests(&mut self) -> Vec<(String, [f32; 3], [f32; 3])> {
        std::mem::take(&mut self.projectile_light_requests)
    }

    /// TaystJK cg_ents.c CG_EntityEffects, packed `constantLight`: RGB in
    /// low 24 bits, radius in the top byte times four. Player/body/NPC/
    /// invisible states reuse the field and must NOT emit this light.
    pub fn constant_entity_light(entity: &PresentedEntity) -> Option<FxLight> {
        if matches!(entity.entity_type, super::ET_PLAYER | super::ET_BODY | super::ET_NPC | super::ET_INVISIBLE) {
            return None;
        }
        let packed = entity.state.field_i32("constantLight").unwrap_or(0) as u32;
        if packed == 0 { return None; }
        Some(FxLight {
            kind: FxLightKind::EntityConstant,
            origin: entity.origin,
            radius: ((packed >> 24) & 255) as f32 * 4.0,
            source_radius: 0.0,
            rgb: [
                (packed & 255) as f32 / 255.0,
                ((packed >> 8) & 255) as f32 / 255.0,
                ((packed >> 16) & 255) as f32 / 255.0,
            ],
            spot: None, segment: None, blade_segments: None,
        })
    }

    /// Client `BG_GetVehicleModelName` registers each `$vehicle` in the
    /// CS_MODELS sequence. Its `VEH_LoadVehicle` registers weapon names in
    /// weap1/weap2/muzzle order. The game sends these 1-based integer IDs in
    /// projectile `otherEntityNum2` (with EF_JETPACK_ACTIVE), not CS_EFFECTS.
    pub fn sync_vehicle_weapons(&mut self, game: &ClientGameState) {
        self.vehicle_weapon_table.sync(&self.vehicle_definitions, game.vehicle_registration_order());
    }

    pub fn vehicle_definitions(&self) -> &VehicleDefinitions { &self.vehicle_definitions }

    /// Live toggle, with no prediction work or allocations when disabled.
    pub fn set_simulated_projectiles(&mut self, enabled: bool) {
        if self.simulated_projectiles_enabled != enabled {
            self.simulated_projectiles.clear();
            self.simulated_projectiles_enabled = enabled;
        }
    }

    pub fn simulated_projectiles_enabled(&self) -> bool {
        self.simulated_projectiles_enabled
    }

    /// TaystJK CG_LocalMissile at the accepted local EV_FIRE_WEAPON seam.
    /// This is strictly client presentation and never creates gameplay missiles.
    pub fn note_simulated_projectile(
        &mut self,
        event: &PresentationEvent,
        ps: &jka_protocol::server::PlayerState,
        game: &ClientGameState,
        time: i32,
        ping: i32,
    ) {
        // Only a predicted weapon fire event has the exact firing command clock.
        // Never spawn a late local copy from a packet/snapshot event.
        let Some(command_time) = event.predicted_fire_command_time else { return; };
        if !self.simulated_projectiles_enabled || !game.is_japro() { return; }
        let features = game.japro_weapon_features();
        if !features.unlagged_projectiles { return; }
        let weapon = event.state.field_i32("weapon")
            .filter(|w| *w > 0)
            .unwrap_or_else(|| ps.field_i32("weapon").unwrap_or(0));
        let alt = event.event == EntityEvent::EV_ALT_FIRE;
        let tribes = features.tribes_weapons;
        let sniper = features.projectile_sniper;
        let Some(speed) = simulated_projectile_speed(weapon, alt, tribes, sniper) else { return; };
        // player_state_to_entity_state is built from the committed usercmd's
        // PlayerState at event creation, not the potentially newer render PS.
        let Some(origin) = super::entity_vec3(&event.state, "pos.trBase") else { return; };
        let Some(angles) = super::entity_vec3(&event.state, "apos.trBase") else { return; };
        let race = ps.stats.get(11).is_some_and(|stat| *stat != 0);
        if race && weapon == WP_DISRUPTOR { return; } // server forces hitscan in race
        let center_muzzle = race
            || game.plugin_disable() & crate::japro_cg::plugin_disable::CENTER_MUZZLE != 0;
        let (muzzle, mut direction) = local_projectile_muzzle(
            origin, angles, ps.field_i32("viewheight").unwrap_or(26) as f32,
            weapon, center_muzzle,
        );
        // jaPRO FireWeapon: seed = pers.cmd.serverTime % 10000.
        // Only reproducible if jcinfo advertises WT_PSEUDORANDOM_FIRE.
        // Without it, the server uses Q_flrand (not networked); leave the
        // direction centered rather than invent a deterministic 'exact' spread.
        let mut seed = command_time.rem_euclid(10000) as u32;
        let spread = if features.pseudorandom_fire {
            match (weapon, alt) {
                (WP_BLASTER, _) if tribes => if alt { 1.6 } else { 1.6 * 0.15 },
                (WP_BLASTER, true) => 1.6,
                (WP_REPEATER, false) => if tribes { 1.4 * 0.15 } else { 1.4 },
                _ => 0.0,
            }
        } else { 0.0 };
        if spread > 0.0 {
            let theta = std::f32::consts::PI * (2.0 * simulated_random(&mut seed) - 1.0);
            let radius = spread * simulated_random(&mut seed);
            let mut shot_angles = angles;
            shot_angles[0] += radius * theta.sin();
            shot_angles[1] += radius * theta.cos();
            direction = angles_to_axis(shot_angles)[0];
        }
        // jaPRO race Flechette uses stake gun rather than 5 ordinary bolts;
        // WT_STAKE_GUN is not advertised. Don't invent 5 race projectiles.
        if weapon == WP_FLECHETTE && race { return; }
        if weapon == WP_FLECHETTE && alt && !tribes && features.pseudorandom_fire {
            let mut a = angles;
            a[0] -= simulated_random(&mut seed) * 4.0 + 8.0;
            a[1] += (2.0 * simulated_random(&mut seed) - 1.0) * 2.0;
            direction = angles_to_axis(a)[0];
        }
        // CG_LocalMissile / jaPRO CreateMissileNew prestep. `start_time`
        // is the trajectory epoch; the visual is not emitted before the shot.
        let prestep = if race { RACE_ROCKET_PRESTEP_MS } else { ((ping.max(0) as f32 * 0.9) as i32).clamp(0, 135) };
        let expiry = (ping.max(0) + 1000 / game.server_fps().max(1) + 100).clamp(120, 450);
        let mut flight = LocalMissileFlight::new(
            muzzle, direction, speed, time.saturating_sub(prestep),
            simulated_projectile_gravity(weapon, alt, tribes, sniper),
        );
        if race && weapon == WP_ROCKET_LAUNCHER && !alt {
            flight = flight.snapped_to_network();
        }
        let shot = SimulatedProjectile {
            id: self.next_simulated_projectile_id,
            weapon, alt,
            owner: ps.field_i32("clientNum").unwrap_or(-1),
            start_time: flight.start_time,
            end_time: time.saturating_add(expiry),
            origin: flight.origin,
            velocity: flight.velocity,
            gravity: flight.gravity,
            // Covers server/client time skew for very fast Tribes shots without
            // an unbounded search that could consume unrelated missiles.
            match_radius: (speed * (prestep as f32 * 0.001 + 0.04)).clamp(64.0, 1500.0),
            last_fx_time: i32::MIN,
        };
        self.next_simulated_projectile_id = if self.next_simulated_projectile_id >= 60_000 {
            50_000
        } else { self.next_simulated_projectile_id + 1 };
        if self.simulated_projectiles.len() >= 48 { self.simulated_projectiles.remove(0); }
        self.simulated_projectiles.push(shot);

        // jaPRO Golan Arms primary: five bolts; the first has no spread,
        // following four use sequential Q_crandom calls under WT_PSEUDORANDOM_FIRE.
        // The independent WT_FLECHETTE_SPRD bit is not in jcinfo; this models
        // the standard pattern and leaves authoritative server missiles final.
        if weapon == WP_FLECHETTE && features.pseudorandom_fire && (!alt || !tribes) {
            let count = if alt { 2 } else { 5 };
            for _ in 1..count {
                let mut a = angles;
                if alt {
                    a[0] -= simulated_random(&mut seed) * 4.0 + 8.0;
                    a[1] += (2.0 * simulated_random(&mut seed) - 1.0) * 2.0;
                } else {
                    a[0] += (2.0 * simulated_random(&mut seed) - 1.0) * 4.0;
                    a[1] += (2.0 * simulated_random(&mut seed) - 1.0) * 4.0;
                }
                let mut pellet = shot;
                pellet.id = self.next_simulated_projectile_id;
                pellet.velocity = angles_to_axis(a)[0].map(|v| v * speed);
                self.next_simulated_projectile_id = if self.next_simulated_projectile_id >= 60_000 {
                    50_000
                } else { self.next_simulated_projectile_id + 1 };
                if self.simulated_projectiles.len() >= 48 { self.simulated_projectiles.remove(0); }
                self.simulated_projectiles.push(pellet);
            }
        }
    }

    /// Run once after the authoritative CG_Missile presenter, before end_frame.
    /// A conservative best-position match retires the temporary visual rather
    /// than rendering two missiles. It never changes the authoritative entity.
    pub fn present_simulated_projectiles(
        &mut self, authoritative: &[PresentedEntity], time: i32,
    ) -> Vec<(u16, MissileModel)> {
        if !self.simulated_projectiles_enabled || self.simulated_projectiles.is_empty() {
            return Vec::new();
        }
        // At most 48 local shots: fixed stack storage avoids an allocation
        // on every 2000+ FPS presentation frame while a shot is in flight.
        let mut used_real = [u16::MAX; 48];
        let mut used_real_count = 0;
        self.simulated_projectiles.retain(|shot| {
            if time >= shot.end_time || time < shot.start_time { return false; }
            let predicted = shot.position(time);
            let max_delta = shot.match_radius;
            let candidate = authoritative.iter().filter(|real| {
                if real.presentation_kind() != super::EntityPresentationKind::Missile
                    || real.state.field_i32("weapon") != Some(shot.weapon)
                    || (real.state.field_i32("eFlags").unwrap_or(0) & EF_ALT_FIRING != 0) != shot.alt
                    || used_real[..used_real_count].contains(&real.number)
                { return false; }
                // `otherEntityNum` may be ENTITYNUM_NONE (1023); only trust
                // an explicit shooter when the server provides one.
                if let Some(owner) = real.state.field_i32("otherEntityNum") {
                    if owner >= 0 && owner < 1023 && owner != shot.owner { return false; }
                }
                let distance2 = (0..3).map(|i| (real.origin[i] - predicted[i]).powi(2)).sum::<f32>();
                // Same weapon and origin are not enough in a firefight: avoid
                // handing off to a projectile traveling the opposite way.
                let moving_together = super::entity_vec3(&real.state, "pos.trDelta")
                    .filter(|v| v.iter().any(|component| component.abs() > 0.01))
                    .is_none_or(|v| {
                        let rv = normalize_or_up(v);
                        let lv = normalize_or_up(shot.velocity);
                        (0..3).map(|i| rv[i] * lv[i]).sum::<f32>() > 0.65
                    });
                moving_together && distance2 <= max_delta * max_delta
            }).min_by(|a,b| {
                let distance2 = |real: &&PresentedEntity| (0..3)
                    .map(|i| (real.origin[i] - predicted[i]).powi(2)).sum::<f32>();
                distance2(a).total_cmp(&distance2(b))
            });
            if let Some(real) = candidate {
                used_real[used_real_count] = real.number;
                used_real_count += 1;
                return false;
            }
            true
        });
        let mut draws = Vec::new();
        for index in 0..self.simulated_projectiles.len() {
            let shot = self.simulated_projectiles[index];
            let origin = shot.position(time);
            let forward = shot.direction(time);
            // Reuse stock CG_Missile trails, and sample at a modest cadence
            // to avoid one FX worker command for every 2500-FPS render frame.
            if time.saturating_sub(shot.last_fx_time) >= 16 || shot.last_fx_time == i32::MIN {
                if let Some(name) = trail_effect(shot.weapon, shot.alt) {
                    self.projectile_light_requests.push((name.to_owned(), origin, forward));
                    self.play(name, origin, forward);
                }
                self.simulated_projectiles[index].last_fx_time = time;
            }
            if shot.weapon == WP_ROCKET_LAUNCHER {
                self.immediate_lights.push(FxLight {
                    kind: FxLightKind::Missile, origin, radius: 125.0, source_radius: 0.0,
                    rgb: [1.0, 1.0, 0.5], spot: None, segment: None, blade_segments: None,
                });
            }
            if let Some(qpath) = missile_model(shot.weapon, shot.alt) {
                // Same CG_Missile non-interpolated spinning axis as the
                // authoritative ET_MISSILE, including flechette models.
                let axis = jka_movement::rotate_around_direction(forward, time as f32 * 0.25);
                draws.push((shot.id, MissileModel { qpath: qpath.to_owned(), origin, axis }));
            }
        }
        draws
    }


    /// Build rope ribbons from the interpolated snapshot *after* player posing.
    /// This only feeds FxDraw; movement, traces, and grapple commands are untouched.
    pub fn render_grapples(
        &mut self,
        entities: &[PresentedEntity],
        game: &ClientGameState,
        time: i32,
        mut owner_hand: impl FnMut(u16) -> Option<[f32; 3]>,
    ) {
        // Nothing to do on base or JK2 servers: no allocation and no rope FX.
        if !game.is_japro() && !game.is_japlus() {
            self.grapple_ropes.clear();
            return;
        }
        for hook in entities.iter().filter(|ent| ent.entity_type == super::ET_MISSILE) {
            if game.duel_hides_missile(hook) { continue; }
            let Some(owner) = super::grapple::grapple_owner(hook, game) else { continue };
            let start = owner_hand(owner).or_else(|| {
                entities.iter().find(|ent| ent.number == owner && ent.entity_type == super::ET_PLAYER)
                    .map(|player| [player.origin[0], player.origin[1], player.origin[2] + 24.0])
            });
            let Some(start) = start else { continue };
            if !start.iter().chain(hook.origin.iter()).all(|v| v.is_finite()) { continue }
            let rope = self.grapple_ropes.entry(hook.number).or_default();
            let delta = super::entity_vec3(&hook.state, "pos.trDelta").unwrap_or([0.0; 3]);
            let flying = hook.state.field_i32("pos.trType").unwrap_or(0) != 0;
            let generation = hook.state.field_i32("pos.trTime").unwrap_or(0);
            super::grapple::append_grapple_rope(
                &mut self.immediate_draws, rope, owner, generation, time,
                start, hook.origin, if flying { delta } else { [0.0; 3] },
            );
        }
        // The snapshot no longer contains a hook: remove its rope immediately.
        // Seeking and entity-number reuse reset state separately as well.
        self.grapple_ropes.retain(|_, rope| rope.last_time == time);
    }

    /// CG_Missile: play the weapon's trail effect for this frame and return
    /// the missile model refEntity, if the weapon has one.
    pub fn missile(&mut self, entity: &PresentedEntity, game: &ClientGameState, time: i32) -> Option<MissileModel> {
        if game.duel_hides_missile(entity) {
            self.missile_fx.remove(&entity.number);
            return None;
        }
        let owners = game.missile_combat_owner(&entity.state).map_or(0, |owner| 1u32 << owner);
        if owners != 0 { self.set_combat_scope(owners); }
        let model = self.missile_visible(entity, game, time);
        if owners != 0 { self.set_combat_scope(0); }
        model
    }

    fn missile_visible(&mut self, entity: &PresentedEntity, game: &ClientGameState, time: i32) -> Option<MissileModel> {
        let state = &entity.state;
        // TaystJK CG_GrappleTrail/CG_GrappleEndpoint: grapple missiles
        // display their dedicated MD3 head, not ordinary weapon shot FX.
        // The deforming rope is submitted separately after player posing.
        if super::grapple::grapple_owner(entity, game).is_some() {
            return Some(super::grapple::grapple_endpoint_model(entity, time));
        }
        let weapon = state.field_i32("weapon").unwrap_or(0);
        if weapon == WP_SABER || weapon == G2_MODEL_PART {
            return None; // thrown sabers / G2 parts: owned by the player presenter
        }
        let e_flags = state.field_i32("eFlags").unwrap_or(0);
        let alt = e_flags & EF_ALT_FIRING != 0;
        let delta = super::entity_vec3(state, "pos.trDelta").unwrap_or([0.0; 3]);
        let forward = normalize_or_up(delta);

        let other2 = state.field_i32("otherEntityNum2").unwrap_or(0);
        let generation = MissileFxGeneration {
            trajectory_time: state.field_i32("pos.trTime").unwrap_or(0),
            weapon,
            custom_effect: other2,
            alt_fire: alt,
        };
        if other2 != 0 {
            if is_vehicle_projectile(e_flags, other2) {
                // TaystJK CG_Missile: g_vehWeaponInfo[otherEntityNum2].
                // iShotFX/iModel are authored in ext_data/vehicles/weapons/*.vwp.
                // These are not entries in CS_EFFECTS.
                self.sync_vehicle_weapons(game);
                let vehicle_weapon = self.vehicle_weapon_table.get(&self.vehicle_definitions, other2)
                    .map(|definition| (definition.shot_fx.clone(), definition.model.clone()));
                if let Some((shot_fx, model)) = vehicle_weapon {
                    if shot_fx.is_some() || model.is_some() {
                        if let Some(ref shot_fx) = shot_fx {
                            self.projectile_light_requests.push((shot_fx.clone(), entity.origin, forward));
                            let samples = self.missile_fx_samples(entity.number, generation, time, entity.origin);
                            for origin in samples { self.play(shot_fx, origin, forward); }
                        }
                        if let Some(ref model) = model {
                            return Some(MissileModel {
                                qpath: model.clone(),
                                origin: entity.origin,
                                axis: missile_axis(state, time, forward),
                            });
                        }
                        // A projectile model is optional. A shotFX alone draws
                        // the turbolaser, as in TaystJK CG_Missile.
                        return None;
                    }
                }
                // Exact CG_Missile fallback: if the vehicle entry has neither
                // iShotFX nor iModel, the engine uses cgs.gameEffects[index].
                // This is NOT the normal path for a properly registered TIE.
                if self.reported_vehicle_weapon_missing.insert(other2) {
                    eprintln!(
                        "VEHICLE SHOT FX MISSING: weapon index={other2} registered={:?}; check installed .veh/.vwp assets",
                        self.vehicle_weapon_table.names
                    );
                }
                if let Some(name) = game.effect_qpath(other2) {
                    self.projectile_light_requests.push((name.clone(), entity.origin, forward));
                    let samples = self.missile_fx_samples(entity.number, generation, time, entity.origin);
                    for origin in samples { self.play(&name, origin, forward); }
                }
                return None;
            }
            // Regular custom projectile uses the server CS_EFFECTS index.
            if let Some(name) = game.effect_qpath(other2) {
                self.projectile_light_requests.push((name.clone(), entity.origin, forward));
                let samples = self.missile_fx_samples(entity.number, generation, time, entity.origin);
                for origin in samples { self.play(&name, origin, forward); }
            }
            return None;
        }

        // Exact stock CG_RegisterWeapon data from TaystJK cg_weaponinit.c:
        // rocket missileDlight and altMissileDlight are both radius 125,
        // RGB (1,1,0.5). Most ordinary bolt weaponInfo_t entries set 0;
        // those use only optional FX-derived promotion, never fake stock data.
        if weapon == WP_ROCKET_LAUNCHER {
            self.immediate_lights.push(FxLight {
                kind: FxLightKind::Missile,
                origin: entity.origin,
                radius: 125.0,
                source_radius: 0.0,
                rgb: [1.0, 1.0, 0.5],
                spot: None, segment: None, blade_segments: None,
            });
        }

        if let Some(name) = trail_effect(weapon, alt) {
            self.projectile_light_requests.push((name.to_owned(), entity.origin, forward));
            let samples = self.missile_fx_samples(entity.number, generation, time, entity.origin);
            for origin in samples {
                if alt && (weapon == WP_BRYAR_PISTOL || weapon == WP_BRYAR_OLD) {
                    // FX_BryarAltProjectileThink: one crackle per charge level.
                    for _ in 1..state.field_i32("generic1").unwrap_or(0) {
                        self.play("bryar/crackleShot", origin, forward);
                    }
                }
                self.play(name, origin, forward);
            }
        }

        let qpath = missile_model(weapon, alt)?;
        Some(MissileModel {
            qpath: qpath.to_owned(),
            origin: entity.origin,
            axis: missile_axis(state, time, forward),
        })
    }

    /// The FX part of CG_EntityEvent. The semantic decode is deliberately
    /// split from side effects so the optional event-worker path can prepare
    /// events off-thread while preserving the exact same ordered application.
    #[cfg(test)]
    pub fn entity_event(
        &mut self,
        event: &PresentationEvent,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
    ) -> Option<EventDispatchResult> {
        if game.duel_hides_combat_event(event) {
            return Some(EventDispatchResult::Handled("DUEL_HIDDEN"));
        }
        let prepared = prepare_entity_event(
            event,
            game,
            siege_classes,
            self.event_assets(),
        );
        self.entity_event_prepared(event, &prepared)
    }

    /// Feed `cg_blood` spray with an event's shared [`HitBlood`] verdict.
    pub fn note_hit_blood(&mut self, event: &PresentationEvent, blood: &HitBlood) {
        if !self.blood_mode_enabled() { return; }
        if let Some(wound) = blood.wound {
            self.ninja_blood.note_hit(wound.victim, event.server_time, wound.origin, wound.dir, wound.count);
        } else if event.event == EntityEvent::EV_PAIN && !blood.bloodless
            && matches!(event.state.field_i32("eType"), Some(super::ET_PLAYER | super::ET_NPC))
        {
            self.ninja_blood.note_pain(event.entity_num, event.server_time, event.position, event.parm);
        }
    }

    pub fn entity_event_prepared(
        &mut self,
        event: &PresentationEvent,
        prepared: &PreparedFxEvent,
    ) -> Option<EventDispatchResult> {
        match prepared {
            PreparedFxEvent::None => None,
            PreparedFxEvent::SaberHit { effect, count, origin, dir, .. } => {
                // jaPRO EV_SABER_HIT never consults cg_blood: the stock flesh
                // effect (sparks and its Ghoul2 wound decals) plays at 0 too.
                let mut played = false;
                for _ in 0..*count {
                    played |= self.play_saber_impact(effect, *origin, *dir);
                }
                Some(if played {
                    EventDispatchResult::Handled("FX_SABER_HIT_OPENJK")
                } else {
                    EventDispatchResult::Partial("FX_SABER_HIT_MISSING")
                })
            }
            PreparedFxEvent::SaberBlock {
                effect,
                origin,
                dir,
                clash_flare,
            } => {
                if *clash_flare {
                    self.saber_clash_flare = Some(SaberClashFlareState {
                        flash_time: self.time - 50,
                        position: *origin,
                    });
                }
                let played = self.play_saber_impact(effect, *origin, *dir);
                Some(if played {
                    EventDispatchResult::Handled("FX_SABER_BLOCK_OPENJK")
                } else {
                    EventDispatchResult::Partial("FX_SABER_BLOCK_MISSING")
                })
            }
            PreparedFxEvent::SaberClashFlare { origin } => {
                self.saber_clash_flare = Some(SaberClashFlareState {
                    flash_time: self.time - 50,
                    position: *origin,
                });
                Some(EventDispatchResult::Partial("FX_SABER_CLASH_FLARE_OPENJK"))
            }
            PreparedFxEvent::MissileImpact {
                dir,
                custom_requested,
                custom_effect,
                vehicle_pending,
                vehicle_weapon_index,
                weapon,
                alt,
                charge,
            } => {
                if *vehicle_pending {
                    // CG_VehicleWeaponImpact takes the authored iImpactFX from
                    // the same 1-based vehicle-weapon registration table.
                    let effect = self.vehicle_weapon_table.get(&self.vehicle_definitions, *vehicle_weapon_index)
                        .and_then(|weapon| weapon.impact_fx.clone());
                    let played = effect.as_deref()
                        .is_some_and(|name| self.play(name, event.position, *dir));
                    return Some(if played {
                        EventDispatchResult::Handled("FX_VEHICLE_WEAPON_IMPACT")
                    } else {
                        EventDispatchResult::Partial("FX_VEHICLE_WEAPON_IMPACT_MISSING")
                    });
                }
                if *custom_requested {
                    let played = custom_effect
                        .as_deref()
                        .is_some_and(|name| self.play(name, event.position, *dir));
                    return Some(if played { EventDispatchResult::Handled("FX_CUSTOM_IMPACT") } else { EventDispatchResult::Partial("FX_CUSTOM_IMPACT_MISSING") });
                }
                let effects = if event.event == EntityEvent::EV_MISSILE_HIT {
                    player_impacts(*weapon, *alt)
                } else {
                    wall_impacts(*weapon, *alt, *charge)
                };
                let mut played = false;
                for &(name, up) in effects {
                    played |= self.play(name, event.position, if up { [0.0, 0.0, 1.0] } else { *dir });
                }
                Some(if played { EventDispatchResult::Handled("FX_MISSILE_IMPACT") } else { EventDispatchResult::Partial("FX_MISSILE_IMPACT_NONE") })
            }
            PreparedFxEvent::GlassBreak { model } => {
                if self.repeated_time {
                    return Some(EventDispatchResult::Handled("FX_GLASS_SHARDS"));
                }
                let specs = glass_shards(event, *model, &self.inline_model_bounds, &self.inline_model_glass_faces);
                let offset = self.pending_glass.len();
                self.pending_glass.extend(specs.iter().cloned());
                for (index, spec) in specs.into_iter().enumerate() {
                    if self.shards.len() >= MAX_SHARDS {
                        self.shards.remove(0);
                    }
                    let centre = std::array::from_fn(|axis| spec.positions.iter().map(|p| p[axis]).sum::<f32>() * 0.25);
                    self.shards.push(Shard {
                        physics_candidate: Some(offset + index),
                        centre0: centre,
                        centre,
                        velocity: spec.velocity,
                        angles: [0.0; 2],
                        start_time: self.time,
                        last_time: self.time + spec.delay_ms,
                        stationary: false,
                        spec,
                    });
                }
                Some(EventDispatchResult::Handled("FX_GLASS_SHARDS"))
            }
            PreparedFxEvent::Gibs { origin, seed } => {
                if self.blood_mode == 3 {
                    if !self.repeated_time && !self.jk2_assets && crate::fx::simulation_enabled() {
                        self.dynamic_gib_requests.push(DynamicGibRequest {
                            entity: event.entity_num, origin: *origin, seed: *seed, time: self.time,
                        });
                    }
                    return Some(EventDispatchResult::Handled("FX_DYNAMIC_GIBS"));
                }
                let specs = gib_specs(*origin, *seed, self.blood_mode);
                if specs.is_empty() || self.repeated_time {
                    return Some(EventDispatchResult::Handled("FX_GIBS"));
                }
                self.pending_gibs.extend(specs.iter().cloned());
                self.add_chunks_with_kind(&specs, Some(ChunkPhysicsKind::Gib));
                Some(EventDispatchResult::Handled("FX_GIBS"))
            }
            PreparedFxEvent::Chunks(specs) => {
                if self.repeated_time {
                    return Some(EventDispatchResult::Handled("FX_CHUNKS"));
                }
                self.pending_debris.extend(specs.iter().cloned());
                for spec in specs {
                    if self.chunks.len() >= MAX_CHUNKS {
                        self.chunks.remove(0);
                    }
                    self.chunks.push(Chunk {
                        start_time: self.time,
                        end_time: self.time + spec.life_ms,
                        base: spec.origin,
                        velocity: spec.velocity,
                        trajectory_time: self.time,
                        origin: spec.origin,
                        axis: scale_axis(angles_to_axis(spec.angles), spec.scale),
                        last_time: self.time,
                        stationary: false,
                        is_gib: false,
                        next_blood_ms: self.time,
                        next_smear_ms: self.time,
                        last_smear_origin: None,
                        physics_candidate: Some(ChunkPhysicsKind::Debris),
                        spec: spec.clone(),
                    });
                }
                Some(EventDispatchResult::Handled("FX_CHUNKS"))
            }
            PreparedFxEvent::PlayEffects { effects, beams, status } => {
                let mut played = false;
                for (name, origin, dir) in effects {
                    played |= self.play(name, *origin, *dir);
                }
                if !self.repeated_time {
                    for spec in beams {
                        self.beams.push(Beam { spec: spec.clone(), start_time: self.time });
                        played = true;
                    }
                }
                Some(if played { EventDispatchResult::Handled(status) } else { EventDispatchResult::Partial("FX_EFFECT_MISSING") })
            }
            PreparedFxEvent::GroundEffect { name, entity, position } => {
                let Some(world) = self.collision_world.as_mut() else {
                    return Some(EventDispatchResult::Partial("FX_NO_COLLISION_WORLD"));
                };
                let mut end = *position;
                end[2] -= 4096.0;
                let trace = world.trace(TraceQuery {
                    start: *position,
                    mins: PLAYER_HULL_MINS,
                    maxs: PLAYER_HULL_MAXS,
                    end,
                    pass_entity: *entity,
                    mask: SABER_CONTACT_MASK, // MASK_SOLID
                });
                if trace.fraction >= 1.0 {
                    return Some(EventDispatchResult::Partial("FX_GROUND_EFFECT_NO_FLOOR"));
                }
                let played = self.play(name, trace.end, [0.0, 0.0, 1.0]);
                Some(if played { EventDispatchResult::Handled("FX_GROUND_EFFECT") } else { EventDispatchResult::Partial("FX_EFFECT_MISSING") })
            }
            PreparedFxEvent::Demp2AltDetonate { origin, dir, size } => {
                // The event has already passed CG_CheckEvents deduplication.
                // Do not gate on repeated render time: distinct events may share it.
                if !self.jk2_assets && crate::fx::simulation_enabled() && *size > 0 {
                    if self.fade_scale_models.len() >= MAX_FADE_SCALE_MODELS {
                        self.fade_scale_models.remove(0);
                    }
                    self.fade_scale_models.push(FadeScaleModel {
                        origin: *origin,
                        size: *size as f32,
                        start_time: self.time,
                    });
                }
                // Keep the independent authored electricity/flash/decal effect.
                Some(if self.play("demp2/altDetonate", *origin, *dir) {
                    EventDispatchResult::Handled("FX_PLAY_EFFECT")
                } else {
                    EventDispatchResult::Partial("FX_EFFECT_MISSING")
                })
            }
            PreparedFxEvent::PlayEffect { name, origin, dir } => {
                let Some(name) = name else {
                    return Some(EventDispatchResult::Partial("FX_PLAY_EFFECT_TYPE_UNKNOWN"));
                };
                Some(if self.play(name, *origin, *dir) { EventDispatchResult::Handled("FX_PLAY_EFFECT") } else { EventDispatchResult::Partial("FX_EFFECT_MISSING") })
            }
            PreparedFxEvent::PlayEffectId { name, origin, dir } => {
                let Some(name) = name.as_deref() else {
                    return Some(EventDispatchResult::Partial("EFFECT_RESOURCE_MISSING"));
                };
                // Portal effects belong to the sky-portal scene, which is not
                // rendered separately; they play in the main scene.
                Some(if self.play_event_effect(name, *origin, *dir) { EventDispatchResult::Handled("FX_PLAY_EFFECT_ID") } else { EventDispatchResult::Partial("FX_EFFECT_MISSING") })
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum PreparedFxEvent {
    None,
    SaberHit {
        /// The victim is a droid or mechanical vehicle.
        bloodless: bool,
        effect: String,
        count: usize,
        origin: [f32; 3],
        dir: [f32; 3],
    },
    SaberBlock {
        effect: String,
        origin: [f32; 3],
        dir: [f32; 3],
        clash_flare: bool,
    },
    SaberClashFlare {
        origin: [f32; 3],
    },
    MissileImpact {
        dir: [f32; 3],
        custom_requested: bool,
        custom_effect: Option<String>,
        vehicle_pending: bool,
        vehicle_weapon_index: i32,
        weapon: i32,
        alt: bool,
        charge: i32,
    },
    Demp2AltDetonate {
        origin: [f32; 3],
        dir: [f32; 3],
        /// EV_PLAY_EFFECT overloads entityState.weapon with shell size.
        size: i32,
    },
    PlayEffect {
        name: Option<&'static str>,
        origin: [f32; 3],
        dir: [f32; 3],
    },
    PlayEffectId {
        name: Option<String>,
        origin: [f32; 3],
        dir: [f32; 3],
    },
    /// `CG_Chunks` fragments (EV_DEBRIS).
    Chunks(Vec<ChunkSpec>),
    /// `CG_GibPlayer` at `origin`, gated by `cg_blood` at dispatch.
    Gibs { origin: [f32; 3], seed: u32 },
    /// `CG_GlassShatter` (EV_GLASS_SHATTER). `model` is the glass entity's inline
    /// model when its state is still known; shards are built on dispatch, where
    /// the map's inline model bounds live.
    GlassBreak { model: Option<usize> },
    /// A batch of effects for one event (concussion alt-fire rings + impact).
    PlayEffects {
        effects: Vec<(String, [f32; 3], [f32; 3])>,
        beams: Vec<BeamSpec>,
        status: &'static str,
    },
    /// An effect placed where a hull dropped from `position` lands (teleport
    /// and Jedi Master spawn effects: `CG_Trace(position -> position - 4096)`).
    GroundEffect {
        name: &'static str,
        entity: i32,
        position: [f32; 3],
    },
}

impl PreparedFxEvent {
    pub fn is_bloodless_saber_hit(&self) -> bool {
        matches!(self, Self::SaberHit { bloodless: true, .. })
    }
}

const WHITE: [f32; 3] = [1.0; 3];
const PLAYER_HULL_MINS: [f32; 3] = [-15.0, -15.0, -24.0 + 8.0]; // DEFAULT_MINS_2 + 8
const PLAYER_HULL_MAXS: [f32; 3] = [15.0, 15.0, 40.0]; // DEFAULT_MAXS_2


pub(super) fn saber_event_direction(event: &PresentationEvent) -> [f32; 3] {
    let mut dir = super::entity_vec3(&event.state, "angles").unwrap_or([0.0; 3]);
    if dir == [0.0; 3] {
        dir[1] = 1.0;
    }
    dir
}

pub(super) fn saber_event_origin(event: &PresentationEvent) -> [f32; 3] {
    super::entity_vec3(&event.state, "origin").unwrap_or(event.position)
}

#[derive(Clone, Copy)]
pub struct FxEventAssets<'a> {
    pub sabers: &'a SaberDefinitions,
    pub vehicles: Option<&'a VehicleDefinitions>,
}

pub fn prepare_entity_event(
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    assets: FxEventAssets<'_>,
) -> PreparedFxEvent {
    let state = &event.state;
    let saber_definitions = assets.sabers;
    match event.event {
        EntityEvent::EV_SABER_HIT => {
            // Vehicles need .veh metadata, and the server flags every
            // thrown-saber hit as flesh. Unknown targets retain that flag.
            let bloodless = is_bloodless_target(event, game, assets.vehicles);
            let parm = if bloodless { 0 } else { event.parm };
            // OpenJK codemp/cgame/cg_event.c EV_SABER_HIT.
            let mut hit_person = "saber/blood_sparks_mp.efx".to_owned();
            let mut hit_person_small = "saber/blood_sparks_25_mp.efx".to_owned();
            let mut hit_person_mid = "saber/blood_sparks_50_mp.efx".to_owned();
            let mut hit_other = "saber/saber_cut.efx".to_owned();
            if let Some((definition, second_style)) =
                impact_saber_definition(saber_definitions, event, game, siege_classes)
            {
                let person = if second_style {
                    definition.hit_person_effect2.as_ref()
                } else {
                    definition.hit_person_effect.as_ref()
                };
                if let Some(effect) = person {
                    hit_person.clone_from(effect);
                    hit_person_small.clone_from(effect);
                    hit_person_mid.clone_from(effect);
                }
                if let Some(effect) = if second_style {
                    definition.hit_other_effect2.as_ref()
                } else {
                    definition.hit_other_effect.as_ref()
                } {
                    hit_other.clone_from(effect);
                }
            }
            let origin = saber_event_origin(event);
            let dir = saber_event_direction(event);
            let (effect, count) = match parm {
                16 => (hit_person, 6),
                3 => (hit_person_small, 1),
                2 => (hit_person_mid, 1),
                value if value != 0 => (hit_person, 3),
                _ => (hit_other, 1),
            };
            PreparedFxEvent::SaberHit {
                effect,
                count,
                origin,
                dir,
                bloodless,
            }
        }
        EntityEvent::EV_SABER_BLOCK => {
            // OpenJK: eventParm != 0 is saber-on-saber; zero is a projectile deflect.
            let origin = saber_event_origin(event);
            let saber = (event.parm != 0)
                .then(|| impact_saber_definition(saber_definitions, event, game, siege_classes))
                .flatten();
            let mut effect = if event.parm != 0 {
                "saber/saber_block.efx".to_owned()
            } else {
                "blaster/deflect.efx".to_owned()
            };
            if event.parm != 0 {
                if let Some((definition, second_style)) = saber.as_ref() {
                    if let Some(custom) = if *second_style {
                        definition.block_effect2.as_ref()
                    } else {
                        definition.block_effect.as_ref()
                    } {
                        effect.clone_from(custom);
                    }
                }
            }
            // OpenJK MP checks the selected saber's primary-style
            // SFL2_NO_CLASH_FLARE flag even when bladeStyle2 is active.
            let clash_flare = event.parm != 0
                && !saber
                    .as_ref()
                    .is_some_and(|(definition, _)| definition.no_clash_flare);
            PreparedFxEvent::SaberBlock {
                effect,
                origin,
                dir: saber_event_direction(event),
                clash_flare,
            }
        }
        EntityEvent::EV_SABER_CLASHFLARE => PreparedFxEvent::SaberClashFlare {
            origin: saber_event_origin(event),
        },
        EntityEvent::EV_MISSILE_HIT | EntityEvent::EV_MISSILE_MISS | EntityEvent::EV_MISSILE_MISS_METAL => {
            let dir = jka_movement::byte_to_dir(event.parm);
            let custom = state.field_i32("emplacedOwner").unwrap_or(0);
            let vehicle_weapon_index = state.field_i32("otherEntityNum2").unwrap_or(0);
            let flags = state.field_i32("eFlags").unwrap_or(0);
            let vehicle_pending = is_vehicle_projectile(flags, vehicle_weapon_index);
            let custom_requested = custom != 0 && !vehicle_pending;
            let custom_effect = if custom_requested { game.effect_qpath(custom) } else { None };
            let weapon = state.field_i32("weapon").unwrap_or(0);
            let alt = flags & EF_ALT_FIRING != 0;
            let charge = if alt { state.field_i32("generic1").unwrap_or(0) } else { 0 };
            PreparedFxEvent::MissileImpact {
                dir,
                custom_requested,
                custom_effect,
                vehicle_pending,
                vehicle_weapon_index,
                weapon,
                alt,
                charge,
            }
        }
        EntityEvent::EV_PLAYER_TELEPORT_IN | EntityEvent::EV_PLAYER_TELEPORT_OUT => {
            PreparedFxEvent::GroundEffect {
                name: "mp/spawn.efx",
                entity: i32::from(event.entity_num),
                position: event.position,
            }
        }
        EntityEvent::EV_BECOME_JEDIMASTER => PreparedFxEvent::GroundEffect {
            name: "mp/jedispawn.efx",
            entity: i32::from(event.entity_num),
            position: event.position,
        },
        EntityEvent::EV_CONC_ALT_IMPACT => {
            // Rings every 64 units along the shot, then the wall impact and the
            // borrowed disruptor alt-miss burst. (The beam trail itself needs
            // FX_ConcAltShot's line primitive and is not drawn.)
            let origin2 = super::entity_vec3(state, "origin2").unwrap_or([0.0; 3]);
            let mut shot_dir = super::entity_vec3(state, "angles").unwrap_or([0.0; 3]);
            let shot_dist = length3(shot_dir);
            if shot_dist > 0.0 {
                shot_dir = shot_dir.map(|v| v / shot_dist);
            }
            let ring_dir = super::entity_vec3(state, "angles2").unwrap_or([0.0; 3]);
            let dir = jka_movement::byte_to_dir(event.parm);
            let mut effects = Vec::new();
            let mut travelled = 0.0;
            // FX_ConcAltShot ends at the last ring `spot`, not at the impact.
            let mut last_spot = origin2;
            while travelled < shot_dist && effects.len() < 256 {
                let spot = std::array::from_fn(|i| origin2[i] + shot_dir[i] * travelled);
                effects.push(("concussion/alt_ring".to_owned(), spot, ring_dir));
                last_spot = spot;
                travelled += 64.0;
            }
            effects.push(("concussion/explosion".to_owned(), event.position, dir));
            effects.push(("disruptor/alt_miss".to_owned(), event.position, dir));
            const BRIGHT: [f32; 3] = [0.75, 0.5, 1.0];
            let beams = vec![
                BeamSpec { start: origin2, end: last_spot, size1: 0.1, size2: 10.0, kill_time: 175, rgb: WHITE, shader: "gfx/effects/blueLine" },
                BeamSpec { start: origin2, end: last_spot, size1: 0.1, size2: 7.0, kill_time: 150, rgb: BRIGHT, shader: "gfx/misc/whiteline2" },
            ];
            PreparedFxEvent::PlayEffects { effects, beams, status: "FX_CONC_ALT_IMPACT" }
        }
        EntityEvent::EV_DISRUPTOR_MAIN_SHOT | EntityEvent::EV_DISRUPTOR_SNIPER_SHOT => {
            // The reference starts the beam at the shooter's weapon muzzle bolt
            // (first person: last frame's flash point); the server's origin2 is
            // the muzzle it fired from, used here for every viewpoint.
            let start = super::entity_vec3(state, "origin2").unwrap_or([0.0; 3]);
            let end = event.position;
            let beams = if event.event == EntityEvent::EV_DISRUPTOR_MAIN_SHOT {
                // FX_DisruptorMainShot (cg_disruptorMainTime default 150).
                vec![BeamSpec { start, end, size1: 0.1, size2: 6.0, kill_time: 150, rgb: WHITE, shader: "gfx/effects/redLine" }]
            } else {
                // FX_DisruptorAltShot (cg_disruptorAltTime default 175); shouldtarget = full charge.
                let mut beams = vec![BeamSpec { start, end, size1: 0.1, size2: 10.0, kill_time: 175, rgb: WHITE, shader: "gfx/effects/redLine" }];
                if state.field_i32("shouldtarget").unwrap_or(0) != 0 {
                    beams.push(BeamSpec { start, end, size1: 0.1, size2: 7.0, kill_time: 175, rgb: [0.8, 0.7, 0.0], shader: "gfx/misc/whiteline2" });
                }
                beams
            };
            PreparedFxEvent::PlayEffects { effects: Vec::new(), beams, status: "FX_DISRUPTOR_BEAM" }
        }
        EntityEvent::EV_DISRUPTOR_SNIPER_MISS | EntityEvent::EV_DISRUPTOR_HIT => {
            let dir = jka_movement::byte_to_dir(event.parm);
            let weapon = state.field_i32("weapon").unwrap_or(0) != 0;
            let name = match (event.event, weapon) {
                (EntityEvent::EV_DISRUPTOR_SNIPER_MISS, true) | (EntityEvent::EV_DISRUPTOR_HIT, false) => "disruptor/wall_impact",
                (EntityEvent::EV_DISRUPTOR_SNIPER_MISS, false) => "disruptor/alt_miss",
                _ => "disruptor/flesh_impact",
            };
            PreparedFxEvent::PlayEffects {
                effects: vec![(name.to_owned(), event.position, dir)],
                beams: Vec::new(),
                status: "FX_DISRUPTOR_IMPACT",
            }
        }
        EntityEvent::EV_DEBRIS => prepare_chunks(event, game),
        EntityEvent::EV_GIB_PLAYER => PreparedFxEvent::Gibs {
            origin: event.position,
            seed: (event.receive_sequence as u32) ^ (event.server_time as u32).rotate_left(5),
        },
        EntityEvent::EV_GLASS_SHATTER => {
            let entity = state.field_i32("genericenemyindex").unwrap_or(-1);
            let model = u16::try_from(entity)
                .ok()
                .and_then(|number| game.entity_state(number))
                .and_then(|glass| usize::try_from(glass.field_i32("modelindex").unwrap_or(0)).ok());
            PreparedFxEvent::GlassBreak { model }
        }
        EntityEvent::EV_MISC_MODEL_EXP => {
            // CG_MiscModelExplosion: effects scattered through the breakable's bbox.
            let maxs = super::entity_vec3(state, "origin2").unwrap_or([0.0; 3]);
            let mins = super::entity_vec3(state, "angles2").unwrap_or([0.0; 3]);
            let size = state.field_i32("time").unwrap_or(0);
            let chunk_type = event.parm;
            // (effect, optional second effect, base chunk count)
            let (effect, effect2, base): (&str, Option<&str>, i32) = match chunk_type {
                1 => ("chunks/glassbreak", None, 5),
                6 => ("chunks/glassbreak", Some("chunks/metalexplode"), 5),
                2 | 3 => ("chunks/sparkexplode", None, 5),
                0 | 7 | 10 | 11 | 14 => ("chunks/metalexplode", None, 2),
                12 => ("chunks/grateexplode", None, 8),
                13 => ("chunks/ropebreak", None, 20),
                15 | 4 | 5 | 9 | 16 => (if size == 2 { "chunks/rockbreaklg" } else { "chunks/rockbreakmed" }, None, 13),
                _ => return PreparedFxEvent::None,
            };
            let count = (base + 7 * size).clamp(0, 128);
            let mut rng = (event.receive_sequence as u32).wrapping_mul(0x9E37_79B1) | 1;
            let mut next = move || {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                (rng >> 8) as f32 / (1u32 << 24) as f32
            };
            let mid: [f32; 3] = std::array::from_fn(|i| (mins[i] + maxs[i]) * 0.5);
            let mut effects = Vec::with_capacity(count as usize);
            for _ in 0..count {
                let org: [f32; 3] = std::array::from_fn(|i| {
                    let r = next() * 0.8 + 0.1;
                    r * mins[i] + (1.0 - r) * maxs[i]
                });
                let dir = normalize_or_up([org[0] - mid[0], org[1] - mid[1], org[2] - mid[2]]);
                let name = match effect2 {
                    Some(second) if next() >= 0.5 => second,
                    _ => effect,
                };
                effects.push((name.to_owned(), org, dir));
            }
            PreparedFxEvent::PlayEffects { effects, beams: Vec::new(), status: "FX_MISC_MODEL_EXPLOSION" }
        }
        EntityEvent::EV_PLAY_EFFECT => {
            // TaystJK CG_EntityEvent uses the temporary entity's evaluated
            // position (CG_CheckEvents / cent->lerpOrigin), not es->origin.
            // G_PlayEffect sends water-entry splashes as ET_EVENTS entities:
            // their surface hit is in pos.trBase, while es->origin is zero.
            // event.position already evaluates that trajectory at server_time.
            let mut dir = super::entity_vec3(state, "angles").unwrap_or([0.0; 3]);
            if dir == [0.0; 3] { dir[1] = 1.0; }
            if event.parm == EFFECT_EXPLOSION_DEMP2ALT {
                return PreparedFxEvent::Demp2AltDetonate {
                    origin: event.position,
                    dir,
                    size: state.field_i32("weapon").unwrap_or(0),
                };
            }
            PreparedFxEvent::PlayEffect {
                name: play_effect_type(event.parm),
                origin: event.position,
                dir,
            }
        }
        EntityEvent::EV_PLAY_EFFECT_ID | EntityEvent::EV_PLAY_PORTAL_EFFECT_ID => {
            let mut dir = angles_to_axis(super::entity_vec3(state, "angles").unwrap_or([0.0; 3]))[0];
            if dir == [0.0; 3] { dir[1] = 1.0; }
            PreparedFxEvent::PlayEffectId {
                name: game.effect_qpath(event.parm),
                origin: event.position,
                dir,
            }
        }
        _ => PreparedFxEvent::None,
    }
}

// TaystJK codemp/cgame/cg_effects.c CG_GibPlayer/CG_LaunchGib:
// mode 1: one skull or brain; mode 2: that first part plus the following
// *ordered* nine parts (the second leg is intentional). Only the blood
// rendering differs: fragments use Ninja droplets and surface ink, not Q3
// bloodTrail/bloodMark. MD3 paths are inherited, not synthesized assets.
/// Same contact cadence as player fluid displacement; each grounded sample
/// lays one smear stroke and feeds the original movement brush.
pub(super) const GIB_SMEAR_INTERVAL_MS: i32 = 33;
pub(super) const GIB_BLEED_INTERVAL_MS: i32 = 400;
pub(super) const GIB_BLEED_DURATION_MS: i32 = 1600;
pub(super) const GIB_GROUND_BLEED_DURATION_MS: i32 = 10_000;
pub(super) const CORPSE_GROUND_BLEED_DURATION_MS: i32 = 18_000;
/// Fresh smear stroke widths; they narrow to a quarter as the part dries.
pub(super) const GIB_SMEAR_WIDTH_CM: f32 = 28.0;
pub(super) const CORPSE_SMEAR_WIDTH_CM: f32 = 22.0;

/// Finite contact pigment supply: smaller marks as the fragment/corpse ages.
/// Fluid displacement continues even after it runs dry.
pub(super) fn ground_deposit_size_cm(age_ms: i32, duration_ms: i32, fresh_cm: f32) -> f32 {
    if age_ms >= duration_ms || duration_ms <= 0 { return 0.0; }
    let remaining = 1.0 - age_ms.max(0) as f32 / duration_ms as f32;
    fresh_cm * (0.25 + 0.75 * remaining)
}
fn gib_specs(origin: [f32; 3], seed: u32, mode: u8) -> Vec<ChunkSpec> {
    if mode == 0 || mode == 3 { return Vec::new(); }
    const GIB_VELOCITY: f32 = 250.0;
    const GIB_JUMP: f32 = 250.0;
    let mut rng = SmallRng::new(seed);
    let first = if rng.irand(0, 1) != 0 { "skull" } else { "brain" };
    let mut models = vec![first];
    if mode >= 2 {
        models.extend(["abdomen", "arm", "chest", "fist", "foot", "forearm", "intestine", "leg", "leg"]);
    }
    models.into_iter().map(|model| ChunkSpec {
        dynamic_gib: None,
        qpath: format!("models/gibs/{model}.md3"),
        origin,
        velocity: [
            rng.range(-1.0, 1.0) * GIB_VELOCITY,
            rng.range(-1.0, 1.0) * GIB_VELOCITY,
            GIB_JUMP + rng.range(-1.0, 1.0) * GIB_VELOCITY,
        ],
        angles: [0.0; 3],
        angle_velocity: [0.0; 3],
        // Double the original TaystJK 5–8 s lifetime: 10–16 s, in both
        // legacy trajectories and Rapier-promoted gib bodies.
        life_ms: 2 * (5000 + (rng.range(0.0, 1.0) * 3000.0) as i32),
        bounce_factor: 0.6,
        scale: 1.0,
    }).collect()
}

#[derive(Clone, Copy, Debug)]
pub struct DynamicGibRequest {
    pub entity: u16,
    pub origin: [f32; 3],
    pub seed: u32,
    pub time: i32,
}

pub fn dynamic_gib_specs(
    pieces: Vec<([f32; 3], super::player_presenter::DynamicGib)>, seed: u32,
) -> Vec<ChunkSpec> {
    let mut rng = SmallRng::new(seed);
    pieces.into_iter().map(|(origin, piece)| ChunkSpec {
        qpath: String::new(), // typed Ghoul2 payload; never looked up in the VFS
        dynamic_gib: Some(piece),
        origin,
        velocity: [rng.range(-250.0, 250.0), rng.range(-250.0, 250.0), 250.0 + rng.range(-250.0, 250.0)],
        angles: [0.0; 3],
        angle_velocity: [rng.range(-180.0, 180.0), rng.range(-180.0, 180.0), rng.range(-180.0, 180.0)],
        life_ms: 2 * (5000 + (rng.range(0.0, 1.0) * 3000.0) as i32),
        bounce_factor: 0.6,
        scale: 1.0,
    }).collect()
}

/// CG_Chunks: the LE_FRAGMENT spray for a broken brush/model (material_t in
/// `trickedentindex`). Glass, sparks, grates and rope only play effects/sounds.
fn prepare_chunks(event: &PresentationEvent, game: &ClientGameState) -> PreparedFxEvent {
    let state = &event.state;
    let chunk_type = state.field_i32("trickedentindex").unwrap_or(8);
    let num_chunks = state.field_i32("eventParm").unwrap_or(0).clamp(0, MAX_CHUNKS as i32);
    let (speed_mod, has_models) = match chunk_type {
        4 | 5 | 9 | 15 | 16 => (0.5, true),
        0 | 3 | 7 | 10 => (0.8, true),
        6 | 11 | 14 => (1.0, true),
        _ => (1.0, false), // MAT_GLASS, ELECTRICAL, GRATE1, ROPE, NONE
    };
    if !has_models || num_chunks == 0 {
        return PreparedFxEvent::None;
    }
    let custom = state.field_i32("modelindex").unwrap_or(0);
    let custom_model = (custom > 0).then(|| game.model_qpath(custom)).flatten();
    let origin = super::entity_vec3(state, "origin").unwrap_or(event.position);
    let mins = super::entity_vec3(state, "angles2").unwrap_or([0.0; 3]);
    let maxs = super::entity_vec3(state, "origin2").unwrap_or([0.0; 3]);
    let speed = state.field_f32("speed").unwrap_or(0.0);
    let mut base_scale = state.field_f32("apos.trBase[0]").unwrap_or(0.0);
    if base_scale <= 0.0 || base_scale.is_nan() {
        base_scale = 1.0;
    }
    let mut rng = SmallRng::new((event.receive_sequence as u32) ^ (event.server_time as u32).rotate_left(11));
    let mut specs = Vec::with_capacity(num_chunks as usize);
    for _ in 0..num_chunks {
        let family = match chunk_type {
            7 => "metal/metal1",
            9 => "rock/rock1",
            5 => "rock/rock2",
            4 => "rock/rock3",
            16 => if rng.irand(0, 1) != 0 { "rock/rock1" } else { "rock/rock3" },
            15 => "metal/wmetal1",
            11 => "crate/crate1",
            14 => "crate/crate2",
            10 => if rng.irand(0, 1) != 0 { "metal/metal2" } else { "metal/metal1" },
            _ => "metal/metal2", // METAL, ELEC_METAL, GLASS_METAL
        };
        let qpath = custom_model
            .clone()
            .unwrap_or_else(|| format!("models/chunks/{family}_{}.md3", rng.irand(1, 4)));
        let spot: [f32; 3] = std::array::from_fn(|i| {
            let r = rng.range(0.0, 1.0) * 0.8 + 0.1;
            r * mins[i] + (1.0 - r) * maxs[i]
        });
        let dir = normalize_or_up([spot[0] - origin[0], spot[1] - origin[1], spot[2] - origin[2]]);
        let chunk_speed = rng.range(speed * 0.5, speed * 1.25) * speed_mod;
        let angles = [rng.range(0.0, 360.0), rng.range(0.0, 360.0), rng.range(0.0, 360.0)];
        let spin = rng.range(0.0, 1.0) * 600.0 + 200.0;
        specs.push(ChunkSpec {
            dynamic_gib: None,
            qpath,
            origin: spot,
            velocity: dir.map(|c| c * chunk_speed),
            angles,
            angle_velocity: [rng.range(-1.0, 1.0) * spin, rng.range(-1.0, 1.0) * spin, 0.0],
            life_ms: 1300 + (rng.range(0.0, 1.0) * 900.0) as i32,
            bounce_factor: 0.2 + rng.range(0.0, 1.0) * 0.2,
            scale: rng.range(base_scale * 0.75, base_scale * 1.25),
        });
    }
    PreparedFxEvent::Chunks(specs)
}

/// CG_GlassShatter + CG_DoGlass. Prefer the actual authored brush-model quad
/// (R_GetBModelVerts), including inclined panes. Only old maps without a usable
/// planar quad use the bounds fallback; never substitute another entity's face.
fn glass_shards(
    event: &PresentationEvent,
    model: Option<usize>,
    bounds: &[([f32; 3], [f32; 3])],
    faces: &[Option<[[f32; 3]; 4]>],
) -> Vec<ShardSpec> {
    let state = &event.state;
    let dmg_pt = super::entity_vec3(state, "origin").unwrap_or(event.position);
    let dmg_dir = super::entity_vec3(state, "angles").unwrap_or([0.0; 3]);
    let dmg_radius = state.field_i32("trickedentindex").unwrap_or(0) as f32;
    let max_shards = state.field_i32("pos.trTime").unwrap_or(0).max(0) as usize;

    // The glass entity's own model, else the smallest inline model around the damage point.
    let by_entity = model.filter(|index| *index > 0 && *index < bounds.len());
    let by_point = || {
        bounds.iter().enumerate().skip(1) // model 0 is the world
            .filter(|(_, (mins, maxs))| (0..3).all(|i| dmg_pt[i] >= mins[i] - 16.0 && dmg_pt[i] <= maxs[i] + 16.0))
            .min_by(|(_, a), (_, b)| {
                let volume = |(mins, maxs): &([f32; 3], [f32; 3])| (0..3).map(|i| maxs[i] - mins[i]).product::<f32>();
                volume(a).total_cmp(&volume(b))
            })
            .map(|(index, _)| index)
    };
    let Some(model_index) = by_entity.or_else(by_point) else {
        return Vec::new();
    };
    let (mins, maxs) = bounds[model_index];

    let verts = faces.get(model_index).copied().flatten().unwrap_or_else(|| {
        // Conservative fallback for maps whose BSP model has no 4-vertex
        // planar surface. Normal maps use the authored pane, not this box.
        let extent: [f32; 3] = std::array::from_fn(|i| maxs[i] - mins[i]);
        let thin = (0..3).min_by(|&a, &b| extent[a].total_cmp(&extent[b])).unwrap_or(0);
        let (u, v) = match thin { 0 => (1, 2), 1 => (0, 2), _ => (0, 1) };
        let corner = |x: f32, y: f32| {
            let mut p = [0.0; 3];
            p[thin] = (mins[thin] + maxs[thin]) * 0.5;
            p[u] = x;
            p[v] = y;
            p
        };
        [corner(mins[u], mins[v]), corner(maxs[u], mins[v]),
         corner(maxs[u], maxs[v]), corner(mins[u], maxs[v])]
    });
    // CG_CalcHeightWidth: mean perpendicular distances to the two opposed
    // edges, rather than the XYZ AABB dimensions (wrong for angled glass).
    let distance_to_edge = |a: [f32; 3], b: [f32; 3]| -> f32 {
        let base: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let len2 = base.iter().map(|v| v * v).sum::<f32>();
        if len2 <= f32::EPSILON { return 0.0; }
        let cross = [
            base[1] * a[2] - base[2] * a[1],
            base[2] * a[0] - base[0] * a[2],
            base[0] * a[1] - base[1] * a[0],
        ];
        (cross.iter().map(|v| v * v).sum::<f32>() / len2).sqrt()
    };
    let delta = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|i| b[i] - a[i])
    };
    let edge_distance = |line: [f32; 3], point: [f32; 3]| -> f32 {
        distance_to_edge(delta(verts[0], point), line)
    };
    let width = (edge_distance(delta(verts[0], verts[3]), verts[1])
        + edge_distance(delta(verts[0], verts[3]), verts[2])) * 0.5;
    let height = (edge_distance(delta(verts[0], verts[1]), verts[2])
        + edge_distance(delta(verts[0], verts[1]), verts[3])) * 0.5;
    if width <= f32::EPSILON || height <= f32::EPSILON { return Vec::new(); }

    let mut rng = SmallRng::new((event.receive_sequence as u32) ^ (event.server_time as u32).rotate_left(7));
    let mut off_x = [[0.0f32; 20]; 20];
    let mut off_z = [[0.0f32; 20]; 20];
    for i in 0..20 {
        for t in 0..20 {
            off_x[t][i] = rng.range(-1.0, 1.0) * 0.03;
            off_z[i][t] = rng.range(-1.0, 1.0) * 0.03;
        }
    }

    const TIME_DECAY_SLOW: f32 = 0.1;
    const TIME_DECAY_MED: f32 = 0.04;
    const TIME_DECAY_FAST: f32 = 0.009;
    let (step_height, mx_height, time_decay) = if height < 100.0 {
        (0.2, 5, TIME_DECAY_SLOW)
    } else if height > 220.0 {
        (0.05, 20, TIME_DECAY_FAST)
    } else {
        (0.1, 10, TIME_DECAY_MED)
    };
    let step_width = (0.25 - width * 0.0002).max(0.01);
    let mx_width = ((width * 0.2) as i32).max(5);
    let time_decay = (time_decay + TIME_DECAY_FAST) * 0.5;

    let offx = |i: i32, t: i32| off_x[i.rem_euclid(20) as usize][t.rem_euclid(20) as usize];
    let offz = |t: i32, i: i32| off_z[t.rem_euclid(20) as usize][i.rem_euclid(20) as usize];
    let bilerp = |uv: [f32; 2]| -> [f32; 3] {
        // CG_CalcBiLerp: rows (v0,v1) and (v3,v2), mixed by uv[1].
        std::array::from_fn(|axis| {
            let bottom = verts[0][axis] * (1.0 - uv[0]) + verts[1][axis] * uv[0];
            let top = verts[3][axis] * (1.0 - uv[0]) + verts[2][axis] * uv[0];
            bottom * (1.0 - uv[1]) + top * uv[1]
        })
    };

    let mut specs = Vec::new();
    let mut z = 0.0f32;
    let mut i = 0i32;
    'rows: while z < 1.0 {
        let mut x = 0.0f32;
        let mut t = 0i32;
        while x < 1.0 {
            let jitter_x = |t_index: i32, i_index: i32, base: f32| {
                if t_index > 0 && t_index < mx_width { base - offx(i_index, t_index) } else { base }
            };
            let jitter_z = |t_index: i32, i_index: i32, base: f32| {
                if i_index > 0 && i_index < mx_height { base - offz(t_index, i_index) } else { base }
            };
            let uv = [
                [jitter_x(t, i, x), jitter_z(t, i, z)],
                [jitter_x(t + 1, i, x) + step_width, jitter_z(t + 1, i, z)],
                [jitter_x(t + 1, i + 1, x) + step_width, jitter_z(t + 1, i + 1, z) + step_height],
                [jitter_x(t, i + 1, x), jitter_z(t, i + 1, z) + step_height],
            ];
            let sub: [[f32; 3]; 4] = uv.map(bilerp);

            let mut dif = (0..3).map(|k| (sub[0][k] - dmg_pt[k]).powi(2)).sum::<f32>() * time_decay
                - rng.range(0.0, 1.0) * 32.0;
            dif -= dmg_radius * dmg_radius;
            let (stick, delay_ms) = if dif > 1.0 {
                (true, (dif + rng.range(0.0, 1.0) * 200.0) as i32)
            } else {
                (false, 0)
            };

            // CG_DoGlassQuad.
            let mut velocity = [rng.range(-12.0, 12.0), rng.range(-12.0, 12.0), -1.0];
            if !stick {
                for k in 0..3 {
                    velocity[k] += 0.3 * dmg_dir[k];
                }
            }
            specs.push(ShardSpec {
                positions: sub,
                uvs: uv,
                velocity,
                accel_z: -(600.0 + rng.range(0.0, 1.0) * 100.0),
                rotation: [rng.range(-40.0, 40.0), rng.range(-40.0, 40.0)],
                bounce: rng.range(0.0, 1.0) * 0.2 + 0.15,
                delay_ms,
            });
            if max_shards != 0 && specs.len() >= max_shards {
                break 'rows;
            }
            x += step_width;
            t += 1;
        }
        z += step_height;
        i += 1;
    }
    specs
}

fn saber_trail_rgb(color: i32) -> [u8; 3] {
    if let Some(rgb) = custom_saber_rgb(color) {
        return rgb;
    }
    match color {
        0 => [255, 0, 0],
        1 => [255, 64, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 64, 255],
        5 => [220, 0, 255],
        _ => [0, 64, 255],
    }
}

impl Drop for WeaponFx {
    fn drop(&mut self) {
        let _ = self.worker_tx.send(FxWorkerCommand::Shutdown);
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}

/// q_math.c PerpendicularVector: the axis `src` is least aligned with,
/// projected onto the plane across `src`.
fn perpendicular3(src: [f32; 3]) -> [f32; 3] {
    let mut pos = 0;
    let mut smallest = 1.0_f32;
    for (i, component) in src.iter().enumerate() {
        if component.abs() < smallest {
            smallest = component.abs();
            pos = i;
        }
    }
    let mut unit = [0.0; 3];
    unit[pos] = 1.0;
    let d = dot3(src, unit) / dot3(src, src);
    normalize3(sub3(unit, scale3(src, d)))
}

/// q_math.c RotatePointAroundVector: `point` turned `degrees` counterclockwise
/// (right-handed) about the unit vector `dir`.
fn rotate_about3(point: [f32; 3], dir: [f32; 3], degrees: f32) -> [f32; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    add3(
        add3(scale3(point, cos), scale3(cross3(dir, point), sin)),
        scale3(dir, dot3(dir, point) * (1.0 - cos)),
    )
}

fn normalize_or_up(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length == 0.0 { [0.0, 0.0, 1.0] } else { v.map(|c| c / length) }
}

fn scale_axis(axis: [[f32; 3]; 3], scale: f32) -> [[f32; 3]; 3] {
    axis.map(|row| row.map(|value| value * scale))
}

/// The Rapier debris body starts with the exact rendered LE_FRAGMENT basis.
pub fn rapier_debris_axis(angles: [f32; 3]) -> [[f32; 3]; 3] {
    angles_to_axis(angles)
}

pub fn angles_to_axis(angles: [f32; 3]) -> [[f32; 3]; 3] {
    let (sp, cp) = angles[0].to_radians().sin_cos();
    let (sy, cy) = angles[1].to_radians().sin_cos();
    let (sr, cr) = angles[2].to_radians().sin_cos();
    [
        [cp * cy, cp * sy, -sp],
        [sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, sr * cp],
        [cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saber_wall_sound_cooldown_owner_follows_game() {
        let blade = |entity_num, saber_num, blade_num| SaberTrailKey { entity_num, saber_num, blade_num };
        let (a, b, other) = (blade(7, 0, 0), blade(7, 0, 1), blade(8, 0, 0));
        // JK2 (MVSDK cent->saberHitWallSoundDebounceTime): one per player.
        let mut last = HashMap::new();
        let jk2 = |key| saber_wall_sound_debounce_key(key, true);
        assert!(saber_wall_sound_due(&mut last, jk2(a), 1_000));
        assert!(!saber_wall_sound_due(&mut last, jk2(b), 1_000));
        assert!(!saber_wall_sound_due(&mut last, jk2(a), 1_099));
        assert!(saber_wall_sound_due(&mut last, jk2(other), 1_099));
        assert!(saber_wall_sound_due(&mut last, jk2(b), 1_100));
        assert!(!saber_wall_sound_due(&mut last, jk2(a), 1_100));
        // A rewound clock stays quiet until reset (begin_frame/reset_for_seek).
        assert!(!saber_wall_sound_due(&mut last, jk2(a), 900));
        last.clear();
        assert!(saber_wall_sound_due(&mut last, jk2(a), 900));
        // JKA (TaystJK blade[b].hitWallDebounceTime): one per blade.
        let mut last = HashMap::new();
        let jka = |key| saber_wall_sound_debounce_key(key, false);
        assert!(saber_wall_sound_due(&mut last, jka(a), 1_000));
        assert!(saber_wall_sound_due(&mut last, jka(b), 1_000));
        assert!(!saber_wall_sound_due(&mut last, jka(a), 1_099));
        assert!(saber_wall_sound_due(&mut last, jka(a), 1_100));
    }

    #[test]
    fn saber_wall_sound_uses_shared_non_entity_weapon_channel() {
        // Both MVSDK and TaystJK: S_StartSound(endpos, -1, CHAN_WEAPON, ...).
        let sound = saber_wall_contact_sound([1.0, 2.0, 3.0], 2);
        assert_eq!((sound.entity, sound.channel), (1023, 2));
        assert_eq!(sound.qpath, "sound/weapons/saber/saberhitwall2.wav");
    }

    #[test]
    fn taystjk_charge_states_shaders_and_camera_shake() {
        for (weapon, state, shader, scale) in [
            (WP_BRYAR_PISTOL, WEAPON_CHARGING_ALT, "gfx/effects/bryarFrontFlash", 1.0),
            (WP_BRYAR_OLD, WEAPON_CHARGING_ALT, "gfx/effects/bryarFrontFlash", 1.0),
            (WP_BOWCASTER, WEAPON_CHARGING, "gfx/effects/greenFrontFlash", 1.0),
            (WP_DEMP2, WEAPON_CHARGING_ALT, "gfx/misc/lightningFlash", 1.75),
        ] {
            let effect = weapon_charge(weapon, state, 5_000, 5_500).unwrap();
            assert_eq!(effect.shader, shader);
            assert_eq!(effect.scale, scale);
            assert!((effect.progress - 0.5).abs() < 1.0e-6);
            assert_eq!(weapon_charge_shake(weapon, state, 5_000, 5_500), Some(0.15));
            assert_eq!(weapon_charge_shake(weapon, state, 5_000, 6_500), Some(0.2));
            assert_eq!(weapon_charge(weapon, state, 5_000, 4_900).unwrap().progress, 0.0);
        }
        assert!(weapon_charge(WP_BLASTER, WEAPON_CHARGING, 0, 2_000).is_none());
        assert!(weapon_charge(WP_BOWCASTER, WEAPON_CHARGING_ALT, 0, 2_000).is_none());
        assert!(weapon_charge(WP_BRYAR_PISTOL, WEAPON_CHARGING, 0, 2_000).is_none());
        assert!(weapon_charge(WP_DEMP2, WEAPON_CHARGING, 0, 2_000).is_none());
        assert!(weapon_charge(WP_BRYAR_PISTOL, 0, 0, 2_000).is_none());
    }

    #[test]
    fn taystjk_charge_sprite_is_immediate_muzzle_attached_and_not_emitted_idle() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.begin_frame(5_500);
        let muzzle = [12.0, -5.0, 24.0];
        fx.weapon_charge_sprite(muzzle, WP_BOWCASTER, WEAPON_CHARGING, 5_000);
        assert_eq!(fx.immediate_draws.len(), 1);
        match &fx.immediate_draws[0] {
            FxDraw::Sprite { origin, radius, rotation, rgba, shader, .. } => {
                assert_eq!(*origin, muzzle);
                assert_eq!(shader.as_ref(), "gfx/effects/greenFrontFlash");
                assert!((1.5..3.0).contains(radius));
                assert!((0.0..360.0).contains(rotation));
                assert_eq!(*rgba, [255, 255, 255, 179]);
            }
            other => panic!("expected sprite, got {other:?}"),
        }
        fx.weapon_charge_sprite(muzzle, WP_BOWCASTER, 0, 5_000);
        assert_eq!(fx.immediate_draws.len(), 1, "idle must not spawn a charge glow");
    }

    #[test]
    fn zero_delay_map_runner_uses_worker_cadence_without_throttling_authored_delay() {
        assert_eq!(fx_runner_cadence_ms(0, 15), 66);
        assert_eq!(fx_runner_cadence_ms(0, 250), 4);
        assert_eq!(fx_runner_cadence_ms(25, 15), 25);
        assert_eq!(fx_runner_cadence_ms(0, crate::fx::FX_FPS_LEGACY_JKA), 1);
    }

    #[test]
    fn fx_sprite_interpolation_tracks_ids_and_smooths_birth_death() {
        let sprite = |x: f32| FxDraw::Sprite {
            shader_time: 0.0, origin: [x, 0.0, 0.0], radius: 5.0,
            rotation: 0.0, rgba: [255, 255, 255, 200], shader: "steam".into(),
        };
        let previous: HashMap<u64, FxDraw> = [(10, sprite(0.0)), (11, sprite(2.0))].into();
        let mut frame = FxFrame::default();
        frame.particle_draw_ids = vec![(0, 10), (1, 12)];
        let shared = std::sync::Arc::new(vec![sprite(10.0), sprite(7.0)]);
        interpolate_fx_particles(&mut frame, &shared, &previous, 0.5);
        frame.shared_draws = Some(shared);
        let draws = crate::fx::system::FxDrawStream::from_frame(frame);
        assert_eq!(draws.len(), 3);
        let FxDraw::Sprite { origin, rgba, .. } = draws.get(0).unwrap() else { panic!() };
        assert_eq!(origin[0], 5.0);
        assert_eq!(rgba[3], 200);
        let FxDraw::Sprite { rgba, .. } = draws.get(1).unwrap() else { panic!() };
        assert_eq!(rgba[3], 100, "newborn fades in over one FX tick");
        let FxDraw::Sprite { rgba, .. } = draws.get(2).unwrap() else { panic!() };
        assert_eq!(rgba[3], 100, "expired particle fades out over one FX tick");
    }

    #[test]
    fn async_fx_snapshot_keeps_draws_but_consumes_one_shot_events() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.time = 1000;
        fx.next_fx_tick_time = Some(2000.0); // no worker submission in this test
        std::sync::Arc::make_mut(&mut fx.cached_fx_draws).push(FxDraw::Line {
            start: [0.0; 3], end: [1.0, 2.0, 3.0], width: 1.0,
            rgba: [255; 4], shader: "gfx/test".into(),
        });
        fx.cached_fx_tick.sounds.push(FxSound::auto([0.0; 3], "sound/test.wav".to_owned()));
        let first = fx.end_async_fx_tick(None);
        assert_eq!(first.shared_draws.as_ref().unwrap().len(), 1);
        assert_eq!(first.sounds.len(), 1);
        let second = fx.end_async_fx_tick(None);
        assert_eq!(second.shared_draws.as_ref().unwrap().len(), 1, "continuous visual persists until next FX tick");
        assert!(std::sync::Arc::ptr_eq(first.shared_draws.as_ref().unwrap(), second.shared_draws.as_ref().unwrap()),
            "presentation frames must share the worker geometry");
        assert!(second.sounds.is_empty(), "one-shot sound must never replay");
    }

    #[test]
    fn profile_saber_respects_no_blade_and_no_dlight_independently() {
        let blade = PlayerFxRequest::SaberBlade {
            origin: [1.0, 2.0, 3.0], direction: [1.0, 0.0, 0.0],
            length: 40.0, length_max: 40.0, radius: 3.0, color: 0,
            entity_alpha: 1.0, entity_num: 0, saber_num: 0, blade_num: 0,
            saber_move: 0, torso_anim: 0, saber_in_flight: false,
            trail_style: 0, num_blades: 1,
            no_blade: false, no_dlight: false, no_wall_marks: false,
        };
        let mut rng = Rng::new(1234);
        assert!(!profile_saber_blade_draws_for_request(&blade, false, 0, 0, &mut rng).is_empty());
        assert!(!profile_saber_blade_draws_for_request(&blade, true, 0, 0, &mut rng).is_empty());
        assert!(profile_saber_light_allowed(&blade));

        let mut hidden = blade.clone();
        if let PlayerFxRequest::SaberBlade { no_blade, .. } = &mut hidden { *no_blade = true; }
        for modern in [false, true] {
            assert!(profile_saber_blade_draws_for_request(&hidden, modern, 0, 0, &mut rng).is_empty(),
                "Profile must honor noBlade in both its classic and modern shader paths");
        }
        assert!(profile_saber_light_allowed(&hidden),
            "TaystJK noBlade must not implicitly set noDlight for a single blade");

        let mut dark = blade.clone();
        if let PlayerFxRequest::SaberBlade { no_dlight, .. } = &mut dark { *no_dlight = true; }
        assert!(!profile_saber_blade_draws_for_request(&dark, false, 0, 0, &mut rng).is_empty(),
            "noDlight alone must not remove the visible blade");
        assert!(!profile_saber_light_allowed(&dark));
        let mut fully_hidden = hidden.clone();
        if let PlayerFxRequest::SaberBlade { no_dlight, .. } = &mut fully_hidden { *no_dlight = true; }
        assert!(profile_saber_blade_draws_for_request(&fully_hidden, false, 0, 0, &mut rng).is_empty());
        assert!(!profile_saber_light_allowed(&fully_hidden));

        let mut hidden_staff = hidden;
        if let PlayerFxRequest::SaberBlade { num_blades, .. } = &mut hidden_staff { *num_blades = 3; }
        assert!(!profile_saber_light_allowed(&hidden_staff),
            "TaystJK CG_DoSaberLight also suppresses hidden multi-blade light");
        let mut black = blade;
        if let PlayerFxRequest::SaberBlade { color, .. } = &mut black { *color = SABER_BLACK; }
        assert!(!profile_saber_light_allowed(&black),
            "Black single blades have no stock saber dlight");
    }

    #[test]
    fn projected_efx_marks_respect_world_geometry_count_and_lifetime() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        let tris = [
            ([[ -100.0, -100.0, 0.0 ], [100.0, -100.0, 0.0], [100.0, 100.0, 0.0]], [0.0, 0.0, 1.0]),
            ([[ -100.0, -100.0, 0.0 ], [100.0, 100.0, 0.0], [-100.0, 100.0, 0.0]], [0.0, 0.0, 1.0]),
        ];
        fx.set_mark_surfaces(Some(std::sync::Arc::new(jka_assets::bsp::MarkSurfaces::from_world_triangles(tris))));
        fx.set_mark_count(1);
        fx.begin_frame(1000);
        let mark = |x: f32| FxDecalSpawn {
            origin: [x, 0.0, 0.0], normal: [0.0, 0.0, 1.0],
            radius: 8.0, rotation: 0.0, shader: "gfx/damage/bullet_mrk".to_owned(),
            rgba: [255, 255, 255, 255], life_ms: 10_000, class: FxClass::General, ghoul2: false,
        };
        fx.spawn_efx_mark(mark(0.0));
        assert_eq!(fx.efx_world_marks.len(), 1, "markable BSP receives the decal");
        assert!(!fx.efx_world_marks[0].indices.is_empty());
        fx.spawn_efx_mark(mark(25.0));
        assert_eq!(fx.efx_world_marks.len(), 1, "oldest decal recycled at r_markcount");
        assert!(fx.efx_world_marks[0].positions.iter().all(|p| p[0] > 15.0));
        fx.set_mark_count(0);
        assert!(fx.efx_world_marks.is_empty());
        fx.spawn_efx_mark(mark(0.0));
        assert!(fx.efx_world_marks.is_empty(), "zero disables wall decals");
    }

    #[test]
    fn vehicle_missiles_use_vwp_indices_not_effect_configstrings() {
        // From the TaystJK oktry2.dm_26 fighter shot: flags=2048, otherEntityNum2=1.
        assert!(is_vehicle_projectile(2048, 1));
        assert!(is_vehicle_projectile(2048 | EF_ALT_FIRING, 2));
        assert!(!is_vehicle_projectile(0, 1));
        assert!(!is_vehicle_projectile(EF_JETPACK_ACTIVE, 0));
        assert!(!is_vehicle_projectile(EF_JETPACK_ACTIVE, -1));
    }

    #[test]
    fn flag_carrier_light_uses_japro_radius_and_has_no_persistent_trail() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.begin_frame(1000);
        fx.player_fx(&PlayerFxRequest::PowerupLight {
            origin: [10.0, 20.0, 30.0], rgb: [1.0, 0.2, 0.2],
        });
        let frame = fx.end_frame();
        assert_eq!(frame.lights.len(), 1);
        assert_eq!(frame.lights[0].origin, [10.0, 20.0, 30.0]);
        assert_eq!(frame.lights[0].rgb, [1.0, 0.2, 0.2]);
        assert!((200.0..=231.0).contains(&frame.lights[0].radius));
        fx.begin_frame(1016);
        assert!(fx.end_frame().lights.is_empty(), "dropping the flag stops its light immediately");
    }

    #[test]
    fn tayst_rocket_missile_light_follows_entity_in_both_fire_modes() {
        use jka_protocol::gamestate::{EntityState, ENTITY_FIELDS};
        let mut fx = WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap());
        let mut state = EntityState { number: 7, fields: [0; ENTITY_FIELDS.len()] };
        let set = |state: &mut EntityState, key: &str, value: u32| {
            let index = ENTITY_FIELDS.iter().position(|(field, _)| *field == key).unwrap();
            state.fields[index] = value;
        };
        set(&mut state, "weapon", WP_ROCKET_LAUNCHER as u32);
        for (time, alt) in [(1000, 0), (1016, EF_ALT_FIRING)] {
            set(&mut state, "eFlags", alt as u32);
            let entity = PresentedEntity {
                number: 7, entity_type: super::super::ET_MISSILE,
                origin: [time as f32, 21.0, 43.0], angles: [0.0; 3],
                state: state.clone(),
            };
            fx.begin_frame(time);
            let _ = fx.missile(&entity, &ClientGameState::new(), time);
            let lights = fx.end_frame().lights;
            let light = lights.iter().find(|light| light.kind == FxLightKind::Missile).unwrap();
            assert_eq!(light.origin, entity.origin);
            assert_eq!(light.radius, 125.0);
            assert_eq!(light.rgb, [1.0, 1.0, 0.5]);
        }
    }

    #[test]
    fn tayst_constant_light_uses_packed_rgb_radius_and_excludes_players() {
        use jka_protocol::gamestate::{EntityState, ENTITY_FIELDS};
        let mut state = EntityState { number: 10, fields: [0; ENTITY_FIELDS.len()] };
        let index = ENTITY_FIELDS.iter().position(|(field, _)| *field == "constantLight").unwrap();
        state.fields[index] = (20 << 24) | (64 << 16) | (128 << 8) | 255;
        let mut entity = PresentedEntity {
            number: 10, entity_type: super::super::ET_GENERAL,
            origin: [1.0, 2.0, 3.0], angles: [0.0; 3], state,
        };
        let light = WeaponFx::constant_entity_light(&entity).unwrap();
        assert_eq!(light.kind, FxLightKind::EntityConstant);
        assert_eq!(light.radius, 80.0);
        assert_eq!(light.rgb, [1.0, 128.0/255.0, 64.0/255.0]);
        assert_eq!(light.origin, [1.0, 2.0, 3.0]);
        entity.entity_type = super::super::ET_PLAYER;
        assert!(WeaponFx::constant_entity_light(&entity).is_none());
    }

    #[test]
    fn aggressive_direct_beam_uses_existing_line_promotion_route() {
        let mut fx = WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap());
        let spec = BeamSpec { start: [1.0, 2.0, 3.0], end: [501.0, 2.0, 3.0], size1: 1.0,
            size2: 8.0, kill_time: 150, rgb: [1.0, 0.1, 0.2], shader: "gfx/effects/redLine" };
        fx.begin_frame(1000);
        fx.beams.push(Beam { spec: spec.clone(), start_time: 1000 });
        let conservative = fx.end_frame();
        assert!(conservative.auto_light_candidates.is_empty());
        fx.begin_frame(1010);
        fx.set_fx_light_promotion_level(2);
        let aggressive = fx.end_frame();
        assert_eq!(aggressive.auto_light_candidates.len(), 1);
        assert_eq!(aggressive.auto_light_candidates[0].segment, Some([spec.start, spec.end]));
    }

    #[test]
    fn black_saber_uses_tayst_assets_and_has_no_dynamic_light() {
        assert_eq!(
            saber_shaders(SABER_BLACK),
            ("gfx/effects/sabers/blackglow", "gfx/effects/sabers/blackcore")
        );
        // TaystJK's trail-colour switch has no black case, so black falls through
        // to the same blue vertex colour as its default while using blacktrail.
        assert_eq!(saber_trail_rgb(SABER_BLACK), [0, 64, 255]);

        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.begin_frame(1_000);
        fx.saber_dynamic_light(
            SaberTrailKey { entity_num: 1, saber_num: 0, blade_num: 0 },
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            32.0,
            32.0,
            SABER_BLACK,
            1,
            false,
        );
        assert!(fx.end_frame().lights.is_empty());

        // Its 3+ blade path is a separate combined-light routine and does include
        // black blades as white, matching TaystJK CG_DoSaberLight.
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.begin_frame(1_001);
        fx.saber_dynamic_light(
            SaberTrailKey { entity_num: 2, saber_num: 0, blade_num: 0 },
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            32.0,
            32.0,
            SABER_BLACK,
            4,
            false,
        );
        let frame = fx.end_frame();
        assert_eq!(frame.lights.len(), 1);
        assert_eq!(frame.lights[0].rgb, [1.0, 1.0, 1.0]);
    }

    fn missile_generation() -> MissileFxGeneration {
        MissileFxGeneration {
            trajectory_time: 900,
            weapon: WP_BLASTER,
            custom_effect: 0,
            alt_fire: false,
        }
    }

    #[test]
    fn force_lightning_cadence_is_per_entity_and_has_legacy_override() {
        let mut states = HashMap::new();
        assert!(force_fx_sample_due(&mut states, 1, "force/lightning", 100, 30));
        assert!(force_fx_sample_due(&mut states, 2, "force/lightning", 100, 30));
        assert!(!force_fx_sample_due(&mut states, 1, "force/lightning", 105, 30));
        assert!(!force_fx_sample_due(&mut states, 2, "force/lightning", 105, 30));
        assert!(force_fx_sample_due(&mut states, 1, "force/lightning", 134, 30));
        assert!(!force_fx_sample_due(&mut states, 2, "force/lightning", 130, 30));
        assert!(force_fx_sample_due(&mut states, 2, "mp/drain", 130, 30));
        assert!(force_fx_sample_due(&mut states, 1, "force/lightning", 135, 0));
    }

    #[test]
    fn fixed_continuous_fx_rate_is_independent_of_presentation_frames() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.set_continuous_fx_fps(90);
        let generation = missile_generation();

        assert_eq!(
            fx.missile_fx_samples(7, generation, 1000, [0.0, 0.0, 0.0]),
            vec![[0.0, 0.0, 0.0]],
            "first presentation seeds one visible sample"
        );
        assert!(
            fx.missile_fx_samples(7, generation, 1005, [5.0, 0.0, 0.0]).is_empty(),
            "rendering again before the 90 Hz tick must not add density"
        );

        let sample = fx.missile_fx_samples(7, generation, 1012, [12.0, 0.0, 0.0]);
        assert_eq!(sample.len(), 1);
        assert!((sample[0][0] - 11.111_111).abs() < 0.001);

        let samples = fx.missile_fx_samples(7, generation, 1035, [35.0, 0.0, 0.0]);
        assert_eq!(samples.len(), 2);
        assert!((samples[0][0] - 22.222_221).abs() < 0.001);
        assert!((samples[1][0] - 33.333_332).abs() < 0.001);
    }

    fn footprint_fx() -> WeaponFx {
        WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap())
    }

    fn footprint_at(yaw: f32, foot: jka_assets::animevents::FootstepType) -> FootstepImpact {
        FootstepImpact { entity: 3, foot, material: 8, position: [100.0, 50.0, 10.0], normal: [0.0, 0.0, 1.0], yaw }
    }

    fn mesh_of(frame: &FxFrame, shader: &str) -> Option<(Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[u8; 4]>)> {
        frame.draws.iter().find_map(|draw| match draw {
            FxDraw::Mesh { positions, uvs, rgba, shader: name, .. } if name.as_ref() == shader => {
                Some((positions.clone(), uvs.clone(), rgba.clone()))
            }
            _ => None,
        })
    }

    #[test]
    fn a_footprint_points_its_toes_along_the_legs_yaw() {
        use jka_assets::animevents::FootstepType;
        let mut fx = footprint_fx();
        fx.begin_frame(1000);
        // Yaw 90 on flat ground: the toes point along +Y, so the quad's +v edge is at y = 56.
        fx.footstep(&footprint_at(90.0, FootstepType::Right), FootstepStages::from_level(3), false);
        let frame = fx.end_frame();
        let (positions, uvs, rgba) = mesh_of(&frame, "footstep_r").expect("a print");
        assert_eq!(positions.len(), 4);
        for (position, uv) in positions.iter().zip(&uvs) {
            assert!((uv[1] - (0.5 + (position[1] - 50.0) / 12.0)).abs() < 1e-4, "v follows the toe direction: {position:?} {uv:?}");
            assert!((position[2] - 10.24).abs() < 1e-4, "lifted off the floor");
        }
        assert!(rgba.iter().all(|c| *c == [1, 1, 1, 255]));
    }

    #[test]
    fn left_feet_mirror_the_right_print_and_heavy_steps_use_their_own_shader() {
        use jka_assets::animevents::FootstepType;
        let mut fx = footprint_fx();
        fx.begin_frame(1000);
        fx.footstep(&footprint_at(0.0, FootstepType::Left), FootstepStages::from_level(3), false);
        fx.footstep(&footprint_at(0.0, FootstepType::HeavyRight), FootstepStages::from_level(3), false);
        let frame = fx.end_frame();
        let (positions, uvs, _) = mesh_of(&frame, "footstep_r").expect("the light left print");
        // At yaw 0 axis1 = Z x axis2 = +Y, so u grows with y for a right foot and falls for a left one.
        for (position, uv) in positions.iter().zip(&uvs) {
            assert!((uv[0] - (0.5 - (position[1] - 50.0) / 12.0)).abs() < 1e-4);
        }
        let (_, _, rgba) = mesh_of(&frame, "footstep_heavy_r").expect("the heavy right print");
        assert!(rgba.iter().all(|c| *c == [1, 1, 1, 255]));
    }

    #[test]
    fn footprints_need_the_marks_stage_soft_ground_and_a_style() {
        use jka_assets::animevents::FootstepType;
        let draws = |fx: &mut WeaponFx, impact: &FootstepImpact, level: u8, owner: bool| {
            fx.foot_marks.clear();
            fx.footstep(impact, FootstepStages::from_level(level), owner);
            fx.foot_marks.len()
        };
        let mut fx = footprint_fx();
        fx.begin_frame(1000);
        let sand = footprint_at(0.0, FootstepType::Right);
        assert_eq!(draws(&mut fx, &sand, 3, false), 1);
        assert_eq!(draws(&mut fx, &sand, 2, false), 0, "effects but no graphics");
        let concrete = FootstepImpact { material: 11, ..sand.clone() };
        assert_eq!(draws(&mut fx, &concrete, 3, false), 0, "hard ground keeps no print");
        fx.set_footprint_mode(FootprintMode::Off);
        assert_eq!(draws(&mut fx, &sand, 3, false), 0, "r_footprints off");
        // In 3D mode the local player's snow is the Snowflow field's; everyone else's gets a print.
        fx.set_footprint_mode(FootprintMode::ThreeD);
        let snow = FootstepImpact { material: 14, ..sand };
        assert_eq!(draws(&mut fx, &snow, 3, true), 0);
        assert_eq!(draws(&mut fx, &snow, 3, false), 1);
        fx.set_footprint_mode(FootprintMode::TwoD);
        assert_eq!(draws(&mut fx, &snow, 3, true), 1);
    }

    #[test]
    fn prints_truncate_rgb_and_keep_alpha_in_the_last_second() {
        use jka_assets::animevents::FootstepType;
        let mut fx = footprint_fx();
        fx.begin_frame(1000);
        fx.footstep(&footprint_at(0.0, FootstepType::Right), FootstepStages::from_level(3), false);
        fx.begin_frame(1000 + SABER_MARK_LIFETIME_MS - 500);
        let (_, _, rgba) = mesh_of(&fx.end_frame(), "footstep_r").unwrap();
        assert!(rgba.iter().all(|c| *c == [0, 0, 0, 255]), "half faded: {rgba:?}");
        fx.begin_frame(1000 + SABER_MARK_LIFETIME_MS);
        assert!(mesh_of(&fx.end_frame(), "footstep_r").is_none(), "gone after 10 s");
    }

    #[test]
    fn blood_tracks_reuse_the_stock_foot_uv_and_fade() {
        use jka_assets::animevents::FootstepType;
        let mut fx = footprint_fx();
        fx.set_footprint_mode(FootprintMode::Off);
        fx.begin_frame(1000);
        let concrete = FootstepImpact { material: 11, ..footprint_at(60.0, FootstepType::Right) };
        assert!(fx.push_footprint(&concrete, Some(0.5)));
        let (positions, uvs, rgba) = mesh_of(&fx.end_frame(), "$blood_footstep_r").unwrap();
        assert_eq!(positions.len(), 4);
        assert_eq!(uvs.len(), 4);
        assert!(rgba.iter().all(|&v| v == [93, 0, 0, 255]), "{rgba:?}");
        fx.begin_frame(1000 + 2000);
        let (_, _, still_red) = mesh_of(&fx.end_frame(), "$blood_footstep_r").unwrap();
        assert_eq!(rgba, still_red, "blood prints retain pigment until the final second");
        fx.begin_frame(1000 + 4900);
        let (_, _, faded) = mesh_of(&fx.end_frame(), "$blood_footstep_r").unwrap();
        assert!(faded[0][0] < rgba[0][0]);
        fx.begin_frame(1000 + 5000);
        assert!(mesh_of(&fx.end_frame(), "$blood_footstep_r").is_none());
    }

    #[test]
    fn rotating_about_the_up_axis_turns_counterclockwise() {
        let forward = rotate_about3([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0);
        assert!((forward[1] - 1.0).abs() < 1e-5 && forward[0].abs() < 1e-5);
        assert_eq!(perpendicular3([0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn item_cone_is_sampled_at_the_continuous_fx_rate() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.set_continuous_fx_fps(100);
        let due = |fx: &WeaponFx| fx.entity_fx.get(&5).map(|state| state.next_time);
        fx.begin_frame(1000);
        fx.item_cone(5, [0.0; 3]);
        assert_eq!(due(&fx), Some(1010));
        fx.begin_frame(1004);
        fx.item_cone(5, [0.0; 3]);
        assert_eq!(due(&fx), Some(1010), "rendering again before the tick adds nothing");
        fx.begin_frame(1010);
        fx.item_cone(5, [0.0; 3]);
        assert_eq!(due(&fx), Some(1020));
    }

    /// The real `mp/itemcone.efx` (a cylinder plus flares) must produce geometry.
    #[test]
    #[ignore = "requires JKA_TEST_BASE with the stock PK3s"]
    fn stock_item_cone_effect_draws_a_cylinder() {
        let base = std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE");
        let mut fx = WeaponFx::new(AssetSearchPath::open(std::path::Path::new(&base)).unwrap());
        fx.set_continuous_fx_fps(crate::fx::FX_FPS_LEGACY_JKA);
        fx.begin_frame(1000);
        fx.item_cone(5, [0.0, 0.0, 32.0]);
        let frame = fx.end_frame();
        let cylinders = frame.draws.iter().filter(|draw| matches!(draw, FxDraw::Cylinder { .. })).count();
        println!("item cone draws: {} ({} cylinder)", frame.draws.len(), cylinders);
        assert_eq!(cylinders, 1, "the light cone");
        assert!(frame.draws.len() > 1, "and its flares");
    }

    #[test]
    fn legacy_jka_continuous_fx_samples_every_presentation() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.set_continuous_fx_fps(crate::fx::FX_FPS_LEGACY_JKA);
        let generation = missile_generation();

        for (time, x) in [(1000, 0.0), (1001, 1.0), (1001, 1.25), (1002, 2.0)] {
            assert_eq!(
                fx.missile_fx_samples(9, generation, time, [x, 0.0, 0.0]),
                vec![[x, 0.0, 0.0]],
            );
        }
    }

    #[test]
    fn push_puffs_follow_cg_add_puff() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.set_view([1000.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        fx.begin_frame(1000);
        fx.player_fx(&PlayerFxRequest::PushPuffs { origin: [0.0; 3] });
        let frame = fx.end_frame();
        assert_eq!(frame.draws.len(), 2);
        let FxDraw::Sprite { radius, rgba, .. } = &frame.draws[0] else { panic!() };
        assert_eq!((*radius, *rgba), (8.0, [24, 32, 40, 0]), "c = 1 at spawn");
        fx.begin_frame(1060);
        let frame = fx.end_frame();
        let FxDraw::Sprite { origin, radius, rgba, .. } = &frame.draws[0] else { panic!() };
        assert!((origin[1] - 3.3).abs() < 1e-4, "drifts along the view's left at 55 u/s");
        assert!((radius - 9.0).abs() < 1e-5 && rgba[0] == 12, "half faded, half grown");
        fx.begin_frame(1120);
        assert!(fx.end_frame().draws.is_empty(), "120 ms life");
    }

    #[test]
    fn saber_blade_uses_stock_openjk_materials_and_optional_ribbon() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        let blade = PlayerFxRequest::SaberBlade {
            origin: [1.0, 2.0, 3.0],
            direction: [1.0, 0.0, 0.0],
            length: 10.0,
            length_max: 10.0,
            radius: 2.0,
            color: 0,
            entity_alpha: 1.0,
            entity_num: 7,
            saber_num: 0,
            blade_num: 0,
            saber_move: 0,
            torso_anim: 0,
            saber_in_flight: false,
            trail_style: 0,
            num_blades: 1,
            no_dlight: false, no_blade: false,
            no_wall_marks: false,
        };

        fx.begin_frame(1000);
        fx.player_fx(&blade);
        let classic = fx.end_frame();
        assert_eq!(classic.lights.len(), 1, "CG_DoSaber emits one dlight for a single blade");
        assert_eq!(classic.lights[0].origin, [6.0, 2.0, 3.0]);
        assert_eq!(classic.lights[0].segment, Some([[1.0, 2.0, 3.0], [11.0, 2.0, 3.0]]));
        assert_eq!(classic.lights[0].rgb, [1.0, 0.2, 0.2]);
        assert!(classic.lights[0].radius >= 14.0 && classic.lights[0].radius <= 17.0);
        assert!(classic.draws.iter().any(|draw| matches!(
            draw,
            FxDraw::SaberGlow { shader, hilt_radius, .. }
                if shader.as_ref() == "gfx/effects/sabers/red_glow"
                    && (5.5..=5.75).contains(hilt_radius)
        )));
        assert!(classic.draws.iter().any(|draw| matches!(
            draw,
            FxDraw::Line { shader, .. } if shader.as_ref() == "gfx/effects/sabers/red_line"
        )));
        assert!(classic.draws.iter().all(|draw| match draw {
            FxDraw::SaberGlow { shader, .. } => shader.as_ref() == "gfx/effects/sabers/red_glow",
            FxDraw::Line { shader, .. } => shader.as_ref() == "gfx/effects/sabers/red_line",
            _ => false,
        }));
        assert_eq!(classic.draws.len(), 2, "one RT_SABER_GLOW plus one RT_LINE core");

        fx.set_saber_core_mode(2);
        fx.begin_frame(1000);
        fx.player_fx(&blade);
        let pulsed = fx.end_frame();
        assert_eq!(pulsed.draws.len(), 3, "one glow, normal core, thin sbak core");
        let (FxDraw::Line { start: normal_start, end: normal_end, shader: normal_shader, .. },
             FxDraw::Line { start: pulse_start, end: pulse_end, width, shader: pulse_shader, .. }) =
            (&pulsed.draws[1], &pulsed.draws[2]) else { panic!("expected two core lines"); };
        assert_eq!((normal_start, normal_end, normal_shader),
                   (pulse_start, pulse_end, pulse_shader));
        assert!((*width - sbak_core_radius(1000)).abs() < 0.0001);
        fx.begin_frame(1200);
        fx.player_fx(&blade);
        let next = fx.end_frame();
        let FxDraw::Line { width: next_width, .. } = &next.draws[2] else { panic!() };
        assert!((*next_width - sbak_core_radius(1200)).abs() < 0.0001);

        // Every legacy mode must alter only core submissions; the glow remains.
        for (mode, total, expected_lines) in [(0, 2, 1), (1, 2, 1), (2, 3, 2), (3, 1, 0)] {
            fx.set_saber_core_mode(mode);
            fx.begin_frame(1000);
            fx.player_fx(&blade);
            let output = fx.end_frame();
            assert_eq!(output.draws.len(), total, "wrong draw count for core mode {mode}");
            assert!(matches!(output.draws[0], FxDraw::SaberGlow { .. }));
            assert_eq!(output.draws.iter().filter(|draw| matches!(draw, FxDraw::Line { .. })).count(), expected_lines);
            if mode == 1 {
                let FxDraw::Line { width, .. } = &output.draws[1] else { panic!("expected sbak only"); };
                assert!((*width - sbak_core_radius(1000)).abs() < 0.0001);
            }
        }
        fx.set_saber_core_mode(2);
        fx.set_modern_sabers(1);
        fx.begin_frame(1001);
        fx.player_fx(&blade);
        let modern = fx.end_frame();
        assert!(matches!(modern.draws[..], [FxDraw::SaberBeam { black: false, .. }]), "one beam, core included");
        assert_eq!(modern.blades.len(), 1, "the blade still heats the air and holds back clouds");
    }

    #[test]
    fn sbak_core_profile_matches_live_and_respects_mode() {
        let mut rng = Rng::new(1);
        let legacy = profile_saber_blade_draws(
            [1.0, 2.0, 3.0], [0.0, 1.0, 0.0], 40.0, 40.0, 3.0,
            2, 1.0, 0, 2, 600, &mut rng,
        );
        assert_eq!(legacy.len(), 3);
        let FxDraw::Line { width, shader, .. } = &legacy[2] else { panic!() };
        assert!((*width - sbak_core_radius(600)).abs() < 0.0001);
        assert_eq!(shader.as_ref(), "gfx/effects/sabers/yellow_line");
        for (mode, expected) in [(0, 2), (1, 2), (2, 3), (3, 1)] {
            let draws = profile_saber_blade_draws(
                [1.0, 2.0, 3.0], [0.0, 1.0, 0.0], 40.0, 40.0, 3.0,
                2, 1.0, 0, mode, 600, &mut rng,
            );
            assert_eq!(draws.len(), expected, "profile mode {mode}");
            assert!(matches!(draws[0], FxDraw::SaberGlow { .. }));
        }
        let modern = profile_saber_blade_draws(
            [1.0, 2.0, 3.0], [0.0, 1.0, 0.0], 40.0, 40.0, 3.0,
            2, 1.0, 1, 2, 600, &mut rng,
        );
        assert!(matches!(modern[..], [FxDraw::SaberBeam { rgb: [255, 255, 0], .. }]));
    }

    #[test]
    fn saber_flicker_matches_cg_dosaber_radius_math() {
        // Fully extended: glow spans radius * [0.85, 1.0], core radius/3 +/- 7.5%.
        let (glow_lo, core_lo) = saber_flicker_radii(2.0, 40.0, 40.0, -1.0, -1.0);
        let (glow_hi, core_hi) = saber_flicker_radii(2.0, 40.0, 40.0, 1.0, 1.0);
        assert!((glow_lo - 1.7).abs() < 1.0e-5 && (glow_hi - 2.0).abs() < 1.0e-5);
        assert!((core_lo - (2.0 / 3.0 - 0.15)).abs() < 1.0e-5);
        assert!((core_hi - (2.0 / 3.0 + 0.15)).abs() < 1.0e-5);

        // Still extending: both radii pick up the 1 + 2 / length halo.
        let (glow, core) = saber_flicker_radii(2.0, 4.0, 40.0, 1.0, 0.0);
        assert!((glow - 2.0 * 1.5).abs() < 1.0e-5);
        assert!((core - (2.0 / 3.0) * 1.5).abs() < 1.0e-5);
    }

    #[test]
    fn saber_no_dlight_suppresses_stock_blade_light() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        let blade = PlayerFxRequest::SaberBlade {
            origin: [0.0; 3],
            direction: [1.0, 0.0, 0.0],
            length: 40.0,
            length_max: 40.0,
            radius: 3.0,
            color: 4,
            entity_alpha: 1.0,
            entity_num: 3,
            saber_num: 0,
            blade_num: 0,
            saber_move: 0,
            torso_anim: 0,
            saber_in_flight: false,
            trail_style: 0,
            num_blades: 1,
            no_dlight: true, no_blade: false,
            no_wall_marks: false,
        };
        fx.begin_frame(1000);
        fx.player_fx(&blade);
        let frame = fx.end_frame();
        assert!(frame.lights.is_empty());
        assert!(!frame.draws.is_empty(), "noDlight must not suppress the blade itself");
    }

    #[test]
    fn tayst_no_blade_keeps_optional_single_blade_light_but_never_draws_core() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        let blade = PlayerFxRequest::SaberBlade {
            origin: [0.0; 3], direction: [1.0, 0.0, 0.0], length: 32.0,
            length_max: 32.0, radius: 3.0, color: crate::cgame::SABER_BLUE, entity_alpha: 1.0,
            entity_num: 2, saber_num: 0, blade_num: 0, saber_move: 0,
            torso_anim: 0, saber_in_flight: false, trail_style: 2,
            num_blades: 1, no_dlight: false, no_blade: true, no_wall_marks: false,
        };
        fx.begin_frame(1000);
        fx.player_fx(&blade);
        let frame = fx.end_frame();
        assert!(frame.draws.is_empty(), "noBlade forbids blade core and glow");
        assert_eq!(frame.lights.len(), 1, "TaystJK allows noBlade to still cast light");

        fx.begin_frame(1100);
        let mut dark = blade;
        if let PlayerFxRequest::SaberBlade { no_dlight, .. } = &mut dark { *no_dlight = true; }
        fx.player_fx(&dark);
        let frame = fx.end_frame();
        assert!(frame.draws.is_empty());
        assert!(frame.lights.is_empty(), "noBlade plus noDlight is fully invisible");
    }

    #[test]
    fn three_blade_saber_combines_to_one_openjk_light() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.begin_frame(1000);
        for (blade_num, direction, color) in [
            (0, [1.0, 0.0, 0.0], 0),
            (1, [-1.0, 0.0, 0.0], 3),
            (2, [0.0, 1.0, 0.0], 4),
        ] {
            fx.player_fx(&PlayerFxRequest::SaberBlade {
                origin: [0.0; 3],
                direction,
                length: 10.0,
                length_max: 10.0,
                radius: 2.0,
                color,
                entity_alpha: 1.0,
                entity_num: 9,
                saber_num: 0,
                blade_num,
                saber_move: 0,
                torso_anim: 0,
                saber_in_flight: false,
                trail_style: 0,
                num_blades: 3,
                no_dlight: false, no_blade: false,
                no_wall_marks: false,
            });
        }
        let frame = fx.end_frame();
        assert_eq!(frame.lights.len(), 1, "OpenJK CG_DoSaberLight emits one staff light");
        let light = &frame.lights[0];
        assert!((light.origin[0] - 0.0).abs() < 1e-5);
        assert!((light.origin[1] - (10.0 / 3.0)).abs() < 1e-5);
        assert!((light.origin[2] - 0.0).abs() < 1e-5);
        let expected = [
            (1.0 + 0.2 + 0.2) / 3.0,
            (0.2 + 1.0 + 0.4) / 3.0,
            (0.2 + 0.2 + 1.0) / 3.0,
        ];
        for (actual, expected) in light.rgb.iter().zip(expected) {
            assert!((*actual - expected).abs() < 1e-5);
        }
        assert!(light.radius >= 20.0 && light.radius <= 28.0);
        assert!(light.blade_segments.is_none());
    }

    #[test]
    fn rt_multiblade_preserves_color_weights_and_clipped_endpoints() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.set_rt_lighting(true);
        fx.begin_frame(1000);
        for (blade_num, authored, visible, no_dlight) in [
            (0, 10.0, 5.0, false), (1, 20.0, 20.0, false),
            (2, 30.0, 0.0, false), (3, 40.0, 40.0, true),
        ] {
            fx.saber_dynamic_light(SaberTrailKey { entity_num: 9, saber_num: 0, blade_num },
                [0.0; 3], [1.0, 0.0, 0.0], visible, authored, blade_num as i32, 4, no_dlight);
        }
        let frame = fx.end_frame();
        assert_eq!(frame.lights.len(), 1);
        let segments = frame.lights[0].blade_segments.as_ref().unwrap();
        assert_eq!(segments.len(), 3, "noDlight blades must never enter the aggregate");
        assert_eq!(segments[0].endpoints, [[0.0; 3], [5.0, 0.0, 0.0]]);
        assert!((segments[0].weight - 1.0 / 6.0).abs() < 1e-6);
        assert!((segments[1].weight - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(segments[2].weight, 0.0, "fully clipped blades emit no light");
        for (i, segment) in segments.iter().enumerate() {
            assert_eq!(segment.rgb, saber_light_rgb(i as i32).unwrap());
        }
    }

    #[test]
    fn saber_trail_connects_consecutive_blade_samples_with_stock_shader() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        // A thrown saber is always trail-active in OpenJK and avoids depending
        // on a specific saberMove enum value in this focused renderer test.
        let mut blade = PlayerFxRequest::SaberBlade {
            origin: [0.0, 0.0, 0.0], direction: [1.0, 0.0, 0.0], length: 10.0, length_max: 10.0, radius: 2.0,
            color: 4, entity_alpha: 1.0, entity_num: 2, saber_num: 0, blade_num: 0,
            saber_move: 0, torso_anim: 0, saber_in_flight: true, trail_style: 0,
            num_blades: 1, no_dlight: false, no_blade: false, no_wall_marks: false,
        };
        fx.begin_frame(1000);
        fx.player_fx(&blade);
        let _ = fx.end_frame();
        if let PlayerFxRequest::SaberBlade { origin, direction, .. } = &mut blade {
            *origin = [0.0, 1.0, 0.0];
            *direction = [0.0, 1.0, 0.0];
        }
        fx.begin_frame(1010);
        fx.player_fx(&blade);
        let frame = fx.end_frame();
        let quad = frame.draws.iter().find_map(|draw| match draw {
            FxDraw::Mesh { positions, uvs, rgba, indices, shader } if shader.starts_with("gfx/effects/sabers/") =>
                Some((positions, uvs, rgba, shader, indices)),
            _ => None,
        }).expect("second sample should emit a saber trail mesh");
        assert_eq!(quad.3.as_ref(), "gfx/effects/sabers/saberBlur");
        assert_eq!(quad.0.len(), 4, "one live segment = one quad");
        assert_eq!(quad.4[..], [0, 1, 3, 3, 1, 2, 3, 1, 0, 2, 1, 3]);
        assert_eq!(quad.2[0][..3], [0, 64, 255]);
        assert_eq!(quad.0[0], [0.0, 1.0, 0.0]);
        assert_eq!(quad.1[2][0], 0.25, "10 ms / 40 ms stock fallback duration");

        fx.set_saber_trail(0);
        fx.begin_frame(1060);
        fx.player_fx(&blade);
        assert!(!fx.end_frame().draws.iter().any(|draw| matches!(draw,
            FxDraw::Mesh { shader, .. } if shader.starts_with("gfx/effects/sabers/"))));
    }

    #[test]
    fn relit_blade_trail_starts_from_the_off_sample_not_the_last_lit_one() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        let blade = |origin: [f32; 3], length: f32| PlayerFxRequest::SaberBlade {
            origin, direction: [1.0, 0.0, 0.0], length, length_max: 40.0, radius: 2.0,
            color: 4, entity_alpha: 1.0, entity_num: 2, saber_num: 0, blade_num: 1,
            saber_move: 0, torso_anim: 0, saber_in_flight: true, trail_style: 0,
            num_blades: 2, no_dlight: false, no_blade: false, no_wall_marks: false,
        };
        let trail_positions = |frame: &FxFrame| frame.draws.iter().find_map(|draw| match draw {
            FxDraw::Mesh { positions, shader, .. } if shader.starts_with("gfx/effects/sabers/") =>
                Some(positions.clone()),
            _ => None,
        });
        let has_quad = |frame: &FxFrame| trail_positions(frame).is_some();

        fx.begin_frame(1000);
        fx.player_fx(&blade([0.0, 0.0, 0.0], 10.0));
        let _ = fx.end_frame();

        // The blade is switched off mid-swing while the hilt keeps moving.
        fx.begin_frame(1010);
        fx.player_fx(&blade([100.0, 0.0, 0.0], 0.0));
        assert!(!has_quad(&fx.end_frame()), "an off blade draws no trail");

        // Relit: the quad must connect to the off sample, not to x = 0.
        fx.begin_frame(1020);
        fx.player_fx(&blade([100.0, 1.0, 0.0], 10.0));
        let frame = fx.end_frame();
        let positions = trail_positions(&frame).expect("relit blade should trail from the off sample");
        assert_eq!(positions[3], [100.0, 0.0, 0.0], "old base is where the blade was switched off");
    }

    #[test]
    fn vanilla_weapon_tables_match_cg_register_weapon() {
        assert_eq!(trail_effect(WP_BLASTER, false), Some("blaster/shot"));
        assert_eq!(trail_effect(WP_DEMP2, true), None, "DEMP2 alt has no trail func");
        assert_eq!(trail_effect(WP_THERMAL, false), None);
        assert_eq!(missile_model(WP_ROCKET_LAUNCHER, true), Some("models/weapons2/merr_sonn/projectile.md3"));
        assert_eq!(missile_model(WP_BLASTER, false), None);
        assert_eq!(wall_impacts(WP_THERMAL, false, 0).len(), 2);
        assert_eq!(wall_impacts(WP_FLECHETTE, true, 0).len(), 0, "flechette alt impact is its own blow effect");
        assert_eq!(wall_impacts(WP_BRYAR_PISTOL, true, 4), [("bryar/wall_impact3", false)]);
        assert_eq!(play_effect_type(12), Some("env/water_impact"));
    }
}

#[cfg(test)]
mod event_beam_tests {
    use super::*;
    use jka_protocol::gamestate::{EntityState, ENTITY_FIELDS};

    fn event(kind: EntityEvent, parm: i32, fields: &[(&str, u32)]) -> PresentationEvent {
        let mut state = EntityState { number: 40, fields: [0; ENTITY_FIELDS.len()] };
        for (name, value) in fields {
            let index = ENTITY_FIELDS.iter().position(|(field, _)| field == name).unwrap();
            state.fields[index] = *value;
        }
        PresentationEvent {
            receive_sequence: 7,
            predicted_fire_command_time: None,
            source_entity_num: 40,
            entity_num: 40,
            event: kind,
            raw_event: kind.as_i32(),
            parm,
            position: [100.0, 0.0, 0.0],
            event_only_entity: true,
            server_time: 5_000,
            state,
        }
    }

    fn prepare(event: &PresentationEvent) -> PreparedFxEvent {
        prepare_entity_event(event, &ClientGameState::new(), &[], FxEventAssets {
            sabers: &SaberDefinitions::default(),
            vehicles: None,
        })
    }

    #[test]
    fn mechanical_vehicle_uses_non_flesh_saber_fx_and_never_bleeds() {
        use crate::cgame::{bleeding::prepare_hit_blood, CLASS_VEHICLE, CS_MODELS, ET_NPC};

        let root = std::env::temp_dir().join(format!("djk-vehicle-saber-{}", std::process::id()));
        let dir = root.join("ext_data/vehicles");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("test.veh");
        let mut text = String::new();
        let cases = [
            ("walker", "VH_WALKER", true),
            ("swoop", "vh_speeder", true),
            ("fighter", "VH_FIGHTER", true),
            ("tauntaun", "VH_ANIMAL", false),
            ("unknown", "VH_NONE", false),
        ];
        for (name, kind, _) in cases {
            text.push_str(&format!("{name} {{\nmodel {name}\ntype {kind}\n}}\n"));
        }
        std::fs::write(&file, text).unwrap();
        let mut vfs = AssetSearchPath::open_search_dirs([&root]).unwrap();
        let vehicles = load_vehicle_definitions(&mut vfs).unwrap();
        drop(vfs);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(&dir).unwrap();
        std::fs::remove_dir(dir.parent().unwrap()).unwrap();
        std::fs::remove_dir(root).unwrap();

        let assets = FxEventAssets { sabers: &SaberDefinitions::default(), vehicles: Some(&vehicles) };
        let mut game = ClientGameState::new();
        let pain = event(EntityEvent::EV_PAIN, 50, &[
            ("eType", ET_NPC as u32), ("NPC_class", CLASS_VEHICLE as u32), ("modelindex", 1),
        ]);
        let hit = event(EntityEvent::EV_SABER_HIT, 3, &[("otherEntityNum", u32::from(pain.entity_num))]);
        let mut shot = event(EntityEvent::EV_MISSILE_HIT, 0, &[
            ("weapon", 5), ("otherEntityNum", u32::from(pain.entity_num)),
        ]);
        shot.event_only_entity = false;
        let victim = game.entity_mut(pain.entity_num).unwrap();
        victim.current_state = Some(pain.state.clone());
        victim.current_valid = true;
        for (name, _, mechanical) in cases {
            game.set_configstring(CS_MODELS + 1, format!("${name}*default").into_bytes());
            let prepared = prepare_entity_event(&hit, &game, &[], assets);
            assert_eq!(prepared.is_bloodless_saber_hit(), mechanical, "{name}");
            let PreparedFxEvent::SaberHit { effect, .. } = prepared else {
                panic!("no saber effect for {name}");
            };
            let expected = if mechanical { "saber/saber_cut.efx" } else { "saber/blood_sparks_25_mp.efx" };
            assert_eq!(effect, expected, "{name}");
            for hit in [&hit, &shot] {
                let blood = prepare_hit_blood(hit, &game, assets.vehicles);
                assert_eq!((blood.bloodless, blood.wound.is_none()), (mechanical, mechanical), "{name}");
            }
            assert_eq!(prepare_hit_blood(&pain, &game, assets.vehicles).bloodless, mechanical, "{name}");
        }
    }

    #[test]
    fn demp2_alt_detonation_decodes_shell_size_from_weapon_field() {
        let e = event(EntityEvent::EV_PLAY_EFFECT, 9, &[("weapon", 6)]);
        let PreparedFxEvent::Demp2AltDetonate { origin, dir, size } = prepare(&e)
            else { panic!("expected DEMP2 shell and EFX"); };
        assert_eq!(size, 6);
        assert_eq!(origin, e.position);
        assert_eq!(dir, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn fade_scale_model_uses_reference_cubic_expansion_and_lifetime() {
        let model = FadeScaleModel { origin: [1.0, 2.0, 3.0], size: 6.0, start_time: 1000 };
        assert!(model.pose(999).is_none());
        let half = model.pose(1400).unwrap();
        assert_eq!(half.origin, model.origin);
        assert_eq!(half.axis, [[0.75, 0.0, 0.0], [0.0, 0.75, 0.0], [0.0, 0.0, 0.375]]);
        assert_eq!(half.red, 223);
        assert!(model.pose(1799).is_some());
        assert!(model.pose(1800).is_none());
    }

    #[test]
    fn water_entry_play_effect_uses_temp_entity_surface_hit_not_zero_origin() {
        // TaystJK PM_WaterEvents -> G_PlayEffect(EFFECT_WATER_SPLASH,
        // tr.endpos, tr.plane.normal) -> EV_PLAY_EFFECT (eventParm 12).
        // G_TempEntity encodes the hit position in pos.trBase, not origin.
        let splash = event(EntityEvent::EV_PLAY_EFFECT, 12, &[
            ("angles[0]", 0.0f32.to_bits()),
            ("angles[1]", 0.0f32.to_bits()),
            ("angles[2]", 1.0f32.to_bits()),
        ]);
        let PreparedFxEvent::PlayEffect { name, origin, dir } = prepare(&splash)
            else { panic!("expected the authored splash effect"); };
        assert_eq!(name, Some("env/water_impact"));
        assert_eq!(origin, splash.position, "temporary entity pos.trBase, not es->origin");
        assert_eq!(dir, [0.0, 0.0, 1.0], "preserve the traced water-surface normal");
    }

    #[test]
    fn play_effect_surface_position_is_shared_by_other_authored_liquid_effects() {
        for (id, expected) in [(13, "env/acid_splash"), (14, "env/lava_splash")] {
            let splash = event(EntityEvent::EV_PLAY_EFFECT, id, &[
                ("origin[0]", 1.0f32.to_bits()),
                ("origin[1]", 2.0f32.to_bits()),
                ("origin[2]", 3.0f32.to_bits()),
                ("angles[2]", 1.0f32.to_bits()),
            ]);
            let PreparedFxEvent::PlayEffect { name, origin, .. } = prepare(&splash)
                else { panic!("expected authored liquid effect"); };
            assert_eq!(name, Some(expected));
            assert_eq!(origin, splash.position);
        }
    }

    #[test]
    fn disruptor_alt_shot_adds_beef_beam_only_at_full_charge() {
        let full = event(EntityEvent::EV_DISRUPTOR_SNIPER_SHOT, 0, &[("shouldtarget", 1)]);
        let PreparedFxEvent::PlayEffects { beams, .. } = prepare(&full) else { panic!("expected beams") };
        assert_eq!(beams.len(), 2);
        assert_eq!(beams[0].end, [100.0, 0.0, 0.0]);
        let partial = event(EntityEvent::EV_DISRUPTOR_SNIPER_SHOT, 0, &[]);
        let PreparedFxEvent::PlayEffects { beams, .. } = prepare(&partial) else { panic!("expected beams") };
        assert_eq!(beams.len(), 1);
        assert_eq!((beams[0].size2, beams[0].kill_time), (10.0, 175));
    }

    #[test]
    fn disruptor_impacts_pick_the_reference_effect() {
        let name = |kind, weapon| {
            let e = event(kind, 0, &[("weapon", weapon)]);
            let PreparedFxEvent::PlayEffects { effects, .. } = prepare(&e) else { panic!("expected effect") };
            effects[0].0.clone()
        };
        assert_eq!(name(EntityEvent::EV_DISRUPTOR_HIT, 1), "disruptor/flesh_impact");
        assert_eq!(name(EntityEvent::EV_DISRUPTOR_HIT, 0), "disruptor/wall_impact");
        assert_eq!(name(EntityEvent::EV_DISRUPTOR_SNIPER_MISS, 1), "disruptor/wall_impact");
        assert_eq!(name(EntityEvent::EV_DISRUPTOR_SNIPER_MISS, 0), "disruptor/alt_miss");
    }

    #[test]
    fn misc_model_explosion_scatters_inside_the_box() {
        let e = event(EntityEvent::EV_MISC_MODEL_EXP, 12, &[("time", 1)]);
        let PreparedFxEvent::PlayEffects { effects, .. } = prepare(&e) else { panic!("expected effects") };
        assert_eq!(effects.len(), 8 + 7); // grate: 8 + 7 * size
        assert!(effects.iter().all(|(name, ..)| name == "chunks/grateexplode"));
        let none = event(EntityEvent::EV_MISC_MODEL_EXP, 8, &[]); // MAT_NONE
        assert!(matches!(prepare(&none), PreparedFxEvent::None));
    }

    #[test]
    fn beams_expire_after_their_kill_time() {
        let mut fx = WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap());
        fx.begin_frame(1_000);
        let shot = event(EntityEvent::EV_DISRUPTOR_MAIN_SHOT, 0, &[]);
        let prepared = prepare(&shot);
        fx.entity_event_prepared(&shot, &prepared);
        let lines = |frame: &FxFrame| frame.draws.iter().filter(|draw| matches!(draw, FxDraw::Line { .. })).count();
        assert_eq!(lines(&fx.end_frame()), 1);
        fx.begin_frame(1_151);
        assert_eq!(lines(&fx.end_frame()), 0);
    }

    #[test]
    fn debris_spawns_tumbling_fragments_that_fall_and_expire() {
        let bits = |v: f32| v.to_bits();
        let debris = event(
            EntityEvent::EV_DEBRIS,
            0,
            &[
                ("trickedentindex", 9), // MAT_GREY_STONE
                ("eventParm", 6),
                ("speed", bits(100.0)),
                ("origin2[0]", bits(16.0)),
                ("origin2[1]", bits(16.0)),
                ("origin2[2]", bits(16.0)),
            ],
        );
        let PreparedFxEvent::Chunks(specs) = prepare(&debris) else { panic!("expected chunks") };
        assert_eq!(specs.len(), 6);
        assert!(specs.iter().all(|spec| spec.qpath.starts_with("models/chunks/rock/rock1_")));
        assert!(specs.iter().all(|spec| (1300..=2200).contains(&spec.life_ms)));

        let mut fx = WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap());
        fx.begin_frame(1_000);
        fx.entity_event_prepared(&debris, &PreparedFxEvent::Chunks(specs));
        let first = fx.chunk_models();
        assert_eq!(first.len(), 6);
        fx.begin_frame(1_500);
        let later = fx.chunk_models();
        // No collision world in this test: pure gravity, so z has dropped 0.5 g t^2 more than velocity gain.
        assert!(later.iter().zip(&first).all(|(a, b)| a.origin != b.origin));
        fx.begin_frame(3_300);
        assert!(fx.chunk_models().is_empty(), "fragments live at most 2.2 s");
    }

    #[test]
    fn debris_promotion_is_atomic_and_does_not_promote_gibs() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        let specs = vec![ChunkSpec {
            dynamic_gib: None,
            qpath: "models/chunks/rock/rock1_1.md3".into(),
            origin: [0.0, 0.0, 32.0], velocity: [50.0, 0.0, 0.0],
            angles: [0.0; 3], angle_velocity: [0.0; 3],
            life_ms: 1500, bounce_factor: 0.2, scale: 1.0,
        }];
        let event = event(EntityEvent::EV_DEBRIS, 0, &[]);
        fx.begin_frame(1000);
        fx.entity_event_prepared(&event, &PreparedFxEvent::Chunks(specs.clone()));
        assert_eq!(fx.take_debris_spawns().len(), 1);
        fx.resolve_debris_promotion(false); // no map collider yet
        assert_eq!(fx.chunk_models().len(), 1);
        assert!(fx.take_debris_spawns().is_empty());

        fx.begin_frame(1100);
        fx.entity_event_prepared(&event, &PreparedFxEvent::Chunks(specs));
        assert_eq!(fx.take_debris_spawns().len(), 1);
        fx.resolve_debris_promotion(true);
        assert_eq!(fx.chunk_models().len(), 1, "fallback from previous frame is kept");
        assert!(fx.chunks.iter().all(|chunk| chunk.physics_candidate.is_none()));

        fx.add_chunks(&[ChunkSpec {
            dynamic_gib: None,
            qpath: "models/chunks/gib.md3".into(),
            origin: [0.0; 3], velocity: [0.0; 3],
            angles: [0.0; 3], angle_velocity: [0.0; 3],
            life_ms: 1000, bounce_factor: 0.5, scale: 1.0,
        }]);
        assert_eq!(fx.chunk_models().len(), 2, "non-EV_DEBRIS chunks stay legacy");
    }

    #[test]
    fn gib_and_breakable_promotion_are_independent() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.set_blood_mode(1);
        fx.begin_frame(2000);
        let debris = event(EntityEvent::EV_DEBRIS, 0, &[]);
        let chunk = ChunkSpec {
            dynamic_gib: None,
            qpath: "models/chunks/rock/rock1_1.md3".into(),
            origin: [0.0, 0.0, 30.0], velocity: [1.0, 2.0, 3.0],
            angles: [0.0; 3], angle_velocity: [0.0; 3], life_ms: 1500,
            bounce_factor: 0.3, scale: 1.0,
        };
        fx.entity_event_prepared(&debris, &PreparedFxEvent::Chunks(vec![chunk]));
        let gibs = event(EntityEvent::EV_GIB_PLAYER, 0, &[]);
        fx.entity_event_prepared(&gibs, &PreparedFxEvent::Gibs {
            origin: [0.0, 0.0, 30.0], seed: 12345,
        });
        assert_eq!(fx.take_debris_spawns().len(), 1);
        assert_eq!(fx.take_gib_spawns().len(), 1);
        fx.resolve_debris_promotion(true);
        assert_eq!(fx.chunks.len(), 1);
        fx.resolve_gib_promotion(false);
        assert_eq!(fx.chunk_models().len(), 1);
    }

    #[test]
    fn glass_promotion_keeps_unaccepted_shards_and_preserves_uvs() {
        let assets = AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap();
        let mut fx = WeaponFx::new(assets);
        fx.begin_frame(1234);
        let specs = vec![ShardSpec {
            positions: [[1.0, 2.0, 3.0]; 4], uvs: [[0.0, 0.0]; 4],
            velocity: [0.0; 3], accel_z: -600.0, rotation: [0.0; 2],
            bounce: 0.2, delay_ms: 20,
        }; 3];
        for (index, spec) in specs.iter().cloned().enumerate() {
            fx.shards.push(Shard {
                spec, physics_candidate: Some(index), centre0: [1.0, 2.0, 3.0],
                centre: [1.0, 2.0, 3.0], velocity: [0.0; 3], angles: [0.0; 2],
                start_time: 1234, last_time: 1254, stationary: false,
            });
        }
        fx.pending_glass.extend(specs);
        assert_eq!(fx.take_glass_spawns().len(), 3);
        fx.resolve_glass_promotion(2);
        assert_eq!(fx.shards.len(), 1);
        assert_eq!(fx.shards[0].physics_candidate, None);
    }

    #[test]
    fn glass_shatter_tessellates_the_thin_face_and_delays_far_shards() {
        // A 200 x 4 x 120 window with the damage point at its centre.
        let bounds = [([-1.0e4; 3], [1.0e4; 3]), ([0.0, 0.0, 0.0], [200.0, 4.0, 120.0])];
        let bits = |v: f32| v.to_bits();
        let shatter = event(
            EntityEvent::EV_GLASS_SHATTER,
            0,
            &[("origin[0]", bits(100.0)), ("origin[1]", bits(2.0)), ("origin[2]", bits(60.0))],
        );
        let specs = glass_shards(&shatter, Some(1), &bounds, &[]);
        assert!(specs.len() > 20, "a window this size breaks into many shards: {}", specs.len());
        assert!(specs.iter().all(|shard| shard.positions.iter().all(|p| (p[1] - 2.0).abs() < 1e-3)), "shards lie in the thin axis' mid-plane");
        let near = specs.iter().filter(|shard| shard.delay_ms == 0).count();
        assert!(near > 0 && near < specs.len(), "the impact area falls at once, the rest is delayed");
        // Entity model unknown: falls back to the box around the damage point.
        assert_eq!(glass_shards(&shatter, None, &bounds, &[]).len(), specs.len());
        // Capped by pos.trTime.
        let capped = event(EntityEvent::EV_GLASS_SHATTER, 0, &[("origin[0]", bits(100.0)), ("origin[1]", bits(2.0)), ("origin[2]", bits(60.0)), ("pos.trTime", 7)]);
        assert_eq!(glass_shards(&capped, Some(1), &bounds, &[]).len(), 7);
    }

    #[test]
    fn glass_shatter_uses_rotated_authored_face_instead_of_bounds_plane() {
        let bounds = [([-1.0e4; 3], [1.0e4; 3]), ([0.0, 0.0, 0.0], [200.0, 200.0, 120.0])];
        let authored = [[0.0, 0.0, 0.0], [200.0, 200.0, 0.0],
                        [200.0, 200.0, 120.0], [0.0, 0.0, 120.0]];
        let faces = [None, Some(authored)];
        let bits = |v: f32| v.to_bits();
        let shatter = event(EntityEvent::EV_GLASS_SHATTER, 0,
            &[("origin[0]", bits(100.0)), ("origin[1]", bits(100.0)), ("origin[2]", bits(60.0))]);
        for model in [Some(1), None] {
            let shards = glass_shards(&shatter, model, &bounds, &faces);
            assert!(!shards.is_empty());
            assert!(shards.iter().all(|shard| shard.positions.iter().all(|p|
                (p[0] - p[1]).abs() < 1.0e-3)), "shards must remain on the angled pane");
        }
    }

    #[test]
    fn gib_counts_follow_cg_blood_and_launch_upwards() {
        assert!(gib_specs([0.0; 3], 1, 0).is_empty());
        assert!(gib_specs([0.0; 3], 1, 3).is_empty(), "mode 3 must never load stock gibs");
        let skull_or_brain = gib_specs([0.0; 3], 1, 1);
        assert_eq!(skull_or_brain.len(), 1);
        assert!(skull_or_brain[0].qpath.ends_with("skull.md3") || skull_or_brain[0].qpath.ends_with("brain.md3"));
        assert!(skull_or_brain[0].velocity[2] >= 0.0 && skull_or_brain[0].bounce_factor == 0.6);
        let mut fx = WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap());
        fx.set_blood_mode(1);
        fx.begin_frame(1_000);
        let gib = event(EntityEvent::EV_GIB_PLAYER, 0, &[]);
        fx.entity_event_prepared(&gib, &prepare(&gib));
        assert_eq!(fx.take_gib_spawns().len(), 1);
        assert_eq!(fx.chunk_models().len(), 1);
        let full = gib_specs([0.0; 3], 1, 2);
        assert_eq!(full.len(), 10);
        assert_eq!(full[0].qpath, skull_or_brain[0].qpath);
        assert_eq!(full[1..].iter().map(|part| part.qpath.as_str()).collect::<Vec<_>>(), vec![
            "models/gibs/abdomen.md3", "models/gibs/arm.md3", "models/gibs/chest.md3",
            "models/gibs/fist.md3", "models/gibs/foot.md3", "models/gibs/forearm.md3",
            "models/gibs/intestine.md3", "models/gibs/leg.md3", "models/gibs/leg.md3",
        ]);
        assert!(full.iter().all(|part| (10_000..=16_000).contains(&part.life_ms)
            && part.bounce_factor == 0.6 && (0.0..=500.0).contains(&part.velocity[2])));
        assert_eq!(full[0].life_ms, skull_or_brain[0].life_ms);
        fx.set_blood_mode(2);
        fx.begin_frame(2_000);
        fx.entity_event_prepared(&gib, &prepare(&gib));
        assert_eq!(fx.take_gib_spawns().len(), 10);
        assert_eq!(fx.chunk_models().len(), 11, "old mode-1 chunk remains until expiry");
        fx.set_blood_mode(3);
        fx.begin_frame(3_000);
        fx.entity_event_prepared(&gib, &prepare(&gib));
        assert!(fx.take_gib_spawns().is_empty());
        let requests = fx.take_dynamic_gib_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].entity, gib.entity_num);
        assert_eq!(fx.chunk_models().len(), 11, "mode 3 creates no stock chunks");
    }
}

#[cfg(test)]
mod tripmine_laser_tests {
    use super::*;
    #[test]
    fn tripmine_fx_obeys_fixed_rate_per_entity_and_resets_after_rearming() {
        let mut states = HashMap::new();
        let o = [10.0, 20.0, 30.0];
        let d = [1.0, 0.0, 0.0];
        let e = "tripMine/laserMP";
        let mut emissions = 0;
        for time in 0..1000 {
            if tripmine_sample_due(&mut states, 5, time, 90, e, o, d) { emissions += 1; }
        }
        assert!((89..=91).contains(&emissions), "90 Hz emission got {emissions}");
        assert_eq!(states.len(), 1);
        // Slow moving/attached lasers should stay rate limited too.
        let mut moving = HashMap::new();
        let mut moving_emissions = 0;
        for time in 0..1000 {
            let start = [time as f32 * 0.1, 0.0, 0.0];
            if tripmine_sample_due(&mut moving, 15, time, 90, e, start, d) {
                moving_emissions += 1;
            }
        }
        assert!((89..=91).contains(&moving_emissions));
        assert!(tripmine_sample_due(&mut states, 6, 500, 90, e, o, d));
        assert!(!tripmine_sample_due(&mut states, 6, 501, 90, e, o, d));
        // Moved mine / entity-number reuse must emit immediately.
        assert!(tripmine_sample_due(&mut states, 6, 502, 90, e, [75.0, 20.0, 30.0], d));
        assert!(tripmine_sample_due(&mut states, 6, 503, 0, e, o, d));
        assert!(tripmine_sample_due(&mut states, 6, 504, 0, e, o, d));
        // Seek backwards or restart must not preserve the prior cadence.
        assert!(tripmine_sample_due(&mut states, 6, 100, 90, e, o, d));
    }

    #[test]
    fn tripmine_fx_cadence_does_not_backfill_or_burst_after_long_frames() {
        let mut states = HashMap::new();
        let o = [0.0; 3];
        let d = [0.0, 1.0, 0.0];
        assert!(tripmine_sample_due(&mut states, 1, 0, 90, "tripMine/laserMP", o, d));
        assert!(tripmine_sample_due(&mut states, 1, 100, 90, "tripMine/laserMP", o, d));
        assert!(!tripmine_sample_due(&mut states, 1, 101, 90, "tripMine/laserMP", o, d));
    }


    #[test]
    fn tripmine_emission_uses_mount_direction_force_sight_and_advancing_time() {
        use jka_protocol::{gamestate::{EntityState, ENTITY_FIELDS}, server::{PlayerState, Snapshot}};
        let mut fx = WeaponFx::new(AssetSearchPath::open_search_dirs(Vec::<std::path::PathBuf>::new()).unwrap());
        // Observe presentation requests without requiring installed game assets.
        let (tx, rx) = mpsc::channel();
        fx.worker_tx = tx;
        let mut state = EntityState { number: 7, fields: [0; ENTITY_FIELDS.len()] };
        let set = |state: &mut EntityState, name: &str, bits: u32| {
            state.fields[ENTITY_FIELDS.iter().position(|(field, _)| *field == name).unwrap()] = bits;
        };
        set(&mut state, "time", (-1_i32) as u32);
        set(&mut state, "weapon", WP_TRIP_MINE as u32);
        set(&mut state, "eFlags", EF_FIRING as u32);
        set(&mut state, "pos.trDelta[1]", 2.0_f32.to_bits());
        let mut entity = PresentedEntity {
            number: 7, entity_type: super::super::ET_GENERAL,
            origin: [10.0, 20.0, 30.0], angles: [0.0; 3], state,
        };
        for (step, (active, level, glow, count)) in [
            (false, 3, false, 1), (true, 1, false, 3),
            (true, 2, false, 5), (true, 3, false, 7), (true, 3, true, 1),
        ].into_iter().enumerate() {
            let mut player_state = PlayerState::default();
            assert!(player_state.set_field_bits("fd.forcePowersActive", if active { 1 << FP_SEE } else { 0 }));
            assert!(player_state.set_field_bits("fd.forcePowerLevel[FP_SEE]", level));
            let mut game = ClientGameState::new();
            game.set_initial_snapshot(&Snapshot {
                server_time: 1000, message_num: 1, delta_num: -1, snap_flags: 0, ping: 0,
                server_command_num: 0, area_mask: [0; 32], player_state,
                vehicle_player_state: None, entities: Vec::new(),
            }).unwrap();
            set(&mut entity.state, "bolt2", u32::from(glow));
            let time = 1000 + step as i32 * 16;
            fx.begin_frame(time);
            fx.tripmine_laser(&entity, &game);
            let plays: Vec<_> = rx.try_iter().filter_map(|command| match command {
                FxWorkerCommand::PlayDir { name, origin, dir, .. } => Some((name, origin, dir)),
                _ => None,
            }).collect();
            assert_eq!(plays.len(), count);
            for (name, origin, dir) in plays {
                assert_eq!(name, if glow { "tripMine/glowbit" } else { "tripMine/laserMP" });
                assert_eq!(origin, [16.6, 20.0, 30.0], "mount angle controls the offset");
                assert_eq!(dir, [0.0, 1.0, 0.0], "trajectory controls the beam direction");
            }
            fx.begin_frame(time);
            fx.tripmine_laser(&entity, &game);
            assert!(!rx.try_iter().any(|command| matches!(command, FxWorkerCommand::PlayDir { .. })),
                "paused frames must not accumulate standing effects");
        }
    }

    #[test]
    fn standing_tripmine_selection_matches_taystjk() {
        assert_eq!(armed_tripmine_effect(-1, WP_TRIP_MINE, EF_FIRING, 0), Some("tripMine/laserMP"));
        assert_eq!(armed_tripmine_effect(-1, WP_TRIP_MINE, EF_FIRING, 1), Some("tripMine/glowbit"));
        assert_eq!(armed_tripmine_effect(0, WP_TRIP_MINE, EF_FIRING, 0), None);
        assert_eq!(armed_tripmine_effect(-1, WP_TRIP_MINE, 0, 0), None);
        assert_eq!(armed_tripmine_effect(-1, WP_DISRUPTOR, EF_FIRING, 0), None);
    }
}
