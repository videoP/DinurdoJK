//! Setup > Game, natively. Each `rows.*(` call carries literal label, help
//! and cvar text: `settings_search_codegen.rs` indexes them, and maps each
//! row to its rail section by the `fn *_rows(` markers below (keep their
//! order: launch, link, gameplay, visibility, spectating).
use super::{Id, Rows, Value};
use crate::app::egui_menu::SetupSection;
use crate::app::App;
use crate::config::GameLaunchScreen;
use crate::japro_cg::style;
use crate::ui::kit::Tone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum GameId {
    LaunchScreen,
    #[cfg_attr(not(windows), allow(dead_code))]
    LinkRegister,
    #[cfg_attr(not(windows), allow(dead_code))]
    LinkUnregister,
    #[cfg_attr(not(windows), allow(dead_code))]
    LinkChange,
    #[cfg_attr(not(windows), allow(dead_code))]
    LinkRefresh,
    #[cfg_attr(not(windows), allow(dead_code))]
    LinkCancel,
    #[cfg_attr(not(windows), allow(dead_code))]
    LinkConfirm,
    AutoUpdate,
    CheckUpdates,
    DownloadUpdate,
    ApplyUpdate,
    RaceGhosts,
    SimulatedProjectiles,
    PredictKnockback,
    AutoSwitch,
    HeadLook,
    SwimTilt,
    SwimTurnBank,
    MoveLean,
    ScorePlums,
    ScreenShake,
    EnemyGroundMarkers,
    Style(u32),
    SpecHud,
    SpecHudMap,
    FollowFastest,
}

impl From<GameId> for Id {
    fn from(id: GameId) -> Self {
        Id::Game(id)
    }
}

/// Cached jka:// registry state; Refresh re-reads it.
#[cfg(windows)]
#[derive(Clone)]
pub(in crate::app) struct LinkState {
    status: Result<crate::protocol_link::RegistrationStatus, String>,
    confirm_replace: bool,
    message: Option<Result<String, String>>,
}

#[cfg(windows)]
impl LinkState {
    pub(in crate::app) fn read() -> Self {
        Self { status: crate::protocol_link::registration_status(), confirm_replace: false, message: None }
    }
}

/// Index of a small integer setting among `count` options.
fn index(value: i64, count: usize) -> usize {
    value.clamp(0, count.saturating_sub(1) as i64) as usize
}

impl App {
    /// Rows for the selected rail section; returns (title, summary).
    pub(super) fn game_rows(&self, rows: &mut Rows, section: Option<SetupSection>) -> (String, String) {
        let (title, summary) = match section {
            Some(SetupSection::GameGameplay) => {
                self.gameplay_rows(rows);
                ("Gameplay & animations", "Weapon preferences and client-side player presentation.")
            }
            Some(SetupSection::GamePlayerVisibility) => {
                self.visibility_rows(rows);
                ("Player visibility & effects", "Client-side player visibility and presentation preferences across mods.")
            }
            Some(SetupSection::GamePresentation) => {
                self.spectating_rows(rows);
                ("Spectating", "Spectator and demo presentation, shared by every server, mod and demo.")
            }
            _ => {
                self.launch_rows(rows);
                ("Launch & updates", "Launch behavior, updates and server links.")
            }
        };
        (title.to_owned(), summary.to_owned())
    }

    fn launch_rows(&self, rows: &mut Rows) {
        rows.section("Startup");
        let options: Vec<&str> = GameLaunchScreen::OPTIONS.iter().map(|(_, _, label)| *label).collect();
        let selected = GameLaunchScreen::OPTIONS.iter()
            .position(|(screen, _, _)| *screen == self.game_launch_screen).unwrap_or(0);
        rows.dropdown(GameId::LaunchScreen, "Launch screen",
            "The menu the game opens on. Applies next launch; launching directly into a map takes priority.",
            "ui_gameLaunchScreen", &options, selected);
        // The cvar stores a page name, not an index.
        rows.set_default(crate::console::find("ui_gameLaunchScreen")
            .and_then(|entry| GameLaunchScreen::OPTIONS.iter().position(|(_, page, _)| *page == entry.default.trim()))
            .map(Value::Index));
        rows.cvar_switch("Simple main menu",
            "Plain black behind the menus instead of the background map and player model. Menus open without loading a world.",
            "ui_simpleMainMenu", self.simple_main_menu);

        #[cfg(windows)]
        self.link_rows(rows);

        rows.section("Updates");
        rows.switch(GameId::AutoUpdate, "Check for updates at launch",
            "Announce new stable releases on startup. Checks videop/DinurdoJK on GitHub once per launch; downloads are always manual.",
            "", self.updater.auto_check);
        let updater = &self.updater;
        let installed = env!("CARGO_PKG_VERSION");
        let (status, tone) = if updater.checking {
            ("Checking GitHub...".to_owned(), Tone::Dim)
        } else if let Some(release) = &updater.release {
            (format!("{} available  (installed {installed})", release.tag), Tone::Accent)
        } else if let Some(result) = &updater.manual_result {
            (result.clone(), Tone::Dim)
        } else {
            (format!("Installed {installed}"), Tone::Dim)
        };
        rows.status(Id::None, "Version",
            "Installed build and the newest release. Releases come from GitHub and are verified before they apply.",
            &status, tone);
        if updater.downloading {
            let ratio = if updater.total == 0 { 0.0 } else { updater.downloaded as f32 / updater.total as f32 };
            let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
            rows.progress(ratio.clamp(0.0, 1.0),
                &format!("Downloading  {:.1} / {:.1} MB", mb(updater.downloaded), mb(updater.total)));
        } else if updater.staged.is_some() {
            rows.note(if updater.applying { "Starting the installer..." }
                else { "Verified. It will apply when you next start the game." }, Tone::Accent);
        }
        let mut actions: Vec<(Id, &str, bool)> = vec![(GameId::CheckUpdates.into(), "Check now", false)];
        if updater.release.is_some() && !updater.downloading && !updater.applying {
            if updater.staged.is_some() {
                actions.push((GameId::ApplyUpdate.into(), "Restart & apply", true));
            } else {
                actions.push((GameId::DownloadUpdate.into(), "Download & install", true));
            }
        }
        rows.buttons("Check GitHub Releases now. Downloads are always manual and verified before they apply.", &actions);
        if let Some(error) = &updater.error {
            rows.note(error, Tone::Warning);
        }
    }

    #[cfg(windows)]
    fn link_rows(&self, rows: &mut Rows) {
        use crate::protocol_link::RegistrationStatus;
        let Some(link) = self.settings_page.link.as_ref() else { return };
        rows.section("Server links");
        let (text, tone, action) = match &link.status {
            Ok(RegistrationStatus::OwnedByUs) => {
                ("Registered to DinurdoJK".to_owned(), Tone::Accent, Some((GameId::LinkUnregister, "Unregister")))
            }
            Ok(RegistrationStatus::Unregistered) => {
                ("Not registered".to_owned(), Tone::Dim, Some((GameId::LinkRegister, "Register")))
            }
            Ok(RegistrationStatus::OtherHandler) => {
                ("Another application".to_owned(), Tone::Warning, Some((GameId::LinkChange, "Change handler")))
            }
            Err(error) => (error.clone(), Tone::Warning, None),
        };
        rows.status(Id::None, "jka:// links",
            "Open jka:// server links with DinurdoJK. Registers jka://host[:port] for your Windows user only. Nothing changes in the registry at startup, and another client's association is only replaced after you confirm.",
            &text, tone);
        if link.confirm_replace {
            rows.note("Replace the current jka:// handler with DinurdoJK for this Windows user?", Tone::Warning);
            rows.buttons("Replaces the registry association for your Windows user only.", &[
                (Id::from(GameId::LinkCancel), "Cancel", false),
                (Id::from(GameId::LinkConfirm), "Replace handler", true),
            ]);
        } else {
            let mut actions: Vec<(Id, &str, bool)> = vec![(GameId::LinkRefresh.into(), "Refresh", false)];
            if let Some((id, label)) = action {
                actions.push((id.into(), label, false));
            }
            rows.buttons("Register, unregister or re-read the current jka:// association.", &actions);
        }
        match &link.message {
            Some(Ok(text)) => rows.note(text, Tone::Accent),
            Some(Err(error)) => rows.note(error, Tone::Warning),
            None => {}
        }
    }

    fn gameplay_rows(&self, rows: &mut Rows) {
        rows.section("Racing");
        rows.action(GameId::RaceGhosts, "Race ghosts",
            "Browse race demos for the current map and style, and race several synchronized ghosts.",
            "Open", false, self.game_session.as_ref().is_some_and(|session| session.live));

        rows.section("Weapons");
        rows.switch(GameId::SimulatedProjectiles, "Simulate projectiles",
            "Show your shots instantly on jaPRO servers. Your own projectile appears right after firing on servers advertising unlagged projectiles. Pseudorandom spread uses the local firing command time when advertised by jcinfo; unsupported spread overrides stay server authoritative. Not used on vanilla JKA/JK2 or JA+.",
            "cg_simulatedProjectiles", self.simulated_projectiles);
        rows.switch(GameId::PredictKnockback, "Predict rocket knockback",
            "Anticipate your own rocket jumps in jaPRO race. Predicts your primary rocket splash impulse from the shared simulated projectile trajectory and native Pmove. Requires Simulate projectiles and a server advertising UNLAGGEDPROJ. Diagnostics: console values 2..5.",
            "cg_predictKnockback", self.network.predict_knockback != 0);
        rows.disable_last(!self.simulated_projectiles);
        rows.choice(GameId::AutoSwitch, "Auto switch",
            "Swap to better weapons you pick up. Never switches away from the saber, and picks your best weapon when one runs dry. Safe skips rockets, thermal detonators and mines.",
            "cg_autoSwitch", &["Never", "Safe weapons", "Any weapon"], index(self.audio.game.auto_switch as i64, 3));

        rows.section("Player animations");
        rows.choice(GameId::HeadLook, "Automatic head tracking",
            "Turn heads toward nearby look targets. Off: none. On: standard tracking. Smoothed: turn gradually toward new targets without changing their selection or gameplay aim. Local rendering only.",
            "cg_headLook", &["Off", "On", "Smoothed"], index(i64::from(self.head_look), 3));
        rows.slider(GameId::SwimTilt, "Directional swim tilt",
            "Tilt the swimming body toward its motion. Adds a gradual head-up lift near the surface and keeps the original swim animations. 0 = original JKA pose, 1 = near-horizontal forward swim. Camera, collision and gameplay are unchanged.",
            "cg_swimTilt", self.swim_tilt, 0.0, 1.0, 0.05);
        rows.slider(GameId::SwimTurnBank, "Swim turn banking",
            "Roll into turns while swimming. Up to 60 degrees of bank from how quickly horizontal swim velocity changes direction, only while moving; 0 disables the extra roll. Swim tilt 0 disables all swim tilting.",
            "cg_swimTurnBank", self.swim_turn_bank, 0.0, 1.0, 0.05);
        rows.slider(GameId::MoveLean, "Airborne acceleration lean",
            "Lean into air acceleration when jumping. Client-only pitch and roll for jumps, strafejumps and bunnyhops, mostly from air acceleration and braking with a small speed baseline. Normal air movement only: none through 500 UPS, full by 800. Ground, noclip and swimming are unchanged.",
            "cg_moveLean", self.move_lean, 0.0, 1.0, 0.05);

        rows.section("View effects");
        rows.switch(GameId::ScorePlums, "Score numbers",
            "Floating score numbers where you score.",
            "cg_scorePlums", self.audio.game.score_plums);
        rows.choice(GameId::ScreenShake, "Screen shake",
            "Camera shake from explosions and weapons. Effects: explosions and creature stomps. Effects + weapons: also the kick of rockets, alt repeater, flechette and charged shots, and shake while charging bryar, bowcaster and DEMP2. Server-triggered shake (rancors, scripted quakes) is unaffected, as in OpenJK.",
            "cg_screenShake", &["Off", "Effects", "Effects + weapons"], index(i64::from(self.screen_shake), 3));
    }

    fn visibility_rows(&self, rows: &mut Rows) {
        let bit = |bit| self.japro_cg.style_bit(bit);
        // cg_stylePlayer is a bit mask: each row resets only its own bit.
        let registered: u32 = crate::console::find("cg_stylePlayer")
            .and_then(|entry| entry.default.trim().parse().ok()).unwrap_or(0);
        let default = |bit: u32| Some(Value::Bool(registered & bit != 0));
        rows.section("Private duels");
        rows.switch(GameId::Style(style::HIDE_DUELERS), "Hide duelers",
            "Hide players in someone else's private duel. Server-specific duel rules still apply.",
            "cg_stylePlayer", bit(style::HIDE_DUELERS));
        rows.set_default(default(style::HIDE_DUELERS));
        rows.switch(GameId::Style(style::VFX_DUELERS), "Translucent duelers",
            "Draw other duels as blue translucent ghosts. Replaces the dark models inside a bubble.",
            "cg_stylePlayer", bit(style::VFX_DUELERS));
        rows.set_default(default(style::VFX_DUELERS));
        rows.switch(GameId::Style(style::SHELL), "Duel glow shell",
            "Glow around you and your duel opponent. Shown while you duel; it fades with distance.",
            "cg_stylePlayer", bit(style::SHELL));
        rows.set_default(default(style::SHELL));
        rows.switch(GameId::Style(style::HIDE_NONDUELERS), "Hide non-duelers while dueling",
            "Hide bystanders during your own duel. Applies on stock servers; JA+ uses its own duel visibility rules and jaPRO already hides bystanders.",
            "cg_stylePlayer", bit(style::HIDE_NONDUELERS));
        rows.set_default(default(style::HIDE_NONDUELERS));

        rows.section("Ground indicators");
        rows.switch(GameId::EnemyGroundMarkers, "Enemy ground markers",
            "Thin yellow ground rings under eligible opponents; in team games they switch to the enemy team color (red/blue). Independent of shadows. Uses the classic blob projection range; check competitive server rules before enabling.",
            "cg_enemyGroundMarkers", self.video.enemy_ground_markers);

        rows.section("Player effects");
        rows.switch(GameId::Style(style::DISABLE_BREATHING), "Disable breathing effects",
            "Hide cold breath and underwater bubbles. Applies to every player model.",
            "cg_stylePlayer", bit(style::DISABLE_BREATHING));
        rows.set_default(default(style::DISABLE_BREATHING));
        rows.switch(GameId::Style(style::HIDE_COSMETICS), "Hide cosmetics",
            "Hide player hats, capes and other cosmetics.",
            "cg_stylePlayer", bit(style::HIDE_COSMETICS));
        rows.set_default(default(style::HIDE_COSMETICS));
    }

    fn spectating_rows(&self, rows: &mut Rows) {
        rows.section("Spectating & demos");
        rows.dropdown(GameId::SpecHud, "Spectator HUD",
            "Broadcast overlays while spectating. Legacy outlines: players through walls. Broadcast UI: outlines plus broadcast team panels. Broadcast + scores: also updates the scoreboard automatically. Broadcast + telemetry: follow-cycle health, armor, ammo, Force and score. Free spectating uses a client-side camera.",
            "cg_specHud", &["Off", "Legacy outlines", "Broadcast UI", "Broadcast + scores", "Broadcast + telemetry"],
            index(i64::from(self.japro_cg.spec_hud), 5));
        rows.choice(GameId::SpecHudMap, "Broadcast radar",
            "Top-down map of every player. Shows positions and view directions at the top left of the broadcast UI: the whole map, or a close view that follows the player you watch.",
            "cg_specHudMap", &["Off", "Whole map", "Follow view"], index(i64::from(self.japro_cg.spec_hud_map), 3));
        rows.switch(GameId::FollowFastest, "Follow the fastest player",
            "Keep following whoever is fastest. While spectating on a server it only cuts to someone clearly faster who stays ahead for a moment, and never more than once every couple of seconds.",
            "cg_specFollowFastest", self.japro_cg.follow_fastest);
        rows.cvar_switch("Face direction of motion",
            "In spectator third person, turn the chase camera toward the followed player's horizontal movement.",
            "cg_specCameraMotion", self.spectator_camera.motion_direction);
        rows.cvar_switch("Record demos automatically",
            "Every map on a server gets its own demo in the demos folder. Duel and team games start a new demo each round. A recording you start with /record is left alone. Old demos are not deleted for you.",
            "cg_autoRecordDemo", self.auto_demo.enabled);
        rows.cvar_switch("Save match history",
            "Keep your result, kills, deaths and opponents after each match. Shown under History on the main menu and stored only on this PC. Warmup and matches without a kill or death are skipped.",
            "cl_matchHistory", self.match_history_enabled);
    }

    pub(super) fn apply_game_setting(&mut self, id: GameId, value: Value) {
        use GameId::*;
        let flag = |on: bool| if on { "1" } else { "0" };
        let result = match (id, value) {
            (LaunchScreen, Value::Index(k)) => match GameLaunchScreen::OPTIONS.get(k) {
                Some(&(screen, _, _)) if screen != self.game_launch_screen => {
                    self.set_console_cvar("ui_gameLaunchScreen", screen.page_name())
                }
                _ => Ok(()),
            },
            (AutoUpdate, Value::Bool(on)) => {
                if let Err(error) = self.updater.set_auto_check(on) {
                    self.updater.error = Some(error);
                }
                Ok(())
            }
            (CheckUpdates, Value::Press) => {
                self.check_for_updates(true);
                Ok(())
            }
            (DownloadUpdate, Value::Press) => {
                self.download_update();
                Ok(())
            }
            (ApplyUpdate, Value::Press) => {
                self.apply_update_now();
                Ok(())
            }
            (RaceGhosts, Value::Press) => {
                if self.game_session.as_ref().is_some_and(|session| session.live) {
                    self.open_race_ghosts();
                }
                Ok(())
            }
            (SimulatedProjectiles, Value::Bool(on)) => self.set_console_cvar("cg_simulatedProjectiles", flag(on)),
            (PredictKnockback, Value::Bool(on)) => self.set_console_cvar("cg_predictKnockback", flag(on)),
            (AutoSwitch, Value::Index(k)) => self.set_console_cvar("cg_autoSwitch", &k.to_string()),
            (HeadLook, Value::Index(k)) => self.set_console_cvar("cg_headLook", &k.to_string()),
            (SwimTilt, Value::Number(v)) if (v - self.swim_tilt).abs() > 1e-4 => {
                self.set_console_cvar("cg_swimTilt", &format!("{v:.2}"))
            }
            (SwimTurnBank, Value::Number(v)) if (v - self.swim_turn_bank).abs() > 1e-4 => {
                self.set_console_cvar("cg_swimTurnBank", &format!("{v:.2}"))
            }
            (MoveLean, Value::Number(v)) if (v - self.move_lean).abs() > 1e-4 => {
                self.set_console_cvar("cg_moveLean", &format!("{v:.2}"))
            }
            (ScorePlums, Value::Bool(on)) => self.set_console_cvar("cg_scorePlums", flag(on)),
            (ScreenShake, Value::Index(k)) => self.set_console_cvar("cg_screenShake", &k.to_string()),
            (EnemyGroundMarkers, Value::Bool(on)) => self.set_console_cvar("cg_enemyGroundMarkers", flag(on)),
            (Style(bit), Value::Bool(on)) => {
                self.set_style_bit(bit, on);
                Ok(())
            }
            (SpecHud, Value::Index(k)) => self.set_console_cvar("cg_specHud", &k.to_string()),
            (SpecHudMap, Value::Index(k)) => self.set_console_cvar("cg_specHudMap", &k.to_string()),
            (FollowFastest, Value::Bool(on)) => self.set_console_cvar("cg_specFollowFastest", flag(on)),
            #[cfg(windows)]
            (LinkRegister | LinkUnregister | LinkChange | LinkRefresh | LinkCancel | LinkConfirm, Value::Press) => {
                self.apply_link_action(id);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.console_status = error;
        }
    }

    #[cfg(windows)]
    fn apply_link_action(&mut self, id: GameId) {
        use crate::protocol_link;
        let Some(link) = self.settings_page.link.as_mut() else { return };
        match id {
            GameId::LinkUnregister => {
                link.message = Some(match protocol_link::unregister_explicit() {
                    Ok(true) => Ok("DinurdoJK's jka:// handler removed.".to_owned()),
                    Ok(false) => Err("Association is no longer owned by this executable; nothing was removed.".to_owned()),
                    Err(error) => Err(error),
                });
                link.status = protocol_link::registration_status();
                link.confirm_replace = false;
            }
            GameId::LinkRegister => {
                link.message = Some(protocol_link::register_if_unclaimed_explicit()
                    .map(|()| "DinurdoJK registered for jka:// links.".to_owned()));
                link.status = protocol_link::registration_status();
            }
            GameId::LinkChange => {
                link.confirm_replace = true;
                link.message = None;
            }
            GameId::LinkRefresh => {
                *link = LinkState::read();
            }
            GameId::LinkCancel => link.confirm_replace = false,
            GameId::LinkConfirm => {
                // Another process might have changed the association since
                // the page opened; this is the user's explicit opt-in.
                link.message = Some(protocol_link::register_explicit()
                    .map(|()| "DinurdoJK registered for jka:// links.".to_owned()));
                link.status = protocol_link::registration_status();
                link.confirm_replace = false;
            }
            _ => {}
        }
    }
}
