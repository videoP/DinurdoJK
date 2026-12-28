//! What the modern Force styles react to: how soon a timed power runs out, and
//! what just happened to the player who holds it.
//!
//! No upstream client does this. The times are the server's: WP_ForcePowerStart
//! and WP_ForcePowerRun (w_force.c), the same in JKA, jaPRO and JK2. The network
//! sends neither the end time nor the level of a power. So the start is taken from
//! the `forcePowersActive` bit, and the level from how long the power lasted before.
//! The Force pool and the health, which can end a power early, are only known
//! for the followed player.

use super::physics::ANIM_TOGGLEBIT;
use super::attachments::JAPRO_CINFO2_WTTRIBES;
use super::{
    AnimationSet, PlayerPresenter, PresentedEntity, EF_DEAD, ET_NPC, ET_PLAYER, FP_ABSORB, FP_PROTECT, FP_RAGE,
    FP_SPEED,
};
use crate::cgame::PresentationEvent;
use jka_protocol::entity_event::EntityEvent;

/// Heal, jump, mind trick, grip, lightning, team heal, team force and drain. Push
/// and pull never set a bit: their gesture tells.
const CAST_BITS: i32 = 1 | 1 << 1 | 1 << 5 | 1 << 6 | 1 << 7 | 1 << 11 | 1 << 12 | 1 << 13;

/// `forcePowerDuration` per level, shortest first.
const TIMED: [(i32, &[i32]); 4] = [
    (FP_SPEED, &[10_000, 15_000, 20_000]),
    (FP_RAGE, &[8_000, 14_000, 20_000]),
    (FP_PROTECT, &[20_000]),
    (FP_ABSORB, &[20_000]),
];

/// A power fails for this long before its end, a short one for 3/10 of its time.
const WEAR_MS: i32 = 4000;
/// Snapshots are 25 to 50 ms apart.
const END_SLACK_MS: i32 = 150;
/// Still on this long after the expected end: the expectation was wrong.
const OVERRUN_MS: i32 = 400;
/// Longer without news than this: what happened meanwhile is not replayed.
const UNSEEN_MS: i32 = 500;
/// Out of sight for this long, a player is forgotten.
const FORGET_MS: i32 = 30_000;
pub(super) const SURGE_MS: f32 = 500.0;
/// Force spent again this soon belongs to the same surge.
const SAME_SURGE_MS: i32 = 220;
/// Lightning, drain and grip spend for as long as they are held.
const STEADY_BITS: i32 = 1 << 6 | 1 << 7 | 1 << 13;
const STEADY_MS: i32 = 400;
const JUMP_BIT: i32 = 1 << 1;
/// After a blow the pool falls because of the blow.
const BLOW_MS: i32 = 200;
const STRAIN_MS: f32 = 900.0;
/// EV_FALL below this is a soft landing.
const HARD_LANDING: i32 = 20;

/// Longer than the server's steps from one point to the next.
const REFILL_MS: i32 = 450;

/// The followed player's own numbers, from playerState.
#[derive(Clone, Copy, Debug)]
pub struct ForceReserve {
    pub client: u16,
    pub force: i32,
    pub health: i32,
}

/// The player spends Force, lands hard or breaks the water.
#[derive(Clone, Copy)]
pub(super) struct Surge {
    time: i32,
    /// 0..1, from what it cost.
    pub power: f32,
    /// It comes up from the feet, not out of the chest.
    pub rises: bool,
}

pub(in crate::cgame) struct ForceVitals {
    last: i32,
    active: i32,
    torso: i32,
    submerged: bool,
    /// When each timed power came on, if that was seen.
    since: [Option<i32>; TIMED.len()],
    /// How long each is expected to last.
    lasts: [i32; TIMED.len()],
    /// 0 for most of the time, rising to 1 at the end. Kept once a power is off.
    wear: [f32; TIMED.len()],
    /// 0..1: hurt or drained a moment ago.
    strain: f32,
    surged: Option<Surge>,
    /// The Force pool a frame ago. Only of the followed player.
    pool: Option<i32>,
    struck: Option<i32>,
    /// When the player last pushed or pulled, and whether it was a pull.
    thrown: Option<(i32, bool)>,
    /// When the pool last rose.
    refilled: Option<i32>,
    /// The last moment that makes a heart skip: a surge, a wound or a drain.
    pub(super) jolted: Option<i32>,
}

impl ForceVitals {
    fn new(now: i32, active: i32, torso: i32) -> Self {
        Self {
            last: now, active, torso, submerged: false, since: [None; TIMED.len()],
            lasts: TIMED.map(|(_, lasts)| lasts[lasts.len() - 1]), wear: [0.0; TIMED.len()],
            strain: 0.0, surged: None, pool: None, struck: None, thrown: None, refilled: None, jolted: None,
        }
    }

    fn slot(power: i32) -> usize { TIMED.iter().position(|(id, _)| *id == power).unwrap_or(0) }

    /// 0 while the power is only running, 1 as it ends.
    pub(super) fn wear(&self, power: i32) -> f32 { self.wear[Self::slot(power)] }

    /// The wear, with a share of what the player is suffering right now.
    pub(super) fn unstable(&self, power: i32) -> f32 {
        1.0 - (1.0 - self.wear(power)) * (1.0 - 0.5 * self.strain)
    }

    /// 1 at a surge, falling evenly to 0.
    pub(super) fn surge(&self) -> f32 {
        self.surged.map_or(0.0, |surge| 1.0 - (self.last - surge.time).max(0) as f32 / SURGE_MS).max(0.0)
    }

    pub(super) fn latest_surge(&self) -> Option<Surge> { self.surged.filter(|_| self.surge() > 0.0) }

    /// The surge as plain brightness: strong at once, then fading.
    pub(super) fn flare(&self) -> f32 {
        self.latest_surge().map_or(0.0, |surge| surge.power * self.surge())
    }

    /// The followed player: the exact Force pool is known, and nobody else is told.
    pub(super) fn own(&self) -> bool { self.pool.is_some() }

    pub(super) fn strain(&self) -> f32 { self.strain }

    /// Pushed (false) or pulled (true) a moment ago.
    pub(super) fn threw(&self, now: i32) -> Option<bool> {
        self.thrown.filter(|(at, _)| (0..=UNSEEN_MS).contains(&(now - at))).map(|(_, pull)| pull)
    }

    /// The pool is filling up, point by point. Known only for the followed player.
    pub(super) fn refills(&self, now: i32) -> bool {
        self.refilled.is_some_and(|at| (0..=REFILL_MS).contains(&(now - at)))
    }

    pub(super) fn submerged(&self) -> bool { self.submerged }

    fn suffer(&mut self, amount: f32, time: i32) {
        self.strain = (self.strain + amount).min(1.0);
        self.jolted = Some(time);
        self.struck = Some(time);
    }

    fn surge_at(&mut self, time: i32, power: f32, rises: bool) {
        let power = power.min(1.0);
        if let Some(surge) = self.surged.as_mut().filter(|surge| (0..SAME_SURGE_MS).contains(&(time - surge.time))) {
            surge.power = surge.power.max(power);
            return;
        }
        self.surged = Some(Surge { time, power, rises });
        self.jolted = Some(time);
    }

    /// Force spent since the last frame. The pool tells it exactly. For others the
    /// bits and gestures have to do.
    fn spend(&mut self, now: i32, active: i32, threw: bool, tribes: bool, reserve: Option<ForceReserve>) {
        let steady = active & STEADY_BITS != 0;
        let rises = active & JUMP_BIT != 0 && !steady && !threw;
        if threw || active & !self.active & CAST_BITS != 0 { self.surge_at(now, 0.6, rises); }
        let Some(reserve) = reserve else {
            let quiet = self.surged.is_none_or(|surge| now - surge.time >= STEADY_MS);
            if steady && quiet { self.surge_at(now, 0.5, false); }
            return;
        };
        let fell = self.pool.map_or(0, |pool| pool - reserve.force);
        if fell < 0 { self.refilled = Some(now); }
        let blow = self.struck.is_some_and(|at| now - at < BLOW_MS);
        // Protect and Absorb take single points to stay up. WT_TRIBES Absorb takes 5.
        let upkeep = if tribes && active & (1 << FP_ABSORB) != 0 { 5 }
            else { i32::from(!steady && active & JUMP_BIT == 0) };
        if fell > upkeep && !blow { self.surge_at(now, 0.4 + fell as f32 / 25.0, rises); }
    }

    fn advance(
        &mut self, now: i32, active: i32, torso: i32, submerged: bool, tribes: bool, reserve: Option<ForceReserve>,
    ) {
        let elapsed = now - self.last;
        let seen = elapsed <= UNSEEN_MS;
        if seen {
            let gesture = match AnimationSet::name(torso & !ANIM_TOGGLEBIT).filter(|_| torso != self.torso) {
                Some("BOTH_FORCEPUSH") => Some(false),
                Some("BOTH_FORCEPULL") => Some(true),
                _ => None,
            };
            self.spend(now, active, gesture.is_some(), tribes, reserve);
            if submerged != self.submerged { self.surge_at(now, 0.5, true); }
            if let Some(pull) = gesture { self.thrown = Some((now, pull)); }
        }
        self.pool = reserve.map(|reserve| reserve.force);
        self.strain *= (-elapsed as f32 / STRAIN_MS).exp();

        for (slot, (power, levels)) in TIMED.into_iter().enumerate() {
            let on = active & (1 << power) != 0;
            let was_on = self.active & (1 << power) != 0;
            if !on {
                // Ended by itself after exactly a level's time: that is the level.
                if let Some(start) = self.since[slot].take().filter(|_| seen) {
                    if let Some(level) = levels.iter().find(|&&level| (now - start - level).abs() <= END_SLACK_MS) {
                        self.lasts[slot] = *level;
                    }
                }
                continue;
            }
            if !was_on {
                self.since[slot] = seen.then_some(now);
                self.wear[slot] = 0.0;
            }
            let mut fade = WEAR_MS;
            let mut left = i32::MAX;
            if let Some(start) = self.since[slot] {
                let on_for = now - start;
                if on_for > self.lasts[slot].saturating_add(OVERRUN_MS) {
                    // A higher level, or a server with its own times.
                    self.lasts[slot] = levels.iter().copied()
                        .find(|&level| level + OVERRUN_MS >= on_for).unwrap_or(i32::MAX);
                }
                // jaPRO WT_TRIBES keeps Protect up for a minute.
                let lasts = if tribes && power == FP_PROTECT { 60_000 } else { self.lasts[slot] };
                fade = fade.min(lasts / 10 * 3);
                left = lasts.saturating_sub(on_for);
            }
            if let Some(reserve) = reserve {
                // WP_ForcePowerRun: one point of the pool, or two of health, per step.
                let ends = match power {
                    FP_PROTECT => reserve.force * 300,
                    FP_ABSORB => reserve.force * if tribes { 120 } else { 600 },
                    FP_RAGE => reserve.health / 2 * match self.lasts[slot] { 8_000 => 150, 14_000 => 300, _ => 450 },
                    _ => i32::MAX,
                };
                left = left.min(ends);
            }
            let target = 1.0 - (left as f32 / fade.max(1) as f32).clamp(0.0, 1.0);
            // A hit takes a bite out of the pool, an absorbed power refills it.
            self.wear[slot] += (target - self.wear[slot]) * (1.0 - (-elapsed as f32 / 150.0).exp());
        }
        self.last = now;
        self.active = active;
        self.torso = torso;
        self.submerged = submerged;
    }
}

/// An uneven 0..1 stutter for things about to fail.
pub(super) fn stutter(time: i32, entity: u16) -> f32 {
    let t = time.rem_euclid(60_000) as f32 * 0.001 + f32::from(entity) * 0.37;
    let wave = (23.0 * t).sin() + (37.7 * t + 1.3).sin();
    let x = ((wave + 0.4) / 1.8).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl PlayerPresenter {
    /// Once per frame, after the entity events and before the players are drawn.
    pub fn prepare_force_vitals(
        &mut self, entities: &[PresentedEntity], followed: Option<&PresentedEntity>,
        reserve: Option<ForceReserve>, now: i32,
    ) {
        if self.force_protect_style == 0 && self.force_absorb_style == 0 && self.force_rage_style == 0
            && self.force_boon_style == 0 && self.speed_trail != 2
        {
            self.force_vitals.clear();
            return;
        }
        let tribes = self.japro_cinfo2 & JAPRO_CINFO2_WTTRIBES != 0;
        let followed_number = followed.map(|entity| entity.number);
        let others = entities.iter().filter(|entity| Some(entity.number) != followed_number);
        for entity in others.chain(followed) {
            if !matches!(entity.entity_type, ET_PLAYER | ET_NPC) { continue; }
            let field = |name| entity.state.field_i32(name).unwrap_or(0);
            if field("eFlags") & EF_DEAD != 0 {
                // Death ends every power, and says nothing about its level.
                if let Some(vitals) = self.force_vitals.get_mut(&entity.number) {
                    *vitals = ForceVitals { lasts: vitals.lasts, ..ForceVitals::new(now, 0, 0) };
                }
                continue;
            }
            let active = field("forcePowersActive");
            let torso = field("torsoAnim");
            let holds = TIMED.iter().any(|(power, _)| active & (1 << power) != 0);
            let submerged = holds && self.audio_listener_in_bsp_water(entity.origin);
            let vitals = self.force_vitals.entry(entity.number)
                .or_insert_with(|| ForceVitals { submerged, ..ForceVitals::new(now, active, torso) });
            // A demo that was wound back.
            if now < vitals.last { *vitals = ForceVitals { submerged, ..ForceVitals::new(now, active, torso) }; }
            // Coming up under water is not breaking its surface.
            if active != vitals.active { vitals.submerged = submerged; }
            vitals.advance(now, active, torso, submerged, tribes,
                reserve.filter(|reserve| reserve.client == entity.number));
        }
        self.force_vitals.retain(|_, vitals| (0..FORGET_MS).contains(&(now - vitals.last)));
        self.trace_absorbed_force(entities, followed, now);
    }

    pub(super) fn note_force_event(&mut self, event: &PresentationEvent) {
        let time = event.server_time;
        let victim = match event.event {
            EntityEvent::EV_FORCE_DRAINED => event.state.field_i32("owner").and_then(|owner| u16::try_from(owner).ok()),
            _ => Some(event.entity_num),
        };
        let Some(vitals) = victim.and_then(|victim| self.force_vitals.get_mut(&victim)) else { return };
        match event.event {
            EntityEvent::EV_PAIN => vitals.suffer(0.45, time),
            EntityEvent::EV_FORCE_DRAINED => vitals.suffer(0.6, time),
            EntityEvent::EV_FALL if event.parm >= HARD_LANDING => vitals.surge_at(time, 0.6, true),
            _ => {}
        }
    }

    /// Protect took a blow for `client`.
    pub(super) fn note_shield_hit(&mut self, client: Option<u16>, time: i32) {
        if let Some(vitals) = client.and_then(|client| self.force_vitals.get_mut(&client)) {
            vitals.strain = (vitals.strain + 0.25).min(1.0);
            vitals.struck = Some(time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAGE: i32 = 1 << FP_RAGE;

    fn run(vitals: &mut ForceVitals, from: i32, to: i32, active: i32, reserve: Option<ForceReserve>) {
        for time in (from..=to).step_by(20) { vitals.advance(time, active, 0, false, false, reserve); }
    }

    #[test]
    fn a_power_wears_out_only_near_its_end() {
        let mut vitals = ForceVitals::new(0, 0, 0);
        run(&mut vitals, 20, 15_000, RAGE, None);
        assert_eq!(vitals.wear(FP_RAGE), 0.0);
        run(&mut vitals, 15_020, 19_900, RAGE, None);
        assert!(vitals.wear(FP_RAGE) > 0.9);
    }

    #[test]
    fn the_level_is_learned_from_the_last_time() {
        let mut vitals = ForceVitals::new(0, 0, 0);
        run(&mut vitals, 20, 8_000, RAGE, None);
        run(&mut vitals, 8_020, 30_000, 0, None);
        run(&mut vitals, 30_020, 37_900, RAGE, None);
        assert!(vitals.wear(FP_RAGE) > 0.8, "level 1 lasts 8 seconds");
        run(&mut vitals, 37_920, 39_800, RAGE, None);
        assert!(vitals.wear(FP_RAGE) < 0.05, "it went on, so the level is higher now");
    }

    #[test]
    fn spending_shows_but_upkeep_and_blows_do_not() {
        let absorb = 1 << FP_ABSORB;
        let pool = |force| Some(ForceReserve { client: 0, force, health: 100 });
        let mut vitals = ForceVitals::new(0, absorb, 0);
        vitals.advance(20, absorb, 0, false, false, pool(90));
        vitals.advance(40, absorb, 0, false, false, pool(89));
        assert!(vitals.latest_surge().is_none(), "upkeep");
        vitals.suffer(0.4, 50);
        vitals.advance(60, absorb, 0, false, false, pool(70));
        assert!(vitals.latest_surge().is_none(), "a blow");
        vitals.advance(400, absorb | JUMP_BIT, 0, false, false, pool(65));
        assert!(vitals.latest_surge().is_some_and(|surge| surge.rises));
    }

    #[test]
    fn an_unseen_start_gives_no_warning_but_an_empty_pool_does() {
        let protect = 1 << FP_PROTECT;
        let mut vitals = ForceVitals::new(0, protect, 0);
        run(&mut vitals, 20, 19_900, protect, None);
        assert_eq!(vitals.wear(FP_PROTECT), 0.0);
        run(&mut vitals, 19_920, 21_000, protect, Some(ForceReserve { client: 0, force: 2, health: 100 }));
        assert!(vitals.wear(FP_PROTECT) > 0.8);
    }
}
