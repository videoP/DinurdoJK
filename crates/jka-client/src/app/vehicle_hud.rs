//! Inputs of TaystJK cg_draw.c `CG_DrawVehicleHud`, gathered once per frame:
//! cg.predictedVehicleState, the predicted vehicle_t timers, its vehicleInfo_t
//! (`ext_data/vehicles`), and the cgame-side flash/link/target state.
use super::App;
use crate::ui::{VehicleDamageHud, VehicleHudState};
use std::time::Instant;

const MAX_CLIENTS: i32 = 32;
const ENTITYNUM_WORLD: i32 = 1022;
const STAT_HEALTH: usize = 0;
const STAT_ARMOR: usize = 5;
const STAT_RACEMODE: usize = 11;
const VH_FIGHTER: i32 = 2;
const CHAN_LOCAL: i32 = 1;

fn shader(handle: i32) -> Option<String> {
    (handle != 0).then(|| jka_movement::vehicle_shader_name(handle)).flatten()
}

/// dmgIndicBackground, dmgIndicFrame, dmgIndicShield and the four part icons.
fn damage_images(info: &jka_movement::VehicleHudInfo) -> [Option<String>; 7] {
    [
        shader(info.dmg_background), shader(info.dmg_frame), shader(info.dmg_shield),
        shader(info.icon_front), shader(info.icon_back), shader(info.icon_left), shader(info.icon_right),
    ]
}

impl App {
    /// The vehicle type and its vehicleInfo_t for a presented vehicle entity.
    fn presented_vehicle_info(&self, number: i32) -> Option<(jka_movement::VehicleHudInfo, jka_protocol::gamestate::EntityState)> {
        let session = self.game_session.as_ref()?;
        let state = session.presented_entities.iter()
            .find(|entity| i32::from(entity.number) == number)
            .map(|entity| entity.state.clone())
            .or_else(|| u16::try_from(number).ok().and_then(|n| session.client_game.entity_state(n)).cloned())?;
        let name = crate::net::vehicle_type_name(session.client_game.configstrings(), &state)?;
        Some((jka_movement::vehicle_hud_info(&name)?, state))
    }

    /// CG_CheckTargetVehicle, for the call that draws the enemy indicator
    /// (it only draws when the current target is a fighter).
    fn target_vehicle_hud(&self, ps: &jka_protocol::server::PlayerState, now: Instant) -> Option<VehicleDamageHud> {
        let session = self.game_session.as_ref()?;
        let rocket_lock = ps.field_i32("rocketLockIndex").unwrap_or(ENTITYNUM_WORLD);
        let mut target = if rocket_lock < ENTITYNUM_WORLD {
            rocket_lock
        } else if let Some((vehicle, _)) = self.crosshair_vehicle
            .filter(|(_, at)| now.saturating_duration_since(*at).as_millis() < 3000)
        {
            vehicle
        } else if let Some(seen) = self.crosshair_seen.filter(|seen| seen.entity < ENTITYNUM_WORLD) {
            seen.entity
        } else {
            return None;
        };
        if target < MAX_CLIENTS {
            let riding = session.presented_entities.iter()
                .find(|entity| i32::from(entity.number) == target)
                .and_then(|entity| entity.state.field_i32("m_iVehicleNum"))
                .unwrap_or(0);
            if riding >= MAX_CLIENTS {
                target = riding;
            }
        }
        if !(MAX_CLIENTS..ENTITYNUM_WORLD).contains(&target) {
            return None;
        }
        let (info, state) = self.presented_vehicle_info(target)?;
        if info.kind != VH_FIGHTER {
            return None;
        }
        Some(VehicleDamageHud {
            broken_limbs: state.field_i32("brokenLimbs").unwrap_or(0),
            shield_fraction: state.field_i32("activeForcePass").unwrap_or(0) as f32 / 10.0,
            alpha: 1.0,
            hit_fraction: None,
            images: damage_images(&info),
        })
    }

    /// Refresh `vehicle_hud` for cg.time `time`. Also runs the cgame side
    /// effects the HUD code has: the weapon-link sound and the turbo flash.
    pub(in crate::app) fn update_vehicle_hud(&mut self, time: i32) {
        self.vehicle_hud = self.collect_vehicle_hud(time);
        // Mounting/dismounting/targeting changes the art the HUD needs. Image
        // names otherwise only reach the renderer with a full UI publish, so
        // request the atlas now, like an extension HUD refresh does.
        let mut images = Vec::new();
        crate::ui::append_vehicle_hud_images(&mut images, self.vehicle_hud.as_ref());
        if images != self.vehicle_hud_images {
            self.vehicle_hud_images = images;
            self.render_command(super::RenderCommand::SetExtensionHud(
                self.extensions.placed_widgets(),
                self.extensions.native_hidden,
                self.extension_hud_image_paths(),
                self.extensions.hud_shaders.clone(),
            ));
        }
    }

    fn collect_vehicle_hud(&mut self, time: i32) -> Option<VehicleHudState> {
        let session = self.game_session.as_ref()?;
        let live = session.live;
        let ps = self.live_player_state().cloned()
            .or_else(|| session.presented_player_state().cloned())?;
        let vehicle_num = ps.field_i32("m_iVehicleNum").unwrap_or(0);
        if vehicle_num == 0 {
            return None;
        }
        let (info, _) = self.presented_vehicle_info(vehicle_num)?;
        let session = self.game_session.as_ref()?;
        // cg.predictedVehicleState: predicted live, the snapshot vps otherwise.
        let vps = live.then(|| self.predictor.predicted_vehicle().cloned()).flatten()
            .or_else(|| session.current_snapshot.as_ref().and_then(|s| s.vehicle_player_state.clone()))
            .unwrap_or_default();
        // The cgame vehicle_t only advances while predicting.
        let (turbo_time, grav_time) = if live { self.predictor.vehicle_timers().unwrap_or((0, 0)) } else { (0, 0) };
        let gravity_bar = session.client_game.is_japro() && ps.stats[STAT_RACEMODE] != 0;
        let ammo_warning = session.vehicle_ammo_warning
            .filter(|&(_, until)| until > time)
            .map(|(weapon, _)| weapon);
        let hit_until = u16::try_from(vehicle_num).ok()
            .and_then(|number| session.entity_presenter.shield_hit_until(number));
        let client = ps.field_i32("clientNum").unwrap_or(0);

        // CG_DrawVehicleSpeed toggles cg.VHUDTurboFlag every 200 ms in turbo.
        if time <= turbo_time && self.vhud_flash_time < time {
            self.vhud_flash_time = time + 200;
            self.vhud_turbo_flag = !self.vhud_turbo_flag;
        }
        let turbo_flash = time <= turbo_time && self.vhud_turbo_flag;
        // CG_DrawVehicleWeaponsLinked: always-linked weapons, else vehWeaponsLinked.
        let weapons_linked = info.weapon_linkable.contains(&2)
            || vps.field_i32("vehWeaponsLinked").unwrap_or(0) != 0;
        if !gravity_bar && self.vehicle_hud_linked != weapons_linked {
            self.vehicle_hud_linked = weapons_linked;
            if let Some(session) = self.game_session.as_mut() {
                let position = ps.field_vec3("origin").unwrap_or([0.0; 3]);
                if let (Some(sound), Ok(entity)) = (session.sound_presenter.as_mut(), u16::try_from(client)) {
                    sound.play_entity_sound("sound/vehicles/common/linkweaps.wav", entity, CHAN_LOCAL, position, false);
                }
            }
        }

        let shields = vps.stats[STAT_ARMOR];
        let shield_fraction = shields as f32 / info.shields as f32;
        let damage = (info.hide_rider != 0).then(|| VehicleDamageHud {
            broken_limbs: vps.field_i32("brokenLimbs").unwrap_or(0),
            shield_fraction,
            alpha: 1.0,
            hit_fraction: hit_until.filter(|&until| until > time)
                .map(|until| (1.0 - (until - time) as f32 / 2000.0).clamp(0.0, 1.0)),
            images: damage_images(&info),
        });
        let target = damage.is_some().then(|| self.target_vehicle_hud(&ps, Instant::now())).flatten();
        Some(VehicleHudState {
            time_ms: time,
            turbo_time,
            grav_time,
            turbo_recharge: info.turbo_recharge,
            gravity_bar,
            weapons_linked,
            health: vps.stats[STAT_HEALTH],
            armor_max: info.armor,
            shields,
            shields_max: info.shields,
            speed: vps.field_f32("speed").unwrap_or(0.0),
            speed_max: info.speed_max,
            turbo_flash,
            weapon_ids: info.weapon_id,
            ammo: [vps.ammo[0], vps.ammo[1]],
            ammo_max: info.weapon_ammo_max,
            ammo_warning,
            damage,
            target,
        })
    }
}
