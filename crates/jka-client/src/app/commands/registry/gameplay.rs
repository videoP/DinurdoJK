//! Declarative command handlers.
use crate::app::{scene, App, Arc, DemoViewMode, JoinMode};

use super::{CommandDef, CommandResult, CommandScope, GameCommand};
/// TaystJK `CG_ClientList_f` console layout (team code, color and bot marker).
fn show_player_id_line(slot: usize, team: i32, name: &str, bot: bool) -> String {
    let team_label = match team {
        0 => "^3F", // TEAM_FREE
        1 => "^1R", // TEAM_RED
        2 => "^4B", // TEAM_BLUE
        _ => "^3S", // TEAM_SPECTATOR (and unknown values)
    };
    format!("{slot:2} {team_label}   ^7{name}^7{}", if bot { " (bot)" } else { "" })
}

/// Parse an explicitly versioned JK2 *BSP* launch; never let a typo in the
/// version silently select a JKA map or the wrong JK2 asset set.
fn parse_jk2_devmap(words: &[&str]) -> Result<(u8, scene::MapSource), String> {
    let [_verb, version, name] = words else {
        return Err("USAGE: JK2_DEVMAP <1.02|1.04> <MAP>".into());
    };
    let version = match *version {
        "1.02" => 2,
        "1.04" => 4,
        _ => return Err("JK2_DEVMAP VERSION MUST BE 1.02 OR 1.04 (1.03 UNSUPPORTED)".into()),
    };
    match scene::MapSource::from_map_argument(name)? {
        source @ scene::MapSource::Bsp(_) => Ok((version, source)),
        _ => Err("JK2_DEVMAP LOADS COMPILED .BSP MAPS ONLY".into()),
    }
}

impl App {
    /// Load a JK2 1.02/1.04 BSP into the local snapshot shim (`jk2_devmap`,
    /// Solo Game page). False when nothing was launched; the reason is printed.
    pub(in crate::app) fn launch_jk2_local_map(&mut self, version: u8, source: scene::MapSource) -> bool {
        // Do not tear down the active game for missing retail assets. As with
        // JK2 network joins, never silently fall back to JKA's base PK3s.
        if let Some(missing) = jka_assets::pk3::missing_jk2_stock_archive(&self.base, &self.fs_roots, version) {
            self.console_status = format!("JK2 1.0{version} NEEDS {missing} IN FS_JK2BASEPATH OR FS_JK2CDPATH/BASE");
            self.push_console_line(format!("^1{}", self.console_status));
            return false;
        }

        self.leave_render_studio_for_launch();
        // The local server always produces JKA-style decoded snapshots; do not
        // enable JK2 wire prediction/usercmd mode, which is only for live JK2.
        // Invalidate any old CGame before changing the asset namespace.
        if self.net.is_some() || self.game_session.is_some() || self.local_server.is_some() || !self.front_end {
            self.disconnect_to_main_menu();
        }
        self.select_demo_asset_game(Some(version));
        let wanted_game = self.network.fs_game.clone();
        if let Err(error) = self.set_session_fs_game(wanted_game.as_bytes(), "JK2 local map") {
            self.disconnect_to_main_menu();
            self.console_status = format!("JK2_DEVMAP FS_GAME: {error}");
            self.push_console_line(format!("^1{}", self.console_status));
            self.publish_ui();
            return false;
        }
        if let Err(error) = scene::verify_map_source_exists(&self.base, self.game.as_deref(), &source) {
            // A missing BSP must not leave the main menu using JK2 assets.
            self.disconnect_to_main_menu();
            self.console_status = format!("JK2_DEVMAP: {error}");
            self.push_console_line(format!("^1{}", self.console_status));
            self.publish_ui();
            return false;
        }
        self.menu_look_oneshot = false;
        self.menu_look_play = false;
        self.push_console_line(format!("^2JK2 1.0{version} local map:^7 {} (JKA local snapshot shim; not JK2 single-player)", source.label()));
        self.request_map(source);
        true
    }
}

commands! {
    cmd_spearfishing ["spearfishing"] ("spearfishing [0|1|test <1-60>]", "Take out or stow the spear gun. Attack shoots a spear that only you see; hold it to reel the spear in. Test puts a chosen fish on the spear. Offline or on any server.", CommandScope::Always) |self, command| {
        match command.split_whitespace().nth(1) {
            None => self.toggle_spearfishing(),
            Some("0") => self.stop_spearfishing(),
            Some("1") => { if !self.spearfishing.active() { self.toggle_spearfishing(); } },
            Some("test") => self.test_speared_fish(command.split_whitespace().nth(2).and_then(|n| n.parse().ok()).unwrap_or(1)),
            Some(_) => self.push_console_line("Usage: spearfishing [0|1|test <1-60>]"),
        }
        CommandResult::Handled
    }
    cmd_fishing ["fishing"] ("fishing [0|1|spin|tenkara|fly|release|sling|clear|test <1-60>]", "Toggle fishing, stow/equip, pick a rod, release a catch into the water or unhook it (sling) to finish it off on the ground, clear carried trophies, or put a chosen fish on the hook to look at it. Offline or on any server.", CommandScope::Always) |self, command| {
        match command.split_whitespace().nth(1) {
            None => self.toggle_fishing(),
            Some("0") => { self.stop_fishing(); self.publish_transient_ui(); },
            Some("1") => { if !self.fishing.active() { self.toggle_fishing(); } },
            Some("spin") => self.select_fishing_rod(0),
            Some("tenkara") => self.select_fishing_rod(1),
            Some("fly") => self.select_fishing_rod(2),
            Some("release") => self.fishing_catch_command(false),
            Some("sling") => self.fishing_catch_command(true),
            Some("clear") => self.clear_fishing_trophies(),
            Some("test") => self.test_catch(command.split_whitespace().nth(2).and_then(|n| n.parse().ok()).unwrap_or(1)),
            _ => self.push_console_line("Usage: fishing [0|1|spin|tenkara|fly|release|sling|clear|test <1-60>]"),
        }
        CommandResult::Handled
    }

    cmd_fish_inventory ["fish_inventory"] ("fish_inventory", "Open/close session fish inventory; drop a carried fish, or unhook the landed catch.", CommandScope::Always) |self, _command| {
        self.toggle_fish_inventory();
        CommandResult::Handled
    }

    cmd_fishing_hints ["fishing_hints"] ("fishing_hints <0|1>", "Show tackle controls and the line counter. Use 0 to hide the HUD during fights.", CommandScope::Always) |self, command| {
        match command.split_whitespace().nth(1) {
            Some("0")=>self.set_fishing_hints(false),Some("1")=>self.set_fishing_hints(true),
            _=>self.push_console_line("Usage: fishing_hints 0 or 1"),
        }
        CommandResult::Handled
    }

    cmd_fishing_camera ["fishing_camera", "cg_fishingCameraLock", "fishing_camera_pitch", "cg_fishingCameraPitch", "fishing_camera_range", "cg_fishingCameraRange", "fishing_camera_offset", "cg_fishingCameraOffset"] ("fishing_camera [0|1]", "Fishing-only camera: toggle, pitch, range and signed shoulder offset. Runtime settings.", CommandScope::Always) |self, command| {
        let mut words=command.split_whitespace();let name=words.next().unwrap_or("fishing_camera");
        self.fishing_camera_setting(name,words.next());
        CommandResult::Handled
    }

    cmd_fishing_camera_reorient ["fishing_camera_reorient"] ("fishing_camera_reorient", "Re-centre fishing camera on current aim.", CommandScope::Always) |self, _command| {
        self.fishing_camera_reorient();
        CommandResult::Handled
    }

    // TaystJK codemp/client/cl_input.cpp IN_CenterView. This is an engine
    // input command, not a cgame/server command: never forward it over the wire.
    cmd_centerview ["centerview"] ("centerview", "Center the view pitch.", CommandScope::Always) |self, _command| {
        self.live_input.center_view();
        // Local /map and /devmap use a second OpenJK Pmove input accumulator.
        if self.game_session.as_ref().is_some_and(|session| session.local) {
            if let Some(server) = self.local_server.as_mut() {
                server.center_view();
            }
        }
        CommandResult::Handled
    }

    // TaystJK cg_consolecmds.c: showPlayerId and clientlist share CG_ClientList_f.
    cmd_show_player_id ["showPlayerId", "clientlist"] ("showPlayerId", "List active client slots with team, name and bot marker.", CommandScope::Always) |self, _command| {
        let clients = self.game_session.as_ref()
            .map(|session| session.client_game.player_id_list())
            .unwrap_or_default();
        for (slot, team, name, bot) in &clients {
            self.push_console_line(show_player_id_line(*slot, *team, name, *bot));
        }
        self.push_console_line(format!("Listed {:2} clients", clients.len()));
        CommandResult::Handled
    }

    cmd_weapnext ["weapnext", ] ("weapnext", "Select the next weapon.", CommandScope::Always, game = GameCommand::WeaponNext) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] if self.demo_playback_active() => {
                // Like JKA/Tayst cgame, a registered weapon command stays consumed
                // while spectating/following even when it has no weapon-selection
                // effect. DinurdoJK additionally repurposes it in demo Free view.
                if self.demo_view_mode == DemoViewMode::Free {
                    // Weapon-next / wheel-down slows free movement.
                    self.adjust_demo_free_speed(-1);
                }
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_weapprev ["weapprev", ] ("weapprev", "Select the previous weapon.", CommandScope::Always, game = GameCommand::WeaponPrev) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] if self.demo_playback_active() => {
                // Keep the command recognized in every demo camera mode. Only
                // Free view gives it DinurdoJK's camera-speed side effect.
                if self.demo_view_mode == DemoViewMode::Free {
                    // Weapon-prev / wheel-up speeds free movement up.
                    self.adjust_demo_free_speed(1);
                }
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    // TaystJK cg_consolecmds.c / cg_weapons.c; all remain cgame-local.
    cmd_weaplast ["weaplast", ] ("weaplast", "Switch back to the previous selected weapon.", CommandScope::Always, game = GameCommand::WeaponLast) |self, command| {
        if self.execute_game_command(command) { CommandResult::Handled } else { CommandResult::Unhandled }
    }
    cmd_weaponclean ["weaponclean", ] ("weaponclean <raw_weapon_id>", "Choose a weapon by raw WP_* ID (without /weapon slot remapping).", CommandScope::Always, game = GameCommand::WeaponClean) |self, command| {
        if self.execute_game_command(command) { CommandResult::Handled } else { CommandResult::Unhandled }
    }
    cmd_selectfiremode ["selectfiremode", ] ("selectfiremode", "Toggle single-fire primary/alternate firing mode.", CommandScope::Always, game = GameCommand::ToggleFireMode) |self, command| {
        if self.execute_game_command(command) { CommandResult::Handled } else { CommandResult::Unhandled }
    }
    cmd_tell_target ["tell_target", ] ("tell_target <message>", "Send private text to the crosshair target.", CommandScope::Always) |self, command| {
        self.tell_selected_player(command, false);
        CommandResult::Handled
    }
    cmd_tell_attacker ["tell_attacker", ] ("tell_attacker <message>", "Send private text to the last player who damaged you.", CommandScope::Always) |self, command| {
        self.tell_selected_player(command, true);
        CommandResult::Handled
    }
    // +singlefire / +duck / +grapple are holdable commands: release companions
    // are registered and exposed to the keybind release generator.
    cmd_singlefire_down ["+singlefire", ] ("+singlefire", "Fire with selected primary/alternate fire mode.", CommandScope::Always) |self, command| {
        self.tayst_special_button(command); CommandResult::Handled
    }
    cmd_singlefire_up ["-singlefire", ] ("-singlefire", "Release singlefire.", CommandScope::Always) |self, command| {
        self.tayst_special_button(command); CommandResult::Handled
    }
    cmd_duck_down ["+duck", ] ("+duck", "Start the no-roll duck sequence.", CommandScope::Always) |self, command| {
        self.tayst_special_button(command); CommandResult::Handled
    }
    cmd_duck_up ["-duck", ] ("-duck", "Release the no-roll duck button.", CommandScope::Always) |self, command| {
        self.tayst_special_button(command); CommandResult::Handled
    }
    cmd_grapple_down ["+grapple", ] ("+grapple", "Press the grapple button (button 12).", CommandScope::Always) |self, command| {
        self.tayst_special_button(command); CommandResult::Handled
    }
    cmd_grapple_up ["-grapple", ] ("-grapple", "Release the grapple button; JA+ performs a use pulse.", CommandScope::Always) |self, command| {
        self.tayst_special_button(command); CommandResult::Handled
    }
    cmd_lowjump ["lowjump", ] ("lowjump", "Perform a brief jump tap.", CommandScope::Always) |self, _command| {
        self.tayst_lowjump(); CommandResult::Handled
    }

    cmd_follownext ["follownext", ] ("follownext", "Spectate the next player.", CommandScope::Connected) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] if self.demo_playback_active() => {
                self.cycle_demo_follow(1);
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_followprev ["followprev", ] ("followprev", "Spectate the previous player.", CommandScope::Connected) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] if self.demo_playback_active() => {
                self.cycle_demo_follow(-1);
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_devmap ["devmap", "map"] ("devmap <map>", "Load a map for local development: devmap <map>.", CommandScope::Always) |self, command| {
        let entered = std::time::Instant::now();
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, name] => {
                // /map and /devmap are JKA commands. An earlier JK2 demo,
                // connection or /jk2_devmap must not leak its asset namespace.
                if self.fs_roots.active_jk2.is_some() {
                    self.disconnect_to_main_menu();
                }
                match scene::MapSource::from_map_argument(name) {
                    Ok(source) => match scene::verify_map_source_exists(
                        &self.base,
                        self.game.as_deref(),
                        &source,
                    ) {
                        Ok(()) => {
                            self.leave_render_studio_for_launch();
                            // A local map/devmap launch owns the client state. Tear down any
                            // live netchan first so server snapshots/commands cannot continue
                            // arriving while the local map is being prepared.
                            if self.net.is_some() {
                                self.disconnect_to_main_menu();
                            } else {
                                // `map`/`devmap` starts a new local server lifetime.
                                // Do not let the previous local/demo CGame make the
                                // MapPrepared handler think an external authority
                                // already owns the new world.
                                self.game_session = None;
                                self.local_server = None;
                                self.predictor.reset();
                                self.solo_dynamic_models = Arc::new(Vec::new());
                            }
                            self.enter_local_game_dir();
                            // Only `menudevmap` keeps the main-menu look for the next load.
                            self.menu_look_play = std::mem::take(&mut self.menu_look_oneshot);
                            self.request_map(source);
                            // Leaving the old session is part of the wait.
                            if let Some(timing) = self.map_visible_timing.as_mut() {
                                timing.started = entered;
                            }
                            self.console_map_barrier = !self.console_command_buffer.is_empty();
                        }
                        Err(error) => {
                            self.console_status = error.to_ascii_uppercase();
                        }
                    },
                    Err(error) => {
                        self.console_status = error.to_ascii_uppercase();
                    }
                }
                CommandResult::Status
            }
            [_verb] => {
                self.console_status = "USAGE: DEVMAP MP/FFA3[.BSP|.MAP]".into();
                CommandResult::Status
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_jk2_devmap ["jk2_devmap", ] ("jk2_devmap <1.02|1.04> <map>", "Explore a JK2 1.02/1.04 BSP offline using the local snapshot shim (no dedicated server).", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        let (version, source) = match parse_jk2_devmap(&words) {
            Ok(request) => request,
            Err(error) => {
                self.console_status = error;
                self.push_console_line(format!("^1{}", self.console_status));
                return CommandResult::Status;
            }
        };
        if self.launch_jk2_local_map(version, source) {
            self.console_map_barrier = !self.console_command_buffer.is_empty();
        }
        CommandResult::Status
    }

    cmd_force_speed ["force_speed", ] ("force_speed", "Use Force speed.", CommandScope::Always, game = GameCommand::Generic(4)) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] => {
                if let Some(player) = &mut self.local_server {
                    player.request_power(jka_movement::MovementPower::Speed);
                }
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_force_rage ["force_rage", ] ("force_rage", "Use Force rage.", CommandScope::Always, game = GameCommand::Generic(8)) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] => {
                if let Some(player) = &mut self.local_server {
                    player.request_power(jka_movement::MovementPower::Rage);
                }
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_team ["team", ] ("team [team]", "Show or change team: team [free|f|red|r|blue|b|spectator|spectate|spec|s|follow1|follow2|scoreboard].", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] if self.local_server.is_some() => {
                // OpenJK Cmd_Team_f with no argv(1) prints the current team.
                self.local_server
                    .as_mut()
                    .expect("checked above")
                    .report_current_team();
                self.push_local_snapshot(true);
                CommandResult::Handled
            }
            [_verb, requested_team] if self.local_server.is_some() => {
                // OpenJK SetTeam in GT_FFA: scoreboard/follow/spectator forms become
                // TEAM_SPECTATOR; every other token becomes TEAM_FREE. Keep that
                // fallback, while also accepting the common `spectate`/`spec` spellings
                // requested by the local shim.
                let mode = if matches!(
                    requested_team.to_ascii_lowercase().as_str(),
                    "scoreboard"
                        | "score"
                        | "follow1"
                        | "follow2"
                        | "spectator"
                        | "spectate"
                        | "spec"
                        | "s"
                ) {
                    JoinMode::Spectator
                } else {
                    JoinMode::Player
                };
                self.join_as(mode);
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_give ["give", ] ("give all", "Cheat: give <all|health|armor|ammo|weapons|force|item name>.", CommandScope::Connected) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb, what] if what.eq_ignore_ascii_case("all") && self.local_server.is_some() => {
                let result = self
                    .local_server
                    .as_mut()
                    .expect("checked above")
                    .give_all();
                match result {
                    Ok(()) => {
                        self.push_local_snapshot(true);
                        self.update_solo_player_view_and_presentation();
                        self.publish_ui();
                    }
                    Err(error) => self.push_console_line(format!("^1{error}")),
                }
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    // jaPRO amTele X Y Z [YAW]. On network games the command falls through
    // to normal server forwarding; in solo mode use the local amTele shim.
    cmd_amtele ["amTele", ] ("amTele <x> <y> <z> [yaw]", "jaPRO: teleport to a location or saved server telemark.", CommandScope::Connected) |self, command| {
        if self.local_server.is_some() {
            let words: Vec<_> = command.split_whitespace().collect();
            self.local_amtele(&words[1..]);
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_setviewpos ["setviewpos", ] ("setviewpos <x> <y> <z> <yaw>", "Cheat: teleport: setviewpos <x> <y> <z> <yaw>.", CommandScope::Connected) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb, arguments @ ..] if self.local_server.is_some() => {
                self.local_setviewpos(arguments);
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_setviewpos_exact ["setviewpos_exact", ] ("setviewpos_exact <x> <y> <z> <yaw> [pitch]", "Local game: setviewpos without the 400 u/s teleport push, so the view rests exactly there (benchmarks).", CommandScope::Connected) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, arguments @ ..] if self.local_server.is_some() => {
                self.local_setviewpos_with_push(arguments, 1);
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_cycle_spawn ["cycle_spawn", ] ("cycle_spawn", "Cycle the local spawn point.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb] => {
                self.cycle_spawn();
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_noclip ["noclip", ] ("noclip", "Cheat: toggle noclip movement.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        if self.execute_game_command(command) {
            return CommandResult::Handled;
        }
        match words.as_slice() {
            [_verb] => {
                self.toggle_noclip();
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_game_weapon ["weapon", ] ("weapon <1..13>", "Select a weapon slot: weapon <1..13>.", CommandScope::Always, game = GameCommand::Weapon) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_forcenext ["forcenext", ] ("forcenext", "Select the next usable Force power.", CommandScope::Always, game = GameCommand::ForceNext) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_forceprev ["forceprev", ] ("forceprev", "Select the previous usable Force power.", CommandScope::Always, game = GameCommand::ForcePrev) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_forcewheel ["forcewheel", ] ("forcewheel", "Hold bound key/button for the Force power wheel. Releasing the bind selects the highlighted power; right click or Escape cancels.", CommandScope::Always) |self, command| {
        match command.split_whitespace().collect::<Vec<_>>().as_slice() {
            [_verb] => {
                self.toggle_force_radial();
                CommandResult::Handled
            }
            _ => CommandResult::Unhandled,
        }
    }

    // TaystJK cg_consolecmds.c / cg_main.c: these operate on the local
    // holdable selector, never forward as unknown server commands.
    cmd_game_invnext ["invnext", ] ("invnext", "Select the next owned, selectable inventory item.", CommandScope::Always, game = GameCommand::InventoryNext) |self, command| {
        if self.execute_game_command(command) { CommandResult::Handled } else { CommandResult::Unhandled }
    }

    cmd_game_invprev ["invprev", ] ("invprev", "Select the previous owned, selectable inventory item.", CommandScope::Always, game = GameCommand::InventoryPrev) |self, command| {
        if self.execute_game_command(command) { CommandResult::Handled } else { CommandResult::Unhandled }
    }

    cmd_game_invfree ["invfree", ] ("invfree", "Use the first owned holdable other than the jetpack.", CommandScope::Always, game = GameCommand::InventoryFree) |self, command| {
        if self.execute_game_command(command) { CommandResult::Handled } else { CommandResult::Unhandled }
    }

    cmd_game_flipkick ["flipkick", ] ("flipkick", "Run the jaPRO flipkick bind sequence.", CommandScope::Always, game = GameCommand::Flipkick) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_japro_do ["do", ] ("do <vstr> <delay_ms>", "jaPRO: asynchronously execute one vstr after a millisecond delay.", CommandScope::Always) |self, command| {
        let args = jka_protocol::commands::tokenize(command.as_bytes());
        if args.len() != 3 {
            self.push_console_line("Usage: /do <vstr> <delay>".to_owned());
            return CommandResult::Handled;
        }
        if self.game_session.is_none() {
            return CommandResult::Unhandled;
        }
        if self.japro_do_restricted() {
            return CommandResult::Handled;
        }

        // jaPRO stores both the argv value and the resulting "vstr <name>\n"
        // in MAX_QPATH (64-byte) buffers. Com_sprintf may drop the newline at
        // the boundary, so the effective vstr-name payload is 58 bytes.
        const MAX_QPATH: usize = 64;
        const PREFIX_LEN: usize = 5; // "vstr "
        let max_name = MAX_QPATH - 1 - PREFIX_LEN;
        let name_bytes = &args[1][..args[1].len().min(max_name)];
        let vstr = String::from_utf8_lossy(name_bytes).into_owned();

        // The jaPRO source clearly intends `delayMS < 0`; it accidentally
        // compares the delay character buffer itself. Clamp the parsed value
        // to the intended 0..1 hour range while retaining C atoi semantics.
        let delay_ms = jka_protocol::commands::atoi(&args[2]).clamp(0, 1000 * 60 * 60);
        self.start_japro_do(vstr, delay_ms);
        CommandResult::Handled
    }

    cmd_game_sv_saberswitch ["sv_saberswitch", ] ("sv_saberswitch", "Holster/activate lightsaber.", CommandScope::Always, game = GameCommand::Generic(1)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_engage_duel ["engage_duel", ] ("engage_duel", "Challenge the player you are looking at to a private duel.", CommandScope::Always, game = GameCommand::Generic(2)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_heal ["force_heal", ] ("force_heal", "Use Force heal.", CommandScope::Always, game = GameCommand::Generic(3)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_throw ["force_throw", ] ("force_throw", "Use Force push.", CommandScope::Always, game = GameCommand::Generic(5)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_pull ["force_pull", ] ("force_pull", "Use Force pull.", CommandScope::Always, game = GameCommand::Generic(6)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_distract ["force_distract", ] ("force_distract", "Activate Force mind trick.", CommandScope::Always, game = GameCommand::Generic(7)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_protect ["force_protect", ] ("force_protect", "Activate Force protect.", CommandScope::Always, game = GameCommand::Generic(9)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_absorb ["force_absorb", ] ("force_absorb", "Activate Force absorb.", CommandScope::Always, game = GameCommand::Generic(10)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_healother ["force_healother", ] ("force_healother", "Use team heal.", CommandScope::Always, game = GameCommand::Generic(11)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_forcepowerother ["force_forcepowerother", ] ("force_forcepowerother", "Use team energize.", CommandScope::Always, game = GameCommand::Generic(12)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_force_seeing ["force_seeing", ] ("force_seeing", "Activate Force seeing.", CommandScope::Always, game = GameCommand::Generic(13)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_seeker ["use_seeker", ] ("use_seeker", "Use seeker drone.", CommandScope::Always, game = GameCommand::Generic(14)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_field ["use_field", ] ("use_field", "Use forcefield.", CommandScope::Always, game = GameCommand::Generic(15)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_bacta ["use_bacta", ] ("use_bacta", "Use bacta.", CommandScope::Always, game = GameCommand::Generic(16)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_electrobinoculars ["use_electrobinoculars", ] ("use_electrobinoculars", "Use electro binoculars.", CommandScope::Always, game = GameCommand::Generic(17)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_sentry ["use_sentry", ] ("use_sentry", "Use sentry gun.", CommandScope::Always, game = GameCommand::Generic(19)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_jetpack ["use_jetpack", ] ("use_jetpack", "Use jetpack.", CommandScope::Always, game = GameCommand::Generic(20)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_bactabig ["use_bactabig", ] ("use_bactabig", "Use big bacta.", CommandScope::Always, game = GameCommand::Generic(21)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_healthdisp ["use_healthdisp", ] ("use_healthdisp", "Use health dispenser.", CommandScope::Always, game = GameCommand::Generic(22)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_ammodisp ["use_ammodisp", ] ("use_ammodisp", "Use ammo dispenser.", CommandScope::Always, game = GameCommand::Generic(23)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_eweb ["use_eweb", ] ("use_eweb", "Use E-Web.", CommandScope::Always, game = GameCommand::Generic(24)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_use_cloak ["use_cloak", ] ("use_cloak", "Use cloaking device.", CommandScope::Always, game = GameCommand::Generic(25)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_saberattackcycle ["saberAttackCycle", ] ("saberAttackCycle", "Cycle lightsaber attack styles.", CommandScope::Always, game = GameCommand::Generic(jka_movement::GENCMD_SABERATTACKCYCLE)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_emote ["emote", ] ("emote", "Hold bound key/button for the tiered Emote wheel. Left click enters a category or plays an emote; release the bind to cancel.", CommandScope::Always) |self, command| {
        match command.split_whitespace().collect::<Vec<_>>().as_slice() {
            [_verb] => {
                self.toggle_emote_radial();
                CommandResult::Handled
            }
            _ => CommandResult::Unhandled,
        }
    }

    cmd_emote_net_test ["emote_net_test", ] ("emote_net_test <id>", "Send a one-snapshot Fortnite emote ID using a normal taunt (experimental).", CommandScope::Always) |self, command| {
        let id = command.split_whitespace().nth(1).and_then(|value| value.parse::<u16>().ok());
        match id {
            Some(id) if self.live_connected() && self.live_input.queue_emote_taunt(id) => {
                self.push_console_line(format!("^5[DJK EMOTE NET] transmitting ID {id} with immediate taunt (experimental)"));
            }
            _ => self.push_console_line("^3Usage: emote_net_test <0..8191> while connected to a server (8191 = stop)".to_owned()),
        }
        CommandResult::Handled
    }

    cmd_game_taunt ["taunt", ] ("taunt", "Taunt.", CommandScope::Always, game = GameCommand::Generic(27)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_bow ["bow", ] ("bow", "Bow.", CommandScope::Always, game = GameCommand::Generic(28)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_meditate ["meditate", ] ("meditate", "Meditate.", CommandScope::Always, game = GameCommand::Generic(29)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_flourish ["flourish", ] ("flourish", "Flourish.", CommandScope::Always, game = GameCommand::Generic(30)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_gloat ["gloat", ] ("gloat", "Gloat.", CommandScope::Always, game = GameCommand::Generic(31)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_zoom ["zoom", ] ("zoom", "Toggle binocular zoom.", CommandScope::Connected, game = GameCommand::Generic(18)) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

    cmd_game_amrun ["amRun", ] ("amRun", "jaPRO: Toggle the new run animation preference.", CommandScope::Japro, game = GameCommand::AmRun) |self, command| {
        if self.execute_game_command(command) {
            CommandResult::Handled
        } else {
            CommandResult::Unhandled
        }
    }

}

#[cfg(test)]
mod player_id_tests {
    use super::{show_player_id_line, CommandScope};

    #[test]
    fn taystjk_player_id_lines_preserve_slots_colors_and_bot_marker() {
        assert_eq!(show_player_id_line(0, 0, "^5Alice", false), " 0 ^3F   ^7^5Alice^7");
        assert_eq!(show_player_id_line(9, 1, "Red", true), " 9 ^1R   ^7Red^7 (bot)");
        assert_eq!(show_player_id_line(12, 2, "Blue", false), "12 ^4B   ^7Blue^7");
        assert_eq!(show_player_id_line(31, 3, "Spec", false), "31 ^3S   ^7Spec^7");
        assert_eq!(show_player_id_line(2, 999, "Unknown", false), " 2 ^3S   ^7Unknown^7");
    }

    #[test]
    fn player_id_is_a_local_client_command_with_taystjk_alias() {
        let registry = super::super::command_registry();
        let show = registry.find("showplayerid").expect("showPlayerId registered");
        assert_eq!(show.name, "showPlayerId");
        assert_eq!(show.scope, CommandScope::Always);
        assert_eq!(registry.find("clientlist").unwrap().name, show.name);
    }
}

#[cfg(test)]
mod jk2_devmap_tests {
    use super::*;

    #[test]
    fn accepts_explicit_jk2_versions_and_bsp_paths() {
        for (version, expected) in [("1.02", 2), ("1.04", 4)] {
            let (selected, source) = parse_jk2_devmap(&["jk2_devmap", version, "maps/ffa_bespin.bsp"]).unwrap();
            assert_eq!(selected, expected);
            assert!(matches!(source, scene::MapSource::Bsp(name) if name == "ffa_bespin"));
        }
    }

    #[test]
    fn rejects_invalid_version_and_source_map() {
        assert!(parse_jk2_devmap(&["jk2_devmap", "1.03", "ffa_bespin"]).is_err());
        assert!(parse_jk2_devmap(&["jk2_devmap", "1.04", "ffa_bespin.map"]).is_err());
        assert!(parse_jk2_devmap(&["jk2_devmap", "1.02"]).is_err());
    }
}
