//! `r_ninjaFireReactions`: Fluid Ninja effects set off by what happens in the game.
//!
//! The presented player burns in lava, in map fires and after a deadly explosion, smokes
//! afterwards and while disintegrating, and turns blue with Force lightning. The stock
//! flame jets become the flamethrower of the Fire_Smoke_Explosive demo
//! (`renderer::ninja_fire::jet`). Presentation only.
use std::collections::{HashMap, HashSet};
use std::sync::{
    LazyLock, Mutex, MutexGuard,
    atomic::{AtomicBool, Ordering},
};

use glam::Vec3;

use crate::fx::fire_geometry::FlameGeometry;
use crate::ninja_fire_debug::{
    canonical_effect_name, flame_geometry, PlayerEffect, PlayerLayer, PlayerPose, PLAYER_FIRE_DRAIN_MS,
};

/// `PlayerPose::id` while no `ninjafireon` effect asks for the pose.
const POSE_ID: u64 = 1 << 63;
const LAYER_IDS: u64 = 1 << 62;
const LAVA_SMOKE_MS: i32 = 5000;
const SHOCK_SMOKE_MS: i32 = 1500;
const MAP_FIRE_MS: i32 = 2500;
/// Lava and fire take hold at once; Burning Man's own ramp is three seconds.
const IGNITE_SECONDS: f32 = 0.5;
/// An obituary comes before the dead player's state by no more than this.
const DEATH_STATE_MS: i32 = 1000;
/// Half width and height of the part of the player that a flame must touch.
const TOUCH: [f32; 3] = [8.0, -20.0, 32.0];

/// Stock effects that throw a jet of flame (assets1.pk3).
const JETS: [&str; 4] = ["env/flame_jet", "env/mini_flamejet", "bespin/flamejet", "boba/fthrw"];
pub const MAX_JETS: usize = 2;
const JET_RANGE: f32 = 1536.0;
const JET_SOURCE_TIMEOUT_MS: i32 = 250;
/// The renderer needs this long to burn out a jet that has stopped.
const JET_BURN_OUT_MS: i32 = 2500;
/// Squared-distance factor for a jet already drawn, as for promoted map fires.
const JET_RANK_BONUS: f32 = 0.5625;
/// FX owners for jets played by events. Entities end at 1024.
const EVENT_OWNERS: std::ops::Range<u16> = 1024..1040;
/// Plays of one effect this near each other are one moving jet.
const EVENT_JET_MOVE: f32 = 64.0;

/// The presented player this frame.
#[derive(Clone, Copy, Debug)]
pub struct Signals {
    pub client: i32,
    pub origin: [f32; 3],
    pub lava: bool,
    pub water: bool,
    pub dead: bool,
    pub disintegrating: bool,
    pub lightning_hand: bool,
    pub lightning_hands: bool,
    pub shocked: bool,
}

/// A flame jet in render axes and map units.
#[derive(Clone, Copy, Debug)]
pub struct FlameJet {
    pub id: u64,
    pub nozzle: Vec3,
    pub direction: Vec3,
    pub reach: f32,
    pub emitting: bool,
}

struct Layer {
    id: u64,
    effect: PlayerEffect,
    active: bool,
    /// The pose it last burned on; it dies out there.
    pose: Option<PlayerPose>,
}

/// Fire of one play of a map effect, JKA axes.
struct MapFire { min: [f32; 3], max: [f32; 3], until: i32 }

struct Jet {
    id: u64,
    effect: &'static str,
    origin: [f32; 3],
    nozzle: Vec3,
    direction: Vec3,
    reach: f32,
    valve: [i32; 2],
    seen: i32,
    selected: bool,
}

#[derive(Default)]
struct State {
    client: i32,
    time: Option<i32>,
    lava: bool,
    shocked: bool,
    dead: bool,
    caught_until: i32,
    smoke_until: i32,
    /// Time of a deadly explosion, and whether the player was seen dead since.
    exploded: Option<(i32, bool)>,
    layers: Vec<Layer>,
    next_id: u64,
    fires: HashMap<u16, MapFire>,
    jets: HashMap<u16, Jet>,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
/// Jets the renderer can draw: the stock sprites of these are hidden.
static READY: LazyLock<Mutex<HashSet<u64>>> = LazyLock::new(Default::default);

fn state() -> MutexGuard<'static, State> { STATE.lock().unwrap_or_else(|poison| poison.into_inner()) }
fn ready() -> MutexGuard<'static, HashSet<u64>> { READY.lock().unwrap_or_else(|poison| poison.into_inner()) }

pub fn enabled() -> bool { jka_ninja::INCLUDED && ENABLED.load(Ordering::Relaxed) }

/// The saved setting, also in a build that cannot show it.
pub fn wanted() -> bool { ENABLED.load(Ordering::Relaxed) }

pub fn set_enabled(value: bool) {
    ENABLED.store(value, Ordering::Relaxed);
    if !value { clear(); }
}

/// New map, new effect definitions or the option turned off.
pub fn clear() {
    *state() = State::default();
    ready().clear();
}

/// The id under which the presenter supplies the player's pose, if an effect needs it.
pub fn pose_id() -> Option<u64> {
    (enabled() && state().layers.iter().any(|layer| layer.active)).then_some(POSE_ID)
}

/// Before the players are presented. None while the camera is not a player's.
pub fn observe(now: i32, signals: Option<Signals>) {
    if enabled() { state().observe(now, signals); }
}

/// `client` was killed by an explosion (CG_Obituary).
pub fn explosion_death(client: i32, now: i32) {
    if !enabled() { return; }
    let mut state = state();
    if state.time.is_some() && state.client == client { state.exploded = Some((now, false)); }
}

/// MOD_FLECHETTE_ALT_SPLASH to MOD_DET_PACK_SPLASH: rockets, thermals, mines and charges.
pub fn explosive_death(means_of_death: i32) -> bool { (18..=27).contains(&means_of_death) }

/// The player's effects for this frame, burning or dying out.
pub fn layers(now: i32, pose: Option<&PlayerPose>) -> Vec<PlayerLayer> {
    if enabled() { state().layers(now, pose) } else { Vec::new() }
}

/// An effect runner is in the snapshot.
pub fn runner_seen(entity: u16, now: i32) {
    if !enabled() { return; }
    if let Some(jet) = state().jets.get_mut(&entity) { jet.seen = now; }
}

/// An effect runner plays its effect now.
pub fn runner_played(entity: u16, effect: &str, origin: [f32; 3], axis: [[f32; 3]; 3], now: i32) {
    if !enabled() { return; }
    let key = canonical_effect_name(effect);
    let Some(geometry) = flame_geometry(&key) else { return };
    let mut state = state();
    state.fire(entity, &geometry, origin, axis, now);
    state.jet(entity, &key, &geometry, origin, axis, now);
}

/// An event plays `effect`. The FX owner to play it under if it is a jet.
pub fn event_played(effect: &str, origin: [f32; 3], axis: [[f32; 3]; 3], now: i32) -> Option<u16> {
    if !enabled() { return None; }
    let key = canonical_effect_name(effect);
    if !JETS.contains(&key.as_str()) { return None; }
    let geometry = flame_geometry(&key)?;
    let mut state = state();
    state.jets.retain(|_, jet| jet.alive(now));
    let owner = EVENT_OWNERS
        .filter(|owner| state.jets.get(owner).is_some_and(|jet| jet.effect == key && distance_sq(jet.origin, origin) < EVENT_JET_MOVE.powi(2)))
        .chain(EVENT_OWNERS.filter(|owner| !state.jets.contains_key(owner)))
        .next()?;
    state.jet(owner, &key, &geometry, origin, axis, now).then_some(owner)
}

/// The nearest jets, also between two bursts.
pub fn jets(now: i32, camera: Vec3) -> Vec<FlameJet> {
    if !enabled() { return Vec::new(); }
    let mut state = state();
    state.jets.retain(|_, jet| jet.alive(now));
    let mut near: Vec<(u16, f32)> = state.jets.iter().filter_map(|(&owner, jet)| {
        let away = jet.nozzle.distance_squared(camera);
        (away <= JET_RANGE * JET_RANGE).then_some((owner, away * if jet.selected { JET_RANK_BONUS } else { 1.0 }))
    }).collect();
    near.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    near.truncate(MAX_JETS);
    for (owner, jet) in &mut state.jets { jet.selected = near.iter().any(|(chosen, _)| chosen == owner); }
    near.iter().map(|(owner, _)| {
        let jet = &state.jets[owner];
        FlameJet {
            id: jet.id, nozzle: jet.nozzle, direction: jet.direction, reach: jet.reach,
            emitting: (jet.valve[0]..=jet.valve[1]).contains(&now),
        }
    }).collect()
}

pub fn publish_ready(ids: impl IntoIterator<Item = u64>) {
    let mut ready = ready();
    ready.clear();
    if enabled() { ready.extend(ids); }
}

/// The renderer draws this jet, so its stock flame sprites are to be hidden.
pub fn ready_jet(owner: u16) -> bool {
    if !enabled() { return false; }
    let id = state().jets.get(&owner).map(|jet| jet.id);
    id.is_some_and(|id| ready().contains(&id))
}

fn distance_sq(a: [f32; 3], b: [f32; 3]) -> f32 { (0..3).map(|i| (a[i] - b[i]).powi(2)).sum() }

impl Jet {
    fn alive(&self, now: i32) -> bool {
        let seen = now.wrapping_sub(self.seen);
        seen >= 0 && (seen <= JET_SOURCE_TIMEOUT_MS || now <= self.valve[1].saturating_add(JET_BURN_OUT_MS))
    }
}

impl State {
    fn observe(&mut self, now: i32, signals: Option<Signals>) {
        let client = signals.map_or(self.client, |signals| signals.client);
        let step = self.time.map(|time| now.wrapping_sub(time));
        if client != self.client || step.is_some_and(|step| !(0..=1000).contains(&step)) {
            // Another player, a seek or a new session: nothing carries over.
            let (next_id, fires, jets) = (self.next_id, std::mem::take(&mut self.fires), std::mem::take(&mut self.jets));
            *self = Self { client, next_id, fires, jets, ..Default::default() };
        }
        if self.time.is_none() { rverbose!(1, "[NINJA FIRE] reactions follow client {client} from {now} ms"); }
        self.time = Some(now);
        self.fires.retain(|_, fire| now <= fire.until && fire.until.wrapping_sub(now) < 60_000);
        let wanted = signals.map_or([None; 2], |signals| self.wanted(now, &signals));
        for layer in &mut self.layers { layer.active = wanted.contains(&Some(layer.effect)); }
        for effect in wanted.into_iter().flatten() {
            if self.layers.iter().any(|layer| layer.effect == effect) { continue; }
            self.next_id += 1;
            rverbose!(1, "[NINJA FIRE] client {client} at {now} ms: {}", effect.label());
            self.layers.push(Layer { id: LAYER_IDS | self.next_id, effect, active: true, pose: None });
        }
    }

    /// The effect on the body and the one on the hands.
    fn wanted(&mut self, now: i32, signals: &Signals) -> [Option<PlayerEffect>; 2] {
        if self.dead && !signals.dead {
            // Respawned.
            (self.lava, self.shocked, self.caught_until, self.smoke_until) = (false, false, now, now);
        }
        self.dead = signals.dead;
        self.exploded = self.exploded.and_then(|(time, seen)| {
            let waiting = !seen && now.wrapping_sub(time) <= DEATH_STATE_MS;
            (signals.dead || waiting).then_some((time, seen || signals.dead))
        });
        if self.touches_fire(signals.origin) { self.caught_until = now + MAP_FIRE_MS; }
        if self.lava && !signals.lava { self.smoke_until = self.smoke_until.max(now + LAVA_SMOKE_MS); }
        if self.shocked && !signals.shocked { self.smoke_until = self.smoke_until.max(now + SHOCK_SMOKE_MS); }
        (self.lava, self.shocked) = (signals.lava, signals.shocked);
        if signals.water { (self.caught_until, self.smoke_until) = (now, now); }
        let body = if signals.disintegrating {
            Some(PlayerEffect::SmokingManConstant)
        } else if self.exploded.is_some() {
            Some(PlayerEffect::BurningMan3Constant)
        } else if signals.lava || now < self.caught_until {
            Some(PlayerEffect::BurningMan)
        } else if signals.shocked {
            Some(PlayerEffect::BlueMan)
        } else {
            (now < self.smoke_until).then_some(PlayerEffect::SmokingManConstant)
        };
        let hands = match (signals.lightning_hand && !signals.dead, signals.lightning_hands) {
            (true, true) => Some(PlayerEffect::BothFists),
            (true, false) => Some(PlayerEffect::SmokingFist),
            _ => None,
        };
        [body, hands]
    }

    fn touches_fire(&self, origin: [f32; 3]) -> bool {
        let [half, low, high] = TOUCH;
        let min = [origin[0] - half, origin[1] - half, origin[2] + low];
        let max = [origin[0] + half, origin[1] + half, origin[2] + high];
        self.fires.values().any(|fire| (0..3).all(|i| fire.min[i] <= max[i] && fire.max[i] >= min[i]))
    }

    fn layers(&mut self, now: i32, pose: Option<&PlayerPose>) -> Vec<PlayerLayer> {
        let mut drawn = Vec::new();
        self.layers.retain_mut(|layer| {
            let ignite_seconds = if layer.effect == PlayerEffect::BurningMan { IGNITE_SECONDS } else { 0.0 };
            if let Some(pose) = pose.filter(|_| layer.active) {
                let pose = PlayerPose { id: layer.id, ..*pose };
                layer.pose = Some(pose);
                drawn.push(PlayerLayer { effect: layer.effect, pose, ignite_seconds, strength: 1.0 });
                return true;
            }
            let Some(last) = layer.pose.filter(|last| (0..PLAYER_FIRE_DRAIN_MS).contains(&now.wrapping_sub(last.time_ms))) else {
                layer.pose = None;
                return layer.active;
            };
            drawn.push(PlayerLayer {
                effect: layer.effect, ignite_seconds, strength: 1.0,
                pose: PlayerPose { time_ms: now, emitting: false, velocity: Vec3::ZERO, ..last },
            });
            true
        });
        drawn
    }

    fn fire(&mut self, entity: u16, geometry: &FlameGeometry, origin: [f32; 3], axis: [[f32; 3]; 3], now: i32) {
        let Some(bounds) = geometry.visible_bounds(axis) else { return };
        if self.time.is_none() || !origin.iter().all(|p| p.is_finite()) { return; }
        self.fires.insert(entity, MapFire {
            min: std::array::from_fn(|i| origin[i] + bounds.min[i]),
            max: std::array::from_fn(|i| origin[i] + bounds.max[i]),
            until: now.saturating_add(geometry.duration_ms()),
        });
    }

    /// Opens the jet's valve for one play. False if the effect is no jet.
    fn jet(&mut self, owner: u16, key: &str, geometry: &FlameGeometry, origin: [f32; 3], axis: [[f32; 3]; 3], now: i32) -> bool {
        let Some(effect) = JETS.into_iter().find(|jet| *jet == key) else { return false };
        let Some(motion) = geometry.jet(axis).filter(|_| origin.iter().all(|p| p.is_finite())) else { return false };
        let nozzle = Vec3::from_array(crate::scene::render_position(std::array::from_fn(|i| origin[i] + motion.origin[i])));
        let valve = [now, now.saturating_add(geometry.emission_ms().max(150))];
        let old = self.jets.get(&owner).filter(|jet| jet.effect == effect && distance_sq(jet.origin, origin) < EVENT_JET_MOVE.powi(2));
        let (id, selected) = old.map_or_else(|| {
            self.next_id += 1;
            (self.next_id, false)
        }, |jet| (jet.id, jet.selected));
        self.jets.insert(owner, Jet {
            id, effect, origin, nozzle, reach: motion.reach, valve, seen: now, selected,
            direction: Vec3::from_array(crate::scene::render_position(motion.direction)).normalize_or(Vec3::Y),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Signals = Signals {
        client: 3, origin: [0.0; 3], lava: false, water: false, dead: false, disintegrating: false,
        lightning_hand: false, lightning_hands: false, shocked: false,
    };

    fn active(state: &State) -> Vec<PlayerEffect> {
        state.layers.iter().filter(|layer| layer.active).map(|layer| layer.effect).collect()
    }

    #[test]
    fn lava_burns_then_smokes_for_five_seconds() {
        let mut state = State::default();
        state.observe(1000, Some(Signals { lava: true, ..CALM }));
        assert_eq!(active(&state), [PlayerEffect::BurningMan]);
        state.observe(1100, Some(CALM));
        assert_eq!(active(&state), [PlayerEffect::SmokingManConstant]);
        for time in (1200..6000).step_by(100) { state.observe(time, Some(CALM)); }
        assert_eq!(active(&state), [PlayerEffect::SmokingManConstant]);
        state.observe(6100, Some(CALM));
        assert!(active(&state).is_empty());
    }

    #[test]
    fn an_explosion_burns_the_body_until_respawn() {
        let mut state = State::default();
        state.observe(1000, Some(CALM));
        state.exploded = Some((1000, false));
        // The obituary can come before the dead player state.
        state.observe(1050, Some(CALM));
        assert_eq!(active(&state), [PlayerEffect::BurningMan3Constant]);
        state.observe(1100, Some(Signals { dead: true, ..CALM }));
        state.observe(2100, Some(Signals { dead: true, ..CALM }));
        assert_eq!(active(&state), [PlayerEffect::BurningMan3Constant]);
        state.observe(2200, Some(CALM));
        assert!(active(&state).is_empty());
    }

    #[test]
    fn hands_and_body_burn_together_and_another_client_starts_clean() {
        let mut state = State::default();
        state.observe(1000, Some(Signals { shocked: true, lightning_hand: true, lightning_hands: true, ..CALM }));
        assert_eq!(active(&state), [PlayerEffect::BlueMan, PlayerEffect::BothFists]);
        state.observe(1010, Some(Signals { client: 4, ..CALM }));
        assert!(state.layers.is_empty());
    }
}
