//! japro `sailing` branch weapon ripples (cg_sailing.c), feeding the shared
//! Ninja wake through `jka_river::river_ninja::WakeImpacts`:
//! - `explosion_event` = CG_SailingExplosionEvent (+ _ExplosionPreset,
//!   _ExplosionIsDuplicate), called from the same events as cg_event.c.
//! - `track_projectiles` = CG_SailingTrackProjectile (+ _ProjectileRippleScale),
//!   called for every presented ET_MISSILE like CG_Missile.
//!
//! Host substitution: japro tests its analytical sailing ocean (wave height
//! plus a BSP CONTENTS_WATER column probe). This client has no sailing ocean,
//! so the surface is the BSP liquid itself: a trace for the surface plane
//! replaces the wave evaluation and the 7-step entry bisection, and the
//! water's own wave/current velocity is zero. Lava and slime are included with
//! water because the lava and acid fields consume the same wake. Drawn liquid sheets (upward
//! lava/water shader faces) count as well: a map may draw liquid with no
//! liquid brush under it (mp/ffa5's lava is a face on a nodraw brush).
use jka_movement::{CollisionWorld, TraceQuery, TraceWorld, ENTITY_NONE};
use jka_river::river_ninja::{ActorKind, ActorSample, WakeImpacts};

/// CONTENTS_LAVA | CONTENTS_WATER | CONTENTS_SLIME (the promoted acid uses the same wake).
const LIQUID: i32 = 0x2 | 0x4 | 0x0002_0000;
const EF_ALT_FIRING: i32 = 1 << 10;
const EF_JETPACK_ACTIVE: i32 = 1 << 11;
const TR_STATIONARY: i32 = 0;
/// JKA weapon_t / effectTypes_t values used by the presets.
const WP_NONE: i32 = 0;
const WP_STUN_BATON: i32 = 1;
const WP_SABER: i32 = 3;
const WP_BRYAR_PISTOL: i32 = 4;
const WP_REPEATER: i32 = 8;
const WP_FLECHETTE: i32 = 10;
const WP_ROCKET_LAUNCHER: i32 = 11;
const WP_THERMAL: i32 = 12;
const WP_DET_PACK: i32 = 14;
const WP_CONCUSSION: i32 = 15;
const WP_NUM_WEAPONS: i32 = 19;
const G2_MODEL_PART: i32 = 50;
pub(in crate::app) const EFFECT_NONE: i32 = 0;
/// japro SAILING_EXPLOSION_DEDUPE_* and SAILING_PROJECTILE_STATE_MAX_GAP.
const DEDUPE_COUNT: usize = 16;
const DEDUPE_TIME: i32 = 100;
const DEDUPE_DISTANCE: f32 = 12.0;
const PROJECTILE_MAX_GAP: i32 = 250;
const MAX_GENTITIES: usize = 1024;

#[derive(Clone, Copy)]
struct Preset { radius: f32, strength: f32, vertical_reach: f32 }

/// CG_SailingExplosionPreset: effect presets first, then weapon presets.
fn explosion_preset(weapon: i32, alt: bool, effect: i32) -> Option<(Preset, i32)> {
    let p = |radius, strength, vertical_reach| Preset { radius, strength, vertical_reach };
    // EFFECT_EXPLOSION_DETPACK 6, _TRIPMINE 5, _FLECHETTE 7, _DEMP2ALT 9,
    // EFFECT_EXPLOSION 2, _PAS 3, _TURRET 10.
    let by_effect = match effect {
        6 => Some(p(112.0, 520.0, 180.0)),
        5 => Some(p(96.0, 420.0, 160.0)),
        7 => Some(p(72.0, 300.0, 128.0)),
        9 => Some(p(96.0, 350.0, 160.0)),
        2 | 3 | 10 => Some(p(112.0, 480.0, 180.0)),
        _ => None,
    };
    if let Some(preset) = by_effect { return Some((preset, WP_NUM_WEAPONS * 2 + effect)); }
    let preset = match weapon {
        WP_ROCKET_LAUNCHER => p(88.0, 420.0, 160.0),
        WP_THERMAL => p(96.0, 460.0, 160.0),
        WP_REPEATER if alt => p(72.0, 320.0, 128.0),
        WP_CONCUSSION if alt => p(80.0, 360.0, 140.0),
        WP_CONCUSSION => p(96.0, 440.0, 160.0),
        WP_DET_PACK => p(112.0, 520.0, 180.0),
        _ => return None,
    };
    Some((preset, weapon * 2 + i32::from(alt)))
}

/// CG_SailingProjectileRippleScale.
fn projectile_ripple_scale(weapon: i32, flags: i32) -> f32 {
    if flags & EF_JETPACK_ACTIVE != 0 { return 0.32; }
    match weapon {
        WP_ROCKET_LAUNCHER => 0.32,
        WP_THERMAL => 0.28,
        WP_FLECHETTE | WP_REPEATER => if flags & EF_ALT_FIRING != 0 { 0.25 } else { 0.20 },
        _ => 0.18,
    }
}

/// Liquid surface plane crossed by the vertical segment `top -> bottom`.
fn liquid_surface(world: &mut CollisionWorld, x: f32, y: f32, top: f32, bottom: f32) -> Option<f32> {
    let hit = world.trace(TraceQuery { start: [x, y, top], end: [x, y, bottom], mins: [0.0; 3], maxs: [0.0; 3],
        pass_entity: ENTITY_NONE, mask: LIQUID });
    if hit.fraction >= 1.0 || hit.start_solid != 0 || hit.all_solid != 0 || hit.normal[2] <= 0.0 { return None; }
    // CM offsets hit.end by SURFACE_CLIP_EPSILON; prefer the plane equation.
    let z = if hit.normal[2] > 0.99 && hit.distance.is_finite() {
        (hit.distance - hit.normal[0] * x - hit.normal[1] * y) / hit.normal[2]
    } else { hit.end[2] };
    z.is_finite().then_some(z)
}

fn in_liquid(world: &mut CollisionWorld, point: [f32; 3]) -> bool {
    world.point_contents(point, ENTITY_NONE) & LIQUID != 0
}

/// Entry point of `from -> to` into a liquid brush: (fraction, point).
fn brush_entry(world: &mut CollisionWorld, from: [f32; 3], to: [f32; 3]) -> Option<(f32, [f32; 3])> {
    let hit = world.trace(TraceQuery { start: from, end: to, mins: [0.0; 3], maxs: [0.0; 3],
        pass_entity: ENTITY_NONE, mask: LIQUID });
    (hit.fraction < 1.0 && hit.start_solid == 0 && hit.all_solid == 0).then_some((hit.fraction, hit.end))
}

/// The map's liquid queries: collision brushes, and drawn liquid sheets
/// (upward lava/water shader faces) that may have no brush volume.
pub(in crate::app) struct Liquid<'a> {
    pub(in crate::app) world: Option<&'a mut CollisionWorld>,
    pub(in crate::app) sheets: Option<&'a jka_assets::bsp::MarkSurfaces>,
}

/// The shared wake's joint contact band, in map units.
fn contact_band() -> f32 {
    jka_ninja::wake_contact_half_height_cm() / crate::ninja_fire_debug::CM_PER_MAP_UNIT
}

#[derive(Clone, Copy, Default)]
struct Recent { valid: bool, origin: [f32; 3], key: i32, time: i32 }

#[derive(Clone, Copy, Default)]
struct ProjectileState {
    valid: bool,
    weapon: i32,
    owner: i32,
    previous_origin: [f32; 3],
    previous_time: i32,
    last_seen: i32,
    inside: bool,
    emitted: bool,
    flags: i32,
    trajectory: crate::cgame::Trajectory,
}

#[derive(Clone, Copy)]
struct MoverState { id: u16, z: f32, time: i32, last_ring: Option<i32> }

pub(in crate::app) struct WaterImpacts {
    pub(in crate::app) ripples: WakeImpacts,
    recent: [Recent; DEDUPE_COUNT],
    recent_next: usize,
    projectiles: Box<[ProjectileState]>,
    last_frame: Option<i32>,
    /// Vertical motion of the brush models in the wake records, by entity.
    movers: Vec<MoverState>,
    /// This frame's missile swept boxes for river solver bodies.
    pub(in crate::app) probes: Vec<ActorSample>,
}

impl Default for WaterImpacts {
    fn default() -> Self {
        Self { ripples: WakeImpacts::default(), recent: [Recent::default(); DEDUPE_COUNT], recent_next: 0,
            projectiles: vec![ProjectileState::default(); MAX_GENTITIES].into_boxed_slice(), last_frame: None,
            movers: Vec::new(), probes: Vec::new() }
    }
}

impl WaterImpacts {
    pub(in crate::app) fn clear(&mut self) {
        self.ripples.clear();
        self.recent = [Recent::default(); DEDUPE_COUNT];
        self.projectiles.fill(ProjectileState::default());
        self.last_frame = None;
        self.movers.clear();
        self.probes.clear();
    }

    /// Rings for travelling brush models (scripted func_static, lifts, doors) that sink into or
    /// rise out of a liquid: the 2D wake fields see no stroke from vertical motion.
    pub(in crate::app) fn track_movers(&mut self, liquid: Liquid<'_>, records: &[ActorSample], time: i32) {
        /// Slower than this (map units/s) the water closes without a ripple.
        const MIN_SPEED: f32 = 8.0;
        let Liquid { mut world, sheets } = liquid;
        let mut next = Vec::with_capacity(self.movers.len());
        for r in records.iter().filter(|r| r.kind == ActorKind::Mover) {
            let z = r.origin_map[2];
            let old = self.movers.iter().find(|m| m.id == r.id && time >= m.time && time - m.time <= PROJECTILE_MAX_GAP).copied();
            let mut state = MoverState { id: r.id, z, time, last_ring: old.and_then(|m| m.last_ring) };
            if let Some(old) = old.filter(|m| m.time == time) { next.push(old); continue; }
            let speed = old.map_or(0.0, |m| (m.z - z) * 1000.0 / (time - m.time) as f32);
            let due = state.last_ring.is_none_or(|t| time - t >= jka_river::river_ninja::DISPLACEMENT_MS);
            if speed.abs() >= MIN_SPEED && due {
                let [x, y, _] = r.origin_map;
                let (top, bottom) = (r.maxs_map[2], r.mins_map[2]);
                let surface = world.as_deref_mut().and_then(|w| liquid_surface(w, x, y, top, bottom))
                    .or_else(|| sheets.and_then(|s| s.liquid_height_near(x, y, 0.5 * (top + bottom), 0.5 * (top - bottom))));
                if let Some(surface) = surface {
                    let footprint = 0.25 * (r.maxs_map[0] - r.mins_map[0] + r.maxs_map[1] - r.mins_map[1]);
                    self.ripples.push_displacement([x, y, surface], footprint, speed, contact_band(), time);
                    state.last_ring = Some(time);
                }
            }
            next.push(state);
        }
        self.movers = next;
    }

    /// CG_SailingExplosionIsDuplicate.
    fn is_duplicate(&mut self, origin: [f32; 3], key: i32, time: i32) -> bool {
        let max = DEDUPE_DISTANCE * DEDUPE_DISTANCE;
        let duplicate = self.recent.iter().any(|r| r.valid && r.key == key
            && time - r.time >= 0 && time - r.time <= DEDUPE_TIME
            && (0..3).map(|a| (origin[a] - r.origin[a]).powi(2)).sum::<f32>() <= max);
        if duplicate { return true; }
        self.recent[self.recent_next] = Recent { valid: true, origin, key, time };
        self.recent_next = (self.recent_next + 1) % DEDUPE_COUNT;
        false
    }

    /// CG_SailingExplosionEvent. `time` is the presentation time (cg.time).
    pub(in crate::app) fn explosion_event(&mut self, liquid: Liquid<'_>, origin: [f32; 3],
        weapon: i32, alt: bool, effect: i32, time: i32) {
        if !jka_river::river_ninja::wake_enabled() || !origin.iter().all(|v| v.is_finite()) { return; }
        let Some((preset, key)) = explosion_preset(weapon, alt, effect) else { return };
        // Surface within vertical reach of the explosion (no_bsp_water / too_far):
        // the nearer of the liquid brush surface and a drawn liquid sheet.
        let reach = preset.vertical_reach;
        let brush = liquid.world.and_then(|world| liquid_surface(world, origin[0], origin[1], origin[2] + reach, origin[2] - reach));
        let sheet = liquid.sheets.and_then(|s| s.liquid_height_near(origin[0], origin[1], origin[2], reach));
        let Some(surface) = [brush, sheet].into_iter().flatten()
            .min_by(|a, b| (a - origin[2]).abs().total_cmp(&(b - origin[2]).abs())) else {
            // River water lives only in the river sim: let its contact decide.
            if !self.is_duplicate(origin, key, time) {
                self.ripples.push_unresolved_explosion(origin, preset.radius, preset.strength, reach, time);
            }
            return;
        };
        let distance = (origin[2] - surface).abs();
        if distance >= reach { return; }
        if self.is_duplicate(origin, key, time) { return; }
        let mut attenuation = 1.0 - distance / reach;
        attenuation = attenuation * attenuation * (3.0 - 2.0 * attenuation);
        let sign = if origin[2] > surface { -1.0 } else { 1.0 };
        self.ripples.push_explosion([origin[0], origin[1], surface], preset.radius,
            preset.strength * attenuation * sign, contact_band(), time);
    }

    /// Entry ripple at `fraction` of one tracked step.
    fn emit_entry(&mut self, (fraction, point): (f32, [f32; 3]),
        trajectory: crate::cgame::Trajectory, weapon: i32, flags: i32, from_time: i32, to_time: i32) {
        let entry_time = from_time + ((to_time - from_time) as f32 * fraction) as i32;
        // BG_EvaluateTrajectoryDelta (exact for linear and gravity).
        let (a, b) = (trajectory.evaluate(entry_time - 5), trajectory.evaluate(entry_time + 5));
        let velocity = std::array::from_fn(|i| (b[i] - a[i]) / 0.010);
        self.ripples.push_projectile(point, velocity, projectile_ripple_scale(weapon, flags), contact_band(), to_time);
    }

    /// A missile that crossed into liquid and hit the bottom within one
    /// presented frame is never seen inside, so CG_SailingTrackProjectile's
    /// in/out test misses it (japro's deep sailing ocean never needs this).
    /// The hit/miss event rides on the missile's own entity: run the same
    /// entry test over the final step, last tracked position -> impact.
    pub(in crate::app) fn missile_impact_entry(&mut self, liquid: Liquid<'_>, number: u16,
        weapon: i32, impact: [f32; 3], time: i32) {
        if !jka_river::river_ninja::wake_enabled() || !impact.iter().all(|v| v.is_finite()) { return; }
        let Some(st) = self.projectiles.get(usize::from(number)).copied() else { return };
        if !st.valid || st.emitted || st.inside || st.weapon != weapon
            || time < st.previous_time || time - st.last_seen > PROJECTILE_MAX_GAP { return; }
        let Liquid { mut world, sheets } = liquid;
        let contents = world.as_deref_mut()
            .and_then(|w| if in_liquid(w, impact) { brush_entry(w, st.previous_origin, impact) } else { None });
        let entry = contents.or_else(|| sheets.and_then(|s| s.liquid_crossing(st.previous_origin, impact)));
        if let Some(entry) = entry {
            self.emit_entry(entry, st.trajectory, weapon, st.flags, st.previous_time, time);
            self.projectiles[usize::from(number)].emitted = true;
        }
    }

    /// CG_SailingTrackProjectile for every presented ET_MISSILE this frame.
    pub(in crate::app) fn track_projectiles(&mut self, liquid: Liquid<'_>,
        entities: &[crate::cgame::PresentedEntity], time: i32, game: &crate::cgame::ClientGameState) {
        // cg.frametime for the first-sight lookback.
        let frametime = self.last_frame.map_or(0, |last| time.saturating_sub(last));
        self.last_frame = Some(time);
        self.probes.clear();
        let Liquid { mut world, sheets } = liquid;
        if world.is_none() && sheets.is_none() { return; }
        for entity in entities {
            if entity.presentation_kind() != crate::cgame::EntityPresentationKind::Missile { continue; }
            if game.duel_hides_missile(entity) {
                if let Some(slot) = self.projectiles.get_mut(usize::from(entity.number)) { *slot = Default::default(); }
                continue;
            }
            let state = &entity.state;
            let weapon = state.field_i32("weapon").unwrap_or(WP_NONE);
            if state.field_i32("pos.trType").unwrap_or(TR_STATIONARY) == TR_STATIONARY
                || matches!(weapon, WP_NONE | WP_SABER | G2_MODEL_PART | WP_STUN_BATON)
                || (weapon == WP_BRYAR_PISTOL && state.field_i32("saberInFlight").unwrap_or(0) != 0) { continue; }
            let number = usize::from(entity.number);
            if number >= MAX_GENTITIES { continue; }
            let owner = state.field_i32("owner").unwrap_or(-1);
            let current = entity.origin;
            if !current.iter().all(|v| v.is_finite()) { continue; }
            let st = self.projectiles[number];
            // japro also matches cent->trailTime (snapshot entry time). The gap
            // test covers slot reuse here: G_Spawn keeps a freed slot for 1 s.
            let same = st.valid && st.weapon == weapon && st.owner == owner
                && time >= st.previous_time && time - st.last_seen <= PROJECTILE_MAX_GAP;
            let trajectory = crate::cgame::Trajectory::of(state, "pos");
            let (mut st, previous, previous_time, previous_inside) = if same {
                (st, st.previous_origin, st.previous_time, st.inside)
            } else {
                let st = ProjectileState { valid: true, weapon, owner, ..Default::default() };
                let previous_time = time.saturating_sub(frametime.max(50)).max(trajectory.time);
                let previous = if previous_time < time { trajectory.evaluate(previous_time) } else { current };
                let inside = world.as_deref_mut().is_some_and(|w| in_liquid(w, previous));
                (st, previous, previous_time, inside)
            };
            let inside = world.as_deref_mut().is_some_and(|w| in_liquid(w, current));
            let flags = state.field_i32("eFlags").unwrap_or(0);
            if !st.emitted {
                // Liquid brush volume (japro's in/out test), else a drawn
                // liquid sheet with no volume under it.
                let contents = if !previous_inside && inside {
                    world.as_deref_mut().and_then(|w| brush_entry(w, previous, current))
                } else { None };
                if let Some(entry) = contents.or_else(|| sheets.and_then(|s| s.liquid_crossing(previous, current))) {
                    self.emit_entry(entry, trajectory, weapon, flags, previous_time, time);
                    st.emitted = true;
                }
            }
            if !st.emitted {
                // River sim water is invisible here: send this frame's swept
                // box like a player body; the river stamps it only where its
                // surface lies inside. Approximate by design (cheap).
                let (a, b) = (trajectory.evaluate(time - 5), trajectory.evaluate(time + 5));
                let velocity = std::array::from_fn(|i| (b[i] - a[i]) / 0.010);
                if let Some(velocity) = jka_river::river_ninja::projectile_wake_velocity(velocity,
                    projectile_ripple_scale(weapon, flags)) {
                    let r = jka_river::river_ninja::PROJECTILE_RADIUS;
                    let lo: [f32; 3] = std::array::from_fn(|i| previous[i].min(current[i]));
                    let hi: [f32; 3] = std::array::from_fn(|i| previous[i].max(current[i]));
                    self.probes.push(ActorSample { id: entity.number, kind: ActorKind::ImpactProbe, continuity: 0,
                        time_ms: time, origin_map: current,
                        mins_map: [lo[0] - r, lo[1] - r, lo[2] - 1.0], maxs_map: [hi[0] + r, hi[1] + r, hi[2] + 1.0],
                        velocity_map_s: Some(velocity), grounded: false, river_bones: None });
                }
            }
            st.inside = inside;
            st.flags = flags;
            st.trajectory = trajectory;
            st.previous_time = time;
            st.last_seen = time;
            st.previous_origin = current;
            self.projectiles[number] = st;
        }
    }
}
