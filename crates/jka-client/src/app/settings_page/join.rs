//! Native in-game Join menu: session actions, companion controls and accounts.
use super::{Id, Rows, Value};
use crate::app::egui_menu::TOP_RESUME;
use crate::app::session_tools::FlagCarrier;
use crate::app::{App, JoinMode, OverlayMode};
use crate::credential_store::AccountType;
use crate::ui::kit::Tone;
use std::hash::{Hash, Hasher};

const USERNAME_LIMIT: usize = 64;
const PASSWORD_LIMIT: usize = 128;
const SERVER_NAME_LIMIT: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum JoinId {
    DemoPause,
    MapEditor,
    Race,
    AutoTeam,
    Red,
    Blue,
    Player,
    Spectate,
    RaceMode,
    /// Off, Dashboard, then each spectator target.
    Companion,
    FollowRed,
    FollowBlue,
    /// Index into `saved_accounts`.
    Login(usize),
    Logout(usize),
    Edit(usize),
    Forget(usize),
    AddAccount,
    ShowOther,
    EditName,
    EditType,
    EditUsername,
    EditPassword,
    EditSave,
    EditCancel,
    QuitMenu,
    QuitDesktop,
}

impl From<JoinId> for Id {
    fn from(id: JoinId) -> Self {
        Id::Join(id)
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

impl App {
    /// The in-game menu shows the Join page.
    pub(in crate::app) fn native_join_visible(&self) -> bool {
        !self.front_end
            && self.egui_display_overlay() == OverlayMode::Game
            && self.menu_selected == TOP_RESUME
            && self.native_menu_bar_visible()
    }

    fn join_team_gametype(&self) -> bool {
        self.live_connected()
            && self.game_session.as_ref()
                .is_some_and(|session| session.client_game.gametype() >= crate::cgame::GT_TEAM)
    }

    /// TaystJK UI_UpdateCurrentServerInfo: race actions only when jaPRO
    /// advertises JAPRO_CINFO2_RACEMODE (jcinfo2 bit 0).
    fn join_race_available(&self) -> bool {
        self.live_connected()
            && self.game_session.as_ref()
                .is_some_and(|session| session.live && session.client_game.japro_cinfo2() & (1 << 0) != 0)
    }

    fn join_demo_rate(&self) -> Option<f64> {
        self.game_session.as_ref().and_then(|session| session.playback_rate())
    }

    pub(super) fn join_rows(&self, rows: &mut Rows) -> (String, String) {
        let playing = matches!(self.local_server.as_ref().map(|server| server.mode()), Some(JoinMode::Player));
        let mode = if playing { "Playing" } else { "Spectating" };
        let demo_rate = self.join_demo_rate();
        let live = self.live_connected();
        let map = self.game_session.as_ref().and_then(|session| session.map_name.as_deref())
            .filter(|name| !name.is_empty());
        let (title, summary) = if let Some(rate) = demo_rate {
            rows.section("Playback");
            rows.buttons("", &[(JoinId::DemoPause.into(), if rate == 0.0 { "Resume demo" } else { "Pause demo" }, true)]);
            ("Demo playback".to_owned(),
                if rate == 0.0 { "Paused".to_owned() } else { format!("Playing at {rate}\u{d7}") })
        } else {
            let title = if live {
                self.current_server_hostname()
                    .map(|name| crate::logging::strip_jka_colors(&name).trim().to_owned())
                    .filter(|name| !name.is_empty()).unwrap_or_else(|| "Connected server".to_owned())
            } else {
                "Local game".to_owned()
            };
            let parts = [map, self.ui_mod().map(|active| active.label()), Some(mode)];
            (title, parts.into_iter().flatten().collect::<Vec<_>>().join("  \u{b7}  "))
        };

        self.join_team_rows(rows);
        self.join_spectator_actions(rows);

        rows.section("Leave");
        rows.buttons("", &[
            (JoinId::QuitMenu.into(), "Quit to main menu", false),
            (JoinId::QuitDesktop.into(), "Quit to desktop", false),
        ]);

        self.join_companion_row(rows);
        if self.map_editor.is_some() {
            rows.section("Tools");
            rows.buttons("", &[(JoinId::MapEditor.into(), "Edit source map", false)]);
        }
        self.join_account_rows(rows);

        (title, summary)
    }

    fn join_team_rows(&self, rows: &mut Rows) {
        let live = self.live_connected();
        let can_join = live || self.local_server.as_ref().is_some_and(|server| server.can_join());
        let race = self.join_race_available();
        let teams = self.join_team_gametype();
        rows.section("Join");
        if teams {
            rows.buttons("", &[
                (JoinId::Red.into(), "Join red", false),
                (JoinId::Blue.into(), "Join blue", false),
            ]);
            rows.buttons("", &[
                (JoinId::AutoTeam.into(), "Auto join", true),
                (JoinId::Spectate.into(), "Spectate", false),
            ]);
        } else {
            rows.buttons("", &[
                (JoinId::Player.into(), "Join game", true),
                (JoinId::Spectate.into(), "Spectate", false),
            ]);
            rows.button_enabled(0, can_join);
            if !can_join {
                rows.note("Local play requires loaded map collision and player animations.", Tone::Dim);
            }
        }
        // TaystJK ingame_race.menu: RACE! executes `cmd race`; the server decides.
        if race {
            rows.section("Race");
            let toggle = (JoinId::RaceMode.into(), "Toggle race mode", false);
            // TaystJK's team menu joins TEAM_FREE for race.
            if teams {
                rows.buttons("", &[(JoinId::Race.into(), "Join race", true), toggle]);
            } else {
                rows.buttons("", &[toggle]);
            }
        }
    }

    fn join_companion_row(&self, rows: &mut Rows) {
        let targets = self.companion_spectator_targets();
        let names: Vec<String> = targets.iter().map(|(_, name)| crate::logging::strip_jka_colors(name)).collect();
        let mut options = vec!["Off", "Dashboard"];
        options.extend(names.iter().map(String::as_str));
        let selected = if !self.companion_enabled() {
            0
        } else {
            match self.companion_scene_target {
                None => 1,
                Some(client) => targets.iter().position(|(id, _)| *id == client).map_or(usize::MAX, |k| k + 2),
            }
        };
        rows.section("Companion");
        rows.dropdown(JoinId::Companion, "Companion window",
            "Choose a dashboard or a second spectator view.", "", &options, selected);
    }

    fn join_spectator_actions(&self, rows: &mut Rows) {
        let capture = self.game_session.as_ref()
            .is_some_and(|session| matches!(session.client_game.gametype(), 8 | 9));
        if self.is_spectating_live() && capture {
            rows.section("Follow flag carrier");
            rows.buttons("", &[
                (JoinId::FollowRed.into(), "Red flag", false),
                (JoinId::FollowBlue.into(), "Blue flag", false),
            ]);
        }
    }

    fn join_account_rows(&self, rows: &mut Rows) {
        rows.section("Accounts");
        if !crate::credential_store::supported() {
            rows.note("Saved accounts are unavailable on this platform.", Tone::Faint);
            return;
        }
        let current = self.current_account_server_endpoint();
        match current {
            Some(server) => {
                let name = self.current_server_hostname()
                    .map(|name| crate::logging::strip_jka_colors(&name).trim().to_owned())
                    .filter(|name| !name.is_empty());
                rows.status(Id::None, "This server",
                    "Accounts are saved for this exact IP:port. Server passwords are used automatically on join; \
                     Login (/login), Admin (/amlogin) and RCON are sent when you press Log in.",
                    &name.map_or_else(|| server.to_string(), |name| format!("{name}  \u{b7}  {server}")), Tone::Text);
                let mut count = 0;
                for (k, entry) in self.saved_accounts.iter().enumerate().filter(|(_, e)| e.server == server) {
                    count += 1;
                    let detail = match entry.account_type {
                        AccountType::Login => format!("User {}. Passwords stay in Windows Credential Manager.", entry.username),
                        _ => "Passwords stay in Windows Credential Manager and are never shown.".to_owned(),
                    };
                    let manual = entry.account_type != AccountType::Server;
                    let mut buttons = Vec::with_capacity(4);
                    if manual {
                        buttons.push((JoinId::Login(k).into(), "Log in", true, true));
                        buttons.push((JoinId::Logout(k).into(), "Log out", false, true));
                    }
                    buttons.push((JoinId::Edit(k).into(), "Edit", false, true));
                    buttons.push((JoinId::Forget(k).into(), "Forget", false, true));
                    rows.actions(entry.account_type.label(), &detail, &buttons);
                }
                if count == 0 {
                    rows.note("No saved accounts for this server yet.", Tone::Faint);
                }
                if count < AccountType::ALL.len() {
                    rows.action(JoinId::AddAccount, "Add account",
                        "Save a login, admin, RCON or server password for this server.", "Add", false,
                        self.account_editor.is_none());
                }
            }
            None => rows.note("Join a server to add or use accounts for its exact IP:port.", Tone::Faint),
        }

        let others: Vec<usize> = self.saved_accounts.iter().enumerate()
            .filter(|(_, e)| Some(e.server) != current).map(|(k, _)| k).collect();
        if !others.is_empty() {
            rows.action(JoinId::ShowOther, "Other servers",
                &format!("{} saved account{} for other servers.", others.len(), plural(others.len())),
                if self.show_other_accounts { "Hide" } else { "Show" }, false, true);
            if self.show_other_accounts {
                for k in others {
                    let entry = &self.saved_accounts[k];
                    let server = entry.server_name.as_deref().filter(|name| !name.is_empty())
                        .map_or_else(|| entry.server.to_string(), |name| format!("{name}  \u{b7}  {}", entry.server));
                    let kind = match entry.account_type {
                        AccountType::Login => format!("{} {}", entry.account_type.label(), entry.username),
                        _ => entry.account_type.label().to_owned(),
                    };
                    rows.actions(&server, &format!("{kind}. Join that server to log in with it."), &[
                        (JoinId::Edit(k).into(), "Edit", false, true),
                        (JoinId::Forget(k).into(), "Forget", false, true),
                    ]);
                }
            }
        }

        if let Some(editor) = &self.account_editor {
            let new_entry = editor.original_type.is_none();
            rows.section(if new_entry { "Add account" } else { "Edit account" });
            rows.status(Id::None, "Endpoint", "The security identity; it cannot be edited.",
                &editor.server.to_string(), Tone::Text);
            rows.text(JoinId::EditName, "Server name",
                "Optional local display name. It never decides where credentials are sent.", "",
                &editor.server_name, "optional friendly name", None, false);
            let labels: Vec<String> = AccountType::ALL.iter().map(|&kind| {
                let taken = self.saved_accounts.iter().any(|entry| entry.server == editor.server
                    && entry.account_type == kind && editor.original_type != Some(kind));
                if taken { format!("{} (saved)", kind.label()) } else { kind.label().to_owned() }
            }).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            rows.choice(JoinId::EditType, "Type",
                "Login sends /login <user> <password>. Admin sends /amlogin <password>. RCON sets rconPassword \
                 for rcon commands. Server is the join password (g_password), filled in automatically when \
                 connecting.", "", &labels,
                AccountType::ALL.iter().position(|&kind| kind == editor.account_type).unwrap_or(usize::MAX));
            if editor.account_type == AccountType::Login {
                rows.text(JoinId::EditUsername, "Username", "Username passed to the server's /login command.", "",
                    &editor.username, "username", None, false);
            }
            let tip = if !new_entry {
                "Enter a new password, or leave it blank to keep the saved one."
            } else {
                match editor.account_type {
                    AccountType::Login => "Password passed to /login. Stored in Windows Credential Manager, never in DinurdoJK.cfg.",
                    AccountType::Admin => "Admin password passed to /amlogin. Stored in Windows Credential Manager.",
                    AccountType::Rcon => "Loaded into the temporary rconPassword cvar when you press Log in.",
                    AccountType::Server => "Server join password (g_password). Used automatically when this server asks for one.",
                }
            };
            rows.text(JoinId::EditPassword, "Password", tip, "", &editor.password,
                if new_entry { "password" } else { "keep existing" }, None, true);
            let ready = (editor.account_type != AccountType::Login || !editor.username.is_empty())
                && (!new_entry || !editor.password.is_empty());
            rows.actions("", "", &[
                (JoinId::EditSave.into(), "Save", true, ready),
                (JoinId::EditCancel.into(), "Cancel", false, true),
            ]);
        }
        if let Some(error) = &self.account_credential_error {
            rows.note(&format!("Credential store: {error}"), Tone::Danger);
        }
    }

    pub(super) fn apply_join_setting(&mut self, id: JoinId, value: Value) {
        match (id, value) {
            (JoinId::DemoPause, Value::Press) => {
                self.console_status = match self.game_session.as_mut() {
                    Some(playback) => match playback.toggle_pause(std::time::Instant::now()) {
                        Ok(0.0) => "DEMO PAUSED".into(),
                        Ok(rate) => format!("DEMO PLAYING AT {rate}X"),
                        Err(error) => error,
                    },
                    None => "NO DEMO IS PLAYING".into(),
                };
            }
            (JoinId::MapEditor, Value::Press) => self.set_overlay(OverlayMode::MapEdit),
            (JoinId::Race | JoinId::Player, Value::Press) => self.join_as(JoinMode::Player),
            (JoinId::AutoTeam, Value::Press) => self.join_live_team("f", "AUTO JOIN REQUEST SENT"),
            (JoinId::Red, Value::Press) => self.join_live_team("red", "JOIN RED REQUEST SENT"),
            (JoinId::Blue, Value::Press) => self.join_live_team("blue", "JOIN BLUE REQUEST SENT"),
            (JoinId::Spectate, Value::Press) => self.join_as(JoinMode::Spectator),
            (JoinId::RaceMode, Value::Press) => {
                self.forward_command_to_server("race");
                self.console_status = "RACEMODE TOGGLE REQUEST SENT".into();
                self.set_overlay(OverlayMode::None);
            }
            (JoinId::Companion, Value::Index(k)) => match k {
                0 => self.set_companion_enabled(false),
                1 => {
                    self.set_companion_enabled(true);
                    self.set_companion_scene_target(None);
                }
                _ => {
                    if let Some(&(client, _)) = self.companion_spectator_targets().get(k - 2) {
                        self.set_companion_scene_target(Some(client));
                    }
                }
            },
            (JoinId::FollowRed, Value::Press) => self.follow_flag_carrier(FlagCarrier::Red),
            (JoinId::FollowBlue, Value::Press) => self.follow_flag_carrier(FlagCarrier::Blue),
            (JoinId::Login(k), Value::Press) => {
                if let Some(entry) = self.saved_accounts.get(k) {
                    let (server, kind) = (entry.server, entry.account_type);
                    self.account_credential_error = self.login_with_saved_account(server, kind).err();
                }
            }
            (JoinId::Logout(k), Value::Press) => {
                if let Some(entry) = self.saved_accounts.get(k) {
                    let (server, kind) = (entry.server, entry.account_type);
                    self.account_credential_error = self.logout_saved_account(server, kind).err();
                }
            }
            (JoinId::Edit(k), Value::Press) => {
                if let Some(entry) = self.saved_accounts.get(k) {
                    let (server, kind) = (entry.server, entry.account_type);
                    self.begin_edit_account(server, kind);
                }
            }
            (JoinId::Forget(k), Value::Press) => {
                if let Some(entry) = self.saved_accounts.get(k) {
                    let (server, kind) = (entry.server, entry.account_type);
                    match self.forget_saved_account(server, kind) {
                        Ok(()) => {
                            self.account_credential_error = None;
                            self.console_status =
                                format!("{} ACCOUNT FORGOTTEN FOR {server}", kind.label().to_ascii_uppercase());
                        }
                        Err(error) => self.account_credential_error = Some(error),
                    }
                }
            }
            (JoinId::AddAccount, Value::Press) => {
                if let Some(server) = self.current_account_server_endpoint() {
                    self.begin_new_account(server);
                }
            }
            (JoinId::ShowOther, Value::Press) => self.show_other_accounts = !self.show_other_accounts,
            (JoinId::EditType, Value::Index(k)) => {
                let Some(&kind) = AccountType::ALL.get(k) else { return };
                if let Some(editor) = self.account_editor.as_mut() {
                    let taken = self.saved_accounts.iter().any(|entry| entry.server == editor.server
                        && entry.account_type == kind && editor.original_type != Some(kind));
                    if !taken {
                        editor.account_type = kind;
                    }
                }
            }
            (JoinId::EditSave, Value::Press) => self.save_join_account(),
            (JoinId::EditCancel, Value::Press) => {
                self.account_editor = None;
                self.account_credential_error = None;
            }
            (JoinId::QuitMenu, Value::Press) => self.disconnect_to_main_menu(),
            (JoinId::QuitDesktop, Value::Press) => self.request_quit(),
            _ => {}
        }
        self.publish_ui();
    }

    /// Text rows of the account editor, filtered as the egui fields were.
    pub(super) fn apply_join_text(&mut self, id: JoinId, text: &str) {
        let Some(editor) = self.account_editor.as_mut() else { return };
        match id {
            JoinId::EditName => editor.server_name = text.chars().take(SERVER_NAME_LIMIT).collect(),
            JoinId::EditUsername => {
                editor.username = text.chars().filter(|c| !c.is_whitespace() && !matches!(c, ';' | '"' | '\\'))
                    .take(USERNAME_LIMIT).collect();
            }
            JoinId::EditPassword => {
                let strict = matches!(editor.account_type, AccountType::Login | AccountType::Admin);
                editor.password = text.chars()
                    .filter(|c| if strict { !c.is_whitespace() && !matches!(c, ';' | '"' | '\\') } else { !c.is_control() })
                    .take(PASSWORD_LIMIT).collect();
            }
            _ => {}
        }
        self.publish_ui();
    }

    fn save_join_account(&mut self) {
        let Some(state) = self.account_editor.clone() else { return };
        let result = self.save_account_edit(state.server, &state.server_name, state.account_type, state.original_type,
            &state.username, &state.password);
        match result {
            Ok(()) => {
                self.account_editor = None;
                self.account_credential_error = None;
                self.console_status = format!("{} ACCOUNT {} FOR {}", state.account_type.label().to_ascii_uppercase(),
                    if state.original_type.is_none() { "SAVED" } else { "UPDATED" }, state.server);
            }
            Err(error) => self.account_credential_error = Some(error),
        }
    }

    /// Republish when the session behind the page changes (team mode, demo
    /// rate, spectating, companion targets, accounts).
    pub(super) fn tick_join_page(&mut self) -> bool {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (self.live_connected(), self.join_team_gametype(), self.join_race_available(), self.is_spectating_live(),
            self.demo_playback_active(), self.join_demo_rate().map(f64::to_bits), self.companion_enabled(),
            self.companion_scene_target).hash(&mut hasher);
        (self.current_account_server_endpoint(), self.saved_accounts.len(), self.account_editor.is_some(),
            &self.account_credential_error, self.map_editor.is_some(),
            self.local_server.as_ref().map(|server| (server.can_join(), server.mode() == JoinMode::Player)))
            .hash(&mut hasher);
        self.current_server_hostname().hash(&mut hasher);
        self.game_session.as_ref().and_then(|session| session.map_name.as_deref()).hash(&mut hasher);
        for (client, name) in self.companion_spectator_targets() {
            (client, name).hash(&mut hasher);
        }
        let signature = hasher.finish();
        let changed = signature != self.settings_page.join_signature;
        self.settings_page.join_signature = signature;
        changed
    }

    pub(in crate::app) fn join_live_team(&mut self, team: &str, status: &str) {
        debug_assert!(matches!(team, "red" | "blue" | "f"));
        self.forward_command_to_server(&format!("team {team}"));
        self.console_status = status.into();
        self.set_overlay(OverlayMode::None);
    }

    pub(in crate::app) fn join_as(&mut self, mode: JoinMode) {
        if self.live_connected() {
            // OpenJK/TaystJK Cmd_Team_f refuses an active player's
            // `team spectator` in Duel, while Cmd_FollowCycle_f (`follownext`)
            // is the intended tournament escape path: it first moves the
            // player to TEAM_SPECTATOR, then selects a follow target.
            //
            // Preserve the ordinary `team spectator` command when already
            // spectating so this button does not unexpectedly cycle a follow.
            let leave_duel_via_follow = mode == JoinMode::Spectator
                && !self.is_spectating_live()
                && self.game_session.as_ref()
                    .is_some_and(|session| matches!(session.client_game.gametype(), 3 | 4));
            let command = match mode {
                JoinMode::Player => "team free",
                JoinMode::Spectator if leave_duel_via_follow => "follownext",
                JoinMode::Spectator => "team spectator",
            };
            self.forward_command_to_server(command);
            self.console_status = match mode {
                JoinMode::Player => "JOIN GAME REQUEST SENT".into(),
                JoinMode::Spectator => "JOIN SPECTATE REQUEST SENT".into(),
            };
            self.set_overlay(OverlayMode::None);
            return;
        }

        if mode == JoinMode::Player && !self.solo_initial_spawn_pending {
            // ClientSpawn -> SelectSpawnPoint(ps.origin): random among the
            // furthest half of the spots, so a rejoin does not reuse this one.
            if let Some(index) = crate::scene::select_spawn_index(
                &self.spawns,
                self.camera.position.to_array(),
                false,
                crate::app::commands::buffer::random_unit(),
            ) {
                self.spawn_index = index;
            }
        }
        let Some(spawn) = self.spawns.get(self.spawn_index).copied() else {
            return;
        };
        let result = match self.local_server.as_mut() {
            Some(server) => server.join(mode, spawn),
            None => return,
        };
        match result {
            Ok(()) => {
                if mode == JoinMode::Player {
                    self.solo_initial_spawn_pending = false;
                }
                self.push_local_snapshot(true);
                self.third_person_camera.reset();
                self.update_solo_player_view_and_presentation();
                self.set_overlay(OverlayMode::None);
            }
            Err(error) => {
                self.console_status = error;
                self.publish_ui();
            }
        }
    }
}
