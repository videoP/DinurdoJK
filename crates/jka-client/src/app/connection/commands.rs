//! Connection commands.
use crate::app::{App, Duration, Instant};

impl App {
    /// CL_ForwardCommandToServer.
    pub(in crate::app) fn forward_command_to_server(&mut self, line: &str) {
        let line = line.trim();
        let verb = line.split_whitespace().next().unwrap_or("");
        if matches!(verb.to_ascii_lowercase().as_str(), "follow" | "follownext" | "followprev" | "follow1" | "follow2" | "team") {
            self.spectator_broadcast.cancel_for_user();
        }
        if verb.starts_with('-') {
            return;
        }
        if verb.starts_with('+') || !self.live_connected() {
            self.push_console_line(format!("^1Unknown command \"{verb}^7\""));
            return;
        }
        let text = if line.split_whitespace().nth(1).is_some() {
            line
        } else {
            verb
        };
        // jaPRO CG_Say_f: console say/say_team/tell expand %H% etc. here.
        let macros = text.contains('%').then(|| self.chat_macros());
        if let Some(net) = self.net.as_mut() {
            let bytes = crate::app::chat::forwarded_chat_command_bytes(text, macros.as_ref())
                .unwrap_or_else(|| crate::cgame::text_to_jka_bytes(text));
            if let Err(error) = net.session_mut().add_reliable_command(&bytes, false) {
                self.push_console_line(format!("^1{error}"));
            }
        }
    }

    /// The source for local geometric deformation cvars is VideoSettings.
    /// They are presentation choices; do not change gameplay collision bounds.
    pub(in crate::app) fn current_profile_tuning(&self) -> crate::cgame::jiggle::JiggleRemeshTuning {
        Self::profile_remesh_tuning(&self.video)
    }

    fn profile_remesh_tuning(video: &crate::ui::VideoSettings) -> crate::cgame::jiggle::JiggleRemeshTuning {
        crate::cgame::jiggle::JiggleRemeshTuning {
            body_shape: video.body_shape_params(),
            body_details: video.body_details,
            breast_size: video.jiggle_breast_size,
            glute_size: video.jiggle_glute_size,
            breast_bottom_z: video.jiggle_breast_remesh_bottom_z,
            breast_top_z: video.jiggle_breast_remesh_top_z,
            glute_bottom_z: video.jiggle_glute_remesh_bottom_z,
            glute_top_z: video.jiggle_glute_remesh_top_z,
        }
    }

    /// Demo and isolated profile/Studio presenters share settings, not clocks or state.
    pub(in crate::app) fn apply_video_jiggle_config(
        video: &crate::ui::VideoSettings,
        presenter: &mut crate::cgame::player_presenter::PlayerPresenter,
    ) {
        presenter.set_jiggle_config(
            video.client_physics && video.jiggle_physics != 0,
            video.jiggle_physics,
            video.client_physics_hz,
            video.client_physics_max_substeps,
            crate::cgame::jiggle::JiggleTuning {
                overall_strength: video.jiggle_strength,
                breast_strength: video.jiggle_breast_strength,
                glute_strength: video.jiggle_glute_strength,
                stomach_strength: video.jiggle_stomach_strength,
                stiffness_scale: video.jiggle_stiffness,
                damping_scale: video.jiggle_damping,
                glute_jiggle_bottom_z: video.jiggle_glute_jiggle_bottom_z,
                glute_jiggle_top_z: video.jiggle_glute_jiggle_top_z,
                locomotion: video.jiggle_locomotion,
                impulse_cap: video.jiggle_impulse_cap,
                swirl: video.jiggle_swirl,
                breast_stiffness: video.jiggle_breast_stiffness,
                breast_damping: video.jiggle_breast_damping,
                glute_stiffness: video.jiggle_glute_stiffness,
                glute_damping: video.jiggle_glute_damping,
                stomach_damping: video.jiggle_stomach_damping,
                stomach_stiffness: video.jiggle_stomach_stiffness,
                breast_size: video.jiggle_breast_size,
                glute_size: video.jiggle_glute_size,
            },
            Self::profile_remesh_tuning(video),
        );
    }

    /// Update the real color1 cvar. It then reaches the server through the
    /// same NetworkSettings::userinfo() path as every other CVAR_USERINFO.
    pub(in crate::app) fn sync_packed_cosmetics_cvar(&mut self) -> Result<(), String> {
        let cosmetics = crate::profile_wire::PackedCosmetics {
            mask: self.network.cosmetics,
            hat: crate::profile_wire::cosmetic_id(&self.network.global_hat),
            cape: crate::profile_wire::cosmetic_id(&self.network.global_cape),
        };
        let encoded = if cosmetics == crate::profile_wire::PackedCosmetics::default() {
            crate::global_cosmetics::encode(self.network.color1, &self.network.global_hat)
        } else {
            crate::profile_wire::encode_cosmetics(self.network.color1, cosmetics)
        };
        if self.network.color1_value() != encoded {
            self.network.set_cvar("color1", &encoded)
                .ok_or_else(|| "color1 cvar is not registered".to_owned())??;
        }
        Ok(())
    }

    /// Body settings feed the actual color2 cvar. Never write outgoing
    /// info strings here: they simply serialize the existing cvar value.
    pub(in crate::app) fn sync_packed_body_cvar(&mut self) -> Result<(), String> {
        let body = crate::profile_wire::BodyWire::from_tuning(self.current_profile_tuning());
        let encoded = if body.is_neutral() {
            crate::global_cosmetics::encode(self.network.color2, &self.network.global_cape)
        } else if let Some(encoded) = body.encode(self.network.color2) {
            encoded
        } else {
            // Do not transmit stale body data when the updated profile no
            // longer fits. Fall back to saber color, never partial deformations.
            self.push_console_error("color2: body profile exceeds the 220-character wire limit; sending saber color only".to_owned());
            self.network.color2.to_string()
        };
        if self.network.color2_value() != encoded {
            self.network.set_cvar("color2", &encoded)
                .ok_or_else(|| "color2 cvar is not registered".to_owned())??;
        }
        Ok(())
    }

    /// Queue CL_CheckUserinfo and report whether the reliable command really
    /// entered the stream. Callers that gate UI state on delivery must not
    /// silently clear their pending bit when the reliable ring is full.
    pub(in crate::app) fn queue_userinfo(&mut self) -> Result<(), String> {
        if !self.live_connected() {
            return Ok(());
        }
        let server_info = self
            .net
            .as_ref()
            .map(|net| {
                crate::net::mod_support::server_info(&net.session().decoder().configstrings)
                    .to_vec()
            })
            .unwrap_or_default();
        self.refresh_setu_cvars();
        let mut settings = self.network.clone();
        if let Some(password) = self.connection_saved_password.as_ref() {
            settings.password.clone_from(password);
        }
        let mut info = if let Some(version) = self.net.as_ref().and_then(|net| net.session().jk2_version()) {
            let mut info = settings.jk2_userinfo_for_version(&self.solo_client_info.model_cvar(), version);
            let powers = self.jk2_effective_forcepowers();
            jka_protocol::session::set_info_value(&mut info, b"forcepowers", powers.as_bytes());
            info
        } else { settings.userinfo_for_server(&self.solo_client_info.model_cvar(), &server_info) };
        // Fishing is a transient appearance overlay on the normal userinfo.
        // Never put the catch in archived color1 or overwrite cp_cosmetics/c3/c4.
        let sling=self.fishing.sling();
        if self.fishing_network_allowed() && sling.iter().any(|&w|w!=0) {
            if let Some(c1)=jka_protocol::commands::info_value(&info,b"color1") {
                let (color,hat)=crate::global_cosmetics::decode_wire(c1);
                let (color,cosmetics)=crate::profile_wire::decode_cosmetics(c1).unwrap_or((color,
                    crate::profile_wire::PackedCosmetics{mask:settings.cosmetics,
                        hat:crate::profile_wire::cosmetic_id(&hat),
                        cape:crate::profile_wire::cosmetic_id(&settings.global_cape)}));
                if let Ok(color)=u8::try_from(color) {
                    let encoded=crate::profile_wire::encode_fish_sling(color,cosmetics,sling);
                    let mut candidate=info.clone();
                    if jka_protocol::session::set_info_value(&mut candidate,b"color1",encoded.as_bytes()) && candidate.len()<1000 {
                        info=candidate;
                    }
                }
            }
        }
        let command = [b"userinfo \"".as_slice(), &info, b"\""].concat();
        let Some(net) = self.net.as_mut() else {
            return Err("network session disappeared while queuing userinfo".to_owned());
        };
        net.session_mut()
            .add_reliable_command(&command, false)
            .map_err(|error| error.to_string())
    }

    /// CL_CheckUserinfo: resend userinfo after a CVAR_USERINFO change.
    pub(in crate::app) fn send_userinfo(&mut self) {
        if !self.live_connected() {
            return;
        }
        match self.queue_userinfo() {
            Ok(()) => self.profile_userinfo_pending = false,
            Err(error) => self.push_console_line(format!("^1{error}")),
        }
    }

    /// Queue one already-engine-parsed client command as a reliable server
    /// command. This is the `cmd ...` payload after the engine strips `cmd`.
    pub(in crate::app) fn queue_server_command(&mut self, line: &str) -> Result<(), String> {
        if !self.live_connected() {
            return Err("not connected to a live server".to_owned());
        }
        let bytes = crate::app::chat::forwarded_chat_command_bytes(line.trim(), None)
            .unwrap_or_else(|| crate::cgame::text_to_jka_bytes(line.trim()));
        let Some(net) = self.net.as_mut() else {
            return Err("network session disappeared while queuing command".to_owned());
        };
        net.session_mut()
            .add_reliable_command(&bytes, false)
            .map_err(|error| error.to_string())
    }

    /// TaystJK `setForce same`: active players send their current team with
    /// `forcechanged`, while spectators send the bare command. Read the local
    /// client's CS_PLAYERS entry rather than the viewed snapshot so follow mode
    /// cannot accidentally use the followed player's team.
    pub(in crate::app) fn live_forcechanged_team_arg(&self) -> Option<&'static str> {
        let net = self.net.as_ref()?;
        let decoder = net.session().decoder();
        // TaystJK setForce same reads ui_myteam, whose numeric cvar default
        // is TEAM_FREE (0). Our closest authoritative copy is the local
        // player configstring. If it has not arrived yet, preserve that
        // same TEAM_FREE default instead of accidentally sending the bare
        // spectator form. Follow mode must never use the followed client.
        let team = usize::try_from(decoder.client_number)
            .ok()
            .and_then(|client_num| u16::try_from(client_num).ok())
            .and_then(|client_num| crate::cgame::CS_PLAYERS.checked_add(client_num))
            .and_then(|index| decoder.configstrings.get(&index))
            .and_then(|info| jka_protocol::commands::info_value(info, b"t"))
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0);
        match team {
            0 => Some("FREE"),
            1 => Some("RED"),
            2 => Some("BLUE"),
            // TEAM_SPECTATOR (and malformed/unknown values) use the bare
            // command, exactly like UI_UpdateClientForcePowers(NULL).
            _ => None,
        }
    }

    /// Profile APPLY: commit the staged name, send userinfo once, then the
    /// TaystJK/JKA `cmd forcechanged [current team]` if Force was touched.
    pub(in crate::app) fn apply_profile_changes(&mut self) {
        let staged_name = self.profile_name_input.trim().to_owned();
        if !staged_name.is_empty() && staged_name != self.network.name {
            let name = crate::cgame::unicode_input_to_jka_text(&staged_name);
            if let Err(error) = self.profile_set_cvar("name", &name) {
                self.console_status = error;
            } else {
                self.profile_name_input = name.clone();
            }
        }
        let force_touched = self.profile_force_pending;
        if self.live_connected() {
            // `cmd` (CL_ForwardToServer_f) only forwards once the connection is
            // Active. Queuing forcechanged during the join window is the one
            // path that never reached the server, so wait for Active and keep
            // the touched bit set instead of clearing it.
            let active = self.net.as_ref().is_some_and(|net| {
                net.state() == jka_protocol::session::ConnectionState::Active
            });
            if force_touched && !active {
                self.push_console_line(
                    "^3Force loadout pending: still joining the server; press APPLY again once in game"
                        .to_owned(),
                );
                return;
            }
            // TaystJK UI_UpdateClientForcePowers sets forcepowers and appends
            // `cmd forcechanged [team]`; the next frame's Cbuf_Execute queues
            // that command before CL_CheckUserinfo queues userinfo. Keep the
            // order: sv_floodProtect only runs a game command a full interval
            // after the previous client command, while userinfo always runs.
            if force_touched {
                let command = self.live_forcechanged_team_arg().map_or_else(
                    || "forcechanged".to_owned(),
                    |team| format!("forcechanged \"{team}\""),
                );
                if let Err(error) = self.queue_server_command(&command) {
                    // Keep the touched bit set so Apply remains available and
                    // retries the exact Tayst notification next time.
                    self.push_console_line(format!("^1Could not apply Force loadout: {error}"));
                    return;
                }
                self.profile_force_pending = false;
            }
            if self.profile_userinfo_pending || force_touched {
                if let Err(error) = self.queue_userinfo() {
                    self.push_console_line(format!("^1Could not apply profile userinfo: {error}"));
                    return;
                }
                self.profile_userinfo_pending = false;
            }
            if force_touched {
                let sequence = self.net.as_ref().map_or(-1, |net| net.session().reliable_sequence());
                self.push_console_line(format!("^5Force loadout applied: sent forcechanged + userinfo (reliable seq {sequence})"));
            }
        } else {
            // No server can consume forcechanged. The cvar is still retained
            // locally for the next connection/profile use.
            self.profile_userinfo_pending = false;
            if force_touched {
                self.profile_force_pending = false;
                self.push_console_line(
                    "^3Force loadout saved locally; forcechanged not sent (not on a live server)"
                        .to_owned(),
                );
            }
        }
    }

    /// True when the Profile page has edits that APPLY has not sent yet.
    pub(in crate::app) fn profile_has_pending_changes(&self) -> bool {
        let name = self.profile_name_input.trim();
        self.profile_userinfo_pending
            || self.profile_force_pending
            || (!name.is_empty() && name != self.network.name)
    }

    /// Write a cvar from a Profile control: applied locally at once, sent on APPLY.
    pub(in crate::app) fn profile_set_cvar(
        &mut self,
        name: &str,
        value: &str,
    ) -> Result<(), String> {
        self.profile_defer_send = true;
        let result = self.set_console_cvar(name, value);
        self.profile_defer_send = false;
        result
    }

    /// Engine and cgame commands that only exist for a live connection.
    /// Returns true when the line was consumed.
    pub(in crate::app) fn execute_game_command(&mut self, line: &str) -> bool {
        use crate::app::GameCommand;
        let words: Vec<_> = line.split_whitespace().collect();
        let Some(&verb) = words.first() else { return false; };
        let local_active = self.game_session.as_ref().is_some_and(|session| session.live && session.local);
        let action = crate::app::command_registry().find(verb).and_then(|def| def.game_command);
        // Tackle-cycle is a contextual bind, not a server saber-style command.
        // If the user explicitly binds another cycle key, the original style
        // key must not change their saber while fishing.
        if self.fishing.active()&&matches!(action,Some(GameCommand::Generic(jka_movement::GENCMD_SABERATTACKCYCLE))){return true;}
        // Explicit weapon selection (including selecting the already-held saber)
        // and saber activation must exit the client-only fishing context first.
        // Do not wait for a weapon ID change or for the remote taunt to expire.
        if self.fishing.active() && matches!(action,
            Some(GameCommand::WeaponNext | GameCommand::WeaponPrev | GameCommand::WeaponLast
                | GameCommand::WeaponClean | GameCommand::Weapon | GameCommand::Generic(1))) {
            self.stop_fishing();
            self.publish_transient_ui();
        }
        if !self.live_connected() && !local_active { return false; }
        if let Some(selection) = action.filter(|action| {
            !matches!(action, GameCommand::Generic(_) | GameCommand::Flipkick | GameCommand::AmRun)
        }) {
            if self.execute_jk2_selection(selection, &words) {
                return true;
            }
        }
        match action {
            Some(GameCommand::AmRun) => {
                if self.active_server_mod() == crate::net::mod_support::ServerMod::Japro {
                    let bits = crate::japro_cg::toggle_run_animation(self.network.plugin_disable);
                    if let Err(error) = self.set_console_cvar("cp_pluginDisable", &bits.to_string()) {
                        self.push_console_line(format!("^1amrun:^7 {error}"));
                    }
                }
                return true;
            }
            Some(GameCommand::Flipkick) => { self.start_japro_flipkick(); return true; }
            Some(GameCommand::Generic(27)) if self.live_input.is_jk2() => {
                // MVSDK bg_pmove.c PM_Animate handles JK2 taunts via
                // BUTTON_GESTURE (usercmd bit 3), not a generic command.
                // IN_KeyDown's one-frame latch preserves a quick /taunt tap.
                self.live_input.note_pressed("+button3");
                return true;
            }
            Some(GameCommand::Generic(value))
                if self.live_input.is_jk2()
                    && jka_protocol::jk2::presentation::wire_generic_command(value).is_none() =>
            {
                self.push_console_line(format!("^3{verb}: JK2 has no such generic command"));
                return true;
            }
            Some(GameCommand::Generic(value)) => {
                let local_supported = local_active && self.local_server.as_ref()
                    .is_some_and(|server| server.supports_generic_command(value));
                if self.live_connected() || local_supported {
                    self.live_input.queue_generic_command(value);
                    if (27..=31).contains(&value) && crate::emotes::stop_world() {
                        self.live_input.queue_emote_stop();
                    }
                    return true;
                }
            }
            Some(GameCommand::InventoryFree) => {
                if let Some(ps) = self.live_player_state().cloned() {
                    if let Some(generic) = self.live_input.use_first_inventory(&ps) {
                        self.live_input.queue_generic_command(generic);
                    }
                }
                return true;
            }
            Some(action @ (GameCommand::InventoryNext | GameCommand::InventoryPrev)) => {
                if let Some(ps) = self.live_player_state().cloned() {
                    self.live_input.cycle_inventory(&ps, matches!(action, GameCommand::InventoryNext));
                    self.show_inventory_selection(&ps);
                }
                return true;
            }
            Some(action @ (GameCommand::WeaponNext | GameCommand::WeaponPrev |
                GameCommand::WeaponLast | GameCommand::WeaponClean | GameCommand::ToggleFireMode |
                GameCommand::ForceNext | GameCommand::ForcePrev | GameCommand::Weapon)) => {
                if let Some(ps) = self.live_player_state().cloned() {
                    match action {
                        GameCommand::WeaponNext => self.live_input.cycle_weapon_in_order(&ps, true, &self.extensions.weapon_cycle),
                        GameCommand::WeaponPrev => self.live_input.cycle_weapon_in_order(&ps, false, &self.extensions.weapon_cycle),
                        GameCommand::WeaponLast => self.live_input.select_last_weapon(&ps),
                        GameCommand::ToggleFireMode => {
                            self.live_input.toggle_single_fire(&ps);
                            self.redirect_held_singlefire();
                        },
                        GameCommand::WeaponClean => if let Some(arg) = words.get(1) {
                            if self.live_input.select_weapon_clean(&ps, arg) {
                                self.live_input.queue_generic_command(1); // sv_saberswitch
                            }
                        },
                        GameCommand::ForceNext | GameCommand::ForcePrev => {
                            let forward = matches!(action, GameCommand::ForceNext);
                            let japro = self.active_server_mod() == crate::net::mod_support::ServerMod::Japro;
                            // EternalJK CG_Next/PrevForcePower_f: race shortcut
                            // precedes the spectator and inventory branches.
                            if crate::net::LiveInput::japro_race_force_teleport(&ps, japro) {
                                self.live_input.inventory_select = 5; // HI_BINOCULARS: +useforce zoom
                                self.forward_command_to_server(if forward { "amTeleMark" } else { "amTele" });
                                return true;
                            }
                            // CG_Next/PrevForcePower_f: never select while
                            // spectating or following another player.
                            if ps.field_i32("pm_type").unwrap_or(0) == 4
                                || ps.field_i32("pm_flags").unwrap_or(0) & 4096 != 0
                            {
                                return true;
                            }
                            // EternalJK: +use or no usable powers selects a
                            // holdable instead, without changing key bindings.
                            if self.live_buttons.contains("+use")
                                || self.live_buttons.contains("+button5")
                                || crate::net::LiveInput::no_useable_force(&ps, japro)
                            {
                                self.live_input.cycle_inventory(&ps, forward);
                                self.show_inventory_selection(&ps);
                            } else {
                                self.live_input.cycle_force(&ps, forward);
                                self.force_select_until = Some(Instant::now() + Duration::from_millis(1400));
                                self.weapon_select_until = None;
                                self.inventory_select_until = None;
                                self.publish_transient_ui();
                            }
                        }
                        GameCommand::Weapon => if let Some(slot) = words.get(1) { self.live_input.select_weapon_slot(&ps, slot); },
                        _ => unreachable!(),
                    }
                    if matches!(action, GameCommand::WeaponNext | GameCommand::WeaponPrev
                        | GameCommand::WeaponLast | GameCommand::WeaponClean | GameCommand::Weapon)
                        && ps.field_i32("pm_flags").unwrap_or(0) & 4096 == 0
                        && ps.field_i32("pm_type").unwrap_or(0) != 4
                        && ps.field_i32("emplacedIndex").unwrap_or(0) == 0
                    {
                        self.weapon_select_until = Some(Instant::now() + Duration::from_millis(1400));
                        self.force_select_until = None;
                        self.inventory_select_until = None;
                        self.publish_transient_ui();
                    }
                }
                return true;
            }
            None => {}
        }
        // Remote reliable commands retain priority over lightweight local
        // authority handlers, which have no netchan and must still fall through.
        if self.live_connected() && crate::console::is_server_command(verb) {
            self.forward_command_to_server(line); return true;
        }
        false
    }
}
