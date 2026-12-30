//! TaystJK CG_BreathPuffs (codemp/cgame/cg_players.c).
//! CGame owns the weather trigger; the Ghoul2 presenter owns per-centity timers
//! and attaches retail JKA EFX at the animated `*head_front` tag.
use crate::cgame::player_presenter::{
    ghoul2_model_scale, model_bolt_matrix_timed, normalize_vec3, transform_jka_model_point,
    transform_jka_model_vector, Ghoul2PresentationView, Matrix3x4, PlayerFxRequest, PlayerModelAsset, PlayerPresenter,
    PresentedEntity, EF_DEAD, ET_PLAYER,
};
use crate::cgame::{ClientGameState, PresentationEvent, CS_SOUNDS, MAX_CLIENTS};
use jka_protocol::entity_event::EntityEvent;

const CONTENTS_WATER: i32 = 0x0000_0004;
const CONTENTS_LAVA: i32 = 0x0000_0002;
const CONTENTS_SLIME: i32 = 0x0002_0000;
const NORMAL_BREATH_MS: i32 = 3000;
const SWIM_BREATH_MS: i32 = 1200;
const TALKING_BREATH_MS: i32 = 300;
// P_WorldEffects sends one gurgle per second. Allow for snapshot jitter.
const GURGLE_WINDOW_MS: i32 = 1200;

#[derive(Default)]
pub(super) struct BreathTiming {
    next_puff: i32,
    water_until: Option<i32>,
    drowning_until: Option<i32>,
}

fn next_breath_puff_time(now: i32, talking: bool, water: bool, drowning_until: Option<i32>) -> i32 {
    let interval = if talking || (water && drowning_until.is_some_and(|end| now < end)) {
        TALKING_BREATH_MS
    } else if water {
        SWIM_BREATH_MS
    } else {
        NORMAL_BREATH_MS
    };
    now.saturating_add(interval)
}

impl PlayerPresenter {
    /// airOutTime is server-only. Use the actual drowning events, including
    /// in solo and muted demos, so a battlesuit or noclip cannot fool a timer.
    pub fn note_breath_event(
        &mut self, event: &PresentationEvent, game: &ClientGameState, now: i32,
        entities: &[PresentedEntity], followed: Option<&PresentedEntity>,
    ) {
        match event.event {
            EntityEvent::EV_WATER_CLEAR | EntityEvent::EV_WATER_LEAVE => {
                if let Some(timing) = self.breath_puff_times.get_mut(&event.entity_num) {
                    timing.drowning_until = None;
                    timing.water_until = None;
                }
            }
            EntityEvent::EV_WATER_UNDER => {
                // Do not wait out a dry three-second timer on entry.
                if let Some(timing) = self.breath_puff_times.get_mut(&event.entity_num) {
                    timing.next_puff = now;
                }
            }
            EntityEvent::EV_GENERAL_SOUND if (1..256).contains(&event.parm) => {
                let Some(path) = game.configstring(CS_SOUNDS + event.parm as u16) else { return };
                if !path.eq_ignore_ascii_case(b"sound/player/gurp1.wav")
                    && !path.eq_ignore_ascii_case(b"sound/player/gurp2.wav") { return; }
                let until = event.server_time.saturating_add(GURGLE_WINDOW_MS);
                if until <= now { return; }
                // G_Sound uses a temporary entity with a snapped position and
                // no owner. Accept only one nearby live player, allowing for
                // interpolation and prediction. Never guess between swimmers.
                let mut candidates = followed.into_iter().chain(entities).filter(|e| {
                    e.entity_type == ET_PLAYER && usize::from(e.number) < MAX_CLIENTS
                        && e.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD == 0
                        && e.origin.iter().zip(event.position).map(|(a,b)| (a-b)*(a-b)).sum::<f32>() <= 48.0 * 48.0
                });
                let Some(player) = candidates.next() else { return };
                if candidates.any(|e| e.number != player.number) { return; }
                let timing = self.breath_puff_times.entry(player.number).or_default();
                if timing.drowning_until.is_none_or(|end| now >= end) {
                    timing.next_puff = now;
                }
                timing.drowning_until = Some(until);
            }
            _ => {}
        }
    }

    // Only build the solid list for CG_PointContents on a new breath. An
    // already scheduled burst needs just the player's current mouth pose.
    pub(super) fn breath_due(&self, entities: &[PresentedEntity], followed: Option<u16>, now: i32) -> bool {
        let due = |number| self.breath_first_person != Some(number)
            && self.breath_puff_times.get(&number).is_none_or(|timing| timing.next_puff <= now);
        self.japro.style_player & crate::japro_cg::style::DISABLE_BREATHING == 0
            && (followed.is_some_and(due) || entities.iter().any(|e| e.entity_type == ET_PLAYER
                && due(e.number) && e.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD == 0))
    }

    pub(super) fn breath_contents(&mut self, view: Ghoul2PresentationView) -> i32 {
        use jka_movement::TraceWorld;
        let mut contents = if view.in_surface_water { CONTENTS_WATER } else { 0 };
        if let Some(world) = &mut self.collision_world {
            // CG_PointContents also includes transformed inline brush models.
            contents |= crate::net::PredictionWorld {
                world, solids: &self.presentation_solids, client_num: self.viewer_client,
            }.point_contents(view.jka_position(), -1);
        }
        contents
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn queue_breath_puff(
        &mut self,
        entity: &PresentedEntity,
        model: &PlayerModelAsset,
        pose: &[Matrix3x4],
        player_axis: [[f32; 3]; 3],
        player_origin: [f32; 3],
        current_time: i32,
        submit_geometry: bool,
    ) -> Result<(), String> {
        // CG_G2PlayerAngles calls this for ET_PLAYER only, excluding corpses,
        // emplaced users and dead bodies. No NPC breathing in TaystJK MP.
        if entity.entity_type != ET_PLAYER || !model.humanoid { return Ok(()); }
        if entity.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD != 0 {
            self.breath_puff_times.remove(&entity.number);
            return Ok(());
        }
        if entity.state.field_i32("otherEntityNum2").unwrap_or(0) != 0
            || self.japro.style_player & crate::japro_cg::style::DISABLE_BREATHING != 0
        {
            return Ok(());
        }

        let timing = self.breath_puff_times.entry(entity.number).or_default();
        let due = current_time >= timing.next_puff;
        if due {
            // CG_BreathPuffs advances the timer before testing the camera or bolt.
            timing.next_puff = next_breath_puff_time(
                current_time, self.breath_talking.contains(&entity.number),
                self.breath_view_contents & CONTENTS_WATER != 0, timing.drowning_until,
            );
        }
        if !due && timing.water_until.is_none() { return Ok(()); }
        if !submit_geometry || self.breath_first_person == Some(entity.number) {
            timing.water_until = None;
            return Ok(());
        }
        let water = !due || self.breath_view_contents & CONTENTS_WATER != 0;
        if due && self.breath_view_contents & (CONTENTS_LAVA | CONTENTS_SLIME) != 0 {
            timing.water_until = None;
            return Ok(());
        }
        if !water {
            timing.water_until = None;
            if !self.cold_breath_effects { return Ok(()); }
        }

        // Native FX_PlayBoltedEffectID requires a real *head_front Ghoul2 bolt.
        // Never substitute *head_top (the smoke would exit the scalp).
        let Some(matrix) = model_bolt_matrix_timed(
            &mut self.perf, &model.glm, &model.gla, pose, "*head_front",
        )? else { return Ok(()); };
        let scale = ghoul2_model_scale(entity);
        let origin = transform_jka_model_point(
            [matrix[0][3] * scale, matrix[1][3] * scale, matrix[2][3] * scale],
            player_axis,
            player_origin,
        );
        // Ghoul2 internal (low) bolt matrix uses public +X=-low column 1,
        // +Y=low column 0, +Z=low column 2. Preserve the authored EFX frame.
        let mut axis = [[0.0; 3]; 3];
        for (index, column) in [1, 0, 2].into_iter().enumerate() {
            let sign = if index == 0 { -1.0 } else { 1.0 };
            axis[index] = normalize_vec3(transform_jka_model_vector(
                [matrix[0][column] * sign, matrix[1][column] * sign, matrix[2][column] * sign],
                player_axis,
            ));
        }
        if water {
            if due {
                timing.water_until = Some(current_time.saturating_add(crate::fx::system::WATER_BURST_MS));
            } else if timing.water_until.is_some_and(|end| current_time >= end) {
                // Include the first pose crossing the final spawn deadline.
                timing.water_until = None;
            }
            self.fx_requests.push(PlayerFxRequest::WaterBreath {
                entity_num: entity.number, start: due, origin, axis,
            });
        } else {
            self.fx_requests.push(PlayerFxRequest::Effect { name: "misc/breath", origin, axis });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tayst_breath_intervals_and_contents_masks() {
        assert_eq!(NORMAL_BREATH_MS, 3000);
        assert_eq!(TALKING_BREATH_MS, 300);
        assert_eq!(next_breath_puff_time(500, false, false, None), 3500);
        assert_eq!(next_breath_puff_time(500, true, false, None), 800);
        assert_eq!(next_breath_puff_time(500, false, true, None), 1700);
        assert_eq!(next_breath_puff_time(500, false, true, Some(501)), 800);
        assert_eq!(next_breath_puff_time(500, false, true, Some(500)), 1700);
        assert_eq!(next_breath_puff_time(500, false, false, Some(501)), 3500);
        assert_eq!(CONTENTS_WATER, 4);
        assert_eq!(CONTENTS_LAVA, 2);
        assert_eq!(CONTENTS_SLIME, 0x20000);
    }
}
