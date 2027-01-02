//! Setup > Audio, natively: General (mix and gameplay sounds) and
//! Positional (engines, Echofield, Steam Audio and diagnostics). Rows carry
//! literal label, help and cvar text for the Settings search index; the
//! codegen maps rows before `fn positional_rows(` to General.
use super::{Id, Rows, Value};
use crate::app::egui_menu::SetupSection;
use crate::app::App;
use crate::ui::kit::Tone;
use jka_audio::audio::{steam_room as room, EalFallback, PositionalAudio};

/// `s_khz` values of the Mixer rate row.
const MIX_RATES: [&str; 5] = ["0", "11", "22", "44", "48"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum AudioId {
    RaceStart,
    SteamPreset,
    /// (cvar index into `MASK_CVARS`, bit)
    MaskBit(u8, u8),
}

impl From<AudioId> for Id {
    fn from(id: AudioId) -> Self {
        Id::Audio(id)
    }
}

const MASK_CVARS: [&str; 2] = ["s_echoFieldExcitationMask", "s_echoFieldEmitterMask"];
const EXCITATION_TYPES: [(u8, &str); 5] = [(0, "Wind"), (1, "Foliage"), (2, "Grass"), (3, "Water"), (4, "Lava")];
const EMITTER_TYPES: [(u8, &str); 11] = [
    (4, "Leaf rustle"), (5, "Grass"), (6, "Wind whistle"), (7, "Flowing water"), (8, "Drips"), (9, "Rain"),
    (10, "Still water"), (11, "Lava"), (12, "Cave sounds"), (13, "Cave drone"), (14, "Mechanical"),
];
/// Steam Audio "3D Sound" presets: (name, reflections, rays, bounces, paths, sources).
const STEAM_PRESETS: [(&str, bool, u32, u32, bool, u32); 4] = [
    ("Low", false, 2048, 16, false, 8),
    ("Medium", true, 1024, 8, false, 4),
    ("High", true, 2048, 64, true, 8),
    ("Very High", true, 8192, 64, true, 16),
];
const WHO: [(&str, &str); 4] = [("0", "Off"), ("1", "Everyone"), ("2", "Others"), ("3", "Only me")];

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

impl App {
    pub(super) fn audio_rows(&self, rows: &mut Rows, section: Option<SetupSection>) -> (String, String) {
        if section == Some(SetupSection::AudioPositional) {
            self.positional_rows(rows);
            ("Positional audio".to_owned(), "Map acoustics, spatial audio engines and subsystem diagnostics.".to_owned())
        } else {
            self.general_audio_rows(rows);
            ("General audio".to_owned(), "Sound levels and gameplay audio feedback. Changes are live and saved.".to_owned())
        }
    }

    fn general_audio_rows(&self, rows: &mut Rows) {
        let a = &self.audio;
        let g = &a.game;
        rows.section("Mix");
        rows.cvar_slider("Effects / game", "Game and effects volume. The stock default is 50%.",
            "s_volume", a.effects_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.effects_volume));
        rows.cvar_slider("Voice", "Voice channel volume. The stock default is 100%.",
            "s_volumeVoice", a.voice_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.voice_volume));
        rows.cvar_slider("Music", "Level music and the duel track.",
            "s_musicvolume", a.music_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.music_volume));
        rows.cvar_slider("Emote music", "Emote songs in game and in Profile. Independent of effects and level music.",
            "s_emoteMusicVolume", a.emote_music_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.emote_music_volume));
        rows.cvar_slider("Ambience volume", "The map's ambient sound sets. On top of the effects volume; not in stock JKA.",
            "s_ambientVolume", a.ambient_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.ambient_volume));
        rows.cvar_slider("River ambience", "Water loops driven by solved river flow. Scaled by effects volume; zero turns river ambience off.",
            "s_riverVolume", a.river_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.river_volume));
        rows.section("Water soundscape");
        rows.cvar_switch("Enhanced water sounds", "Water ambience, swimming effects and positional wildlife sounds. Enable Fish on the Sea life page for animal encounters.", "s_waterSounds", a.water_sounds.enabled);
        rows.cvar_slider("Ocean ambience", "Distant coastal surf. With Water quality High, also open-sea waves and wind that follow the wind speed.", "s_oceanAmbienceVolume", a.water_sounds.ocean, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.water_sounds.ocean));
        rows.cvar_slider("Underwater ambience", "Underwater bubbles and nearby animal calls. The bubbles grow louder as you swim.", "s_underwaterAmbienceVolume", a.water_sounds.underwater, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.water_sounds.underwater));
        rows.cvar_slider("Water movement", "Swimming, wading, splashes, immersion transitions and nearby animal movement.", "s_waterMovementVolume", a.water_sounds.movement, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.water_sounds.movement));
        rows.cvar_slider("Lake and shore lapping", "Gentle lapping over lakes and along shallow ocean coasts.", "s_shorelineSurfVolume", a.water_sounds.surf, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.water_sounds.surf));
        rows.section("Device");
        rows.choice(super::video::act(|app, value| if let Value::Index(k) = value {
                if let Some(khz) = MIX_RATES.get(k) { app.set_mixer_rate_from_menu(khz); }
            }),
            "Mixer rate",
            "Internal software mixer rate. Independent of the output device; Auto picks 44.1 kHz for both JKA and JK2. Restarts the sound system when changed.",
            "s_khz", &["Auto", "11.025", "22.05", "44.1", "48 kHz"],
            MIX_RATES.iter().position(|khz| *khz == a.mix_khz.to_string()).unwrap_or(usize::MAX));
        rows.set_default(Some(Value::Index(0)));
        rows.cvar_switch("Low latency output", "Queues as little sound as the device allows, so everything is heard sooner (about 10 ms on a typical USB device). Turn it off if you hear crackle. Restarts the sound system when changed.",
            "s_lowLatency", jka_audio::audio::low_latency());
        let trim = jka_audio::audio::trim_silence();
        rows.cvar_slider("Skip leading silence", "Many stock sound effects begin with 30 to 200 ms of silence. Sounds with no more than this start at their first audible moment; longer silences are kept. 250 ms covers nearly all of them. Off plays them as the original game does.",
            "s_trimSilence", trim as f32, 0.0, 500.0, 10.0);
        rows.display_last(&if trim == 0 { "Off".to_owned() } else { format!("{trim} ms") });
        rows.cvar_switch("Mute when unfocused", "Silence the game while another window has focus.",
            "s_muteWhenUnfocused", a.mute_when_unfocused);

        rows.section("Voices");
        rows.cvar_choice("Jump voice",
            "Voice line on jumps. Off, everyone, other players only, or only yours. jaPRO defaults to off; DinurdoJK keeps stock JKA (everyone).",
            "cg_jumpSounds", &WHO, &g.jump.to_string());
        rows.cvar_choice("Roll voice",
            "Voice line when rolling. Uses the model's roll voice, falling back to its jump voice.",
            "cg_rollSounds", &WHO, &g.roll.to_string());
        rows.cvar_switch("Silence taunts", "Mute taunt voice lines.", "cg_noTaunt", g.no_taunt);
        rows.cvar_choice("Footsteps",
            "Surface footstep sounds for walking and running. Footprints are a visual setting (Environment > Surface).",
            "cg_footsteps", &[("0", "Off"), ("3", "On")], if g.footsteps > 0 { "3" } else { "0" });
        rows.cvar_choice("Underwater audio",
            "Tidewater depth-dependent double low-pass and attenuation. Works with every positional audio engine; music and UI stay clear.",
            "s_underwater", &[("0", "Off"), ("2", "On")], if a.underwater == 0 { "0" } else { "2" });

        rows.section("Combat & game feedback");
        rows.cvar_dropdown("Hit sound",
            "Feedback when you damage an enemy. A team sound plays for teammates. Sets 1-4 need the jaPRO hitsound assets; Saber plain uses only the plain saber-hit sound, Saber any any variant.",
            "cg_hitsounds", &[("0", "Off"), ("1", "Set 1"), ("2", "Set 2"), ("3", "Set 3"), ("4", "Set 4"),
                ("5", "Saber plain"), ("6", "Saber any")], &g.hit.to_string());
        rows.cvar_choice("Kill sound",
            "Frag sound when you kill someone. Mid-air also plays a special sound for rocket, conc, bowcaster, alt repeater and saber kills on airborne targets; needs the jaPRO frag assets.",
            "cg_killSounds", &[("0", "Off"), ("1", "Frag"), ("2", "Frag + mid-air")], &g.kill.to_string());
        rows.cvar_dropdown("Kill message",
            "Center-screen kill confirmation. Normal adds your FFA place and score; Kill only drops that line; High moves the message up.",
            "cg_killMessage", &[("0", "Off"), ("1", "Normal + score"), ("2", "Kill only"), ("3", "High")],
            &g.kill_message.to_string());
        rows.cvar_choice("Awards",
            "Reward medals and announcer. Quake 3 swaps Excellent, Impressive, Humiliation and Denied to their Q3 versions where supported.",
            "cg_drawRewards", &[("0", "Off"), ("1", "JKA"), ("2", "Quake 3")], &g.draw_rewards.to_string());
        rows.cvar_choice("Chat beep",
            "Sound for chat lines. Off by default. Legacy: the classic talk beep on every line. Distinct: separate beeps for private messages and team chat (jaPRO).",
            "cg_chatSounds", &[("0", "Off"), ("1", "Legacy"), ("2", "Distinct")], &g.chat_sounds.to_string());
        rows.switch(AudioId::RaceStart, "Race start sound",
            "Sound when your jaPRO race run begins. Played by the start trigger in race mode.",
            "cg_raceSounds", g.race_sounds & 1 != 0);
        rows.set_default(None);

        rows.section("Music & ambience");
        rows.cvar_switch("Level ambience",
            "The map's ambient sound sets. The worldspawn soundSet around you and local ambient emitters.",
            "cg_ambientSounds", g.ambient);
        rows.cvar_switch("Duel music", "Play the duel track during your duels. Returns to the level music afterwards.",
            "cg_duelMusic", g.duel_music);
        rows.cvar_dropdown("Duel start", "Countdown sound and BEGIN DUEL text when your duel starts.",
            "cg_duelSounds", &[("0", "Off"), ("1", "Sound + text"), ("2", "Sound only"), ("3", "Text only")], &g.duel.to_string());

        let vario = a.variometer;
        rows.section("Movement variometer");
        rows.cvar_switch("Movement variometer",
            "Hear your acceleration or strafe angle. Only for your living player, online and local; stops in menus, on death and while spectating.",
            "s_variometer", vario);
        rows.cvar_choice("Variometer input",
            "What the tone follows. Acceleration: horizontal speed changes. Strafe angle: difference from the strafehelper's optimal angle; high or rising means overshooting, silent inside the dead zone. Works with the visual strafehelper hidden.",
            "s_variometerInput", &[("0", "Acceleration"), ("1", "Strafe angle")], &a.variometer_input.to_string());
        rows.disable_last(!vario);
        rows.cvar_choice("Variometer sound",
            "Tone style. Classic: high beeps for gains, a low tone for losses. BeatDrop-inspired: rising, falling or flat note pairs. Continuous: pitch without beep gaps.",
            "s_variometerStyle", &[("0", "Classic"), ("1", "BeatDrop"), ("2", "Continuous")], &a.variometer_style.to_string());
        rows.disable_last(!vario);
        rows.cvar_slider("Variometer dead zone",
            "Silent degrees either side of the optimal angle. Strafe angle input only; default 0.5.",
            "s_variometerDeadZone", a.variometer_dead_zone, 0.0, 5.0, 0.1);
        rows.display_last(&format!("{:.1}\u{b0}", a.variometer_dead_zone));
        rows.disable_last(!vario);
        rows.cvar_slider("Variometer angle scale",
            "Sensitivity of the strafe-angle tone. 1 reaches full pitch 15 degrees past the dead zone, 2 in 7.5, 4 in 3.75.",
            "s_variometerScale", a.variometer_scale, 0.25, 8.0, 0.05);
        rows.display_last(&format!("{:.2}x", a.variometer_scale));
        rows.disable_last(!vario);
        rows.cvar_slider("Variometer volume", "Variometer level. Also scaled by the effects volume.",
            "s_variometerVolume", a.variometer_volume, 0.0, 1.0, 0.01);
        rows.display_last(&percent(a.variometer_volume));
        rows.disable_last(!vario);
    }

    fn positional_rows(&self, rows: &mut Rows) {
        let a = &self.audio;
        let positional = a.positional_audio;
        let eax = positional == PositionalAudio::Eal;
        let vercidium = positional == PositionalAudio::Vercidium;
        let sauerract = positional == PositionalAudio::Sauerract;
        let authored_eax = eax && a.acoustic_data_eal;
        let echo_acoustics = positional == PositionalAudio::Echofield
            || (eax && a.eal_fallback == EalFallback::Echofield);
        let openal = authored_eax || echo_acoustics || vercidium || sauerract;
        let steam = a.may_use_steam();
        let info = self.game_session.as_ref()
            .and_then(|playback| playback.sound_presenter.as_ref())
            .and_then(|sound| sound.info());

        rows.section("Data source");
        rows.status(Id::None, "BSP", "Base map geometry. Always used where an engine needs geometry; Vanilla uses game panning.",
            "Always included", Tone::Dim);
        rows.cvar_switch("EAL", "Use authored .eal acoustics when available. Currently only EAX uses EAL data.",
            "s_acousticData", a.acoustic_data_eal);
        rows.cvar_switch("Echofield Effects",
            "Environmental soundscape under any engine. Also enables extra acoustic features in EAX and Echofield; applies live.",
            "s_echoFieldEnhancements", a.echofield_settings.enhancements);
        if a.echofield_settings.enhancements {
            rows.section("Echofield effects");
            self.echofield_rows(rows, true, echo_acoustics, authored_eax);
        }

        rows.section("Acoustic processing");
        let engines: Vec<(String, &str)> = PositionalAudio::NAMES.iter().enumerate()
            .map(|(index, name)| (index.to_string(), *name)).collect();
        let engines: Vec<(&str, &str)> = engines.iter().map(|(value, name)| (value.as_str(), *name)).collect();
        rows.cvar_dropdown("Acoustic Engine",
            "The engine that places world sounds and gives them the room. Two reverbs never stack; EAX is EalMan with OpenAL Soft EAX rendering. Google is not implemented yet.",
            "s_positionalAudio", &engines, &positional.index().to_string());
        if a.acoustic_data_eal && !eax {
            rows.note("EAL data is not used by this engine yet.", Tone::Dim);
        }
        if eax {
            rows.cvar_choice("EAX fallback",
                "Engine used without authored EAL. When BSP only is selected, or a map has no .eal file.",
                "s_ealFallback", &[("0", "Vanilla"), ("1", "Echofield"), ("2", "Steam Audio")], &a.eal_fallback.index().to_string());
            if !a.acoustic_data_eal {
                rows.note("BSP only: EAX uses the selected fallback on every map.", Tone::Dim);
            }
        }
        rows.cvar_choice("Listener position",
            "Where your ears are, in every mode. At the camera (OpenJK), or at the head of the player you play or follow, so third person hears from the player; facing stays the camera's.",
            "s_listenerPosition", &[("0", "Camera"), ("1", "Player head")], if App::listener_at_head() { "1" } else { "0" });
        rows.cvar_slider("Doppler",
            "Pitch shift as sounds approach and pass. 0 none, 1 full; your speed is the player's, so a swinging third-person camera shifts no pitch.",
            "s_doppler", room::doppler_scale(), 0.0, 1.0, 0.01);
        rows.cvar_switch("Real sound travel",
            "Real distance falloff and speed of sound. Full volume as far as the game has it, then 1/r, so loud sounds carry past ~38 m; with Steam the highs also fade in the air. Off: the game's linear fade.",
            "s_positionalAudioPhysical", room::physical());
        if openal {
            rows.cvar_switch("OpenAL headphone HRTF",
                "Binaural headphone positioning for OpenAL sources. Used by EAL, Echofield, Vercidium and Sauerract; changing it reconfigures OpenAL Soft live.",
                "s_ealHrtf", a.eal_hrtf);
        }
        let (state, tone) = if sauerract {
            match &info {
                Some(info) if info.eal_effects_error.is_some() => (format!("{} (dry OpenAL)", info.eal_effects_error.as_deref().unwrap_or_default()), Tone::Warning),
                Some(info) if info.sauerract_ready => ("Baked voxel acoustics | A* propagation".to_owned(), Tone::Text),
                Some(_) => ("Loading / baking Sauerract acoustic grid".to_owned(), Tone::Dim),
                None => ("Load a BSP map to bake the grid".to_owned(), Tone::Dim),
            }
        } else if vercidium {
            match &info {
                Some(info) if info.eal_effects_error.is_some() => (
                    format!("{} ({})", info.eal_effects_error.as_deref().unwrap_or_default(),
                        if info.eal_effects_active { "dry OpenAL 3D" } else { "OpenJK panning" }),
                    Tone::Warning,
                ),
                Some(info) if info.vercidium_ready => (format!("Static BSP  |  {} reverb groups", info.eal_rooms), Tone::Text),
                Some(_) => ("Preparing Vercidium acoustics".to_owned(), Tone::Dim),
                None => ("Load a BSP map to start Vercidium".to_owned(), Tone::Dim),
            }
        } else if !eax && !echo_acoustics {
            (format!("{} (no EAL / Echofield reverb)", positional.name()), Tone::Faint)
        } else if let Some(info) = &info {
            if !info.echofield_reverb {
                (format!("{}: {}", if a.acoustic_data_eal { "No authored EAL" } else { "BSP only" },
                    EalFallback::NAMES[usize::from(a.eal_fallback.index())]), Tone::Dim)
            } else if let Some(error) = &info.eal_effects_error {
                (format!("Unavailable: {error}"), Tone::Warning)
            } else if info.echo_field_selected {
                if info.eal_rooms > 0 {
                    (format!("Static BSP \u{b7} {} reverb sends", info.eal_rooms), Tone::Text)
                } else {
                    ("Static BSP \u{b7} preparing acoustics".to_owned(), Tone::Dim)
                }
            } else if let Some(path) = &info.eal_file {
                (format!("{}: {} | {}", if info.eal_effects_active { "Active" } else { "Inactive" }, path,
                    info.eal_environment.as_deref().unwrap_or("waiting for listener position")), Tone::Text)
            } else {
                ("Waiting for map acoustics".to_owned(), Tone::Dim)
            }
        } else {
            ("Enabled: load a map to hear its acoustics".to_owned(), Tone::Dim)
        };
        rows.status(Id::None, "Map acoustics",
            "Which acoustics the current map uses. Vercidium 3D loads the Windows x64 SDK from DinurdoJK/dependencies/vaudionative.dll.",
            &state, tone);
        if openal {
            let (state, tone) = if !vercidium && !sauerract && !positional.may_use_echofield() {
                ("Select an OpenAL audio mode", Tone::Faint)
            } else if let Some(info) = &info {
                if info.eal_effects_error.is_some() && !info.eal_effects_active {
                    ("Unavailable", Tone::Warning)
                } else if info.eal_hrtf {
                    ("Active", Tone::Text)
                } else if !a.eal_hrtf {
                    ("Off", Tone::Dim)
                } else if info.eal_effects_active {
                    (match info.eal_hrtf_status {
                        2 => "Denied by device",
                        5 => "Unsupported output format",
                        _ => "Requested; device HRTF is off",
                    }, Tone::Warning)
                } else if info.eal_file.is_none() && !info.echo_field_selected {
                    ("Waiting for map acoustics", Tone::Dim)
                } else {
                    ("Requested \u{b7} awaiting worker", Tone::Dim)
                }
            } else if !a.eal_hrtf {
                ("Off", Tone::Dim)
            } else {
                ("Waiting for map", Tone::Dim)
            };
            rows.status(Id::None, "OpenAL HRTF status", "Headphone positioning as reported by the OpenAL effects worker.",
                state, tone);
        }

        if echo_acoustics {
            rows.section("Echofield acoustics");
            self.echofield_rows(rows, false, true, authored_eax);
        }

        if steam {
            rows.section("Steam Audio");
            let current = STEAM_PRESETS.iter().position(|&(_, reflections, rays, bounces, paths, sources)| {
                room::reflections() == reflections && room::paths() == paths
                    && (!reflections || (room::rays() == rays && room::bounces() == bounces && room::sources() == sources))
            });
            let mut names: Vec<&str> = STEAM_PRESETS.iter().map(|(name, ..)| *name).collect();
            if current.is_none() {
                names.push("Custom");
            }
            rows.choice(AudioId::SteamPreset, "3D Sound",
                "Preset for Steam Audio room acoustics. Low: direction and wall muffling, no ray passes. Medium: 1024 rays, 8 bounces, 4 own echoes. High (default): 2048 rays, 64 bounces, 8 own echoes, sound round corners. Very High: 8192 rays, 64 bounces, 16 own echoes.",
                "s_steamAudioReflections s_steamAudioRays s_steamAudioBounces s_steamAudioPaths s_steamAudioSources", &names, current.unwrap_or(names.len() - 1));
            rows.set_default(Some(Value::Index(2)));
            rows.cvar_switch("Steam binaural HRTF",
                "Steam Audio headphone rendering for positional sounds. Live; no map reload.",
                "s_steamAudioBinaural", a.steam_audio_binaural);
            if a.steam_audio_binaural {
                rows.cvar_choice("HRTF interpolation",
                    "Smoothing of HRTF direction changes. Nearest is the fast default; Bilinear can reduce stepping or crackle on moving sources at more audio-thread CPU.",
                    "s_steamAudioHrtfInterpolation", &[("0", "Nearest"), ("1", "Bilinear")],
                    &a.steam_audio_hrtf_interpolation.to_string());
            }
            rows.cvar_switch("Occlusion / transmission",
                "Walls muffle and filter direct sound. Live occlusion plus frequency-dependent material transmission, simulated on a worker at a bounded rate; no rebake needed.",
                "s_steamAudioEnvironmental", a.steam_audio_environmental);
            rows.cvar_switch("Room reflections",
                "The room around you rings. Rays from where you stand are traced through the level and every sound goes through that reverb.",
                "s_steamAudioReflections", room::reflections());
            rows.cvar_choice("Echo",
                "How the room echo is worked out. Real Time: as you go, with own echoes for the loudest sounds. Precalculated: once per level in the background, steadier, no own echoes; real time until ready.",
                "s_steamAudioEcho", &[("0", "Real Time"), ("1", "Precalculated")], if room::echo() { "1" } else { "0" });
            rows.cvar_choice("Echoes of their own",
                "Loud sounds that also ring off their own walls. How many, in their own room as well as yours.",
                "s_steamAudioSources", &[("0", "Off"), ("4", "4"), ("8", "8"), ("12", "12"), ("16", "16")],
                &room::sources().to_string());
            rows.cvar_switch("Sound around corners",
                "Hidden sounds arrive from the last corner. Along the level's baked paths.",
                "s_steamAudioPaths", room::paths());
            rows.cvar_slider("Reverb", "How loud the room reverb is.", "s_steamAudioReverb", room::reverb_gain(), 0.0, 4.0, 0.01);
        }

        rows.section("Output & diagnostics");
        let Some(info) = info else {
            rows.status(Id::None, "Device format", "Audio output opens with the first game or demo.", "Not active", Tone::Faint);
            return;
        };
        rows.status(Id::None, "Device format", "Actual output format. The internal mix is converted to the device rate.",
            &format!("{}ch \u{b7} {} Hz \u{b7} {}", info.channels, info.sample_rate, info.sample_format), Tone::Text);
        rows.status(Id::None, "Buffer", "Output buffer for the current device.", &info.buffer_size, Tone::Dim);
        rows.status(Id::None, "Mix headroom",
            "Peak before the final safety limiter. Above 1.0 the floating-point mix would clip without output protection.",
            &format!("peak {:.2} \u{b7} {} overload sample{} \u{b7} {} voices", info.peak_before_limiter,
                info.overload_samples, if info.overload_samples == 1 { "" } else { "s" }, info.active_voices),
            if info.overload_samples > 0 { Tone::Warning } else { Tone::Dim });
        rows.status(Id::None, "Voice allocation",
            "Channel replacements are expected; full-pool kicks cut off the oldest sound. Counters reset on level load and seek.",
            &format!("{} replacements \u{b7} {} full-pool kicks", info.channel_replacements, info.capacity_kicks),
            if info.capacity_kicks > 0 { Tone::Warning } else { Tone::Dim });
        if steam {
            let (state, tone) = if !info.steam_audio_enabled {
                ("Disabled".to_owned(), Tone::Faint)
            } else if info.steam_audio_scene_triangles == 0 {
                ("Enabled \u{b7} waiting for next RBSP map load".to_owned(), Tone::Dim)
            } else {
                (format!("Geometry ready \u{b7} {} acoustic tris", info.steam_audio_scene_triangles), Tone::Text)
            };
            rows.status(Id::None, "Steam Audio state", "Feature gate and the attached BSP acoustic geometry.", &state, tone);
            let (state, tone) = if !info.steam_audio_enabled {
                ("Disabled".to_owned(), Tone::Faint)
            } else if let Some(progress) = self.steam_audio_bake_progress {
                (format!("Baking in background \u{b7} {:.0}%", progress * 100.0), Tone::Text)
            } else if let Some(error) = &self.steam_audio_bake_error {
                (format!("Bake failed \u{b7} {error}"), Tone::Warning)
            } else if info.steam_audio_bake_ready {
                (format!("Ready \u{b7} {} probes \u{b7} {:.2} MiB{}", info.steam_audio_probe_count,
                    info.steam_audio_bake_bytes as f64 / (1024.0 * 1024.0),
                    if info.steam_audio_bake_cache_hit { " \u{b7} cached" } else { "" }), Tone::Text)
            } else if info.steam_audio_scene_triangles > 0 {
                ("Geometry ready \u{b7} bake queued".to_owned(), Tone::Dim)
            } else {
                ("Waiting for map load".to_owned(), Tone::Dim)
            };
            rows.status(Id::None, "Acoustic bake",
                "Floor probes plus baked reflections, reverb and pathing. Cache hits attach at once; first bakes run in the background.",
                &state, tone);
            let (state, tone) = if !info.steam_audio_enabled {
                ("Disabled".to_owned(), Tone::Faint)
            } else if !info.steam_audio_environmental_enabled {
                ("Off \u{b7} direct sound unchanged".to_owned(), Tone::Dim)
            } else if let Some(error) = &info.steam_audio_environmental_error {
                (format!("Unavailable \u{b7} {error}"), Tone::Warning)
            } else if info.steam_audio_environmental_active {
                (format!("Active \u{b7} {} sources \u{b7} {:.2} ms", info.steam_audio_environment_voice_count,
                    info.steam_audio_environment_last_ms), Tone::Text)
            } else if info.steam_audio_scene_triangles > 0 {
                ("Initializing".to_owned(), Tone::Dim)
            } else {
                ("Waiting for map acoustic scene".to_owned(), Tone::Dim)
            };
            rows.status(Id::None, "Direct DSP",
                "Live raycast occlusion and material transmission. Queried on a worker at up to 30 Hz.", &state, tone);
            let (state, tone) = if let Some(error) = &info.steam_audio_hrtf_error {
                (format!("Unavailable \u{b7} {error}"), Tone::Warning)
            } else if info.steam_audio_binaural_active {
                (format!("Active \u{b7} {} voices", info.steam_audio_hrtf_voice_count), Tone::Text)
            } else if info.steam_audio_binaural_enabled {
                ("Requested \u{b7} waiting for Steam Audio".to_owned(), Tone::Dim)
            } else {
                ("Disabled".to_owned(), Tone::Dim)
            };
            rows.status(Id::None, "Steam HRTF status", "Live Steam Audio headphone positioning.", &state, tone);
        }
    }

    /// Echofield rows: `effects` for the soundscape (Echofield Effects),
    /// otherwise the engine's acoustic simulation.
    fn echofield_rows(&self, rows: &mut Rows, effects: bool, echo_acoustics: bool, authored_eax: bool) {
        let e = self.audio.echofield_settings;
        for (label, help, cvar, on) in [
            ("World emitters", "Play sounds from nearby world features.", "s_echoFieldEmitters", e.emitters),
            ("Terrain audio", "Play sounds at terrain transitions, surfaces and passages.", "s_echoFieldTerrain", e.terrain),
            ("Diffraction", "Let sound take paths around obstacles.", "s_echoFieldDiffraction", e.diffraction),
            ("Material transmission", "Filter sound travelling through walls and movers.", "s_echoFieldTransmission", e.transmission),
            ("Air absorption", "Frequency-dependent atmospheric absorption.", "s_echoFieldAirAbsorption", e.air_absorption),
            ("Per-source reverb balance", "Adjust each source's reverb by critical distance.", "s_echoFieldDirectReverb", e.per_source_dr),
            ("Update moving sounds", "Refresh acoustics as a source or the listener moves.", "s_echoFieldUpdateMoving", e.resample_moving_sources),
        ] {
            let applicable = match cvar {
                "s_echoFieldEmitters" | "s_echoFieldTerrain" => effects,
                "s_echoFieldAirAbsorption" | "s_echoFieldDirectReverb" => effects && echo_acoustics,
                // Shared settings belong to the engine when it (or the EAX
                // fallback) uses BSP acoustics; otherwise to EAX's effects.
                _ => if effects { authored_eax && !echo_acoustics } else { echo_acoustics },
            };
            if applicable {
                rows.switch(Id::Cvar, label, help, cvar, on);
            }
        }
        if effects {
            for (label, help, cvar, value, min) in [
                ("Soundscape level", "Overall level of environmental sources.", "s_echoFieldVolume", e.master_volume, 0.0),
                ("Emitter density", "How many emitters can be heard at a distance.", "s_echoFieldEmitterDensity", e.emitter_density, 0.25),
                ("Excitation level", "Wind and other continuous environmental sound.", "s_echoFieldExcitationVolume", e.excitation_volume, 0.0),
                ("Terrain level", "Level of terrain sonification.", "s_echoFieldTerrainIntensity", e.terrain_intensity, 0.0),
            ] {
                rows.slider(Id::Cvar, label, help, cvar, value, min, 1.0, 0.01);
                rows.display_last(&percent(value));
            }
            if echo_acoustics && e.air_absorption {
                rows.cvar_slider("Relative humidity", "Air humidity for absorption. Zero follows the local weather.",
                    "s_echoFieldHumidity", e.humidity, 0.0, 100.0, 1.0);
                rows.display_last(&if e.humidity == 0.0 { "Auto".to_owned() } else { format!("{:.0}%", e.humidity) });
            }
            rows.cvar_slider("Terrain scan radius", "Distance covered by terrain probes.",
                "s_echoFieldTerrainRange", e.terrain_range as f32, 8.0, 32.0, 1.0);
            rows.display_last(&format!("{} m", e.terrain_range));
            rows.section("Excitation types");
            for (bit, name) in EXCITATION_TYPES {
                rows.switch(AudioId::MaskBit(0, bit), name, "Continuous environmental sound driven by this feature.",
                    "s_echoFieldExcitationMask", e.excitation_mask & (1 << bit) != 0);
                rows.set_default(None);
            }
            rows.section("Emitter types");
            for (bit, name) in EMITTER_TYPES {
                rows.switch(AudioId::MaskBit(1, bit), name, "World emitters of this kind.",
                    "s_echoFieldEmitterMask", e.emitter_mask & (1 << bit) != 0);
                rows.set_default(None);
            }
            return;
        }
        if !echo_acoustics {
            return;
        }
        rows.section("Walls & directions");
        rows.cvar_slider("Rays", "Rays cast per sound. 8 to 512, default 32; more gives steadier directions at more worker CPU.",
            "s_echoFieldRays", e.rays as f32, 8.0, 512.0, 1.0);
        rows.cvar_slider("Source bounces", "Surface hits per ray from a sound. Includes the first hit; default 5.",
            "s_echoFieldSourceBounces", e.source_bounces as f32, 1.0, jka_audio::EchoSettings::MAX_SOURCE_BOUNCES as f32, 1.0);
        rows.cvar_switch("Wall per crossing",
            "Count each wall crossed as a block. Off: upstream's metre of solid per block, so a thin JKA wall barely counts.",
            "s_echoFieldWallModel", e.wall_per_crossing);
        rows.cvar_slider("Wall loss", "Extra quieting per wall. On top of upstream's muffling; 0 is upstream.",
            "s_echoFieldWallLoss", e.wall_loss_db, 0.0, 60.0, 1.0);
        rows.display_last(&format!("{:.0} dB", e.wall_loss_db));
        rows.cvar_slider("Reflection paths", "Delayed early-reflection voices per sound. The main voice is not counted; sounds share the OpenAL source budget.",
            "s_echoFieldEarlyReflectionPaths", e.early_reflection_paths as f32, 0.0,
            jka_audio::EchoSettings::MAX_EARLY_REFLECTION_PATHS as f32, 1.0);
        rows.cvar_slider("Early reflections", "Level of delayed bounces. Needs Reflection paths above zero.",
            "s_echoFieldEarlyReflections", e.reflection_intensity, 0.0, 1.0, 0.01);
        rows.display_last(&percent(e.reflection_intensity));
        rows.cvar_slider("Max reflection delay", "Latest a bounce can arrive and still play separately. Default 50 ms.",
            "s_echoFieldEarlyReflectionMaxMs", e.early_reflection_window_ms as f32, 1.0,
            jka_audio::EchoSettings::MAX_EARLY_REFLECTION_MS as f32, 1.0);
        rows.display_last(&format!("{} ms", e.early_reflection_window_ms));
        rows.cvar_switch("Find routes from your side",
            "Trace paths that bounce near you. Casts 32 rays from the listener and connects their hits to source rays.",
            "s_echoFieldBridge", e.bridge);
        rows.cvar_slider("Listener bounces", "Surface hits per listener ray. Default 2; needs Find routes from your side.",
            "s_echoFieldListenerBounces", e.listener_bounces as f32, 1.0, jka_audio::EchoSettings::MAX_LISTENER_BOUNCES as f32, 1.0);
        rows.disable_last(!e.bridge);
        rows.cvar_slider("Direction smoothing", "Seconds a rerouted direction takes to follow. 0 switches at once (upstream).",
            "s_echoFieldDirectionSmoothing", e.direction_smoothing, 0.0, 1.0, 0.01);
        rows.display_last(&if e.direction_smoothing <= 0.0 { "Off".to_owned() } else { format!("{:.2} s", e.direction_smoothing) });
    }

    pub(super) fn apply_audio_setting(&mut self, id: AudioId, value: Value) {
        match (id, value) {
            (AudioId::RaceStart, Value::Bool(on)) => {
                let bits = self.audio.game.race_sounds;
                let bits = if on { bits | 1 } else { bits & !1 };
                let _ = self.set_console_cvar("cg_raceSounds", &bits.to_string());
            }
            (AudioId::SteamPreset, Value::Index(k)) => {
                let Some(&(_, reflections, rays, bounces, paths, sources)) = STEAM_PRESETS.get(k) else { return };
                let _ = self.set_console_cvar("s_steamAudioReflections", if reflections { "1" } else { "0" });
                let _ = self.set_console_cvar("s_steamAudioPaths", if paths { "1" } else { "0" });
                if reflections {
                    let _ = self.set_console_cvar("s_steamAudioRays", &rays.to_string());
                    let _ = self.set_console_cvar("s_steamAudioBounces", &bounces.to_string());
                    let _ = self.set_console_cvar("s_steamAudioSources", &sources.to_string());
                }
            }
            (AudioId::MaskBit(which, bit), Value::Bool(on)) => {
                let e = self.audio.echofield_settings;
                let mask = if which == 0 { e.excitation_mask } else { e.emitter_mask };
                let flag = 1 << bit;
                let mask = if on { mask | flag } else { mask & !flag };
                let _ = self.set_console_cvar(MASK_CVARS[usize::from(which).min(1)], &mask.to_string());
            }
            _ => {}
        }
    }
}
