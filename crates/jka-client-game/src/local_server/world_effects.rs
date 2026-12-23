//! The drowning half of TaystJK `P_WorldEffects` (g_active.c), which
//! `ClientEndFrame` runs for a joined player.
//!
//! Solo has no damage or death, so `G_Damage(..., MOD_WATER)` has no
//! counterpart: like a god-mode player on a real server, the player keeps
//! gurgling once a second until they surface.

use jka_movement::PlayerView;
use jka_protocol::{
    entity_event::{EntityEvent, EVENT_VALID_MSEC},
    gamestate::{EntityState, ENTITY_FIELDS},
};

use super::{set_entity_i32, set_entity_vec3};
use crate::cgame::{sound_tables::CHAN_VOICE, ET_EVENTS};

/// `G_SoundIndex` names; entry `n` is `CS_SOUNDS + n + 1`.
pub(super) const SOUNDS: [&str; 2] = ["sound/player/gurp1.wav", "sound/player/gurp2.wav"];
const GURP1: i32 = 1;
const GURP2: i32 = 2;

pub(super) struct WorldEffects {
    /// `client->airOutTime`.
    air_out_time: i32,
    /// `ent->damage`: the size of the next drowning hit.
    damage: i32,
    rng: u32,
    /// Live `G_Sound` temp entities with their `eventTime`.
    sounds: Vec<(i32, EntityState)>,
}

impl WorldEffects {
    pub(super) fn new() -> Self {
        Self { air_out_time: 12_000, damage: 0, rng: 1, sounds: Vec::new() }
    }

    /// ClientSpawn: a fresh breath.
    pub(super) fn spawn(&mut self, time: i32) {
        self.air_out_time = time.saturating_add(12_000);
    }

    /// The sound events the next snapshot carries.
    pub(super) fn events(&self) -> impl Iterator<Item = &EntityState> {
        self.sounds.iter().map(|(_, state)| state)
    }

    /// G_RunFrame: temp entities are freed EVENT_VALID_MSEC after their event.
    pub(super) fn expire(&mut self, time: i32) {
        self.sounds.retain(|(event_time, _)| time - event_time <= EVENT_VALID_MSEC);
    }

    /// `P_WorldEffects`. Returns the sound index to play when the player gurgles.
    pub(super) fn run(&mut self, time: i32, view: &PlayerView, noclip: bool, envirosuit: bool) -> Option<i32> {
        if noclip {
            self.air_out_time = time + 12_000; // don't need air
            return None;
        }
        if view.water_level != 3 {
            self.air_out_time = time + 12_000;
            self.damage = 2;
            return None;
        }
        if envirosuit {
            self.air_out_time = time + 10_000;
        }
        if self.air_out_time >= time {
            return None;
        }
        self.air_out_time += 1000;
        if view.health <= 0 {
            return None;
        }
        // take more damage the longer underwater
        self.damage = (self.damage + 2).min(15);
        // play a gurp sound instead of a normal pain sound
        Some(if view.health <= self.damage || self.rand() & 1 != 0 { GURP1 } else { GURP2 })
    }

    /// `G_Sound(ent, CHAN_VOICE, sound)`: an EV_GENERAL_SOUND temp entity at the player.
    pub(super) fn sound(&mut self, time: i32, number: u16, origin: [f32; 3], sound: i32) {
        let mut state = EntityState { number, fields: [0; ENTITY_FIELDS.len()] };
        set_entity_i32(&mut state, "eType", ET_EVENTS + EntityEvent::EV_GENERAL_SOUND.as_i32());
        // SnapVector, then G_SetOrigin (TR_STATIONARY).
        set_entity_vec3(&mut state, "pos.trBase", origin.map(f32::round_ties_even));
        set_entity_i32(&mut state, "eventParm", sound);
        set_entity_i32(&mut state, "saberEntityNum", CHAN_VOICE);
        self.sounds.push((time, state));
    }

    fn rand(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.rng >> 16) & 0x7fff
    }
}
