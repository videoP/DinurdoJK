pub mod cvars;
use crate::camera::{SpectatorCameraSettings, ThirdPersonSettings, ViewBobSettings, ViewWeaponSettings, DEFAULT_CG_FOV};
use crate::fx::{FX_FPS_LEGACY_JKA, FX_FPS_MAX, FX_FPS_MIN};
use crate::player::MouseInputSettings;
use crate::ui::{CrosshairSettings, HudLayout, MovementKeysSettings, PlayerNameSettings, StrafeHelperSettings, PvsMode, TextureFilter, VideoSettings};
#[cfg(test)]
use crate::camera::SpectatorCameraMode;
#[cfg(test)]
use crate::ui::{ColorLutPreset, Ghoul2SkinningMode, Ghoul2BatchMode, SunVisibilityMode, CrtScope, CrtStyle, CrtQuality, CrtReferenceResolution, CrtMask, FullscreenMode, RendererBackend, VsyncMode, HudElementId, HudElementLayout, CloudRenderResolution};
use std::{fs, path::Path};

pub const GAMMA_MIN: f32 = 0.5;
pub const GAMMA_MAX: f32 = 3.0;
const FPS_CAP_MIN: u32 = 1;
pub const FPS_CAP_MAX: u32 = 10_000;

/// Saved frontend destination, applied only when starting without a map.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GameLaunchScreen {
    #[default]
    Main,
    Play,
    Solo,
    Servers,
    Demo,
    Profile,
    Controls,
    Settings,
    ChatLogs,
    Screenshots,
    DeveloperTools,
    Assets,
    Maps,
}

impl GameLaunchScreen {
    pub const OPTIONS: &[(Self, &str, &str)] = &[
        (Self::Main, "main", "Main menu"),
        (Self::Play, "play", "Play"),
        (Self::Solo, "solo", "Solo game"),
        (Self::Servers, "servers", "Join server"),
        (Self::Demo, "demo", "Play demo"),
        (Self::Profile, "profile", "Profile"),
        (Self::Controls, "controls", "Controls"),
        (Self::Settings, "setup", "Settings"),
        (Self::ChatLogs, "chatlogs", "Chat logs"),
        (Self::Screenshots, "screenshots", "Screenshots"),
        (Self::DeveloperTools, "devtools", "Developer tools"),
        (Self::Assets, "assets", "Asset viewer"),
        (Self::Maps, "maps", "Map viewer"),
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::OPTIONS.iter().find(|(_, name, _)| name.eq_ignore_ascii_case(value.trim()))
            .map(|(screen, _, _)| *screen)
    }

    pub fn page_name(self) -> &'static str {
        Self::OPTIONS.iter().find(|(screen, _, _)| *screen == self).unwrap().1
    }

    pub fn label(self) -> &'static str {
        Self::OPTIONS.iter().find(|(screen, _, _)| *screen == self).unwrap().2
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClientPresentationSettings {
    pub palette: crate::palette::Profile,
    pub smooth_clients: u8,
    pub game_launch_screen: GameLaunchScreen,
    /// `ui_simpleMainMenu`: plain black behind the menus, with no background
    /// map and no foreground player.
    pub simple_main_menu: bool,
    pub third_person: ThirdPersonSettings,
    pub spectator_camera: SpectatorCameraSettings,
    /// cg_fpls 0..3 (see `PlayerPresenter::fpls_mode`).
    pub fpls_mode: i32,
    /// OpenJK cg_saberTrail: 0 disables saber swing trails, 1 is normal,
    /// 2 requests the legacy special/high-frequency mode.
    pub saber_trail: i32,
    /// cg_speedTrail under Force Speed: 0 off, 1 TaystJK afterimages, 2 smear.
    pub speed_trail: i32,
    /// cg_forceProtectStyle: 0 the stock shader, 1 web, 2 plasma, 3 Dune.
    pub force_protect_style: i32,
    /// cg_forceAbsorbStyle selects Legacy, Undertow, Vortex or Mirror.
    pub force_absorb_style: i32,
    /// cg_alwaysShowAbsorb keeps the blue shell up while Absorb is active.
    pub always_show_absorb: bool,
    /// cg_forceRageStyle selects Legacy or Bloodlust.
    pub force_rage_style: i32,
    /// cg_forceGripStyle selects JKA, JK2, Spectral or Crush.
    pub force_grip_style: i32,
    /// cg_forceBoonStyle selects Legacy or Living Force.
    pub force_boon_style: i32,
    /// TaystJK cg_saberTeamColors: force red/blue saber colors in ordinary team games.
    pub saber_team_colors: bool,
    /// TaystJK cg_saberStaffMultiColor: primary staff blades after blade 0 use c2.
    pub saber_staff_multi_color: bool,
    /// TaystJK cg_drawTeamOverlay family (styles/position/columns).
    pub team_overlay: crate::ui::TeamOverlaySettings,
    /// TaystJK cg_scoreDeaths: 0 off, 1 server deaths, 2 local fallback, 3 local count.
    pub score_deaths: i32,
    /// Heuristically identify spectators following the local player by matching
    /// three consecutive *distinct* ping samples. Cosmetic only.
    pub score_spectator_guess: bool,
    /// TaystJK cg_drawScores: 0 off, 1 classic, 2 coloured classic, 3 centred boxes.
    pub draw_scores: i32,
    /// TaystJK cg_drawScore (singular): score beside the player HUD.
    pub draw_score: i32,
    pub draw_score_x: f32,
    pub draw_score_y: f32,
    /// TaystJK cg_drawEnemyInfo: top-right opponent / leader panel.
    pub draw_enemy_info: bool,
    /// TaystJK cg_drawPowerUpIcons: top-right icons of held powerups, with their seconds.
    pub draw_powerup_icons: bool,
    pub mouse: MouseInputSettings,
    /// TaystJK in_mouserepeat: 0 off, 1 mouse4+mouse5, 2 mouse4 only.
    pub mouse_repeat_mode: u8,
    /// Optional DinurdoJK first-repeat delay in milliseconds (TaystJK has none).
    pub mouse_repeat_delay: u32,
    /// in_confineCursor: clip the visible UI pointer to the focused game window.
    /// Does not affect relative mouse capture during gameplay.
    pub confine_cursor: bool,
    /// TaystJK/OpenJK horizontal field of view on the 4:3 baseline.
    pub fov: f32,
    /// TaystJK cg_zoomFov: target FOV for the held +zoom bind.
    pub zoom_fov: f32,
    /// TaystJK cg_bobUp/Pitch/Roll + cg_runPitch/Roll (all default 0).
    pub view_bob: ViewBobSettings,
    /// TaystJK cg_drawGun/cg_gunX/Y/Z/cg_fovViewmodel/cg_gunAlpha.
    pub view_weapon: ViewWeaponSettings,
    /// TaystJK flipkick bind timing, counted in CGame frames.
    pub fk_duration: i32,
    pub fk_first_jump_duration: i32,
    pub fk_second_jump_delay: i32,
    /// DinurdoJK `cg_killfeed*`.
    pub killfeed: crate::ui::KillfeedSettings,
    /// DinurdoJK `cg_scoreboardAvatars` / `cg_scoreboardHeadToHead`.
    pub scoreboard: crate::ui::ScoreboardSettings,
    /// DinurdoJK `cg_chat*` chat box settings.
    pub chat: crate::ui::ChatSettings,
    /// DinurdoJK `cg_chatTranslate*`.
    pub chat_translate: crate::chat_translation::Settings,
    /// DinurdoJK local chat models: `cg_chatCensor*`, `cg_chatLlm*`, prompts.
    pub chat_llm: crate::chat_llm::Settings,
    pub model: String,
    /// DinurdoJK compact forced-player-model cvar: 0=off, model=all other players, ally,enemy=team split.
    pub force_model: String,
    pub crosshair: CrosshairSettings,
    pub player_names: PlayerNameSettings,
    pub hud_layout: HudLayout,
    pub movement_keys: MovementKeysSettings,
    pub strafe_helper: StrafeHelperSettings,
    /// jaPRO-compatible strafe-trail appearance, live tracing and recording settings.
    pub strafe_trail: crate::strafe_trail::Settings,
    /// Visual opacity of loaded race ghosts.
    pub race_ghost_alpha: f32,
    /// Draw the archive username/demo label above each synchronized race ghost.
    pub race_ghost_name: bool,
    /// Draw the recorded ghost route through the existing strafe-trail renderer.
    pub race_ghost_trail: bool,
    /// Append ghost speed minus local speed to the ghost's world-space label.
    pub race_ghost_velocity_delta: bool,
    /// Append the current 3D separation from the local racer to the ghost label.
    pub race_ghost_distance_delta: bool,
    /// Public race archive root; `/index/...` is derived from this value.
    pub race_ghost_demo_base_url: String,
    pub console_timestamps: bool,
    /// Optional floating Source/HL2-style console; the original is unchanged when false.
    pub console_hl2: bool,
    /// Floating window coordinates and dimensions, in egui points.
    pub console_hl2_rect: [f32; 4],
    /// TaystJK con_scale: archived console character scale (0.2..10).
    pub console_scale: f32,
    /// TaystJK con_notifylines: recent console rows considered by Con_DrawNotify.
    pub console_notify_lines: i32,
    /// TaystJK con_notifywords: up to eight space-separated chat alert terms; -1 alerts every chat.
    pub console_notify_words: String,
    /// TaystJK con_notifyconnect: desktop alert for connect/disconnect server prints.
    pub console_notify_connect: bool,
    /// TaystJK con_notifyvote: desktop alert when a player calls a vote.
    pub console_notify_vote: bool,
    /// DinurdoJK extension: play the standard talk beep for alert-triggering notifications.
    pub console_notify_beep: bool,
    /// con_suggest: live command/cvar filter popup while typing in the console.
    pub console_suggest: bool,
    /// cg_chatboxCompletion: Tab in the chat input completes player names.
    pub chatbox_completion: bool,
    /// cg_cleanChatbox: 0 off, 1 strip body colors and filter spam, 2 recolor initial body color and filter spam.
    pub clean_chatbox: u8,
    pub streamer: crate::streamer::StreamerSettings,
    /// cl_chatLog: persist live server chat sessions as self-contained HTML.
    pub chat_log: bool,
    /// TaystJK cg_autoRecordDemo: record every map (and round) on servers.
    pub auto_record_demo: bool,
    /// cl_matchHistory: keep a local record of finished matches.
    pub match_history: bool,
    /// TaystJK ui_vgs: use the jaPRO VGS menu in place of stock team voice chat.
    pub ui_vgs: i32,
    /// r_jumpHeightShade: tint landing surfaces by jump height in jaPRO SP physics.
    pub jump_height_shade: bool,
    /// cg_screenShake: 0 off, 1 effect-driven shake (explosions, stomps), 2 also weapon-fire and charging shake.
    pub screen_shake: u8,
    /// cg_simulatedProjectiles: local jaPRO unlagged missile visuals.
    pub simulated_projectiles: bool,
    /// cg_headLook: 0 no automatic head tracking, 1 OpenJK, 2 gradual tracking.
    pub head_look: u8,
    /// cg_swimTilt: 0 = original swim presentation, 1 = full directional body tilt.
    pub swim_tilt: f32,
    /// cg_swimTurnBank: head-to-feet bank from actual velocity curvature (0..1).
    pub swim_turn_bank: f32,
    /// cg_moveLean: airborne acceleration/braking lean (0..1).
    pub move_lean: f32,
    /// cg_jk2LeanFix: use player-relative JK2 1.02 velocity pitch; 1.04 stock.
    pub jk2_lean_fix: bool,
    /// Userinfo / network cvars (name, rate, snaps, cl_maxpackets, ...).
    pub network: crate::net::NetworkSettings,
    /// Built-ins without an archive flag that `seta` added to the config.
    pub seta_cvars: std::collections::BTreeMap<String, String>,
    /// jaPRO cgame options: `cg_stylePlayer`, the race timer, spectator aids.
    pub japro: crate::japro_cg::JaproCgame,
    /// TaystJK-compatible server-browser masters (`sv_master1`..`sv_master5`).
    pub master_servers: [String; crate::server_browser::MAX_MASTER_SLOTS],
    /// `cl_serverFilters`: server-browser hide flags, max ping, mod and gametype filters.
    pub server_filters: String,
}

/// jaPRO/TaystJK client options (sounds, gibs, auto switch: `cg_jumpSounds` and friends). They apply
/// to any server, as in TaystJK. Defaults keep stock JKA behaviour where jaPRO's
/// own defaults would change it (jaPRO ships `cg_jumpSounds 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameOptions {
    /// 0 off, 1 everyone, 2 other players only, 3 own jumps only.
    pub jump: u8,
    /// 0 off, 1 everyone, 2 other players only, 3 own rolls only.
    pub roll: u8,
    /// Suppress taunt voice lines.
    pub no_taunt: bool,
    /// 0 off, 1 sound + text, 2 sound only, 3 text only for the duel start.
    pub duel: u8,
    /// 0 off, 1 frag sound, 2 frag sound with a mid-air variant.
    pub kill: u8,
    /// TaystJK `cg_killMessage`: 0 off, 1 normal + FFA place/score, 2 kill
    /// only at normal height, 3 kill message at TaystJK's higher position.
    pub kill_message: u8,
    /// TaystJK `cg_drawRewards`: 0 off, 1 JKA/Mon Mothma awards, 2 Q3
    /// variants for impressive/excellent/humiliation/denied.
    pub draw_rewards: u8,
    /// 0 off, 1..=4 hit sound set; 5/6 choose saber-hit variants only.
    pub hit: u8,
    /// `cg_duelMusic`: play the duel track while you are in a duel.
    pub duel_music: bool,
    /// `cg_ambientSounds`: level ambience (`sound.txt` general/local sets).
    pub ambient: bool,
    /// `cg_blood`: 0 off, 1 Ninja blood/SkinGore and one skull/brain gib,
    /// 2 the same blood plus TaystJK's complete 10-fragment gib burst;
    /// 3 model-derived Ghoul2 fragments instead of stock MD3 gibs.
    pub blood: u8,
    /// `cg_autoSwitch`: 0 never, 1 switch to a better *safe* weapon on pickup (and
    /// when one runs dry), 2 any better weapon.
    pub auto_switch: u8,
    /// `cg_scorePlums`: floating score numbers when you score.
    pub score_plums: bool,
    /// `cg_ghoul2Marks`: burn marks kept per player model (0 off; jaPRO's default is 16).
    pub g2_marks: u8,
    /// jaPRO `cg_raceSounds` bit mask; bit 0 keeps the race start-trigger sound.
    pub race_sounds: u8,
    /// jaPRO `cg_chatSounds`: 0 silent, 1 the legacy talk beep for every chat
    /// line, 2 distinct beeps for private messages and team chat.
    pub chat_sounds: u8,
    /// jaPRO `cg_footsteps`: 0 off, 1 sounds, 2 + material effects, 3 + prints
    /// (how they look is `r_footprints`), 4 the debugging "always" level.
    pub footsteps: u8,
    /// Runtime-only A/B: 0 BSP world-only footsteps, 1 CG_Trace-style solid entities.
    /// Deliberately not serialized to the config or sent to servers.
    pub footstep_trace: bool,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self {
            jump: 1,
            roll: 1,
            no_taunt: false,
            duel: 1,
            kill: 2,
            kill_message: 1,
            draw_rewards: 1,
            hit: 0,
            duel_music: true,
            ambient: true,
            blood: 0,
            auto_switch: 1,
            score_plums: true,
            g2_marks: 16,
            race_sounds: 1,
            chat_sounds: 0,
            footsteps: 3,
            footstep_trace: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioSettings {
    /// s_khz: 0 selects 44.1 kHz in both games; otherwise an explicit mixer rate.
    pub mix_khz: u8,
    pub effects_volume: f32,
    pub voice_volume: f32,
    pub music_volume: f32,
    pub emote_music_volume: f32,
    /// Tidewater depth-dependent gameplay muffling: 0 off, 2 on (1/3 legacy aliases).
    pub underwater: u8,
    pub river_volume: f32,
    pub water_sounds: crate::cgame::sound_presenter::WaterSoundSettings,
    /// `s_ambientVolume`: level of the map's ambient sound sets (not in stock JKA).
    pub ambient_volume: f32,
    pub variometer: bool,
    pub variometer_style: u8,
    pub variometer_input: u8,
    /// Strafe-angle input: degrees from the optimal angle that stay silent.
    pub variometer_dead_zone: f32,
    /// Strafe-angle input: sensitivity multiplier (1 = full range 15 degrees past the dead zone).
    pub variometer_scale: f32,
    pub variometer_volume: f32,
    pub separation: f32,
    pub mute_when_unfocused: bool,
    /// `s_positionalAudio`: the one acoustics engine (Off keeps the OpenJK
    /// mixer and skips all acoustic scene/bake preparation).
    pub positional_audio: jka_audio::audio::PositionalAudio,
    /// `s_vercidiumStrongerObstruction`: more attenuation for indirect sound.
    pub vercidium_stronger_obstruction: bool,
    /// `s_acousticData`: permit authored EAL data in addition to BSP.
    pub acoustic_data_eal: bool,
    /// `s_ealFallback`: the engine when EAX has no permitted authored `.eal`.
    pub eal_fallback: jka_audio::audio::EalFallback,
    pub echofield_settings: jka_audio::EchoSettings,
    /// Independent OpenAL Soft HRTF preference for EAL-owned sources.
    pub eal_hrtf: bool,
    /// Ephemeral EAL troubleshooting mode (not saved in the user config).
    pub eal_debug_mode: u8,
    /// Live Steam Audio HRTF rendering for positional sounds.
    pub steam_audio_binaural: bool,
    /// Steam Audio HRTF direction interpolation: 0 = nearest, 1 = bilinear.
    pub steam_audio_hrtf_interpolation: u8,
    /// Live direct-path Steam Audio occlusion and transmission.
    pub steam_audio_environmental: bool,
    pub game: GameOptions,
}

impl AudioSettings {
    /// Steam Audio may own a level: its acoustic scene is prepared.
    pub fn may_use_steam(&self) -> bool { self.positional_audio.may_use_steam(self.eal_fallback) }
    /// Skip an EAX fallback Steam bake only if authored data is permitted.
    pub fn steam_audio_unless_eal(&self) -> bool {
        self.acoustic_data_eal && self.positional_audio == jka_audio::audio::PositionalAudio::Eal
    }
    pub fn steam_audio_eal_probes(&self) -> bool {
        self.positional_audio == jka_audio::audio::PositionalAudio::Steam
            && self.acoustic_data_eal
            && jka_audio::audio::steam_room::eal_probes()
    }
    /// The EAL/Echofield worker may run: the map's wall geometry is prepared
    /// (for the reverb, or for the soundscape add-on alone).
    pub fn may_use_echofield(&self) -> bool {
        self.positional_audio.may_use_echofield() || self.echofield_settings.enhancements
    }

    pub fn wants_bsp_acoustics(&self) -> bool {
        self.may_use_echofield() || matches!(self.positional_audio, jka_audio::audio::PositionalAudio::Vercidium | jka_audio::audio::PositionalAudio::Sauerract)
    }
}

impl Default for AudioSettings {
    fn default() -> Self {
        // OpenJK codemp/client/snd_dma.cpp defaults.
        Self {
            mix_khz: 0,
            effects_volume: 0.5,
            voice_volume: 1.0,
            music_volume: 0.25,
            emote_music_volume: 0.5,
            underwater: 2,
            river_volume: 1.0,
            water_sounds: Default::default(),
            ambient_volume: 1.0,
            variometer: false,
            variometer_style: 0,
            variometer_input: 0,
            variometer_dead_zone: 0.5,
            variometer_scale: 1.0,
            variometer_volume: 0.35,
            separation: 0.5,
            mute_when_unfocused: true,
            positional_audio: jka_audio::audio::PositionalAudio::Off,
            vercidium_stronger_obstruction: false,
            acoustic_data_eal: true,
            eal_fallback: jka_audio::audio::EalFallback::Echofield,
            echofield_settings: jka_audio::EchoSettings::default(),
            eal_hrtf: false,
            eal_debug_mode: 0,
            steam_audio_binaural: true,
            steam_audio_hrtf_interpolation: 0,
            steam_audio_environmental: true,
            game: GameOptions::default(),
        }
    }
}

/// An integer cvar value clamped to `0..=max` (cvar `.integer` truncates).
pub fn int_in(value: &str, max: u8) -> Option<u8> {
    let number = value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())?;
    Some((number as i32).clamp(0, i32::from(max)) as u8)
}

/// A single Quake cfg assignment parser for all typed config owners.
/// Game commands and binds are intentionally not interpreted here.
struct ConfigAssignment {
    name: String,
    value: String,
    /// Only explicit set/seta/setu/sets may create unknown user cvars.
    user_flags: Option<crate::net::UserCvarFlags>,
    user_value: String,
}

fn config_assignments(text: &str) -> impl Iterator<Item = ConfigAssignment> + '_ {
    text.lines().filter_map(|raw| {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('#') { return None; }
        let words = split_cfg_words(line);
        if words.len() < 2 { return None; }
        let flags = match words[0].to_ascii_lowercase().as_str() {
            "set" => Some(crate::net::UserCvarFlags::NONE),
            "seta" => Some(crate::net::UserCvarFlags::ARCHIVE),
            "setu" => Some(crate::net::UserCvarFlags::USERINFO),
            "sets" => Some(crate::net::UserCvarFlags::SERVERINFO),
            _ => None,
        };
        let (name, value, user_value) = if flags.is_some() {
            if words.len() < 3 { return None; }
            (words[1].clone(), words[2].clone(), words[2..].join(" "))
        } else {
            (words[0].clone(), words[1].clone(), String::new())
        };
        Some(ConfigAssignment { name, value, user_flags: flags, user_value })
    })
}

/// Load the archived OpenJK sound controls that DinurdoJK already implements
/// (plus music volume so it is ready for the background-track presenter).
pub fn load_audio_settings(primary: &Path) -> AudioSettings {
    let mut settings = AudioSettings::default();
    let source = fs::read_to_string(primary).ok();
    let Some(text) = source else {
        return settings;
    };

    let text = strip_cfg_comments(&text);
    for assignment in config_assignments(&text) {
        if let Some(def) = crate::registry_catalog::catalog().definition(&assignment.name) {
            def.load_audio(&mut settings, &assignment.value);
        }
    }
    settings
}

impl Default for ClientPresentationSettings {
    fn default() -> Self {
        Self {
            palette: crate::palette::Profile::default(),
            smooth_clients: 1,
            game_launch_screen: GameLaunchScreen::default(),
            simple_main_menu: false,
            third_person: ThirdPersonSettings::default(),
            spectator_camera: SpectatorCameraSettings::default(),
            fpls_mode: 1,
            saber_trail: 1,
            speed_trail: 1,
            force_protect_style: 0,
            force_absorb_style: 0,
            always_show_absorb: false,
            force_rage_style: 0,
            force_grip_style: 0,
            force_boon_style: 0,
            saber_team_colors: true,
            saber_staff_multi_color: false,
            team_overlay: crate::ui::TeamOverlaySettings::default(),
            score_deaths: 1,
            score_spectator_guess: true,
            draw_scores: 1,
            draw_score: 2,
            draw_score_x: 0.0,
            draw_score_y: 0.0,
            draw_enemy_info: true,
            draw_powerup_icons: true,
            mouse: MouseInputSettings::default(),
            mouse_repeat_mode: 0,
            mouse_repeat_delay: 0,
            confine_cursor: true,
            fov: DEFAULT_CG_FOV,
            zoom_fov: 30.0,
            view_bob: ViewBobSettings::default(),
            view_weapon: ViewWeaponSettings::default(),
            fk_duration: 50,
            fk_first_jump_duration: 0,
            fk_second_jump_delay: 0,
            killfeed: crate::ui::KillfeedSettings::default(),
            scoreboard: crate::ui::ScoreboardSettings::default(),
            chat: crate::ui::ChatSettings::default(),
            chat_translate: crate::chat_translation::Settings::default(),
            chat_llm: crate::chat_llm::Settings::default(),
            model: "kyle".to_owned(),
            force_model: "0".to_owned(),
            crosshair: CrosshairSettings::default(),
            player_names: PlayerNameSettings::default(),
            hud_layout: HudLayout::default(),
            movement_keys: MovementKeysSettings::default(),
            strafe_helper: StrafeHelperSettings::default(),
            strafe_trail: crate::strafe_trail::Settings::default(),
            race_ghost_alpha: 0.35,
            race_ghost_name: false,
            race_ghost_trail: false,
            race_ghost_velocity_delta: false,
            race_ghost_distance_delta: false,
            race_ghost_demo_base_url: "http://s.playja.pro/races".to_owned(),
            console_timestamps: true,
            console_hl2: false,
            console_hl2_rect: [160.0, 100.0, 840.0, 530.0],
            console_scale: 1.0,
            console_notify_lines: 3,
            console_notify_words: "0".to_owned(),
            console_notify_connect: false,
            console_notify_vote: true,
            console_notify_beep: true,
            console_suggest: true,
            chatbox_completion: true,
            clean_chatbox: 0,
            streamer: crate::streamer::StreamerSettings::default(),
            chat_log: true,
            auto_record_demo: false,
            match_history: true,
            ui_vgs: 1,
            jump_height_shade: true,
            screen_shake: 1,
            simulated_projectiles: false,
            head_look: 1,
            swim_tilt: 0.9,
            swim_turn_bank: 1.0,
            move_lean: 0.75,
            jk2_lean_fix: false,
            network: crate::net::NetworkSettings::default(),
            seta_cvars: Default::default(),
            japro: crate::japro_cg::JaproCgame::default(),
            master_servers: crate::server_browser::DEFAULT_MASTER_CVARS.map(str::to_owned),
            server_filters: crate::server_browser::DEFAULT_SERVER_FILTERS.to_owned(),
        }
    }
}

/// Load local/POV presentation cvars. Stock OpenJK/TaystJK camera and mouse
/// controls live alongside DinurdoJK's presentation settings.
/// Unknown or malformed values retain the client defaults above.
pub fn load_client_presentation_settings(
    primary: &Path,
) -> ClientPresentationSettings {
    let mut settings = ClientPresentationSettings::default();
    let source = fs::read_to_string(primary).ok();
    let Some(text) = source else {
        return settings;
    };

    let text = strip_cfg_comments(&text);
    for assignment in config_assignments(&text) {
        // Ignore removed selectors so old assignments do not become user cvars.
        if assignment.name.eq_ignore_ascii_case("cg_ghoul2MarkMode")
            || assignment.name.eq_ignore_ascii_case("r_detailtexture")
            || assignment.name.eq_ignore_ascii_case("r_shitterTexture")
            || ["r_lakeSourceStyle", "r_lakeSourceCubemapFade", "r_lakeShimmer", "r_lakeShimmerDistance",
                "r_lakeSourceHints", "r_lakeAmplitude", "r_lakeRefraction", "r_lakeOpaqueDepth", "r_lakeWaterColor",
                "r_lakeDeepColor", "r_lakeTint", "r_lakeNinjaWake", "r_tidewaterNinjaWake",
                "r_lakeUnderwaterMode", "r_lakeUnderwaterCaustics", "r_riverUnderwaterOptics", "r_riverUnderwaterColor",
                "r_blueWaterCausticsMode", "r_blueWaterUnderwaterMode", "r_blueWaterSSR", "r_blueWaterRefractionMode",
                "r_blueWaterTransparency", "r_blueWaterWaterColor", "r_blueWaterFogColor", "r_blueWaterPrepareGodotMesh", "r_oceanBackend",
                "cg_emoteCubic", "r_jiggleSolver", "r_jiggleJPStiffness", "r_jiggleJPDrag", "r_jiggleJPAirDrag",
                "r_jiggleJPStretch", "r_jiggleJPSoften", "r_jiggleJPGravity", "r_lavaWake", "r_lavaWakeNoise",
                "r_lavaClipmap", "r_lavaDynamicUpdates", "r_glassStyle", "r_glassWaviness", "r_glassAnimationSpeed",
                "r_bodyAnny", "r_bodyAging", "r_bodyProportions", "r_jiggleStrength", "r_jiggleStiffness", "r_jiggleDamping",
                "r_jiggleBreastStrength", "r_jiggleGluteStrength", "r_jiggleStomachStrength",
                "r_jiggleBreastStiffness", "r_jiggleGluteStiffness", "r_jiggleStomachStiffness",
                "r_jiggleBreastDamping", "r_jiggleGluteDamping", "r_jiggleStomachDamping",
                "r_jiggleGluteCoverageHeight", "r_jiggleGluteLift", "r_jiggleLocomotion", "r_jiggleImpulseCap", "r_jiggleSwirl",
                "r_jiggleBreastRemeshBottomZ", "r_jiggleBreastRemeshTopZ", "r_jiggleGluteRemeshBottomZ",
                "r_jiggleGluteRemeshTopZ", "r_jiggleGluteJiggleBottomZ", "r_jiggleGluteJiggleTopZ"]
                .iter().any(|name| assignment.name.eq_ignore_ascii_case(name))
        {
            continue;
        }
        if let Some(def) = crate::registry_catalog::catalog().definition(&assignment.name) {
            def.load_presentation(&mut settings, &assignment.value);
        } else if crate::console::find(&assignment.name).is_none() {
            if let Some(flags) = assignment.user_flags {
                let _ = settings.network.set_user_cvar(&assignment.name, &assignment.user_value, flags);
            }
        }
        // Flags a `set*` verb adds to a built-in cvar.
        if let Some(flags) = assignment.user_flags {
            if let Some(def) = crate::registry_catalog::catalog().cvar(&assignment.name) {
                let name = def.entry.name.to_owned();
                if flags.contains(crate::net::UserCvarFlags::ARCHIVE) && def.seta_adds_archive {
                    settings.seta_cvars.insert(name, assignment.user_value.clone());
                } else if flags.contains(crate::net::UserCvarFlags::USERINFO)
                    && !def.flags.contains(crate::console::cvars::CvarFlags::USERINFO)
                {
                    settings.network.setu_cvars.insert(name, assignment.user_value.clone());
                }
            }
        }
    }
    crate::ui::movement_components::normalize(&mut settings.strafe_helper.flags,
        &mut settings.japro.speedometer.flags);
    settings
}

pub fn load_video_settings(primary: &Path) -> VideoSettings {
    let mut settings = VideoSettings::default();
    let source = fs::read_to_string(primary).ok();
    let Some(text) = source else {
        return settings;
    };

    let mut context = cvars::VideoLoadState::default();
    let text = strip_cfg_comments(&text);
    let mut legacy_aging = None;
    let mut has_age = false;
    for assignment in config_assignments(&text) {
        if assignment.name.eq_ignore_ascii_case("r_bodyAging") {
            legacy_aging = assignment.value.trim().parse::<f32>().ok().filter(|v| v.is_finite());
            continue;
        }
        has_age |= assignment.name.eq_ignore_ascii_case("r_bodyAge");
        if let Some(def) = crate::registry_catalog::catalog().definition(&assignment.name) {
            def.load_video(&mut settings, &assignment.value, &mut context);
        }
    }
    // The one-sided slider used 0 for the authored body. A centered age wins
    // over it regardless of the order of assignments in the config.
    if let Some(aging) = legacy_aging.filter(|_| !has_age) {
        settings.body_age = 0.5 + 0.5 * aging.clamp(0.0, 1.0);
    }
    // Legacy configs saved a separate on/off flag followed by a nonzero
    // strength even when disabled. Preserve that OFF state during migration,
    // irrespective of config-line order. New configs archive strength only.
    match context.legacy_split_toning_enabled {
        Some(false) => settings.split_toning.strength = 0.0,
        Some(true) if !context.split_toning_strength_seen => {
            settings.split_toning.strength = 0.5;
        }
        _ => {}
    }
    // Preserve pre-mode configs that explicitly enabled DOF via strength alone.
    // An explicit mode always wins, regardless of the order of config lines.
    if !context.dof_mode_seen && context.dof_strength_seen
        && settings.depth_of_field_strength > 0.001
    {
        settings.dof_mode = crate::ui::DofMode::On;
    }
    // Linked brightness sliders always mirror the master, whatever order the
    // config lines were read in.
    settings.sync_linked_brightness();
    // r_dynamicLights is the source of truth for all runtime-light techniques.
    settings.dynamic_shadows = settings.dynamic_shadows.menu_mode();
    settings.cascaded_shadows = settings.dynamic_shadows.is_csm();

    settings.ocean_settings.wind = settings.weather_wind;
    if let (Some(width), Some(height)) = (context.custom_width, context.custom_height) {
        settings.resolution = [width, height];
        // Pre-desktop-choice configurations only saved explicit pixel dimensions.
        if !context.resolution_mode_seen {
            settings.resolution_desktop = false;
            settings.resolution_mode = -1;
        }
    }
    // The custom-width/height cvars are archived alongside r_mode. A stock
    // numeric preset takes precedence over them regardless of cfg line order.
    if let Ok(index) = usize::try_from(settings.resolution_mode) {
        if let Some(resolution) = crate::ui::OPENJK_R_MODES.get(index) {
            settings.resolution = *resolution;
        }
    }
    if let (Some(x), Some(y)) = (context.window_x, context.window_y) {
        settings.window_position = Some([x, y]);
    }
    if context.novis == Some(true) {
        settings.pvs_mode = PvsMode::Off;
    } else if let Some(mode) = context.pvs_mode {
        settings.pvs_mode = mode;
    }
    if let Some(level) = context.anisotropy {
        settings.texture_filter = if level >= 12.0 {
            TextureFilter::Anisotropic16x
        } else if level >= 6.0 {
            TextureFilter::Anisotropic8x
        } else if level >= 3.0 {
            TextureFilter::Anisotropic4x
        } else if level > 1.0 {
            TextureFilter::Anisotropic2x
        } else {
            settings.texture_filter
        };
    }
    settings.ocean_settings = settings.ocean_settings.sanitize();
    settings
}

/// Group the archived settings by purpose without losing any registered archive
/// entry. Unknown/new cvars always remain in the Other section.
const CONFIG_SECTIONS: &[&str] = &[
    "Controls", "Mouse & Input", "Video & Display", "Textures & Materials",
    "World & Models", "Lighting & Shadows", "Postprocessing & Color",
    "Weather & Sky", "Ocean & Water", "Effects & Physics", "HUD & Crosshair",
    "Gameplay & Spectator", "Sound", "Network & Server Browser",
    "Console & Interface", "Diagnostics & Advanced", "Other",
];

fn config_section(name: &str) -> usize {
    let n = name.to_ascii_lowercase();
    let n = n.as_str();
    let matches = |needles: &[&str]| needles.iter().any(|needle| n.contains(*needle));
    if matches(&["sensitivity", "m_yaw", "m_pitch", "mouseaccel", "m_filter", "cl_input", "cl_timerresolution", "in_mouse", "in_confinecursor"]) {
        1
    } else if matches(&["r_rgb565", "r_igpumemoryab", "r_igpuab", "r_collisionworld", "r_shitterprecompute", "r_shittersort", "r_competitiveab", "r_legacyblendtransfer", "r_mode", "r_custom", "r_window", "r_fullscreen", "r_backend", "r_swapinterval", "r_maxframelatency", "r_earlysubmit", "r_presentcopy", "r_ext_multisample", "com_maxfps", "r_hdrpaperwhite", "r_hdrpeak", "r_hdrstyle"]) {
        2
    } else if matches(&["texture", "material", "anisotrop", "r_picmip", "r_pom", "r_parallax", "r_glass", "r_detail", "r_bump", "r_normalmap"]) {
        3
    } else if matches(&["r_ghoul2", "r_lod", "r_pvs", "r_novis", "r_faceplane", "r_world", "r_model", "r_grass", "r_terrain", "r_distancecull", "r_occlusion", "r_patch", "r_bsp", "r_foliage", "fs_allowasset"] ) {
        4
    } else if matches(&["r_sun", "r_shadow", "r_light", "r_rt", "r_ambient", "r_ssr", "r_reflect", "r_mirror", "r_cascade", "r_contactshadow", "r_staticbspao", "r_ssao", "r_aofields", "r_aohalfres", "r_capsuleshadows", "r_entitysun"]) {
        5
    } else if matches(&["r_gamma", "r_hdr", "r_tonemap", "r_autoexposure", "r_glow", "r_bloom", "r_fxaa", "r_smaa", "r_taa", "r_halation", "r_color", "r_lut", "r_crt", "r_film", "r_saturation", "r_contrast", "r_vibrance", "r_exposure", "r_splittoning", "r_post", "r_brightness", "r_dof", "r_depthoffield", "r_motionblur"]) {
        6
    } else if matches(&["r_weather", "r_rain", "r_snow", "r_cloud", "r_fog", "r_sky", "r_wind", "r_puddle", "r_spacedust", "r_acidrain", "r_sand"]) {
        7
    } else if matches(&["r_ocean", "r_water", "cg_waterwake", "r_caustic", "r_shore"]) {
        8
    } else if matches(&["r_fx", "cg_fx", "fx_", "r_footprint", "r_cloth", "r_jiggle", "r_ragdoll", "r_particle", "r_decal", "r_saber", "r_dismember", "r_physics"]) {
        9
    } else if matches(&["cg_hud", "cg_draw", "cg_crosshair", "cg_movementkeys", "cg_strafehelper", "cg_strafetrail", "cg_lagometer", "cg_racetimer", "cg_speedometer", "cg_chatbox", "cg_playername"]) {
        10
    } else if matches(&["cg_", "ui_vgs", "model", "name", "sex", "force", "handicap", "color1", "color2", "japro", "r_jumpheightshade"]) {
        11
    } else if n.starts_with("s_") || n.starts_with("snd_") {
        12
    } else if n.starts_with("cl_") || n.starts_with("snaps") || n.starts_with("rate") || n.starts_with("sv_master") || matches(&["net_", "rcon", "password", "protocol"]) {
        13
    } else if n.starts_with("con_") || n.starts_with("ui_") || matches(&["chatlog", "console"]) {
        14
    } else if matches(&["developer", "r_debug", "r_verbose", "r_show", "r_gpu", "r_perf", "r_pipeline", "r_wireframe", "com_", "fs_"]) {
        15
    } else {
        16
    }
}

fn concise_config_help(entry: &crate::console::Entry) -> String {
    let range = entry.range.trim();
    let description = entry.description.trim().trim_end_matches('.');
    // Preserve authored choice meanings whenever possible; descriptions in the
    // canonical registry often specify what 0/1/2/3 actually do.
    // A 0..1 domain may be a continuous slider (e.g. s_volume), not a
    // boolean. Do not invent off/on semantics for it.
    let domain = range;
    let source = if description.is_empty() { domain.to_owned() }
        else if domain.is_empty() { description.to_owned() }
        else { format!("{domain}; {description}") };
    // One line per setting, at most about two sentences. Truncate at a word
    // boundary, not in the middle of an enum/value token.
    const MAX_HELP_CHARS: usize = 176;
    if source.chars().count() <= MAX_HELP_CHARS { return source; }
    let boundary = source.char_indices().take_while(|(i, _)| *i <= MAX_HELP_CHARS)
        .filter(|(_, ch)| ch.is_whitespace()).map(|(i, _)| i).last();
    let end = boundary.unwrap_or_else(|| source.char_indices()
        .map(|(i, _)| i).take_while(|i| *i <= MAX_HELP_CHARS).last().unwrap_or(0));
    format!("{}…", source[..end].trim_end_matches(|ch: char| matches!(ch, ' ' | ',' | ';' | '.')))
}

fn format_archived_config(
    settings: VideoSettings,
    bindings: &crate::keybinds::Bindings,
    presentation: &ClientPresentationSettings,
    audio: &AudioSettings,
) -> String {
    use std::fmt::Write;
    let state = cvars::ArchiveState { video: &settings, presentation, audio };
    let mut sections: Vec<Vec<_>> = (0..CONFIG_SECTIONS.len()).map(|_| Vec::new()).collect();
    let mut definitions: Vec<_> = crate::registry_catalog::catalog().definitions().iter()
        .filter(|def| def.runtime.flags.contains(crate::console::cvars::CvarFlags::ARCHIVE))
        .collect();
    // A newly registered cvar may accidentally claim ARCHIVE without providing
    // a snapshot getter. Do not panic on the background config writer: omit it
    // and report the registry error once, rather than spamming full backtraces.
    let unbound: Vec<_> = definitions.iter()
        .filter(|def| def.config.archive.is_none())
        .map(|def| def.runtime.entry.name)
        .collect();
    if !unbound.is_empty() {
        static WARN_ONCE: std::sync::Once = std::sync::Once::new();
        WARN_ONCE.call_once(|| eprintln!(
            "[CONFIG] Skipping archived cvar(s) without a config binding: {}. Fix the cvar registry.",
            unbound.join(", ")
        ));
        definitions.retain(|def| def.config.archive.is_some());
    }
    // Preserve declaration order for dependent values like r_novis/r_pvsMode.
    definitions.sort_by_key(|def| def.config.archive.map(|(order, _)| order).unwrap_or(usize::MAX));
    for def in definitions {
        if let Some((_, get)) = def.config.archive {
            sections[config_section(def.runtime.entry.name)].push((def.runtime.entry.name, get(&state)));
        }
    }
    let mut text = String::from("// DinurdoJK configuration - archived settings and bindings.\n");
    let _ = writeln!(text, "\n// ===== {} =====", CONFIG_SECTIONS[0]);
    bindings.write_cfg(&mut text);
    for (index, entries) in sections.iter().enumerate().skip(1) {
        if entries.is_empty() { continue; }
        let _ = writeln!(text, "\n// ===== {} =====", CONFIG_SECTIONS[index]);
        for (name, value) in entries {
            let _ = writeln!(text, "seta {name} \"{value}\"");
        }
    }
    let archived: Vec<_> = presentation.network.user_cvars.values()
        .filter(|cvar| cvar.flags.contains(crate::net::UserCvarFlags::ARCHIVE)).collect();
    if !archived.is_empty() {
        let _ = writeln!(text, "\n// ===== User-defined cvars =====");
        // Cvar_WriteVariables writes only `seta`: USERINFO and SERVERINFO
        // come back from autoexec.cfg (or another `setu`/`sets`).
        for cvar in archived {
            let _ = writeln!(text, "seta {} \"{}\"", cvar.name, cvar.value);
        }
    }
    if !presentation.seta_cvars.is_empty() {
        let _ = writeln!(text, "\n// ===== User-archived cvars =====");
        for (name, value) in &presentation.seta_cvars {
            if !value.contains(['"', '\n', '\r']) {
                let _ = writeln!(text, "seta {name} \"{value}\"");
            }
        }
    }
    text
}

/// Add opt-in explanations to an already flushed snapshot. This preserves the
/// exact serialized values (including latched/confirmed video settings) rather
/// than attempting to reconstruct them from currently mutable UI state.
fn bind_config_help(command: &str, spectator: bool) -> String {
    let mode = if spectator { "spectator override" } else { "gameplay" };
    if command.contains(';') {
        return format!("{mode}: command sequence");
    }
    let verb = command.split_whitespace().next().unwrap_or("");
    if verb.is_empty() {
        return format!("{mode}: empty bind");
    }
    if let Some(entry) = crate::console::find_command(verb, true) {
        let help = entry.description.trim().trim_end_matches('.');
        if !help.is_empty() {
            return format!("{mode}: {help}");
        }
    }
    format!("{mode}: run {verb}")
}

pub fn verbose_config_from_snapshot(snapshot: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(snapshot.len() * 2);
    for line in snapshot.lines() {
        if line.is_empty() || line.trim_start().starts_with("//") {
            let _ = writeln!(out, "{line}");
            continue;
        }
        let words = split_cfg_words(line);
        let note = match words.as_slice() {
            [verb, name, ..] if verb.eq_ignore_ascii_case("seta") =>
                crate::registry_catalog::catalog().definition(name)
                    .map(|def| concise_config_help(&def.runtime.entry)),
            [verb, _, command, ..] if verb.eq_ignore_ascii_case("bind") => {
                Some(bind_config_help(command, false))
            }
            [verb, _, command, ..] if verb.eq_ignore_ascii_case("bindspec") => {
                Some(bind_config_help(command, true))
            }
            [verb, _, command, ..] if verb.eq_ignore_ascii_case("binddemo") => {
                Some(format!("demo override: {command}"))
            }
            [verb] if verb.eq_ignore_ascii_case("unbindall") => Some("Clear normal bindings first".to_owned()),
            [verb] if verb.eq_ignore_ascii_case("unbindspecall") => Some("Clear spectator overrides first".to_owned()),
            [verb] if verb.eq_ignore_ascii_case("unbinddemoall") => Some("Clear demo overrides first".to_owned()),
            _ => None,
        };
        if let Some(note) = note.filter(|note| !note.is_empty()) {
            let note = if note.chars().count() > 176 {
                let end = note.char_indices().filter(|(i, ch)| *i <= 173 && ch.is_whitespace())
                    .map(|(i, _)| i).last().unwrap_or_else(||
                        note.char_indices().map(|(i, _)| i).take_while(|i| *i <= 173).last().unwrap_or(0));
                format!("{}…", note[..end].trim_end())
            } else { note };
            let _ = writeln!(out, "{line} // {note}");
        } else {
            let _ = writeln!(out, "{line}");
        }
    }
    out
}

pub fn save_video_settings(
    path: &Path,
    settings: VideoSettings,
    bindings: &crate::keybinds::Bindings,
    presentation: &ClientPresentationSettings,
    audio: &AudioSettings,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let text = format_archived_config(settings, bindings, presentation, audio);
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn normalize_fps_cap(value: &str, fallback: u32) -> u32 {
    match value.trim().parse::<u32>() {
        Ok(0) => 0,
        Ok(cap) => cap.clamp(FPS_CAP_MIN, FPS_CAP_MAX),
        Err(_) => fallback,
    }
}


pub fn normalize_fx_fps_scope(value: &str, fallback: u32) -> u32 {
    value
        .trim()
        .parse::<u32>()
        .ok()
        .map(|scope| scope.min(crate::fx::FX_FPS_SCOPE_FRAME_DRIVEN))
        .unwrap_or(fallback)
}

pub fn normalize_fx_fps(value: &str, fallback: u32) -> u32 {
    match value.trim().parse::<u32>() {
        Ok(FX_FPS_LEGACY_JKA) => FX_FPS_LEGACY_JKA,
        Ok(value) => value.clamp(FX_FPS_MIN, FX_FPS_MAX),
        Err(_) => fallback,
    }
}

/// `fx_physics` 0..3. Stock level 1 ("non-expensive only") has no code path of
/// its own and behaves exactly like 0, so it is stored as 0.
pub fn normalize_fx_physics(value: &str, fallback: u32) -> u32 {
    match value.trim().parse::<u32>() {
        Ok(0 | 1) => 0,
        Ok(value) => value.min(3),
        Err(_) => fallback,
    }
}

/// `fx_lod` 0..2.
pub fn normalize_fx_lod(value: &str, fallback: u32) -> u32 {
    value
        .trim()
        .parse::<u32>()
        .map_or(fallback, |value| value.min(crate::fx::FX_LOD_ADAPTIVE))
}

/// `r_lodScale` / `r_fxLodScale`, kept in a sane positive range.
pub fn normalize_lod_scale(value: &str, fallback: f32) -> f32 {
    match value.trim().parse::<f32>() {
        Ok(value) if value.is_finite() => {
            value.clamp(crate::fx::LOD_SCALE_MIN, crate::fx::LOD_SCALE_MAX)
        }
        _ => fallback,
    }
}

/// `fx_countScale` 0..1 (stock never scales upward).
pub fn normalize_fx_count_scale(value: &str, fallback: f32) -> f32 {
    match value.trim().parse::<f32>() {
        Ok(value) if value.is_finite() => value.clamp(0.0, 1.0),
        _ => fallback,
    }
}

pub fn parse_rgba8(value: &str) -> Option<[u8; 4]> {
    let mut values = value.split_whitespace();
    let mut out = [0_u8; 4];
    for component in &mut out {
        let parsed = values.next()?.parse::<i32>().ok()?;
        *component = parsed.clamp(0, 255) as u8;
    }
    values.next().is_none().then_some(out)
}

pub fn parse_vec3(value: &str) -> Option<[f32; 3]> {
    let values = value
        .split_whitespace()
        .map(str::parse::<f32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if values.len() != 3 || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some([values[0], values[1], values[2]])
}

pub fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

/// Strip // and /* ... */ outside quotes, as in TaystJK Cbuf_Execute.
/// Also used by the native startup loaders, which do not execute `exec`.
/// Backslash-escaped quotes are supported for serialized bind arguments.
pub fn strip_cfg_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut quoted = false;
    let mut escaped = false;
    let mut line_comment = false;
    let mut block_comment = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        if line_comment {
            if ch == '\n' || ch == '\r' {
                out.push(ch);
                line_comment = false;
            }
            i += 1;
            continue;
        }
        if block_comment {
            if ch == '*' && next == Some('/') {
                block_comment = false;
                i += 2;
            } else {
                // Preserve line separation around multi-line comments.
                if ch == '\n' || ch == '\r' { out.push(ch); }
                i += 1;
            }
            continue;
        }
        if quoted && escaped {
            escaped = false;
        } else if quoted && ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        } else if !quoted && ch == '/' && next == Some('/') {
            line_comment = true;
            i += 2;
            continue;
        } else if !quoted && ch == '/' && next == Some('*') {
            block_comment = true;
            i += 2;
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn split_cfg_words(line: &str) -> Vec<String> {
    let line = strip_cfg_comments(line);
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut token_started = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                token_started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if token_started {
                    out.push(std::mem::take(&mut current));
                    token_started = false;
                }
            }
            _ => {
                current.push(ch);
                token_started = true;
            }
        }
    }
    if token_started {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dof_mode_defaults_underwater_and_preserves_explicit_and_legacy_modes() {
        use crate::ui::DofMode;
        let path = std::env::temp_dir().join(format!(
            "djk-dof-default-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        assert_eq!(VideoSettings::default().dof_mode, DofMode::UnderwaterOnly);
        for (cfg, mode) in [
            ("", DofMode::UnderwaterOnly),
            ("seta r_depthOfField \"0\"\n", DofMode::UnderwaterOnly),
            ("seta r_depthOfField \"0.45\"\n", DofMode::On),
            ("seta r_dofMode \"off\"\nseta r_depthOfField \"0.45\"\n", DofMode::Off),
            ("seta r_depthOfField \"0.45\"\nseta r_dofMode \"off\"\n", DofMode::Off),
            ("seta r_depthOfField \"0.45\"\nseta r_dofMode \"underwater\"\n", DofMode::UnderwaterOnly),
        ] {
            fs::write(&path, cfg).unwrap();
            assert_eq!(load_video_settings(&path).dof_mode, mode, "{cfg}");
        }
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn shitter_ab_values_archive_independently_without_preset_selector() {
        let path = std::env::temp_dir().join(format!(
            "djk-shitter-ab-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        let mut video = VideoSettings::default();
        video.igpu_ab = 19;
        video.igpu_memory_ab = 1;
        video.rgb565 = 1;
        video.collision_world = true;
        video.shitter_precompute = true;
        video.competitive_ab = 5;
        save_video_settings(&path, video, &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(), &AudioSettings::default()).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        for (name, value) in [
            ("r_igpuAB", "19"), ("r_igpuMemoryAB", "1"), ("r_rgb565", "1"),
            ("r_collisionWorld", "1"), ("r_shitterPrecompute", "1"),
            ("r_competitiveAB", "5"),
        ] {
            assert!(text.contains(&format!("seta {name} \"{value}\"")), "{name}");
        }
        assert!(!text.contains("r_qualityPreset"));
        let loaded = load_video_settings(&path);
        assert_eq!(loaded.igpu_ab, 19);
        assert_eq!(loaded.igpu_memory_ab, 1);
        assert_eq!(loaded.rgb565, 1);
        assert!(loaded.collision_world);
        assert!(loaded.shitter_precompute);
        assert_eq!(loaded.competitive_ab, 5);
        // Each value is an ordinary independent preference. No preset replay
        // should undo a manual choice, and older configs retain safe defaults.
        fs::write(&path, "seta r_collisionWorld \"0\"\nseta r_rgb565 \"1\"\n").unwrap();
        let custom = load_video_settings(&path);
        assert!(!custom.collision_world);
        assert!(!custom.shitter_precompute);
        assert_eq!(custom.rgb565, 1);
        assert_eq!(custom.igpu_ab, 0);
        assert_eq!(custom.igpu_memory_ab, 0);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn desktop_resolution_mode_defaults_and_round_trips_without_overwriting_legacy_custom() {
        let path = std::env::temp_dir().join(format!(
            "djk-desktop-mode-{}-{:?}.cfg",
            std::process::id(), std::thread::current().id()
        ));
        let defaults = VideoSettings::default();
        assert_eq!(defaults.fullscreen, FullscreenMode::Exclusive);
        assert!(defaults.resolution_desktop);
        save_video_settings(
            &path, defaults, &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(), &AudioSettings::default(),
        ).unwrap();
        let config = fs::read_to_string(&path).unwrap();
        assert!(config.contains("seta r_mode \"-2\""));
        assert!(config.contains("seta r_fullscreen \"2\""));
        let loaded = load_video_settings(&path);
        assert!(loaded.resolution_desktop);
        assert_eq!(loaded.fullscreen, FullscreenMode::Exclusive);

        // A configuration produced before r_mode -2 existed should keep its
        // explicitly selected custom resolution, not silently switch modes.
        fs::write(&path, "seta r_customwidth \"1024\"\nseta r_customheight \"768\"\n").unwrap();
        let legacy = load_video_settings(&path);
        assert!(!legacy.resolution_desktop);
        assert_eq!(legacy.resolution, [1024, 768]);

        // The mode flag, not equality with a monitor pixel size, decides
        // whether the dimensions will be resolved from the monitor on startup.
        fs::write(&path, "seta r_mode \"-2\"\nseta r_customwidth \"1024\"\nseta r_customheight \"768\"\n").unwrap();
        let desktop = load_video_settings(&path);
        assert!(desktop.resolution_desktop);
        assert_eq!(desktop.resolution, [1024, 768]);
        fs::write(&path, "seta r_mode \"-1\"\nseta r_customwidth \"1024\"\nseta r_customheight \"768\"\n").unwrap();
        assert!(!load_video_settings(&path).resolution_desktop);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn openjk_numeric_modes_round_trip_and_override_custom_dimensions() {
        let path = std::env::temp_dir().join(format!(
            "djk-openjk-r-mode-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        for (mode, resolution) in crate::ui::OPENJK_R_MODES.iter().enumerate() {
            // Both the usual archival ordering and a hand-edited cfg where
            // r_mode appears last must select the same authoritative preset.
            for r_mode_first in [true, false] {
                let mode_line = format!("seta r_mode \"{mode}\"\n");
                let custom_lines = "seta r_customwidth \"1920\"\nseta r_customheight \"1080\"\n";
                let cfg = if r_mode_first {
                    format!("{mode_line}{custom_lines}")
                } else {
                    format!("{custom_lines}{mode_line}")
                };
                std::fs::write(&path, cfg).unwrap();
                let loaded = load_video_settings(&path);
                assert_eq!(loaded.resolution_mode, mode as i32);
                assert_eq!(loaded.resolution, *resolution);
                assert!(!loaded.resolution_desktop);
            }
        }
        std::fs::write(&path, "seta r_mode \"-1\"\nseta r_customwidth \"1920\"\nseta r_customheight \"1080\"\n").unwrap();
        let custom = load_video_settings(&path);
        assert_eq!(custom.resolution_mode, -1);
        assert_eq!(custom.resolution, [1920, 1080]);
        std::fs::write(&path, "seta r_mode \"-2\"\nseta r_customwidth \"1920\"\nseta r_customheight \"1080\"\n").unwrap();
        assert!(load_video_settings(&path).resolution_desktop);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn confined_ui_cursor_setting_round_trips_and_ignores_invalid_values() {
        let path = std::env::temp_dir().join(format!(
            "djk-confine-cursor-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        let mut presentation = ClientPresentationSettings::default();
        assert!(presentation.confine_cursor);
        presentation.confine_cursor = false;
        let saved = format_archived_config(
            VideoSettings::default(),
            &crate::keybinds::Bindings::default(),
            &presentation,
            &AudioSettings::default(),
        );
        assert!(saved.contains("seta in_confineCursor \"0\""));
        fs::write(&path, saved).unwrap();
        assert!(!load_client_presentation_settings(&path).confine_cursor);
        fs::write(&path, "seta in_confineCursor \"1\"\n").unwrap();
        assert!(load_client_presentation_settings(&path).confine_cursor);
        fs::write(&path, "seta in_confineCursor \"invalid\"\n").unwrap();
        assert!(load_client_presentation_settings(&path).confine_cursor);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn user_created_setu_loads_as_userinfo_and_seta_round_trips_flags() {
        let path = std::env::temp_dir().join(format!(
            "djk-setu-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        fs::write(&path, "setu NWH 1\nseta nwh \"1\"\n").unwrap();
        let presentation = load_client_presentation_settings(&path);
        let cvar = presentation.network.user_cvar("nwh").unwrap();
        assert_eq!(cvar.value, "1");
        assert!(cvar.flags.contains(crate::net::UserCvarFlags::USERINFO));
        assert!(cvar.flags.contains(crate::net::UserCvarFlags::ARCHIVE));
        assert_eq!(jka_protocol::commands::info_value(&presentation.network.jk2_userinfo_for_version("kyle/default", jka_protocol::jk2::Version::V102), b"nwh"), Some(b"1".as_slice()));
        let text = format_archived_config(VideoSettings::default(), &crate::keybinds::Bindings::default(),
            &presentation, &AudioSettings::default());
        assert!(text.contains("seta nwh \"1\""));
        assert!(!text.contains("setu nwh"));
        fs::write(&path, text).unwrap();
        let reloaded = load_client_presentation_settings(&path);
        assert_eq!(reloaded.network.user_cvar("nWh"), presentation.network.user_cvar("NWH"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn archived_script_cvar_round_trips_quoted_semicolons() {
        let path = std::env::temp_dir().join(format!(
            "djk-script-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        let mut presentation = ClientPresentationSettings::default();
        let script = "+attack; wait 1; -attack; wait 1; +attack";
        presentation.network.set_user_cvar("ac_attack", script,
            crate::net::UserCvarFlags::ARCHIVE).unwrap();
        let config = format_archived_config(VideoSettings::default(),
            &crate::keybinds::Bindings::default(), &presentation, &AudioSettings::default());
        assert!(config.contains(&format!("seta ac_attack \"{script}\"")));
        fs::write(&path, config).unwrap();
        let reloaded = load_client_presentation_settings(&path);
        assert_eq!(reloaded.network.user_cvar("ac_attack").unwrap().value, script);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn userinfo_only_custom_cvars_are_not_archived_by_default() {
        let mut presentation = ClientPresentationSettings::default();
        presentation.network.set_user_cvar("nwh", "1", crate::net::UserCvarFlags::USERINFO).unwrap();
        let text = format_archived_config(VideoSettings::default(), &crate::keybinds::Bindings::default(),
            &presentation, &AudioSettings::default());
        assert!(!text.contains("setu nwh"));
        assert!(!text.contains("seta nwh"));
    }

    #[test]
    fn game_launch_screen_round_trips_and_invalid_config_keeps_main_menu() {
        let path = std::env::temp_dir().join(format!(
            "jka-launch-screen-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        let mut presentation = ClientPresentationSettings::default();
        assert_eq!(presentation.game_launch_screen, GameLaunchScreen::Main);
        for &(screen, _, _) in GameLaunchScreen::OPTIONS {
            presentation.game_launch_screen = screen;
            save_video_settings(
                &path, VideoSettings::default(), &crate::keybinds::Bindings::default(),
                &presentation, &AudioSettings::default(),
            ).expect("save launch screen");
            assert_eq!(load_client_presentation_settings(&path).game_launch_screen, screen);
        }
        fs::write(&path, "seta ui_gameLaunchScreen \"obsolete-page\"\n").expect("write invalid screen");
        assert_eq!(load_client_presentation_settings(&path).game_launch_screen, GameLaunchScreen::Main);
        fs::write(&path, "seta ui_gameLaunchScreen \"SOLO\"\n").expect("write uppercase screen");
        assert_eq!(load_client_presentation_settings(&path).game_launch_screen, GameLaunchScreen::Solo);
        fs::write(&path, "// config from before launch-screen preference\n").expect("write old config");
        assert_eq!(load_client_presentation_settings(&path).game_launch_screen, GameLaunchScreen::Main);
        fs::remove_file(&path).expect("remove launch-screen test config");
    }

    #[test]
    fn cg_remaps_ignores_old_archived_config_on_startup() {
        let path = std::env::temp_dir().join(format!(
            "jka-remaps-session-{}-{:?}.cfg", std::process::id(), std::thread::current().id()
        ));
        // Existing configs may still contain cg_remaps from when it was archived.
        fs::write(&path, "seta cg_remaps \"0\"\n").expect("write legacy remaps config");
        assert_eq!(load_client_presentation_settings(&path).japro.remaps, 1);
        fs::remove_file(&path).expect("remove remaps test config");
    }

    #[test]
    fn config_comments_preserve_quoted_slashes_and_multiline_block_comments() {
        let input = concat!(
            "// heading\n",
            "seta cg_fov \"111\"// trailing note\n",
            "/* omitted;\n",
            "   seta cg_fov \"33\" */\n",
            "seta cg_rGhostDemoBaseUrl \"http://example.invalid/races\" // URL\n",
            "seta cg_fov /* between */ \"112\"\n",
        );
        let clean = strip_cfg_comments(input);
        assert_eq!(clean.matches("seta cg_fov").count(), 2);
        assert!(!clean.contains("33"));
        assert!(clean.contains("http://example.invalid/races"));
        assert_eq!(split_cfg_words("seta cg_fov \"110\"// help"), ["seta", "cg_fov", "110"]);
        assert_eq!(split_cfg_words("seta sv_master1 \"https://example.org:443/\" // help"),
            ["seta", "sv_master1", "https://example.org:443/"]);
    }

    #[test]
    fn organized_and_verbose_configs_restore_the_same_settings_and_binds() {
        let dir = std::env::temp_dir().join(format!(
            "jka-organized-config-{}-{:?}", std::process::id(), std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let normal = dir.join("normal.cfg");
        let verbose = dir.join("verbose.cfg");
        let mut video = VideoSettings::default();
        video.gamma = 2.25;
        let mut presentation = ClientPresentationSettings::default();
        presentation.fov = 111.0;
        presentation.mouse.sensitivity = 7.25;
        presentation.race_ghost_demo_base_url = "http://example.invalid/races".to_owned();
        let mut audio = AudioSettings::default();
        audio.effects_volume = 0.375;
        let bindings = crate::keybinds::Bindings::default();
        save_video_settings(&normal, video, &bindings, &presentation, &audio).expect("save");
        let compact = std::fs::read_to_string(&normal).expect("read");
        assert!(compact.contains("// ===== Controls ====="));
        assert!(compact.contains("// ===== Video & Display ====="));
        assert!(compact.contains("// ===== Sound ====="));
        assert!(compact.contains("// ===== Ocean & Water ====="));
        assert!(compact.contains("// ===== Mouse & Input ====="));
        assert!(compact.contains("unbindall"));
        assert!(compact.contains("unbindspecall"));
        assert_eq!(compact.lines().filter(|line| line.starts_with("seta ")).count(),
            crate::registry_catalog::catalog().definitions().iter()
                .filter(|def| def.runtime.flags.contains(crate::console::cvars::CvarFlags::ARCHIVE))
                .count());

        let annotated = verbose_config_from_snapshot(&compact);
        assert!(annotated.contains("seta cg_fov \"111.000\" // "));
        assert!(annotated.contains("0..1; OpenJK game/effects volume"));
        assert!(annotated.lines().any(|line| line.starts_with("bind MOUSE1 ") && line.contains(" // ")));
        assert!(annotated.lines().any(|line| line.starts_with("bindspec ") && line.contains(" // ")));
        // Removing the explanations must produce the same executable lines.
        let commands = |text: &str| -> Vec<String> {
            strip_cfg_comments(text).lines().map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned).collect()
        };
        assert_eq!(commands(&compact), commands(&annotated));
        std::fs::write(&verbose, annotated).expect("write verbose");
        for path in [&normal, &verbose] {
            let loaded_video = load_video_settings(path);
            let loaded_presentation = load_client_presentation_settings(path);
            let loaded_audio = load_audio_settings(path);
            let loaded_binds = crate::keybinds::Bindings::load(path);
            assert!((loaded_video.gamma - 2.25).abs() < 0.0001);
            assert!((loaded_presentation.fov - 111.0).abs() < 0.0001);
            assert!((loaded_presentation.mouse.sensitivity - 7.25).abs() < 0.0001);
            assert_eq!(loaded_presentation.race_ghost_demo_base_url, "http://example.invalid/races");
            assert!((loaded_audio.effects_volume - 0.375).abs() < 0.0001);
            assert_eq!(loaded_binds.get(crate::keybinds::BindKey::Mouse(1)),
                bindings.get(crate::keybinds::BindKey::Mouse(1)));
            assert_eq!(loaded_binds.get_spectator(crate::keybinds::BindKey::Mouse(3)),
                bindings.get_spectator(crate::keybinds::BindKey::Mouse(3)));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gamma_methods_round_trip_and_ignore_obsolete_names() {
        use crate::gamma::GammaMethod;
        let path = std::env::temp_dir().join(format!(
            "dinurdojk-gamma-methods-{}-{:?}.cfg",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut settings = VideoSettings::default();
        assert_eq!(settings.gamma_method, GammaMethod::Shader);
        settings.gamma = 2.25;
        for method in GammaMethod::ALL {
            settings.gamma_method = method;
            save_video_settings(
                &path,
                settings,
                &crate::keybinds::Bindings::default(),
                &ClientPresentationSettings::default(),
                &AudioSettings::default(),
            )
            .expect("save");
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains("seta r_gammaMethod"));
            assert!(!text.contains("r_bakedBrightness"));
            let loaded = load_video_settings(&path);
            assert_eq!(loaded.gamma_method, method);
            assert_eq!(loaded.gamma, 2.25);
        }
        for (text, expected) in [
            ("seta r_gamma \"1.5\"\n", GammaMethod::Shader),
            ("seta r_bakedBrightness \"invalid\"\n", GammaMethod::Shader),
            ("seta r_gammaMethod \"invalid\"\n", GammaMethod::Shader),
            ("seta r_bakedBrightness \"1\"\n", GammaMethod::Shader),
            ("seta r_gammaMethod \"2\"\n", GammaMethod::Hardware),
            ("seta r_gammaMethod \"3\"\n", GammaMethod::HardwareSceneOnly),
            (
                "seta r_bakedBrightness \"1\"\nseta r_gammaMethod \"hardware\"\n",
                GammaMethod::Hardware,
            ),
            (
                "seta r_gammaMethod \"shader\"\nseta r_bakedBrightness \"1\"\n",
                GammaMethod::Shader,
            ),
        ] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(
                load_video_settings(&path).gamma_method,
                expected,
                "{text}"
            );
        }
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn split_toning_round_trips_and_defaults_off() {
        let path = std::env::temp_dir().join(format!(
            "dinurdojk-color-{}-{:?}.cfg",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut settings = VideoSettings::default();
        assert_eq!(settings.split_toning.strength, 0.0);
        settings.split_toning = crate::color_grading::SplitToningSettings {
            strength: 0.375,
            shadow_hue: 225.0,
            shadow_saturation: 0.625,
            highlight_hue: 35.0,
            highlight_saturation: 0.125,
            balance: -0.25,
        };
        settings.color_lut = ColorLutPreset::KodakPortra400;
        settings.color_lut_strength = 0.25;
        settings.color_grade = crate::color_grading::ColorGradeSettings {
            exposure_ev: 0.75,
            contrast: 1.15,
            saturation: 0.8,
            vibrance: 0.35,
            temperature: 7200.0,
            tint: -0.2,
            shadows: 45.0,
            highlights: -35.0,
        };
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .expect("save");
        let archived = std::fs::read_to_string(&path).unwrap();
        assert!(archived.contains("seta r_splitToningStrength "));
        assert!(!archived.contains("seta r_splitToning \""));
        let loaded = load_video_settings(&path);
        assert_eq!(loaded.split_toning, settings.split_toning);
        assert_eq!(loaded.color_lut, settings.color_lut);
        assert_eq!(loaded.color_lut_strength, settings.color_lut_strength);
        assert_eq!(loaded.color_grade, settings.color_grade);
        std::fs::write(
            &path,
            "seta r_splitToningStrength \"NaN\"\nseta r_splitToningShadowHue \"inf\"\n",
        )
        .unwrap();
        let loaded = load_video_settings(&path);
        assert_eq!(loaded.split_toning, VideoSettings::default().split_toning);

        // Older configs stored toggle=0 even though strength was nonzero.
        // The new slider must correctly show OFF, regardless of line order.
        for legacy_off in [
            "seta r_splitToning \"0\"\nseta r_splitToningStrength \"0.5\"\n",
            "seta r_splitToningStrength \"0.5\"\nseta r_splitToning \"0\"\n",
        ] {
            std::fs::write(&path, legacy_off).unwrap();
            let loaded = load_video_settings(&path);
            assert_eq!(loaded.split_toning.strength, 0.0);
        }
        std::fs::write(&path, "seta r_splitToning \"1\"\nseta r_splitToningStrength \"0.375\"\n").unwrap();
        assert_eq!(load_video_settings(&path).split_toning.strength, 0.375);
        std::fs::write(&path, "seta r_splitToning \"1\"\n").unwrap();
        assert_eq!(load_video_settings(&path).split_toning.strength, 0.5);
        std::fs::write(&path, "seta r_splitToningStrength \"0.25\"\n").unwrap();
        assert_eq!(load_video_settings(&path).split_toning.strength, 0.25);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn centered_age_migrates_one_sided_aging() {
        let path = std::env::temp_dir().join(format!("jka-age-{}.cfg", std::process::id()));
        for (cfg, expected) in [
            ("seta r_bodyAging 0", 0.5),
            ("seta r_bodyAging 0.5", 0.75),
            ("seta r_bodyAging 1", 1.0),
            ("seta r_bodyAge 0.25\nseta r_bodyAging 1", 0.25),
            ("seta r_bodyAging 1\nseta r_bodyAge 0", 0.0),
        ] {
            std::fs::write(&path, cfg).unwrap();
            assert_eq!(load_video_settings(&path).body_age, expected, "{cfg}");
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn legacy_csm_shadow_modes_migrate_to_realistic() {
        use crate::ui::DynamicShadowsMode;
        let path = std::env::temp_dir().join(format!(
            "jka-legacy-csm-{}-{:?}.cfg",
            std::process::id(), std::thread::current().id()
        ));
        for legacy in ["csm", "csm_entities"] {
            std::fs::write(&path, format!("seta cg_shadows \"{legacy}\"\nseta r_relightMap \"1\"\n")).unwrap();
            let loaded = load_video_settings(&path);
            assert_eq!(loaded.dynamic_shadows, DynamicShadowsMode::Realistic);
            assert_eq!(loaded.effective_shadow_mode(), DynamicShadowsMode::Realistic);
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cloth_controls_survive_config_round_trip() {
        let path =
            std::env::temp_dir().join(format!("jka-cloth-controls-{}.cfg", std::process::id()));
        let mut settings = VideoSettings::default();
        settings.cloth_air_resistance = 2.25;
        settings.cloth_turn_response = 2.75;
        settings.cloth_animation_influence = 0.2;
        settings.cloth_wind = true;
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .unwrap();
        let loaded = load_video_settings(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(loaded.cloth_air_resistance, settings.cloth_air_resistance);
        assert_eq!(loaded.cloth_turn_response, settings.cloth_turn_response);
        assert_eq!(
            loaded.cloth_animation_influence,
            settings.cloth_animation_influence
        );
        assert_eq!(loaded.cloth_wind, settings.cloth_wind);
    }

    #[test]
    fn ocean_wind_cfg_roundtrip() {
        let path = std::env::temp_dir().join(format!("ocean-wind-{}.cfg", std::process::id()));
        let mut settings = VideoSettings::default();
        settings.weather_wind = crate::ocean::AtmosphericWind {
            speed: 800.0,
            direction: 160.0,
            gust: 0.5,
            shift: 30.0,
        };
        settings.ocean_settings.wind = settings.weather_wind;
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .unwrap();
        let loaded = load_video_settings(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(loaded.ocean_settings.wind, settings.ocean_settings.wind);
    }

    #[test]
    fn diagnostic_levels_round_trip() {
        let path = std::env::temp_dir().join(format!(
            "jka-diagnostic-levels-{}-{:?}.cfg",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut settings = VideoSettings::default();
        settings.developer_level = 2;
        settings.developer_tools = true;
        settings.renderer_verbose = 3;
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .expect("save");
        let loaded = load_video_settings(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.developer_level, 2);
        assert!(loaded.developer_tools);
        assert_eq!(loaded.renderer_verbose, 3);
    }

    #[test]
    fn cfg_words_preserve_empty_quoted_values() {
        assert_eq!(
            split_cfg_words(r#"seta sv_master1 """#),
            vec!["seta", "sv_master1", ""]
        );
    }

    #[test]
    fn master_server_cvars_round_trip_disabled_and_custom_slots() {
        let dir = std::env::temp_dir().join(format!(
            "jka-master-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        let mut presentation = ClientPresentationSettings::default();
        presentation.chat_log = true;
        presentation.master_servers[0].clear();
        presentation.master_servers[3] = "custom.example.org:29061".to_owned();
        save_video_settings(
            &path,
            VideoSettings::default(),
            &crate::keybinds::Bindings::default(),
            &presentation,
            &AudioSettings::default(),
        )
        .expect("save");
        let loaded = load_client_presentation_settings(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(loaded.chat_log);
        assert_eq!(loaded.master_servers[0], "");
        assert_eq!(loaded.master_servers[1], "master.jkhub.org");
        assert_eq!(loaded.master_servers[2], "master.ouned.de");
        assert_eq!(loaded.master_servers[3], "custom.example.org:29061");
        assert_eq!(loaded.master_servers[4], "");
    }

    #[test]
    fn audio_settings_load_and_save_openjk_cvars() {
        let dir = std::env::temp_dir().join(format!(
            "jka-audio-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        let audio = AudioSettings {
            mix_khz: 22,
            effects_volume: 0.375,
            variometer: true,
            variometer_style: 1,
            variometer_input: 1,
            variometer_volume: 0.425,
            voice_volume: 0.625,
            music_volume: 0.125,
            separation: 0.75,
            mute_when_unfocused: false,
            positional_audio: jka_audio::audio::PositionalAudio::Steam,
            acoustic_data_eal: false,
            eal_hrtf: true,
            game: GameOptions {
                jump: 3,
                roll: 2,
                no_taunt: true,
                duel: 2,
                kill: 1,
                kill_message: 3,
                draw_rewards: 2,
                hit: 4,
                duel_music: false,
                ambient: false,
                blood: 1,
                auto_switch: 2,
                score_plums: false,
                g2_marks: 4,
                race_sounds: 0,
                chat_sounds: 2,
                footsteps: 1,
                footstep_trace: false,
            },
            ..AudioSettings::default()
        };
        save_video_settings(
            &path,
            VideoSettings::default(),
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &audio,
        )
        .expect("save");
        let loaded = load_audio_settings(&path);
        let text = std::fs::read_to_string(&path).expect("read");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(loaded, audio);
        assert!(text.contains("seta s_khz \"22\""));
        assert!(text.contains("seta s_ealHrtf \"1\""));
        assert!(text.contains("seta s_volume \"0.375\""));
        assert!(text.contains("seta s_variometer \"1\""));
        assert!(text.contains("seta s_variometerStyle \"1\""));
        assert!(text.contains("seta s_variometerInput \"1\""));
        assert!(text.contains("seta s_variometerVolume \"0.425\""));
        assert!(text.contains("seta s_volumeVoice \"0.625\""));
        assert!(text.contains("seta s_musicvolume \"0.125\""));
        assert!(text.contains("seta s_separation \"0.750\""));
        assert!(text.contains("seta s_muteWhenUnfocused \"0\""));
        assert!(text.contains("seta s_positionalAudio \"2\""));
        assert!(text.contains("seta s_acousticData \"0\""));
        assert!(text.contains("seta s_steamAudioEnvironmental \"1\""));
        assert!(text.contains("seta cg_jumpSounds \"3\""));
        assert!(text.contains("seta cg_noTaunt \"1\""));
        assert!(text.contains("seta cg_killMessage \"3\""));
        assert!(text.contains("seta cg_drawRewards \"2\""));
        assert!(text.contains("seta cg_hitsounds \"4\""));
    }

    #[test]
    fn ghoul2_render_settings_survive_a_config_round_trip() {
        let mut settings = VideoSettings::default();
        settings.ghoul2_skinning = Ghoul2SkinningMode::CpuWorkers;
        settings.ghoul2_early_cull = false;
        settings.ghoul2_lod_bias = 2;
        settings.ghoul2_batch_draws = Ghoul2BatchMode::Force;
        settings.ghoul2_anim_smooth = 0.3;

        let dir = std::env::temp_dir().join(format!(
            "jka-ghoul2-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .expect("save");
        let loaded = load_video_settings(&path);
        let text = std::fs::read_to_string(&path).expect("read");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(loaded.ghoul2_skinning, Ghoul2SkinningMode::CpuWorkers);
        assert!(!loaded.ghoul2_early_cull);
        assert_eq!(loaded.ghoul2_lod_bias, 2);
        assert_eq!(loaded.ghoul2_batch_draws, Ghoul2BatchMode::Force);
        assert_eq!(loaded.ghoul2_anim_smooth, 0.3);
        assert!(text.contains("seta r_ghoul2Skinning \"workers\""));
        assert!(text.contains("seta r_ghoul2EarlyCull \"0\""));
        assert!(text.contains("seta r_lodbias \"2\""));
        assert!(text.contains("seta r_ghoul2BatchDraws \"2\""));
        assert!(text.contains("seta r_ghoul2AnimSmooth \"0.3\""));
    }

    #[test]
    fn rt_samples_survive_config_round_trip_and_reject_invalid_values() {
        let dir = std::env::temp_dir().join(format!(
            "jka-rt-samples-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.cfg");
        for samples in [1, 2, 4] {
            let mut settings = VideoSettings::default();
            settings.rt_samples = samples;
            settings.rt_trace_rate = samples;
            save_video_settings(
                &path,
                settings,
                &crate::keybinds::Bindings::default(),
                &ClientPresentationSettings::default(),
                &AudioSettings::default(),
            )
            .unwrap();
            assert_eq!(load_video_settings(&path).rt_samples, samples);
            assert_eq!(
                load_video_settings(&path).rt_trace_rate,
                samples
            );
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("r_rtTraceRate"));
        assert!(!text.contains("r_rtResolution"));
        for value in ["0", "3", "999", "-1", "NaN"] {
            std::fs::write(&path, format!("seta r_rtSamples \"{value}\"\n")).unwrap();
            assert_eq!(load_video_settings(&path).rt_samples, 2);
        }
        for value in ["0", "3", "-1", "0.5", "NaN"] {
            std::fs::write(&path, format!("seta r_rtTraceRate \"{value}\"\n")).unwrap();
            assert_eq!(load_video_settings(&path).rt_trace_rate, 2);
        }
        for (value, rate) in [
            ("full", 1),
            ("half", 4),
            ("1", 1),
            ("0.5", 4),
            ("0.25", 2),
            ("invalid", 2),
        ] {
            std::fs::write(&path, format!("seta r_rtResolution \"{value}\"\n")).unwrap();
            assert_eq!(load_video_settings(&path).rt_trace_rate, rate);
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn cloud_tuning_settings_survive_a_config_round_trip() {
        // Every cloud tuning knob has to appear in both the writer and the
        // parser. A knob present in only one silently resets to its default on
        // the next launch, which is very hard to notice while A/B testing.
        let mut settings = VideoSettings::default();
        settings.cloud_temporal_depth_fix = false;
        settings.cloud_shear = 0.75;
        settings.cloud_base_variation = 0.125;
        settings.weather_wind = crate::ocean::AtmosphericWind {
            speed: 720.0,
            direction: 135.0,
            gust: 0.6,
            shift: 28.0,
        };
        settings.wind_visuals = 0.67;
        settings.cloud_shape_evolution = true;
        settings.cloud_terrain_interaction = true;
        settings.cloud_empty_skip = true;
        settings.cloud_aerial = 0.25;
        settings.cloud_sky_ambient = false;
        settings.cloud_history_blend = 0.5;
        settings.cloud_motion_reject = 1.0;
        settings.cloud_history_depth_reject = false;
        settings.cloud_thickness_variation = 0.875;
        settings.cloud_size = 0.625;

        let dir = std::env::temp_dir().join(format!(
            "jka-cloud-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .expect("save");
        let loaded = load_video_settings(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(loaded.cloud_temporal_depth_fix, false);
        assert!((loaded.cloud_shear - 0.75).abs() < 1e-3);
        assert!((loaded.cloud_base_variation - 0.125).abs() < 1e-3);
        assert_eq!(loaded.weather_wind, settings.weather_wind);
        assert!((loaded.wind_visuals - 0.67).abs() < 1e-3);
        assert_eq!(loaded.cloud_shape_evolution, true);
        assert_eq!(loaded.cloud_terrain_interaction, true);
        assert_eq!(loaded.cloud_empty_skip, true);
        assert!((loaded.cloud_aerial - 0.25).abs() < 1e-3);
        assert_eq!(loaded.cloud_sky_ambient, false);
        assert!((loaded.cloud_history_blend - 0.5).abs() < 1e-3);
        assert!((loaded.cloud_motion_reject - 1.0).abs() < 1e-3);
        assert_eq!(loaded.cloud_history_depth_reject, false);
        assert!((loaded.cloud_thickness_variation - 0.875).abs() < 1e-3);
        assert!((loaded.cloud_size - 0.625).abs() < 1e-3);
    }

    #[test]
    fn asset_override_policy_survives_a_config_round_trip() {
        let mut settings = VideoSettings::default();
        settings.allow_asset_overrides = false;

        let dir = std::env::temp_dir().join(format!(
            "jka-asset-overrides-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .expect("save");
        let loaded = load_video_settings(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!loaded.allow_asset_overrides);
    }

    #[test]
    fn sun_settings_survive_a_config_round_trip() {
        let mut settings = VideoSettings::default();
        settings.sun_override = true;
        settings.sun_yaw = 123.5;
        settings.sun_pitch = -17.25;
        settings.sun_intensity = 777.0;
        settings.sun_color = [1.0, 0.625, 0.25];
        settings.sun_visibility = SunVisibilityMode::Filtered;

        let dir = std::env::temp_dir().join(format!(
            "jka-sun-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .expect("save");
        let loaded = load_video_settings(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(loaded.sun_override);
        assert!((loaded.sun_yaw - 123.5).abs() < 1e-3);
        assert!((loaded.sun_pitch + 17.25).abs() < 1e-3);
        assert!((loaded.sun_intensity - 777.0).abs() < 1e-3);
        assert_eq!(loaded.sun_color, [1.0, 0.625, 0.25]);
        assert_eq!(loaded.sun_visibility, SunVisibilityMode::Filtered);
    }

    #[test]
    fn third_person_loader_accepts_stock_openjk_cvars() {
        let dir = std::env::temp_dir().join(format!(
            "jka-thirdperson-load-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        std::fs::write(
            &path,
            concat!(
                "seta model \"rebel/default\"\n",
                "seta cg_forceModel \"rebel/default,stormtrooper/default\"\n",
                "seta sensitivity \"7.25\"\n",
                "seta m_yaw \"0.031\"\n",
                "seta m_pitch \"-0.019\"\n",
                "seta cl_mouseAccel \"0.45\"\n",
                "seta cg_fov \"110\"\n",
                "seta cg_thirdPerson \"2\"\n",
                "seta cg_specCameraMotion \"1\"\n",
                "seta cg_specOrbitRange \"220\"\n",
                "seta cg_fpls \"3\"\n",
                "seta r_jumpHeightShade \"1\"\n",
                "seta cg_saberTrail \"2\"\n",
                "seta cg_thirdPersonAlpha \"0.375\"\n",
                "seta cg_thirdPersonAngle \"25\"\n",
                "seta cg_thirdPersonCameraDamp \"0.42\"\n",
                "seta cg_thirdPersonHorzOffset \"7\"\n",
                "seta cg_thirdPersonPitchOffset \"-4\"\n",
                "seta cg_thirdPersonRange \"128\"\n",
                "seta cg_thirdPersonSpecialCam \"1\"\n",
                "seta cg_thirdPersonTargetDamp \"0.61\"\n",
                "seta cg_thirdPersonVertOffset \"21\"\n",
                "seta cg_drawCrosshair \"99\"\n",
                "seta cg_crosshairSize \"36\"\n",
                "seta cg_crosshairColor \"64 128 255 200\"\n",
                "seta cg_hudHealth \"bl 40 -72 1.25\"\n",
                "seta cg_hudShield \"bc -120 -40 0.75\"\n",
                "seta cg_hudAmmo \"br -32 -72 1.5\"\n",
                "seta cg_hudForce \"c 180 120 0.9\"\n",
                "seta cg_hudMovementKeys \"tl 30 -12 1.5\"\n",
                "seta cg_hudSnap \"0\"\n",
                "seta cg_hudGridSize \"12\"\n",
            ),
        )
        .expect("write");

        let loaded = load_client_presentation_settings(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(loaded.model, "rebel/default");
        assert_eq!(loaded.force_model, "rebel/default,stormtrooper/default");
        assert!((loaded.mouse.sensitivity - 7.25).abs() < 1e-6);
        assert!((loaded.mouse.yaw - 0.031).abs() < 1e-6);
        assert!((loaded.mouse.pitch + 0.019).abs() < 1e-6);
        assert!((loaded.mouse.accel - 0.45).abs() < 1e-6);
        assert!((loaded.fov - 110.0).abs() < 1e-6);
        assert!(loaded.third_person.enabled);
        assert_eq!(loaded.spectator_camera.mode, SpectatorCameraMode::Orbit);
        assert!(loaded.spectator_camera.motion_direction);
        assert!((loaded.spectator_camera.orbit_range - 220.0).abs() < 1e-6);
        assert_eq!(loaded.fpls_mode, 3);
        assert!(loaded.jump_height_shade);
        assert_eq!(loaded.saber_trail, 2);
        assert!((loaded.third_person.alpha - 0.375).abs() < 1e-6);
        assert!((loaded.third_person.angle - 25.0).abs() < 1e-6);
        assert!((loaded.third_person.camera_damp - 0.42).abs() < 1e-6);
        assert!((loaded.third_person.horz_offset - 7.0).abs() < 1e-6);
        assert!((loaded.third_person.pitch_offset + 4.0).abs() < 1e-6);
        assert!((loaded.third_person.range - 128.0).abs() < 1e-6);
        assert!(loaded.third_person.special_cam);
        assert!((loaded.third_person.target_damp - 0.61).abs() < 1e-6);
        assert!((loaded.third_person.vert_offset - 21.0).abs() < 1e-6);
        // An out-of-range value is clamped to the last crosshair.
        assert_eq!(loaded.crosshair.style, crate::ui::CROSSHAIR_STYLE_MAX);
        assert!((loaded.crosshair.size - 36.0).abs() < 1e-6);
        assert_eq!(loaded.crosshair.color, [64, 128, 255, 200]);
        assert_eq!(
            loaded.hud_layout.health.anchor,
            crate::ui::HudAnchor::BottomLeft
        );
        assert_eq!(loaded.hud_layout.health.offset, [40.0, -72.0]);
        assert!((loaded.hud_layout.health.scale - 1.25).abs() < 1e-6);
        assert_eq!(
            loaded.hud_layout.shield.anchor,
            crate::ui::HudAnchor::BottomCenter
        );
        assert_eq!(loaded.hud_layout.force.anchor, crate::ui::HudAnchor::Center);
        assert_eq!(loaded.hud_layout.movement_keys.offset, [30.0, -12.0]);
        assert!((loaded.hud_layout.movement_keys.scale - 1.5).abs() < 1e-6);
        assert!(!loaded.hud_layout.snap_to_grid);
        assert!((loaded.hud_layout.grid_size - 12.0).abs() < 1e-6);
    }

    #[test]
    fn client_presentation_writer_archives_camera_choices() {
        let dir = std::env::temp_dir().join(format!(
            "jka-thirdperson-save-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("test.cfg");
        let mut presentation = ClientPresentationSettings::default();
        presentation.model = "kyle/default".to_owned();
        presentation.force_model = "rebel/default,stormtrooper/default".to_owned();
        presentation.mouse.sensitivity = 6.5;
        presentation.mouse.yaw = 0.025;
        presentation.mouse.pitch = -0.022;
        presentation.mouse.accel = 0.3;
        presentation.fov = 105.0;
        presentation.third_person.enabled = true;
        presentation.spectator_camera.mode = SpectatorCameraMode::ThirdPerson;
        presentation.spectator_camera.motion_direction = true;
        presentation.spectator_camera.orbit_range = 256.0;
        presentation.fpls_mode = 2;
        presentation.jump_height_shade = true;
        presentation.saber_trail = 0;
        presentation.third_person.alpha = 0.25;
        presentation.third_person.angle = 15.0;
        presentation.third_person.camera_damp = 0.8;
        presentation.third_person.horz_offset = 6.0;
        presentation.third_person.pitch_offset = -3.0;
        presentation.third_person.range = 96.0;
        presentation.third_person.special_cam = true;
        presentation.third_person.target_damp = 0.7;
        presentation.third_person.vert_offset = 18.0;
        presentation.crosshair.style = 4;
        presentation.crosshair.size = 32.0;
        presentation.crosshair.color = [20, 140, 255, 210];
        presentation.hud_layout.health = HudElementLayout {
            anchor: crate::ui::HudAnchor::TopLeft,
            offset: [48.0, 64.0],
            scale: 1.25,
            extent: [1.0, 1.0],
        };
        presentation.hud_layout.fps = HudElementLayout {
            anchor: crate::ui::HudAnchor::TopLeft,
            offset: [-20.0, 10.0],
            scale: 0.75,
            extent: [1.0, 1.0],
        };
        presentation.hud_layout.snap_to_grid = false;
        presentation.hud_layout.grid_size = 16.0;

        save_video_settings(
            &path,
            VideoSettings::default(),
            &crate::keybinds::Bindings::default(),
            &presentation,
            &AudioSettings::default(),
        )
        .expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(text.contains("seta model \"kyle/default\""));
        assert!(text.contains("seta cg_forceModel \"rebel/default,stormtrooper/default\""));
        assert!(text.contains("seta sensitivity \"6.500000\""));
        assert!(text.contains("seta m_yaw \"0.025000\""));
        assert!(text.contains("seta m_pitch \"-0.022000\""));
        assert!(text.contains("seta cl_mouseAccel \"0.300000\""));
        assert!(text.contains("seta cg_fov \"105.000\""));
        assert!(text.contains("seta cg_thirdPerson \"1\""));
        assert!(text.contains("seta cg_specCameraMotion \"1\""));
        assert!(text.contains("seta cg_specOrbitRange \"256.000\""));
        assert!(text.contains("seta cg_fpls \"2\""));
        assert!(text.contains("seta r_jumpHeightShade \"1\""));
        assert!(text.contains("seta cg_saberTrail \"0\""));
        assert!(text.contains("seta cg_fxFPS \"90\""));
        assert!(text.contains("seta cg_thirdPersonAlpha \"0.250\""));
        assert!(text.contains("seta cg_thirdPersonAngle \"15.000\""));
        assert!(text.contains("seta cg_thirdPersonCameraDamp \"0.800\""));
        assert!(text.contains("seta cg_thirdPersonHorzOffset \"6.000\""));
        assert!(text.contains("seta cg_thirdPersonPitchOffset \"-3.000\""));
        assert!(text.contains("seta cg_thirdPersonRange \"96.000\""));
        assert!(text.contains("seta cg_thirdPersonTargetDamp \"0.700\""));
        assert!(text.contains("seta cg_thirdPersonVertOffset \"18.000\""));
        assert!(text.contains("seta cg_drawCrosshair \"4\""));
        assert!(text.contains("seta cg_crosshairSize \"32.000\""));
        assert!(text.contains("seta cg_crosshairColor \"20 140 255 210\""));
        assert!(text.contains("seta cg_hudHealth \"tl 48.000 64.000 1.250 1.000 1.000\""));
        assert!(text.contains("seta cg_hudFps \"tl -20.000 10.000 0.750 1.000 1.000\""));
        assert!(text.contains("seta cg_hudChat \"tl 30.000 -213.176 1.599 0.408 1.150\""));
        assert!(text.contains("seta cg_hudSnap \"0\""));
        assert!(text.contains("seta cg_hudGridSize \"16.000\""));

        // cg_thirdPersonSpecialCam remains the TaystJK runtime-only exception.
        // cg_fpls is archived; cg_thirdPersonSpecialCam remains runtime-only.
        assert!(!text.contains("seta cg_thirdPersonSpecialCam"));
    }

    #[test]
    fn client_presentation_defaults_include_dinurdo_view_choices() {
        let settings = ClientPresentationSettings::default();
        assert_eq!(settings.model, "kyle");
        assert!((settings.fov - DEFAULT_CG_FOV).abs() < 1e-6);
        assert!(!settings.third_person.enabled);
        assert_eq!(
            settings.spectator_camera,
            SpectatorCameraSettings::default()
        );
        assert_eq!(settings.fpls_mode, 1);
        assert_eq!(settings.saber_trail, 1);
        assert_eq!(settings.crosshair, CrosshairSettings::default());
        assert!((settings.third_person.alpha - 1.0).abs() < 1e-6);
        assert!((settings.third_person.angle - 0.0).abs() < 1e-6);
        assert!((settings.third_person.camera_damp - 1.0).abs() < 1e-6);
        assert!((settings.third_person.horz_offset - 0.0).abs() < 1e-6);
        assert!((settings.third_person.pitch_offset - 0.0).abs() < 1e-6);
        assert!((settings.third_person.range - 100.0).abs() < 1e-6);
        assert!(!settings.third_person.special_cam);
        assert!((settings.third_person.target_damp - 1.0).abs() < 1e-6);
        assert!((settings.third_person.vert_offset - 16.0).abs() < 1e-6);
        assert!((settings.mouse.sensitivity - 5.0).abs() < 1e-6);
        assert!((settings.mouse.yaw - 0.022).abs() < 1e-6);
        assert!((settings.mouse.pitch - 0.022).abs() < 1e-6);
        assert_eq!(settings.mouse.accel, 0.0);
    }

    #[test]
    fn parses_jka_style_lines() {
        let words = split_cfg_words("seta r_textureMode \"GL_LINEAR_MIPMAP_LINEAR\"");
        assert_eq!(words, ["seta", "r_textureMode", "GL_LINEAR_MIPMAP_LINEAR"]);
    }

    #[test]
    fn fx_lod_defaults_to_adaptive_and_clamps() {
        assert_eq!(VideoSettings::default().fx_lod, crate::fx::FX_LOD_ADAPTIVE);
        assert_eq!(VideoSettings::default().fx_count_scale, 1.0);
        assert_eq!(VideoSettings::default().fx_lod_scale, 5.0);
        assert_eq!(VideoSettings::default().lod_scale, 5.0);
        assert_eq!(normalize_fx_lod("0", 2), 0);
        assert_eq!(normalize_fx_lod("9", 0), 2);
        assert_eq!(normalize_fx_lod("bad", 1), 1);
        assert_eq!(normalize_fx_count_scale("0.5", 1.0), 0.5);
        assert_eq!(normalize_fx_count_scale("3", 1.0), 1.0);
        assert_eq!(normalize_fx_count_scale("nan", 0.7), 0.7);
        assert_eq!(normalize_lod_scale("2.5", 5.0), 2.5);
        assert_eq!(normalize_lod_scale("0", 5.0), crate::fx::LOD_SCALE_MIN);
        assert_eq!(normalize_lod_scale("bad", 5.0), 5.0);
    }

    #[test]
    fn fx_physics_defaults_to_authored_and_folds_level_one_into_off() {
        assert_eq!(
            VideoSettings::default().fx_physics,
            crate::fx::FX_PHYSICS_AUTHORED
        );
        assert_eq!(normalize_fx_physics("0", 2), 0);
        assert_eq!(normalize_fx_physics("1", 2), 0);
        assert_eq!(normalize_fx_physics("2", 0), 2);
        assert_eq!(normalize_fx_physics("3", 0), 3);
        assert_eq!(normalize_fx_physics("9", 0), 3);
        assert_eq!(normalize_fx_physics("bad", 2), 2);
    }

    #[test]
    fn fx_fps_defaults_and_normalization_preserve_legacy_sentinel() {
        assert_eq!(VideoSettings::default().fx_fps, crate::fx::FX_FPS_DEFAULT);
        assert_eq!(normalize_fx_fps("0", 90), crate::fx::FX_FPS_LEGACY_JKA);
        assert_eq!(normalize_fx_fps("1", 90), crate::fx::FX_FPS_MIN);
        assert_eq!(normalize_fx_fps("137", 90), 137);
        assert_eq!(normalize_fx_fps("9999", 90), crate::fx::FX_FPS_MAX);
        assert_eq!(normalize_fx_fps("bad", 90), 90);
    }

    #[test]
    fn registry_hud_cvars_preserve_config_round_trip_and_legacy_clamping() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dinurdo-registry-{}-{stamp}.cfg",
            std::process::id()
        ));
        let mut settings = VideoSettings::default();
        crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_drawFPS", "2")
            .unwrap();
        crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_drawTimer", "on")
            .unwrap();
        crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_draw2D", "0")
            .unwrap();
        crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_drawHud", "off")
            .unwrap();
        save_video_settings(
            &path,
            settings,
            &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(),
            &AudioSettings::default(),
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("seta cg_drawFPS").count(), 1);
        assert_eq!(text.matches("seta cg_drawTimer").count(), 1);
        assert_eq!(text.matches("seta cg_draw2D").count(), 1);
        assert_eq!(text.matches("seta cg_drawHud").count(), 1);
        let loaded = load_video_settings(&path);
        assert_eq!(loaded.draw_fps, 2);
        assert!(loaded.draw_timer);
        assert!(!loaded.draw_2d);
        assert!(!loaded.draw_hud);
        for (value, expected) in [("7", 7), ("62", 62), ("126", 126), ("1534", 1534), ("-0", 1), ("2048", 1), ("invalid", 1)] {
            fs::write(
                &path,
                format!("seta CG_DRAWFPS \"{value}\"\nseta cg_drawTimer \"yes\"\n"),
            )
            .unwrap();
            let loaded = load_video_settings(&path);
            assert_eq!(loaded.draw_fps, expected, "{value}");
            assert!(loaded.draw_timer);
            assert!(loaded.draw_2d); // absent cvar defaults to on
            assert!(loaded.draw_hud);
        }
        assert!(crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_drawFPS", "2048")
            .is_err());
        assert!(crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_draw2D", "2")
            .is_err());
        assert!(crate::registry_catalog::catalog().video
            .set(&mut settings, "cg_drawHud", "-1")
            .is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn river_material_archive_roundtrip_preserves_authored_colors_and_constants() {
        let path=std::env::temp_dir().join(format!("river-material-{}.cfg",std::process::id()));
        let mut settings=VideoSettings::default();
        settings.river_settings.water.scattering=[0.2,0.4,0.7,1.25];
        settings.river_settings.water.absorption=[12.0,30.0,70.0,15.0];
        settings.river_settings.foam.base_color=[0.9,0.8,0.7];
        settings.river_settings.water.refraction=1.4;
        settings.river_settings.wave_amount=2.5;
        settings.river_settings.foam.gain=0.5;
        settings.river_settings.foam_minimum_depth=1.25;
        settings.river_settings.underwater_visibility=120.0;
        settings.river_settings.underwater_darkening=640.0;
        save_video_settings(&path,settings,&crate::keybinds::Bindings::default(),&ClientPresentationSettings::default(),&AudioSettings::default()).unwrap();
        let loaded=load_video_settings(&path);
        std::fs::remove_file(path).unwrap();
        assert_eq!(loaded.river_settings.uniform(),settings.river_settings.uniform());
        assert_eq!(loaded.river_settings.foam_minimum_depth,settings.river_settings.foam_minimum_depth);
    }

}

#[cfg(test)]
mod sky_cloud_archive_regression {
    use super::*;

    #[test]
    fn selected_sky_and_cloud_modes_survive_config_roundtrip() {
        let file = std::env::temp_dir().join(format!("djk-sky-cloud-{}-{:?}.cfg", std::process::id(), std::thread::current().id()));
        let mut settings = VideoSettings::default();
        settings.sky_backend = 2;
        settings.blue_water_environment.cloud_impostors = true;
        settings.cloud_portal_depth = 2;
        settings.set_cloud_model(2);
        settings.relight_time = 22.25;
        settings.relight_match_system_time = true;
        save_video_settings(&file, settings, &crate::keybinds::Bindings::default(),
            &ClientPresentationSettings::default(), &AudioSettings::default()).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        for name in ["r_skyBackend", "r_blueCloudImpostors", "r_cloudPortalDepth", "r_relightTime", "r_relightMatchSystemTime"] {
            assert!(text.contains(&format!("seta {name} ")), "missing archived {name}");
        }
        let loaded = load_video_settings(&file);
        assert_eq!(loaded.sky_backend, 2);
        assert!(loaded.blue_water_environment.cloud_impostors);
        assert_eq!(loaded.cloud_portal_depth, 2);
        assert_eq!(loaded.cloud_model(), 2);
        assert_eq!(loaded.relight_time, 22.25);
        assert!(loaded.relight_match_system_time);
        let _ = fs::remove_file(file);
    }
}
