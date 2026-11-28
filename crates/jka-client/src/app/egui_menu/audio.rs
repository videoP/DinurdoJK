//! Audio.
use crate::app::egui_menu::{theme, App, selected_setup_section, SetupSection, SETUP_TAB_AUDIO};

impl App {
    pub(in crate::app::egui_menu) fn audio_choice_row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        tip: &str,
        cvar: &str,
        current: u8,
        options: &[(u8, &str)],
    ) {
        let mut picked = None;
        theme::row(ui, label, tip, theme::Reset::None, |ui| {
            for &(value, text) in options {
                if theme::chip(ui, text, value == current).clicked() && value != current {
                    picked = Some(value);
                }
                ui.add_space(3.0);
            }
        });
        if let Some(value) = picked {
            let _ = self.set_console_cvar(cvar, &value.to_string());
        }
    }

    /// "3D Sound": presets of the room acoustics. Low is direction and
    /// muffling behind walls without a ray pass; High is the defaults. The
    /// row says Custom when the cvars are none of them.
    fn egui_steam_audio_preset(&mut self, ui: &mut egui::Ui) {
        use jka_audio::audio::steam_room as room;
        // (reflections, rays, bounces, paths, sources)
        const PRESETS: [(&str, bool, u32, u32, bool, u32); 4] = [
            ("Low", false, 2048, 16, false, 8),
            ("Medium", true, 1024, 8, false, 4),
            ("High", true, 2048, 16, true, 8),
            ("Very High", true, 8192, 32, true, 16),
        ];
        let current = PRESETS.iter().position(|&(_, reflections, rays, bounces, paths, sources)| {
            room::reflections() == reflections && room::paths() == paths
                && (!reflections || (room::rays() == rays && room::bounces() == bounces && room::sources() == sources))
        });
        let mut picked = None;
        theme::row(
            ui,
            "3D Sound",
            "A preset of Steam Audio's room acoustics. Low: direction and muffling behind walls, no ray passes. Medium: 1024 rays, 8 bounces, 4 echoes of their own, no paths. High (the defaults): 2048 rays, 16 bounces, 8 echoes of their own, sound round corners. Very High: 8192 rays, 32 bounces, 16 echoes of their own. Custom: the cvars are none of these.",
            theme::Reset::None,
            |ui| {
                for (index, (name, ..)) in PRESETS.iter().enumerate() {
                    if theme::chip(ui, name, current == Some(index)).clicked() && current != Some(index) { picked = Some(index); }
                    ui.add_space(3.0);
                }
                if current.is_none() { let _ = theme::chip(ui, "Custom", true); }
            },
        );
        let Some(index) = picked else { return };
        let (_, reflections, rays, bounces, paths, sources) = PRESETS[index];
        let _ = self.set_console_cvar("s_steamAudioReflections", if reflections { "1" } else { "0" });
        let _ = self.set_console_cvar("s_steamAudioPaths", if paths { "1" } else { "0" });
        if reflections {
            let _ = self.set_console_cvar("s_steamAudioRays", &rays.to_string());
            let _ = self.set_console_cvar("s_steamAudioBounces", &bounces.to_string());
            let _ = self.set_console_cvar("s_steamAudioSources", &sources.to_string());
        }
    }

    /// The room acoustics settings that are a matter of taste, not part of a
    /// preset, and the parts of the presets one by one.
    fn egui_steam_audio_room_rows(&mut self, ui: &mut egui::Ui) {
        use jka_audio::audio::steam_room as room;
        let toggle = |this: &mut Self, ui: &mut egui::Ui, label: &str, tip: &str, cvar: &str, value: bool| {
            theme::row(ui, label, tip, theme::Reset::None, |ui| {
                if let Some(on) = theme::switch(ui, value) { let _ = this.set_console_cvar(cvar, if on { "1" } else { "0" }); }
            });
        };
        toggle(self, ui, "Room reflections", "s_steamAudioReflections. The room around you rings: rays from where you stand are traced through the level and every sound goes through that reverb.", "s_steamAudioReflections", room::reflections());
        self.audio_choice_row(ui, "Echo", "s_steamAudioEcho. Real Time: worked out as you go, with echoes of their own for the loudest sounds. Precalculated: worked out once per level in the background (kept in the level cache) and looked up where you stand: steadier, no echoes of their own. Until it is ready the echo stays real time.",
            "s_steamAudioEcho", u8::from(room::echo()), &[(0, "Real Time"), (1, "Precalculated")]);
        self.audio_choice_row(ui, "Echoes of their own", "s_steamAudioSources. How many of the loudest sounds also ring off the walls round themselves, in their own room as well as yours.",
            "s_steamAudioSources", room::sources() as u8, &[(0, "Off"), (4, "4"), (8, "8"), (12, "12"), (16, "16")]);
        toggle(self, ui, "Sound around corners", "s_steamAudioPaths. A sound the walls hide arrives along the level's baked paths, from the direction of the last corner.", "s_steamAudioPaths", room::paths());
        let mut reverb = room::reverb_gain();
        let mut changed = false;
        theme::row(ui, "Reverb", "s_steamAudioReverb. How loud the room reverb is.", theme::Reset::None, |ui| {
            changed = ui.add(egui::Slider::new(&mut reverb, 0.0..=2.0).fixed_decimals(2)).changed();
        });
        if changed { let _ = self.set_console_cvar("s_steamAudioReverb", &format!("{reverb:.2}")); }
    }

    pub(in crate::app::egui_menu) fn egui_audio_page(&mut self, ui: &mut egui::Ui) {
        let section = selected_setup_section(ui.ctx(), SETUP_TAB_AUDIO);
        let (title, description) = match section {
            Some(SetupSection::AudioGeneral) => ("AUDIO / GENERAL AUDIO", "Sound levels and gameplay audio feedback."),
            _ => ("AUDIO / POSITIONAL AUDIO", "Map acoustics, spatial audio and subsystem diagnostics."),
        };
        theme::page_title(ui, title, description);

        egui::ScrollArea::vertical()
            .id_salt(("jka_audio_settings", section))
            .auto_shrink([false, false])
            .show(ui, |ui| self.egui_audio_page_contents(ui));
    }

    pub(in crate::app::egui_menu) fn egui_audio_page_contents(&mut self, ui: &mut egui::Ui) {
        let section = selected_setup_section(ui.ctx(), SETUP_TAB_AUDIO);
        if section == Some(SetupSection::AudioGeneral) {
        theme::section(ui, "MIX", "Changes are live and archived to DinurdoJK.cfg, except mixer rate (snd_restart).");
        self.audio_choice_row(
            ui, "Mixer rate",
            "s_khz. Internal software mixer rate, independent of the CPAL device. Auto selects 44.1 kHz for JKA and 22.05 kHz for JK2. Apply with snd_restart or by opening a new game session.",
            "s_khz", self.audio.mix_khz,
            &[(0, "Auto"), (11, "11.025"), (22, "22.05"), (44, "44.1"), (48, "48 kHz")],
        );
        macro_rules! audio_slider {
            ($label:literal, $tip:literal, $field:ident, $cvar:literal) => {
                theme::row(ui, $label, $tip, theme::Reset::None, |ui| {
                    let mut value = self.audio.$field;
                    let readout = format!("{:.0}%", value * 100.0);
                    if theme::slider(ui, &mut value, 0.0..=1.0, &readout) {
                        let _ = self.set_console_cvar($cvar, &value.to_string());
                    }
                });
            };
        }
        audio_slider!(
            "Effects / game",
            "s_volume. OpenJK game/effects volume; stock default is 0.5.",
            effects_volume,
            "s_volume"
        );
        audio_slider!(
            "River ambience",
            "s_riverVolume. Authored water loops driven by solved river flow. Scaled by effects volume; zero disables river ambience.",
            river_volume,
            "s_riverVolume"
        );
        audio_slider!(
            "Voice",
            "s_volumeVoice. OpenJK voice-channel level; stock default is 1.0.",
            voice_volume,
            "s_volumeVoice"
        );
        audio_slider!(
            "Music",
            "s_musicvolume. Level music (the map's music track) and the duel track.",
            music_volume,
            "s_musicvolume"
        );
        audio_slider!(
            "Emote music",
            "s_emoteMusicVolume. Emote songs in game and Profile, independent of game effects and map music.",
            emote_music_volume,
            "s_emoteMusicVolume"
        );
        theme::row(
            ui,
            "Mute when unfocused",
            "s_muteWhenUnfocused. Mutes game and voice audio while another window has focus.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.mute_when_unfocused) {
                    let _ = self
                        .set_console_cvar("s_muteWhenUnfocused", if enabled { "1" } else { "0" });
                }
            },
        );

        theme::section(
            ui,
            "GAMEPLAY SOUNDS",
            "Voice and feedback options. They apply on every server and are archived to DinurdoJK.cfg.",
        );
        self.audio_choice_row(
            ui, "Underwater audio",
            "s_underwater. Smooth low-pass and attenuation on gameplay sounds while the listener is submerged. Independent of Steam Audio/EAL; level music and UI stay unfiltered.",
            "s_underwater", self.audio.underwater,
            &[(0, "Off"), (1, "Subtle"), (2, "Normal"), (3, "Heavy")],
        );
        const WHO: [(u8, &str); 4] = [(0, "Off"), (1, "Everyone"), (2, "Others"), (3, "Only me")];
        theme::row(
            ui,
            "Movement variometer",
            "Audio feedback for horizontal acceleration or strafehelper angle error. Only your living player, in local and online play. Stops in menus, on death and while spectating.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.variometer) {
                    let _ = self.set_console_cvar("s_variometer", if enabled { "1" } else { "0" });
                }
            },
        );
        self.audio_choice_row(
            ui,
            "Variometer input",
            "Acceleration: changes in horizontal speed only. Strafe angle: difference from the strafehelper's optimal angle, including its offset and physics settings. High/rising = overshooting; low/falling = undershooting; silent inside the dead zone below. Works with the visual strafehelper hidden. Silent with no movement input or no valid guide.",
            "s_variometerInput",
            self.audio.variometer_input,
            &[(0, "Acceleration"), (1, "Strafe angle")],
        );
        theme::row(
            ui,
            "Variometer dead zone",
            "s_variometerDeadZone. Strafe angle input only: degrees either side of the optimal angle that stay silent. Default 0.5.",
            theme::Reset::None,
            |ui| {
                let mut degrees = self.audio.variometer_dead_zone;
                let readout = format!("{degrees:.1}°");
                if theme::slider(ui, &mut degrees, 0.0..=5.0, &readout) {
                    let _ = self.set_console_cvar("s_variometerDeadZone", &format!("{degrees:.2}"));
                }
            },
        );
        theme::row(
            ui,
            "Variometer angle scale",
            "s_variometerScale. Strafe angle input only: sensitivity multiplier. 1 reaches the full pitch range 15 degrees past the dead zone; 2 reaches it in 7.5, 4 in 3.75. Default 1.",
            theme::Reset::None,
            |ui| {
                let mut scale = self.audio.variometer_scale;
                let readout = format!("{scale:.2}x");
                if theme::slider(ui, &mut scale, 0.25..=8.0, &readout) {
                    let _ = self.set_console_cvar("s_variometerScale", &format!("{scale:.2}"));
                }
            },
        );
        self.audio_choice_row(
            ui,
            "Variometer sound",
            "Classic: high beeps for gains/undershooting, low steady tone for losses/overshooting. BeatDrop-inspired: rising, falling or flat note pairs. Continuous: pitch feedback without beep gaps. Classic and Continuous are silent in the neutral zone.",
            "s_variometerStyle",
            self.audio.variometer_style,
            &[(0, "A: Classic"), (1, "B: BeatDrop"), (2, "C: Continuous")],
        );
        audio_slider!(
            "Variometer volume",
            "s_variometerVolume. Variometer level, also scaled by Effects / game volume. Saved between sessions.",
            variometer_volume,
            "s_variometerVolume"
        );
        self.audio_choice_row(
            ui,
            "Jump voice",
            "cg_jumpSounds. Voice line on jumps: off, everyone, other players only, or only your own. jaPRO itself defaults to off; DinurdoJK keeps the stock JKA behaviour (everyone).",
            "cg_jumpSounds",
            self.audio.game.jump,
            &WHO,
        );
        self.audio_choice_row(
            ui,
            "Roll voice",
            "cg_rollSounds. The model's roll voice (falls back to its jump voice) when rolling: off, everyone, other players only, or only you.",
            "cg_rollSounds",
            self.audio.game.roll,
            &WHO,
        );
        theme::row(
            ui,
            "Silence taunts",
            "cg_noTaunt. Mutes taunt voice lines.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.game.no_taunt) {
                    let _ = self.set_console_cvar("cg_noTaunt", if enabled { "1" } else { "0" });
                }
            },
        );
        self.audio_choice_row(
            ui,
            "Footsteps",
            "cg_footsteps. The surface's footstep sound for each step of a player's walk and run animation. Footprints are a visual setting (Environment > Surface).",
            "cg_footsteps",
            u8::from(self.audio.game.footsteps > 0) * 3,
            &[(0, "Off"), (3, "On")],
        );
        self.audio_choice_row(
            ui,
            "Chat beep",
            "cg_chatSounds. Off by default. Legacy: the classic talk beep on every chat line. Distinct: separate beeps for private messages and team chat (jaPRO).",
            "cg_chatSounds",
            self.audio.game.chat_sounds,
            &[(0, "Off"), (1, "Legacy"), (2, "Distinct")],
        );
        theme::row(
            ui,
            "Race start sound",
            "cg_raceSounds (bit 1). jaPRO race mode: the sound the start trigger plays when your run begins.",
            theme::Reset::None,
            |ui| {
                let on = self.audio.game.race_sounds & 1 != 0;
                if let Some(enabled) = theme::switch(ui, on) {
                    let mask = if enabled { self.audio.game.race_sounds | 1 } else { self.audio.game.race_sounds & !1 };
                    let _ = self.set_console_cvar("cg_raceSounds", &mask.to_string());
                }
            },
        );
        theme::row(
            ui,
            "Level ambience",
            "cg_ambientSounds. The map's ambient sound sets: the worldspawn soundSet playing around you and local ambient emitters.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.game.ambient) {
                    let _ = self.set_console_cvar("cg_ambientSounds", if enabled { "1" } else { "0" });
                }
            },
        );
        let mut ambient_volume = self.audio.ambient_volume;
        let mut ambient_changed = false;
        theme::row(ui, "Ambience volume", "s_ambientVolume. Level of the map's ambient sound sets, on top of the effects volume. Not in stock JKA.", theme::Reset::None, |ui| {
            ambient_changed = ui.add(egui::Slider::new(&mut ambient_volume, 0.0..=1.0).fixed_decimals(2)).changed();
        });
        if ambient_changed { let _ = self.set_console_cvar("s_ambientVolume", &format!("{ambient_volume:.2}")); }
        theme::row(
            ui,
            "Duel music",
            "cg_duelMusic. Plays the duel track while you are in a duel, then returns to the level music.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.game.duel_music) {
                    let _ = self.set_console_cvar("cg_duelMusic", if enabled { "1" } else { "0" });
                }
            },
        );
        self.audio_choice_row(
            ui,
            "Duel start",
            "cg_duelSounds. The countdown sound and BEGIN DUEL text when your duel starts.",
            "cg_duelSounds",
            self.audio.game.duel,
            &[
                (0, "Off"),
                (1, "Sound + text"),
                (2, "Sound only"),
                (3, "Text only"),
            ],
        );
        self.audio_choice_row(
            ui,
            "Kill sound",
            "cg_killSounds. Frag sound when you kill someone; 'Mid-air' also plays a special sound for rocket, conc, bowcaster, alt repeater and saber kills on airborne targets. Needs the jaPRO sound/frag assets.",
            "cg_killSounds",
            self.audio.game.kill,
            &[(0, "Off"), (1, "Frag"), (2, "Frag + mid-air")],
        );
        self.audio_choice_row(
            ui,
            "Kill message",
            "cg_killMessage. Center-screen kill confirmation. Normal includes your FFA place/score; Kill only suppresses that footer; High moves the message upward.",
            "cg_killMessage",
            self.audio.game.kill_message,
            &[(0, "Off"), (1, "Normal + score"), (2, "Kill only"), (3, "High")],
        );
        self.audio_choice_row(
            ui,
            "Awards",
            "cg_drawRewards. JKA reward medals and announcer. Quake 3 swaps supported Excellent, Impressive, Humiliation and Denied presentation to Q3 variants.",
            "cg_drawRewards",
            self.audio.game.draw_rewards,
            &[(0, "Off"), (1, "JKA"), (2, "Quake 3")],
        );
        self.audio_choice_row(
            ui,
            "Hit sound",
            "cg_hitsounds. Feedback when you damage an enemy (a team sound plays for teammates). Sets 1-4 need the jaPRO sound/effects/hitsound assets; 5 uses only the plain saber-hit sound, 6 any saber-hit variant.",
            "cg_hitsounds",
            self.audio.game.hit,
            &[(0, "Off"), (1, "Set 1"), (2, "Set 2"), (3, "Set 3"), (4, "Set 4"), (5, "Saber plain"), (6, "Saber any")],
        );

        }
        if section == Some(SetupSection::AudioPositional) {
        theme::section(ui, "POSITIONAL AUDIO", "One engine places world sounds and gives them the room: two reverbs never stack.");
        let positional = self.audio.positional_audio;
        self.audio_choice_row(
            ui,
            "Positional audio",
            "s_positionalAudio. Off: OpenJK panning. EAL: the map's authored .eal reverb, as in TaystJK (maps without one use the row below). Steam: Steam Audio HRTF, walls, sound round corners and room reflections. Echofield: reverb worked out from the map's walls, on every map. Changes apply live.",
            "s_positionalAudio",
            positional.index(),
            &[(0, "Off"), (1, "EAL"), (2, "Steam"), (3, "Echofield")],
        );
        let mut doppler = jka_audio::audio::steam_room::doppler_scale();
        let mut doppler_changed = false;
        theme::row(ui, "Doppler", "s_doppler. In every mode: a sound rises in pitch as it and you close in and falls as you part. 0 none, 1 full. Your speed is the player's, so a third-person camera swinging round shifts no pitch.", theme::Reset::None, |ui| {
            doppler_changed = ui.add(egui::Slider::new(&mut doppler, 0.0..=1.0).fixed_decimals(2)).changed();
        });
        if doppler_changed { let _ = self.set_console_cvar("s_doppler", &format!("{doppler:.2}")); }
        let physical = jka_audio::audio::steam_room::physical();
        theme::row(ui, "Real sound travel", "s_positionalAudioPhysical. In every mode: a sound fades with the distance as a real one does (full volume as far as the game has it, then 1/r, so a loud sound carries far past the game's ~38 m) and arrives at the speed of sound. With Steam it also loses its highs in the air (Echofield has its own air absorption). Off: the game's linear fade.", theme::Reset::None, |ui| {
            if let Some(on) = theme::switch(ui, physical) { let _ = self.set_console_cvar("s_positionalAudioPhysical", if on { "1" } else { "0" }); }
        });
        ui.add_enabled_ui(positional == jka_audio::audio::PositionalAudio::Eal, |ui| {
            self.audio_choice_row(
                ui,
                "Maps without .eal",
                "s_ealFallback. With EAL, what a map without an authored .eal file gets: no reverb, Echofield (from its walls), or Steam Audio (its scene is prepared only on such maps).",
                "s_ealFallback",
                self.audio.eal_fallback.index(),
                &[(0, "No reverb"), (1, "Echofield"), (2, "Steam")],
            );
        });
        theme::row(
            ui,
            "OpenAL headphone HRTF",
            "s_ealHrtf. Headphone binaural positioning for EAL / Echofield sources. Changing it live reconfigures OpenAL Soft.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.eal_hrtf) {
                    let _ = self.set_console_cvar("s_ealHrtf", if enabled { "1" } else { "0" });
                }
            },
        );
        let info = self
            .game_session
            .as_ref()
            .and_then(|playback| playback.sound_presenter.as_ref())
            .and_then(|sound| sound.info());
        theme::row(
            ui,
            "Map acoustics status",
            "Shows which acoustics the current map is using.",
            theme::Reset::None,
            |ui| {
                let (state, color) = if !self.audio.positional_audio.may_use_echofield() {
                    (format!("{} (no EAL / Echofield reverb)", self.audio.positional_audio.name()), theme::TEXT_FAINT())
                } else if let Some(info) = &info {
                    if !info.echofield_reverb {
                        ("This map has no .eal: Maps without .eal applies".to_owned(), theme::TEXT_DIM())
                    } else if let Some(error) = &info.eal_effects_error {
                        (format!("Unavailable: {error}"), theme::WARNING())
                    } else if info.echo_field_selected {
                        if info.eal_rooms > 0 {
                            (format!("Static BSP · {} reverb sends", info.eal_rooms), theme::TEXT())
                        } else {
                            ("Static BSP · preparing acoustics".to_owned(), theme::TEXT_DIM())
                        }
                    } else if let Some(path) = &info.eal_file {
                        (format!("{}: {} | {}", if info.eal_effects_active { "Active" } else { "Inactive" },
                            path, info.eal_environment.as_deref().unwrap_or("waiting for listener position")), theme::TEXT())
                    } else {
                        ("Waiting for map acoustics".to_owned(), theme::TEXT_DIM())
                    }
                } else {
                    ("Enabled: load a map to hear its acoustics".to_owned(), theme::TEXT_DIM())
                };
                theme::hint(ui, &state, color);
            },
        );

        theme::row(
            ui,
            "OpenAL HRTF status",
            "Actual headphone positioning state as reported by the OpenAL effects worker.",
            theme::Reset::None,
            |ui| {
                let (state, color) = if !self.audio.positional_audio.may_use_echofield() {
                    ("EAL / Echofield not selected", theme::TEXT_FAINT())
                } else if let Some(info) = &info {
                    if info.eal_effects_error.is_some() {
                        ("Unavailable", theme::WARNING())
                    } else if info.eal_hrtf {
                        ("Active", theme::TEXT())
                    } else if !self.audio.eal_hrtf {
                        ("Off", theme::TEXT_DIM())
                    } else if info.eal_effects_active {
                        (match info.eal_hrtf_status { 2 => "Denied by device", 5 => "Unsupported output format", _ => "Requested; device HRTF is off" }, theme::WARNING())
                    } else if info.eal_file.is_none() && !info.echo_field_selected {
                        ("Waiting for map acoustics", theme::TEXT_DIM())
                    } else {
                        ("Requested · awaiting worker", theme::TEXT_DIM())
                    }
                } else if !self.audio.eal_hrtf {
                    ("Off", theme::TEXT_DIM())
                } else {
                    ("Waiting for map", theme::TEXT_DIM())
                };
                theme::hint(ui, state, color);
            },
        );

        theme::section(
            ui,
            "ECHOFIELD EFFECTS",
            "The Echofield soundscape (world emitters, terrain, wind): an add-on under any positional audio engine.",
        );
        theme::row(
            ui,
            "Echofield effects",
            "s_echoFieldEnhancements. Plays the soundscape of the level around you. With EAL or Echofield it also goes through the reverb; otherwise it plays dry. Changes apply live.",
            theme::Reset::None,
            |ui| {
                if let Some(enabled) = theme::switch(ui, self.audio.echofield_settings.enhancements) {
                    let _ = self.set_console_cvar("s_echoFieldEnhancements", if enabled { "1" } else { "0" });
                }
            },
        );
        self.egui_echofield_controls(ui);
        theme::section(
            ui,
            "STEAM AUDIO",
            "Settings of the Steam Audio engine (s_positionalAudio 2, or the EAL fallback). Its acoustic scene is only prepared on levels it owns.",
        );
        let steam_audio_enabled = self.audio.may_use_steam();
        ui.add_enabled_ui(steam_audio_enabled, |ui| self.egui_steam_audio_preset(ui));
        let binaural_enabled = steam_audio_enabled && self.audio.steam_audio_binaural;
        ui.add_enabled_ui(steam_audio_enabled, |ui| {
            theme::row(
                ui,
                "Steam binaural HRTF",
                "s_steamAudioBinaural. Uses Steam Audio HRTF rendering for positional sounds. This is a live setting and does not require a map reload.",
                theme::Reset::None,
                |ui| {
                    if let Some(enabled) = theme::switch(ui, self.audio.steam_audio_binaural) {
                        let _ = self.set_console_cvar("s_steamAudioBinaural", if enabled { "1" } else { "0" });
                    }
                },
            );
        });
        ui.add_enabled_ui(binaural_enabled, |ui| {
            self.audio_choice_row(
                ui,
                "HRTF interpolation",
                "s_steamAudioHrtfInterpolation. Nearest is the fast default. Bilinear smooths HRTF direction changes and can reduce audible stepping/crackle on moving binaural sources, at higher audio-thread CPU cost. This is live and does not rebuild the Steam Audio scene.",
                "s_steamAudioHrtfInterpolation",
                self.audio.steam_audio_hrtf_interpolation,
                &[(0, "Nearest"), (1, "Bilinear")],
            );
        });
        ui.add_enabled_ui(steam_audio_enabled, |ui| {
            theme::row(
                ui,
                "Occlusion / transmission",
                "s_steamAudioEnvironmental. Live Steam Audio direct-path acoustics for positional world sounds: wall occlusion plus frequency-dependent material transmission. Simulation runs on a dedicated worker at a bounded rate; the audio callback only applies the latest result. No map reload or rebake is required once the map's Steam Audio scene is ready.",
                theme::Reset::None,
                |ui| {
                    if let Some(enabled) = theme::switch(ui, self.audio.steam_audio_environmental) {
                        let _ = self.set_console_cvar(
                            "s_steamAudioEnvironmental",
                            if enabled { "1" } else { "0" },
                        );
                    }
                },
            );
        });

        ui.add_enabled_ui(steam_audio_enabled, |ui| self.egui_steam_audio_room_rows(ui));

        let info = self
            .game_session
            .as_ref()
            .and_then(|playback| playback.sound_presenter.as_ref())
            .and_then(|sound| sound.info());
        theme::section(
            ui,
            "OUTPUT & DIAGNOSTICS",
            "Output format and runtime state of the audio subsystems.",
        );
        if let Some(info) = info {
            theme::row(
                ui,
                "Device format",
                "Actual CPAL output format. The completed internal mix is converted to the device rate.",
                theme::Reset::None,
                |ui| {
                    theme::hint(
                        ui,
                        &format!("{}ch · {} Hz · {}", info.channels, info.sample_rate, info.sample_format),
                        theme::TEXT(),
                    );
                },
            );
            theme::row(
                ui,
                "Buffer",
                "CPAL output buffer selected for the current device.",
                theme::Reset::None,
                |ui| theme::hint(ui, &info.buffer_size, theme::TEXT_DIM()),
            );
            let overload = info.overload_samples > 0;
            theme::row(
                ui,
                "Mix headroom",
                "Peak is measured before the final safety limiter. Values above 1.0 mean the floating-point game mix would clip without output protection.",
                theme::Reset::None,
                |ui| {
                    theme::hint(
                        ui,
                        &format!(
                            "peak {:.2} · {} overload sample{} · {} voices",
                            info.peak_before_limiter,
                            info.overload_samples,
                            if info.overload_samples == 1 { "" } else { "s" },
                            info.active_voices
                        ),
                        if overload { theme::WARNING() } else { theme::TEXT_DIM() },
                    );
                },
            );
            theme::row(
                ui,
                "Voice allocation",
                "Legacy same-channel replacement is expected. Full-pool kicks mean every one-shot channel was busy and a new sound cut off the oldest one (other players' sounds first). Counters reset on level/seek.",
                theme::Reset::None,
                |ui| {
                    theme::hint(
                        ui,
                        &format!("{} channel replacements · {} full-pool kicks",
                            info.channel_replacements, info.capacity_kicks),
                        if info.capacity_kicks > 0 { theme::WARNING() } else { theme::TEXT_DIM() },
                    );
                },
            );
            theme::row(
                ui,
                "Steam Audio state",
                "Master feature gate plus the currently attached BSP acoustic geometry. Geometry ready is only stage one; the rows below separately report offline bake readiness and audible DSP activation.",
                theme::Reset::None,
                |ui| {
                    let state = if !info.steam_audio_enabled {
                        "Disabled".to_string()
                    } else if info.steam_audio_scene_triangles == 0 {
                        "Enabled · waiting for next RBSP map load".to_string()
                    } else {
                        format!("Geometry ready · {} acoustic tris", info.steam_audio_scene_triangles)
                    };
                    theme::hint(
                        ui,
                        &state,
                        if info.steam_audio_enabled { theme::TEXT() } else { theme::TEXT_FAINT() },
                    );
                },
            );
            theme::row(
                ui,
                "Offline acoustic bake",
                "Steam Audio floor probes plus baked reflections/reverb and pathing. Cache hits attach immediately; first-time bakes run in the background after CPU map preparation.",
                theme::Reset::None,
                |ui| {
                    let (state, color) = if !info.steam_audio_enabled {
                        ("Disabled".to_string(), theme::TEXT_FAINT())
                    } else if let Some(progress) = self.steam_audio_bake_progress {
                        (format!("Baking in background · {:.0}%", progress * 100.0), theme::TEXT())
                    } else if let Some(error) = &self.steam_audio_bake_error {
                        (format!("Bake failed · {error}"), theme::WARNING())
                    } else if info.steam_audio_bake_ready {
                        (
                            format!(
                                "Ready · {} probes · {:.2} MiB · {}{}",
                                info.steam_audio_probe_count,
                                info.steam_audio_bake_bytes as f64 / (1024.0 * 1024.0),
                                if info.steam_audio_runtime_validated { "validated" } else { "not validated" },
                                if info.steam_audio_bake_cache_hit { " · cache hit" } else { " · freshly baked" },
                            ),
                            theme::TEXT(),
                        )
                    } else if info.steam_audio_scene_triangles > 0 {
                        ("Geometry ready · bake queued/not yet attached".to_string(), theme::TEXT_DIM())
                    } else {
                        ("Waiting for map load".to_string(), theme::TEXT_DIM())
                    };
                    theme::hint(ui, &state, color);
                },
            );
            theme::row(
                ui,
                "Direct environmental DSP",
                "Live Steam Audio raycast occlusion and material transmission. Scene queries run on a dedicated worker at up to 30 Hz; the fixed-block audio DSP applies the latest coefficients.",
                theme::Reset::None,
                |ui| {
                    let (state, color) = if !info.steam_audio_enabled {
                        ("Disabled by Steam Audio master gate".to_owned(), theme::TEXT_FAINT())
                    } else if !info.steam_audio_environmental_enabled {
                        ("Off · direct sound unchanged".to_owned(), theme::TEXT_DIM())
                    } else if let Some(error) = &info.steam_audio_environmental_error {
                        (format!("Unavailable · {error}"), theme::WARNING())
                    } else if info.steam_audio_environmental_active {
                        (format!("Active · {} sources · {} updates · last {:.2} ms", info.steam_audio_environment_voice_count, info.steam_audio_environment_updates, info.steam_audio_environment_last_ms), theme::TEXT())
                    } else if info.steam_audio_scene_triangles > 0 {
                        ("Initializing direct simulator…".to_owned(), theme::TEXT_DIM())
                    } else {
                        ("Waiting for map acoustic scene".to_owned(), theme::TEXT_DIM())
                    };
                    theme::hint(ui, &state, color);
                },
            );
            theme::row(
                ui,
                "Baked reflections / pathing DSP",
                "Probe-baked reflections, reverb, and pathing are reported separately from live direct occlusion and transmission.",
                theme::Reset::None,
                |ui| {
                    theme::hint(ui, if info.steam_audio_bake_ready { "Pending · baked probe data ready" } else { "Pending · waiting for acoustic bake" }, theme::TEXT_DIM());
                },
            );
            theme::row(
                ui,
                "Steam HRTF status",
                "Live Steam Audio headphone positioning for positional sound sources.",
                theme::Reset::None,
                |ui| {
                    let state = if let Some(error) = &info.steam_audio_hrtf_error {
                        format!("Unavailable · {error}")
                    } else if info.steam_audio_binaural_active {
                        format!(
                            "Active · {} positional voices",
                            info.steam_audio_hrtf_voice_count
                        )
                    } else if info.steam_audio_binaural_enabled {
                        "Requested · waiting for Steam Audio master gate".to_owned()
                    } else {
                        "Disabled".to_owned()
                    };
                    theme::hint(
                        ui,
                        &state,
                        if info.steam_audio_binaural_active {
                            theme::TEXT()
                        } else {
                            theme::TEXT_DIM()
                        },
                    );
                },
            );
        } else {
            theme::row(
                ui,
                "Device format",
                "Audio output has not been opened by the active CGame/demo presenter yet.",
                theme::Reset::None,
                |ui| theme::hint(ui, "Not active", theme::TEXT_FAINT()),
            );
        }
        }
    }
    fn egui_echofield_controls(&mut self, ui: &mut egui::Ui) {
        let settings = self.audio.echofield_settings;
        egui::CollapsingHeader::new("Echofield controls").show(ui, |ui| {
            for (label, description, cvar, enabled) in [
                ("World emitters", "Play sounds from nearby world features.", "s_echoFieldEmitters", settings.emitters),
                ("Terrain audio", "Play sounds at terrain transitions, surfaces, and passages.", "s_echoFieldTerrain", settings.terrain),
                ("Diffraction", "Allow sound to take paths around obstacles.", "s_echoFieldDiffraction", settings.diffraction),
                ("Material transmission", "Filter sound traveling through walls and movers.", "s_echoFieldTransmission", settings.transmission),
                ("Air absorption", "Apply frequency-dependent atmospheric absorption.", "s_echoFieldAirAbsorption", settings.air_absorption),
                ("Per-source reverb balance", "Use critical distance to adjust reverb for each source.", "s_echoFieldDirectReverb", settings.per_source_dr),
                ("Update moving sounds", "Refresh acoustics as a sound source or the listener moves.", "s_echoFieldUpdateMoving", settings.resample_moving_sources),
            ] {
                theme::row(ui, label, description, theme::Reset::None, |ui| {
                    if let Some(on) = theme::switch(ui, enabled) {
                        let _ = self.set_console_cvar(cvar, if on { "1" } else { "0" });
                    }
                });
            }
            for (label, description, cvar, mut value, minimum) in [
                ("Soundscape level", "Overall level of environmental sources.", "s_echoFieldVolume", settings.master_volume, 0.0),
                ("Emitter density", "Number of emitters that can be heard at a distance.", "s_echoFieldEmitterDensity", settings.emitter_density, 0.25),
                ("Excitation level", "Level of wind and other continuous environmental sound.", "s_echoFieldExcitationVolume", settings.excitation_volume, 0.0),
                ("Terrain level", "Level of terrain sonification.", "s_echoFieldTerrainIntensity", settings.terrain_intensity, 0.0),
                ("Early reflections", "Level of delayed reflections in the BSP headphone path.", "s_echoFieldEarlyReflections", settings.reflection_intensity, 0.0),
            ] {
                theme::row(ui, label, description, theme::Reset::None, |ui| {
                    let readout = format!("{:.0}%", value * 100.0);
                    if theme::slider(ui, &mut value, minimum..=1.0, &readout) {
                        let _ = self.set_console_cvar(cvar, &value.to_string());
                    }
                });
            }
            theme::row(ui, "Relative humidity", "Choose a percentage, or set zero to use local weather.", theme::Reset::None, |ui| {
                let mut humidity = settings.humidity;
                let readout = if humidity == 0.0 { "Auto".to_owned() } else { format!("{humidity:.0}%") };
                if theme::slider(ui, &mut humidity, 0.0..=100.0, &readout) {
                    let _ = self.set_console_cvar("s_echoFieldHumidity", &humidity.to_string());
                }
            });
            theme::row(ui, "Terrain scan radius", "Distance covered by terrain probes.", theme::Reset::None, |ui| {
                let mut range = settings.terrain_range as f32;
                let readout = format!("{range:.0} m");
                if theme::slider(ui, &mut range, 8.0..=32.0, &readout) {
                    let _ = self.set_console_cvar("s_echoFieldTerrainRange", &(range.round() as u32).to_string());
                }
            });
            for (title, cvar, mut mask, labels) in [
                ("Excitation types", "s_echoFieldExcitationMask", settings.excitation_mask,
                    &[(0, "Wind"), (1, "Foliage"), (2, "Grass"), (3, "Water"), (4, "Lava")][..]),
                ("Emitter types", "s_echoFieldEmitterMask", settings.emitter_mask,
                    &[(4, "Leaf rustle"), (5, "Grass"), (6, "Wind whistle"),
                    (7, "Flowing water"), (8, "Drips"), (9, "Rain"), (10, "Still water"), (11, "Lava"),
                    (12, "Cave sounds"), (13, "Cave drone"), (14, "Mechanical")][..]),
            ] {
                egui::CollapsingHeader::new(title).show(ui, |ui| {
                    for &(index, label) in labels {
                        let bit = 1 << index;
                        let mut checked = mask & bit != 0;
                        if ui.checkbox(&mut checked, label).changed() {
                            mask = if checked { mask | bit } else { mask & !bit };
                            let _ = self.set_console_cvar(cvar, &mask.to_string());
                        }
                    }
                });
            }
        });
    }
}
