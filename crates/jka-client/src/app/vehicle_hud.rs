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
        if target == ps.field_i32("m_iVehicleNum").unwrap_or(0)
            || !(MAX_CLIENTS..ENTITYNUM_WORLD).contains(&target) {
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

    /// CG_BracketEntity + CG_DrawBracketedEntities, using the presented state
    /// and the existing opaque collision trace. Projection is render-thread late-latched.
    fn collect_vehicle_brackets(&mut self, vehicle_num: i32, ps: &jka_protocol::server::PlayerState,
        vps: &jka_protocol::server::PlayerState) -> Vec<crate::ui::VehicleBracket> {
        use jka_movement::TraceWorld;
        let Some(session) = self.game_session.as_ref() else { return Vec::new(); };
        let game = &session.client_game;
        let definitions = session.weapon_fx.vehicle_definitions();
        let entities = &session.presented_entities;
        let Some(own) = entities.iter().find(|e| i32::from(e.number) == vehicle_num) else { return Vec::new(); };
        let primary = crate::net::vehicle_type_name(game.configstrings(), &own.state)
            .and_then(|name| definitions.get(&name))
            .and_then(|v| v.weapons[0].as_deref())
            .and_then(|name| definitions.weapon_definition(name))
            .filter(|w| w.projectile && !w.has_gravity && w.homing == 0.0 && w.speed != 0.0);
        let camera = glam::Vec3::from_array(crate::scene::jka_position(self.camera.position.to_array()));
        let own_origin = glam::Vec3::from_array(vps.field_vec3("origin").unwrap_or(own.origin));
        let client = ps.field_i32("clientNum").unwrap_or(0);
        let local_team = game.client_info(client as usize, &session.siege_classes).map_or(0, |info| info.team);
        let lock = ps.field_i32("rocketLockIndex").unwrap_or(ENTITYNUM_WORLD);
        let solids = crate::net::solid_entities(entities, session.current_snapshot.as_ref().map_or(0, |s| s.server_time));
        let mut brackets = Vec::new();
        for entity in entities {
            if i32::from(entity.number) == vehicle_num { continue; }
            let state = &entity.state;
            let vehicle = entity.entity_type == crate::cgame::ET_NPC && state.field_i32("NPC_class") == Some(53);
            if !vehicle && state.field_i32("eFlags2").unwrap_or(0) & (1 << 6) == 0 { continue; }
            let origin = glam::Vec3::from_array(entity.origin);
            let distance = origin.distance(camera);
            let client_num = state.field_i32("clientNum").unwrap_or(i32::from(entity.number));
            let targeted = lock == client_num || self.crosshair_vehicle.is_some_and(|(n, at)| n == client_num && self.crosshair_seen.is_some_and(|seen| seen.on_target && seen.is_pilot && seen.at == at))
                || self.crosshair_seen.is_some_and(|seen| seen.on_target && seen.entity == client_num);
            if !targeted {
                if distance < 2000.0 { continue; }
                let Some(world) = self.map_collision.as_mut() else { continue; };
                let trace = crate::net::PredictionWorld { world, solids: &solids, client_num: client }
                    .trace(jka_movement::TraceQuery { start: camera.to_array(), end: entity.origin,
                        mins: [0.0; 3], maxs: [0.0; 3], pass_entity: -1, mask: 0x8000 });
                if trace.fraction < 1.0 { continue; }
            }
            let driver = state.field_i32("m_iVehicleNum").unwrap_or(0) - 1;
            let teamowner = state.field_i32("teamowner").unwrap_or(0);
            let driver_team = (0..MAX_CLIENTS).contains(&driver).then(|| game.client_info(driver as usize, &session.siege_classes)).flatten().map(|info| info.team);
            let team = driver_team.or_else(|| (teamowner != 0).then_some(teamowner));
            let enemy = team.is_some_and(|t| game.gametype() < 6 || t != local_team);
            let color = if enemy { [1.0, 0.0, 0.0, 1.0] } else if team.is_some() { [0.0, 1.0, 0.0, 1.0] } else { [1.0; 4] };
            let radius = crate::net::vehicle_type_name(game.configstrings(), state)
                .and_then(|name| definitions.get(&name)).map(|v| v.g2_radius).filter(|r| *r != 0.0)
                .or_else(|| state.field_i32("g2radius").map(|r| r as f32).filter(|r| *r != 0.0)).unwrap_or(64.0);
            let velocity = glam::Vec3::from_array(std::array::from_fn(|axis| {
                state.field_f32(["pos.trDelta[0]", "pos.trDelta[1]", "pos.trDelta[2]"][axis]).unwrap_or(0.0)
            }));
            let lead = if self.crosshair.vehicle_lead_indicator && enemy && vehicle && velocity != glam::Vec3::ZERO {
                primary.map(|w| crate::scene::render_position((origin + velocity * (origin.distance(own_origin) / w.speed)).to_array()))
            } else { None };
            brackets.push(crate::ui::VehicleBracket { origin: crate::scene::render_position(entity.origin),
                lead, size: (radius * 400.0 / distance.max(1.0)).max(1.0), color });
        }
        brackets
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
            crosshair_shader: shader(info.crosshair_shader),
            brackets: if info.kind == VH_FIGHTER { self.collect_vehicle_brackets(vehicle_num, &ps, &vps) } else { Vec::new() },
        })
    }
}
