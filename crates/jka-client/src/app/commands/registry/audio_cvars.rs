//! Audio cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

app_cvars! {
    APP_S_KHZ {
        runtime: CvarDef::new("s_khz", "0", "0, 11, 22, 44, 48",
            "Internal software mixer rate: 0 auto (44.1 kHz in both JKA and JK2), 11, 22, 44 or 48 kHz. Applied on snd_restart or new audio session; device rate remains independent.",
            CvarType::Enum(&["0", "11", "22", "44", "48"]), CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.audio.mix_khz.to_string()),
            |app, value| App::cvar_set_s_khz(app, APP_S_KHZ.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_khz, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                if let Ok(khz @ (0 | 11 | 22 | 44 | 48)) = value.parse::<u8>() {
                    settings.mix_khz = khz;
                }
            }),
            archive: Some((27359, |state| state.audio.mix_khz.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_khz(&mut self, _name: &str, value: &str) -> Result<(), String> {
                let khz = value.parse::<u8>().map_err(|_| "s_khz expects 0, 11, 22, 44 or 48".to_owned())?;
                if !matches!(khz, 0 | 11 | 22 | 44 | 48) {
                    return Err("s_khz expects 0, 11, 22, 44 or 48".to_owned());
                }
                if self.audio.mix_khz != khz {
                    self.audio.mix_khz = khz;
                    self.mark_config_dirty();
                    self.push_console_line("^3s_khz:^7 run snd_restart to apply to the current game mixer".to_owned());
                    self.publish_ui();
                }
                Ok(())
            }
        }]
    }
    APP_S_LOWLATENCY {
        runtime: CvarDef::new("s_lowLatency", "0", "0|1", "Keep as little sound queued at the device as it allows, so every sound is heard sooner (about 10 ms on a typical USB device). If the output runs dry it queues a little more by itself; if you hear crackle, turn this off. Restarts the sound system when changed.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::low_latency()),
            |app, value| App::cvar_set_s_lowlatency(app, APP_S_LOWLATENCY.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_lowlatency, None),
        config: CvarBinding {
            load_audio: Some(|_settings, _, value| jka_audio::audio::set_low_latency(parse_bool(value).unwrap_or(false))),
            archive: Some((27381, |_state| u8::from(jka_audio::audio::low_latency()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_lowlatency(&mut self, name: &str, value: &str) -> Result<(), String> {
                let on = Self::parse_cvar_bool(name, value)?;
                if on != jka_audio::audio::low_latency() {
                    jka_audio::audio::set_low_latency(on);
                    if self.game_session.as_ref().is_some_and(|session| session.sound_presenter.is_some()) {
                        self.restart_sound_subsystem();
                    }
                    self.mark_config_dirty();
                    self.publish_ui();
                }
                Ok(())
            }
        }]
    }
    APP_S_TRIMSILENCE {
        runtime: CvarDef::new("s_trimSilence", "250", "0..1000", "Cutoff in ms: skip the silence at the start of stock wav and mp3 sound effects when it is no longer than this, so they are heard sooner. Sounds with a longer silence play whole. 0 is off, as the original game; the default 250 covers nearly every stock effect. Loops, music and emotes are not changed.", CvarType::Int { min: 0, max: 1000 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Int(jka_audio::audio::trim_silence() as _),
            |app, value| App::cvar_set_s_trimsilence(app, APP_S_TRIMSILENCE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_trimsilence, None),
        config: CvarBinding {
            load_audio: Some(|_settings, _, value| jka_audio::audio::set_trim_silence(value.trim().parse().unwrap_or(250))),
            archive: Some((27382, |_state| jka_audio::audio::trim_silence().to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_trimsilence(&mut self, name: &str, value: &str) -> Result<(), String> {
                let ms = (Self::parse_cvar_finite(name, value)?.round().max(0.0) as u32).min(jka_audio::audio::TRIM_SILENCE_MAX);
                if ms != jka_audio::audio::trim_silence() {
                    jka_audio::audio::set_trim_silence(ms);
                    self.mark_config_dirty();
                    self.publish_ui();
                }
                Ok(())
            }
        }]
    }
    APP_S_WATERSOUNDS {
        runtime: CvarDef::new("s_waterSounds", "1", "0|1", "Enable enhanced water recordings and ambience. Off keeps stock water sounds.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.audio.water_sounds.enabled),
            |app, value| App::cvar_set_watersounds(app, APP_S_WATERSOUNDS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_watersounds, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| { settings.water_sounds.enabled = parse_bool(value).unwrap_or(settings.water_sounds.enabled); }),
            archive: Some((56000, |state| u8::from(state.audio.water_sounds.enabled).to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_watersounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.water_sounds.enabled = Self::parse_cvar_bool(name, value)?;
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_water_sound_settings(self.audio.water_sounds);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_OCEANAMBIENCEVOLUME {
        runtime: CvarDef::new("s_oceanAmbienceVolume", "1", "0..1", "Distant ocean surf ambience volume. With r_oceanType 5 also the open-sea wave and wind beds, mixed by the wind speed.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.water_sounds.ocean),
            |app, value| App::cvar_set_oceanambiencevolume(app, APP_S_OCEANAMBIENCEVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_oceanambiencevolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| { if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) { settings.water_sounds.ocean = level.clamp(0.0, 1.0); } }),
            archive: Some((56001, |state| format!("{:.3}", state.audio.water_sounds.ocean))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_oceanambiencevolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.water_sounds.ocean = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_water_sound_settings(self.audio.water_sounds);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_UNDERWATERAMBIENCEVOLUME {
        runtime: CvarDef::new("s_underwaterAmbienceVolume", "1", "0..1", "Underwater bubbles and wildlife call volume.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.water_sounds.underwater),
            |app, value| App::cvar_set_underwaterambiencevolume(app, APP_S_UNDERWATERAMBIENCEVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_underwaterambiencevolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| { if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) { settings.water_sounds.underwater = level.clamp(0.0, 1.0); } }),
            archive: Some((56002, |state| format!("{:.3}", state.audio.water_sounds.underwater))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_underwaterambiencevolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.water_sounds.underwater = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_water_sound_settings(self.audio.water_sounds);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_WATERMOVEMENTVOLUME {
        runtime: CvarDef::new("s_waterMovementVolume", "1", "0..1", "Swimming, splashes and animal movement volume.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.water_sounds.movement),
            |app, value| App::cvar_set_watermovementvolume(app, APP_S_WATERMOVEMENTVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_watermovementvolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| { if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) { settings.water_sounds.movement = level.clamp(0.0, 1.0); } }),
            archive: Some((56003, |state| format!("{:.3}", state.audio.water_sounds.movement))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_watermovementvolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.water_sounds.movement = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_water_sound_settings(self.audio.water_sounds);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_SHORELINESURFVOLUME {
        runtime: CvarDef::new("s_shorelineSurfVolume", "1", "0..1", "Lake and shallow coast lapping volume; reserved for dynamic surf as well.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.water_sounds.surf),
            |app, value| App::cvar_set_shorelinesurfvolume(app, APP_S_SHORELINESURFVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_shorelinesurfvolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| { if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) { settings.water_sounds.surf = level.clamp(0.0, 1.0); } }),
            archive: Some((56004, |state| format!("{:.3}", state.audio.water_sounds.surf))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_shorelinesurfvolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.water_sounds.surf = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_water_sound_settings(self.audio.water_sounds);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_RIVERVOLUME {
        runtime: CvarDef::new("s_riverVolume", "1", "0..1", "Simulation-driven river ambience; scaled by s_volume. Zero disables acoustic sampling and playback.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.river_volume),
            |app, value| App::cvar_set_s_rivervolume(app, APP_S_RIVERVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_rivervolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) {
                    settings.river_volume = level.clamp(0.0, 1.0);
                }
            }),
            archive: Some((27356, |state| format!("{:.3}", state.audio.river_volume))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_rivervolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.river_volume = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_river_volume(self.audio.river_volume);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_AMBIENTVOLUME {
        runtime: CvarDef::new("s_ambientVolume", "1", "0..1", "Level of the map's ambient sound sets (cg_ambientSounds: the worldspawn soundSet around you and local ambient emitters), scaled by s_volume. 0 silences them. Not in stock JKA.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.ambient_volume),
            |app, value| App::cvar_set_s_ambientvolume(app, APP_S_AMBIENTVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_ambientvolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) {
                    settings.ambient_volume = level.clamp(0.0, 1.0);
                }
            }),
            archive: Some((27357, |state| format!("{:.3}", state.audio.ambient_volume))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_ambientvolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.ambient_volume = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                    sound.set_ambient_volume(self.audio.ambient_volume);
                }
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_UNDERWATER {
        runtime: CvarDef::new("s_underwater", "2", "0..3",
            "Tidewater depth-dependent underwater gameplay audio: 0 off, 1/2/3 on (legacy values accepted; normalized to 2). Map music and UI are unaffected.",
            CvarType::Int { min: 0, max: 3 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.audio.underwater)),
            |app, value| App::cvar_set_s_underwater(app, APP_S_UNDERWATER.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_underwater, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| { settings.underwater = if int_in(value, 3).unwrap_or(settings.underwater) == 0 { 0 } else { 2 }; }),
            archive: Some((27355, |state| state.audio.underwater.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_underwater(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.underwater = if Self::parse_cvar_finite(name, value)?.clamp(0.0, 3.0) as u8 == 0 { 0 } else { 2 };
                self.apply_underwater_audio();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_VARIOMETERINPUT {
        runtime: CvarDef::new("s_variometerInput", "0", "0..1", "Variometer input: 0 horizontal acceleration, 1 strafehelper angle error (high = overshooting, low = undershooting).", CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.audio.variometer_input)),
            |app, value| App::cvar_set_s_variometerinput(app, APP_S_VARIOMETERINPUT.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_variometerinput, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| { settings.variometer_input = int_in(value, 1).unwrap_or(settings.variometer_input); }),
            archive: Some((27352, |state| state.audio.variometer_input.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_variometerinput(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.variometer_input = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0) as u8;
                self.update_variometer();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_VARIOMETERDEADZONE {
        runtime: CvarDef::new("s_variometerDeadZone", "0.5", "0..5", "Strafe-angle variometer dead zone: degrees either side of the strafehelper's optimal angle that stay silent.", CvarType::Float { min: 0.0, max: 5.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.variometer_dead_zone),
            |app, value| App::cvar_set_s_variometerdeadzone(app, APP_S_VARIOMETERDEADZONE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_variometerdeadzone, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| {
                if let Some(degrees) = value.parse::<f32>().ok().filter(|n| n.is_finite()) {
                    settings.variometer_dead_zone = degrees.clamp(0.0, 5.0);
                }
            }),
            archive: Some((27353, |state| format!("{:.2}", state.audio.variometer_dead_zone))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_variometerdeadzone(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.variometer_dead_zone = Self::parse_cvar_finite(name, value)?.clamp(0.0, 5.0);
                self.update_variometer();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_VARIOMETERSCALE {
        runtime: CvarDef::new("s_variometerScale", "1", "0.25..8", "Strafe-angle variometer sensitivity multiplier. 1 reaches the full tone range 15 degrees past the dead zone; 4 reaches it in under 4.", CvarType::Float { min: 0.25, max: 8.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.variometer_scale),
            |app, value| App::cvar_set_s_variometerscale(app, APP_S_VARIOMETERSCALE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_variometerscale, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| {
                if let Some(scale) = value.parse::<f32>().ok().filter(|n| n.is_finite()) {
                    settings.variometer_scale = scale.clamp(0.25, 8.0);
                }
            }),
            archive: Some((27354, |state| format!("{:.2}", state.audio.variometer_scale))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_variometerscale(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.variometer_scale = Self::parse_cvar_finite(name, value)?.clamp(0.25, 8.0);
                self.update_variometer();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_VARIOMETER {
        runtime: CvarDef::new("s_variometer", "0", "0|1", "Enable the horizontal acceleration variometer.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.audio.variometer),
            |app, value| App::cvar_set_s_variometer(app, APP_S_VARIOMETER.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_variometer, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| { settings.variometer = parse_bool(value).unwrap_or(settings.variometer); }),
            archive: Some((27349, |state| u8::from(state.audio.variometer).to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_variometer(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.variometer = Self::parse_cvar_bool(name, value)?;
                self.update_variometer();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_VARIOMETERVOLUME {
        runtime: CvarDef::new("s_variometerVolume", "0.35", "0..1", "Horizontal variometer volume, scaled by s_volume.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.audio.variometer_volume),
            |app, value| App::cvar_set_s_variometervolume(app, APP_S_VARIOMETERVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_variometervolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| {
                if let Some(level) = value.parse::<f32>().ok().filter(|n| n.is_finite()) {
                    settings.variometer_volume = level.clamp(0.0, 1.0);
                }
            }),
            archive: Some((27350, |state| format!("{:.3}", state.audio.variometer_volume))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_variometervolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.variometer_volume = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                self.update_variometer();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_VARIOMETERSTYLE {
        runtime: CvarDef::new("s_variometerStyle", "0", "0..2", "Variometer sound: 0 Classic, 1 BeatDrop-inspired note pairs, 2 Continuous pitch.", CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.audio.variometer_style)),
            |app, value| App::cvar_set_s_variometerstyle(app, APP_S_VARIOMETERSTYLE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_variometerstyle, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| { settings.variometer_style = int_in(value, 2).unwrap_or(settings.variometer_style); }),
            archive: Some((27351, |state| state.audio.variometer_style.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_variometerstyle(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.variometer_style = Self::parse_cvar_finite(name, value)?.clamp(0.0, 2.0) as u8;
                self.update_variometer();
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_S_EMOTEMUSICVOLUME {
        runtime: CvarDef::new("s_emoteMusicVolume", "0.5", "0..1", "Emote music level, independent of game effects and map music.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.audio.emote_music_volume)),
            |app, value| App::cvar_set_s_emotemusicvolume(app, APP_S_EMOTEMUSICVOLUME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_s_emotemusicvolume, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| { if let Some(level)=value.parse::<f32>().ok().filter(|n|n.is_finite()){settings.emote_music_volume=level.clamp(0.,1.);} }),
            archive: Some((27348, |state| format!("{:.3}", state.audio.emote_music_volume))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_s_emotemusicvolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.emote_music_volume=Self::parse_cvar_finite(name,value)?.clamp(0.,1.);
                self.apply_audio_mix();self.mark_config_dirty();self.publish_ui();Ok(())
            }
        }]
    }
    APP_CG_AMBIENTSOUNDS {
        runtime: CvarDef::new("cg_ambientSounds", "", "0..1", "Level ambience from the map's sound sets (worldspawn soundSet and local ambient entities).", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_ambientsounds(app)), |app, value| App::cvar_set_cg_ambientsounds(app, APP_CG_AMBIENTSOUNDS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_ambientsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.ambient = parse_bool(value).unwrap_or(settings.game.ambient)
                    }
                }),
                archive: Some((404, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.game.ambient))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_ambientsounds(&self) -> String {
                    bool_value(self.audio.game.ambient)
                }
                fn cvar_set_cg_ambientsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.ambient = Self::parse_cvar_bool(name, value)?;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_AUTOSWITCH {
        runtime: CvarDef::new("cg_autoSwitch", "", "0..2", "Weapon pickup/empty auto switch: 0 never, 1 to a better safe weapon (no rocket/thermal/mines), 2 to any better weapon.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_autoswitch(app)), |app, value| App::cvar_set_cg_autoswitch(app, APP_CG_AUTOSWITCH.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_autoswitch, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.auto_switch = int_in(value, 2).unwrap_or(settings.game.auto_switch)
                    }
                }),
                archive: Some((406, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.auto_switch)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_autoswitch(&self) -> String {
                    self.audio.game.auto_switch.to_string()
                }
                fn cvar_set_cg_autoswitch(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.auto_switch =
                            Self::parse_cvar_finite(name, value)?.clamp(0.0, 2.0) as u8;
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_BLOOD {
        runtime: CvarDef::new("cg_blood", "0", "0|1|2|3", "0: no blood (legacy marks); 1: Ninja blood, SkinGore, skull/brain on gib events; 2: same blood and complete jaPRO gib models, with Ninja blood instead of legacy gib decals; 3: dynamic gibs from the actual Ghoul2 player model.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_blood(app)), |app, value| App::cvar_set_cg_blood(app, APP_CG_BLOOD.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_blood, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.game.blood = int_in(value, 3).unwrap_or(settings.game.blood)
                }),
                archive: Some((405, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.blood)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_blood(&self) -> String {
                    self.audio.game.blood.to_string()
                }
                fn cvar_set_cg_blood(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let blood = Self::parse_cvar_finite(name, value)?.clamp(0.0, 3.0) as u8;
                    if self.audio.game.blood != blood {
                        self.audio.game.blood = blood;
                        crate::ninja_blood::set_enabled(blood != 0);
                        if let Some(session) = &mut self.game_session {
                            if let Err(error) = session.weapon_fx.reload_blood_assets(&self.base, self.game.as_deref()) {
                                self.push_console_line(format!("^3[BLOOD]^7 {error}"));
                            }
                        }
                    }
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_CHATSOUNDS {
        runtime: CvarDef::new("cg_chatSounds", "", "0..2", "Beep on incoming chat: 0 silent, 1 the legacy talk beep, 2 distinct beeps for private messages and team chat (jaPRO).", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_chatsounds(app)), |app, value| App::cvar_set_cg_chatsounds(app, APP_CG_CHATSOUNDS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_chatsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.chat_sounds = int_in(value, 2).unwrap_or(settings.game.chat_sounds)
                    }
                }),
                archive: Some((410, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.chat_sounds)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_chatsounds(&self) -> String {
                    self.audio.game.chat_sounds.to_string()
                }
                fn cvar_set_cg_chatsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.chat_sounds =
                            Self::parse_cvar_finite(name, value)?.clamp(0.0, 2.0) as u8;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_DRAWREWARDS {
        runtime: CvarDef::new(
                "cg_drawRewards",
                "",
                "0..2",
                "JKA award medals: 0 off, 1 JKA voice/medals, 2 Quake 3 variants where available.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_drawrewards(app)),
                |app, value| {
                    App::cvar_set_cg_drawrewards(app, APP_CG_DRAWREWARDS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_cg_drawrewards, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.draw_rewards = int_in(value, 2).unwrap_or(settings.game.draw_rewards)
                    }
                }),
                archive: Some((401, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.draw_rewards)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_drawrewards(&self) -> String {
                    self.audio.game.draw_rewards.to_string()
                }
                fn cvar_set_cg_drawrewards(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 2.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.draw_rewards = level;
                    if let Some(session) = &mut self.game_session {
                        session.reward_active = None;
                        session.reward_queue.clear();
                    }
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_DUELMUSIC {
        runtime: CvarDef::new(
                "cg_duelMusic",
                "",
                "0..1",
                "jaPRO: play the duel music track while you are in a duel.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_duelmusic(app)),
                |app, value| {
                    App::cvar_set_cg_duelmusic(app, APP_CG_DUELMUSIC.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_cg_duelmusic, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.duel_music = parse_bool(value).unwrap_or(settings.game.duel_music)
                    }
                }),
                archive: Some((403, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.game.duel_music))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_duelmusic(&self) -> String {
                    bool_value(self.audio.game.duel_music)
                }
                fn cvar_set_cg_duelmusic(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.duel_music = Self::parse_cvar_bool(name, value)?;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_DUELSOUNDS {
        runtime: CvarDef::new(
                "cg_duelSounds",
                "",
                "0..3",
                "jaPRO duel start: 0 off, 1 sound and text, 2 sound only, 3 text only.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_duelsounds(app)),
                |app, value| {
                    App::cvar_set_cg_duelsounds(app, APP_CG_DUELSOUNDS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_cg_duelsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.game.duel = int_in(value, 3).unwrap_or(settings.game.duel)
                }),
                archive: Some((398, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.duel)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_duelsounds(&self) -> String {
                    self.audio.game.duel.to_string()
                }
                fn cvar_set_cg_duelsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 3.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.duel = level;
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_FOOTSTEPS {
        runtime: CvarDef::new("cg_footsteps", "", "0..4", "Player footsteps (jaPRO): 0 off, 1 sounds, 2 sounds and material effects (sand, mud, snow, gravel dust), 3+ same (footprints are controlled separately by r_footprints), 4 debugging.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_footsteps(app)), |app, value| App::cvar_set_cg_footsteps(app, APP_CG_FOOTSTEPS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_footsteps, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.footsteps = int_in(value, 4).unwrap_or(settings.game.footsteps)
                    }
                }),
                archive: Some((411, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.footsteps)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_footsteps(&self) -> String {
                    self.audio.game.footsteps.to_string()
                }
                fn cvar_set_cg_footsteps(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, 4.0) as u8;
                        self.audio.game.footsteps = level;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_FOOTSTEPTRACE {
        runtime: CvarDef::new("cg_footstepTrace", "0", "0|1", "JKA-only ground-trace A/B: 0 default BSP/world-only footsteps, 1 entity-aware CG_Trace (movers/doors). JK2 always uses MVSDK entity-aware CG_Trace regardless of this setting (compare with cg_footstepDebug 3). Live and not archived.", CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.audio.game.footstep_trace),
            |app, value| App::cvar_set_cg_footsteptrace(app, APP_CG_FOOTSTEPTRACE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_cg_footsteptrace, None),
        config: CvarBinding::NONE,
        implementations: [impl App {
            fn cvar_set_cg_footsteptrace(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.audio.game.footstep_trace = Self::parse_cvar_bool(name, value)?;
                self.apply_game_sounds();
                Ok(())
            }
        }]
    }

    APP_CG_GHOUL2MARKS {
        runtime: CvarDef::new("cg_ghoul2Marks", "", "0..64", "Legacy burn marks kept per player model when cg_blood is 0 (0 disables). Requires GPU Ghoul2 skinning.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_ghoul2marks(app)), |app, value| App::cvar_set_cg_ghoul2marks(app, APP_CG_GHOUL2MARKS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_ghoul2marks, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.g2_marks = int_in(value, 64).unwrap_or(settings.game.g2_marks)
                    }
                }),
                archive: Some((408, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.g2_marks)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_ghoul2marks(&self) -> String {
                    self.audio.game.g2_marks.to_string()
                }
                fn cvar_set_cg_ghoul2marks(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.g2_marks =
                            Self::parse_cvar_finite(name, value)?.clamp(0.0, 64.0) as u8;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_HITSOUNDS {
        runtime: CvarDef::new("cg_hitsounds", "", "0..6", "jaPRO hit feedback: 1-4 pick a hit sound (needs the jaPRO sound/effects/hitsound assets), 5 plain saber hit, 6 any saber hit variant.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_hitsounds(app)), |app, value| App::cvar_set_cg_hitsounds(app, APP_CG_HITSOUNDS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_hitsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.game.hit = int_in(value, 6).unwrap_or(settings.game.hit)
                }),
                archive: Some((402, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.hit)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_hitsounds(&self) -> String {
                    self.audio.game.hit.to_string()
                }
                fn cvar_set_cg_hitsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 6.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.hit = level;
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_JUMPSOUNDS {
        runtime: CvarDef::new("cg_jumpSounds", "", "0..3", "jaPRO jump voice: 0 off, 1 everyone, 2 other players only, 3 only you (jaPRO itself defaults to 0).", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_jumpsounds(app)), |app, value| App::cvar_set_cg_jumpsounds(app, APP_CG_JUMPSOUNDS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_jumpsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.game.jump = int_in(value, 3).unwrap_or(settings.game.jump)
                }),
                archive: Some((395, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.jump)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_jumpsounds(&self) -> String {
                    self.audio.game.jump.to_string()
                }
                fn cvar_set_cg_jumpsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 3.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.jump = level;
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_KILLMESSAGE {
        runtime: CvarDef::new("cg_killMessage", "", "0..3", "Kill center-print: 0 off, 1 normal with FFA place/score, 2 kill only, 3 higher on screen.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_killmessage(app)), |app, value| App::cvar_set_cg_killmessage(app, APP_CG_KILLMESSAGE.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_killmessage, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.kill_message = int_in(value, 3).unwrap_or(settings.game.kill_message)
                    }
                }),
                archive: Some((400, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.kill_message)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_killmessage(&self) -> String {
                    self.audio.game.kill_message.to_string()
                }
                fn cvar_set_cg_killmessage(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 3.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.kill_message = level;
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_KILLSOUNDS {
        runtime: CvarDef::new("cg_killSounds", "", "0..2", "jaPRO frag sound when you kill: 1 always, 2 with a mid-air variant (needs the jaPRO sound/frag assets).", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_cg_killsounds(app)), |app, value| App::cvar_set_cg_killsounds(app, APP_CG_KILLSOUNDS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_cg_killsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.game.kill = int_in(value, 2).unwrap_or(settings.game.kill)
                }),
                archive: Some((399, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.kill)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_killsounds(&self) -> String {
                    self.audio.game.kill.to_string()
                }
                fn cvar_set_cg_killsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 2.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.kill = level;
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_NOTAUNT {
        runtime: CvarDef::new(
                "cg_noTaunt",
                "",
                "0..1",
                "jaPRO: silence taunt voice lines.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_notaunt(app)),
                |app, value| App::cvar_set_cg_notaunt(app, APP_CG_NOTAUNT.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_cg_notaunt, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.no_taunt = parse_bool(value).unwrap_or(settings.game.no_taunt)
                    }
                }),
                archive: Some((397, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.game.no_taunt))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_notaunt(&self) -> String {
                    bool_value(self.audio.game.no_taunt)
                }
                fn cvar_set_cg_notaunt(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.no_taunt = Self::parse_cvar_bool(name, value)?;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_RACESOUNDS {
        runtime: CvarDef::new(
                "cg_raceSounds",
                "",
                "0..255",
                "jaPRO race mode sound bit mask; bit 1 keeps the race start-trigger sound.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_racesounds(app)),
                |app, value| {
                    App::cvar_set_cg_racesounds(app, APP_CG_RACESOUNDS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_cg_racesounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.race_sounds = int_in(value, 255).unwrap_or(settings.game.race_sounds)
                    }
                }),
                archive: Some((409, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.race_sounds)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_racesounds(&self) -> String {
                    self.audio.game.race_sounds.to_string()
                }
                fn cvar_set_cg_racesounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.race_sounds =
                            Self::parse_cvar_finite(name, value)?.clamp(0.0, 255.0) as u8;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_ROLLSOUNDS {
        runtime: CvarDef::new(
                "cg_rollSounds",
                "",
                "0..3",
                "jaPRO roll voice: 0 off, 1 everyone, 2 other players only, 3 only you.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_rollsounds(app)),
                |app, value| {
                    App::cvar_set_cg_rollsounds(app, APP_CG_ROLLSOUNDS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_cg_rollsounds, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.game.roll = int_in(value, 3).unwrap_or(settings.game.roll)
                }),
                archive: Some((396, |state| {
                    let audio = state.audio;
                    format!("{}", audio.game.roll)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_rollsounds(&self) -> String {
                    self.audio.game.roll.to_string()
                }
                fn cvar_set_cg_rollsounds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let max = 3.0;
                    let level = Self::parse_cvar_finite(name, value)?.clamp(0.0, max) as u8;
                    self.audio.game.roll = level;
                    self.apply_game_sounds();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_CG_SCOREPLUMS {
        runtime: CvarDef::new(
                "cg_scorePlums",
                "",
                "0..1",
                "Floating score numbers where you score (kills, captures).",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_cg_scoreplums(app)),
                |app, value| {
                    App::cvar_set_cg_scoreplums(app, APP_CG_SCOREPLUMS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_cg_scoreplums, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.game.score_plums = parse_bool(value).unwrap_or(settings.game.score_plums)
                    }
                }),
                archive: Some((407, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.game.score_plums))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_cg_scoreplums(&self) -> String {
                    bool_value(self.audio.game.score_plums)
                }
                fn cvar_set_cg_scoreplums(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.game.score_plums = Self::parse_cvar_bool(name, value)?;
                        self.apply_game_sounds();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_MUSICVOLUME {
        runtime: CvarDef::new(
                "s_musicvolume",
                "",
                "0..1",
                "OpenJK background music volume (level music and the duel track).",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_musicvolume(app)),
                |app, value| {
                    App::cvar_set_s_musicvolume(app, APP_S_MUSICVOLUME.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_s_musicvolume, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    let finite = || {
                        value
                            .parse::<f32>()
                            .ok()
                            .filter(|number| number.is_finite())
                    };
                    {
                        settings.music_volume = finite().unwrap_or(settings.music_volume).clamp(0.0, 1.0)
                    }
                }),
                archive: Some((389, |state| {
                    let audio = state.audio;
                    format!("{:.3}", audio.music_volume)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_musicvolume(&self) -> String {
                    format!("{:.3}", self.audio.music_volume)
                }
                fn cvar_set_s_musicvolume(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.music_volume = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                        self.apply_audio_mix();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_MUTEWHENUNFOCUSED {
        runtime: CvarDef::new(
                "s_muteWhenUnfocused",
                "",
                "0..1",
                "Mute game and voice audio while the game window is unfocused.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_mutewhenunfocused(app)),
                |app, value| {
                    App::cvar_set_s_mutewhenunfocused(
                        app,
                        APP_S_MUTEWHENUNFOCUSED.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_s_mutewhenunfocused, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.mute_when_unfocused =
                            parse_bool(value).unwrap_or(settings.mute_when_unfocused)
                    }
                }),
                archive: Some((391, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.mute_when_unfocused))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_mutewhenunfocused(&self) -> String {
                    bool_value(self.audio.mute_when_unfocused)
                }
                fn cvar_set_s_mutewhenunfocused(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.mute_when_unfocused = Self::parse_cvar_bool(name, value)?;
                        self.apply_audio_mix();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_SEPARATION {
        runtime: CvarDef::new(
                "s_separation",
                "",
                "0..1",
                "OpenJK stereo separation used by positional sound.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_separation(app)),
                |app, value| {
                    App::cvar_set_s_separation(app, APP_S_SEPARATION.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_s_separation, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    let finite = || {
                        value
                            .parse::<f32>()
                            .ok()
                            .filter(|number| number.is_finite())
                    };
                    {
                        settings.separation = finite().unwrap_or(settings.separation).clamp(0.0, 1.0)
                    }
                }),
                archive: Some((390, |state| {
                    let audio = state.audio;
                    format!("{:.3}", audio.separation)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_separation(&self) -> String {
                    format!("{:.3}", self.audio.separation)
                }
                fn cvar_set_s_separation(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.separation = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                        self.apply_audio_mix();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_POSITIONALAUDIO {
        runtime: CvarDef::new(
            "s_positionalAudio", "0", "0..5",
            "The acoustics engine for positional sounds. 0 Vanilla (OpenJK panning), 1 EAX (authored .eal reverb when s_acousticData permits, or s_ealFallback), 2 Steam Audio (HRTF, walls, paths, room reflections), 3 Echofield (BSP acoustics), 4 Vercidium 3D (Windows x64, optional native SDK, static BSP muffling and reverb), 5 Sauerract (baked voxel reverb, source occlusion, A* sound propagation). The Echofield soundscape (s_echoFieldEnhancements) is an add-on under any of them. Changes apply live.",
            CvarType::Int { min: 0, max: 5 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.audio.positional_audio.index())),
            |app, value| App::cvar_set_s_positionalaudio(app, APP_S_POSITIONALAUDIO.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_s_positionalaudio, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                if let Some(mode) = value.trim().parse::<i64>().ok().and_then(jka_audio::audio::PositionalAudio::from_index) {
                    settings.positional_audio = mode;
                }
            }),
            archive: Some((392, |state| state.audio.positional_audio.index().to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_s_positionalaudio(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let index = Self::parse_cvar_finite(name, value)?;
                    let mode = (index.fract() == 0.0)
                        .then(|| jka_audio::audio::PositionalAudio::from_index(index as i64))
                        .flatten()
                        .ok_or_else(|| format!("{name} must be 0 (Vanilla), 1 (EAX), 2 (Steam Audio), 3 (Echofield), 4 (Vercidium) or 5 (Sauerract)"))?;
                    self.audio.positional_audio = mode;
                    self.apply_positional_audio();
                    Ok(())
                }
            }
        ]
    }

    APP_S_VERCIDIUM_STRONGER_OBSTRUCTION {
        runtime: CvarDef::new(
            "s_vercidiumStrongerObstruction", "0", "0|1",
            "Vercidium 3D obstruction strength. 0 uses the SDK defaults. 1 requires more ray energy for sounds around corners or through walls to reach full volume. Changes apply live.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.audio.vercidium_stronger_obstruction),
            |app, value| App::cvar_set_vercidium_stronger_obstruction(app, APP_S_VERCIDIUM_STRONGER_OBSTRUCTION.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_vercidium_stronger_obstruction, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                if let Some(enabled) = parse_bool(value) {
                    settings.vercidium_stronger_obstruction = enabled;
                }
            }),
            archive: Some((37214, |state| u8::from(state.audio.vercidium_stronger_obstruction).to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_vercidium_stronger_obstruction(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.audio.vercidium_stronger_obstruction = enabled;
                    jka_audio::eal_worker::set_vercidium_stronger_obstruction(enabled);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_S_ACOUSTICDATA {
        runtime: CvarDef::new(
            "s_acousticData", "1", "0|1",
            "0 BSP only, 1 BSP + EAL when available. EAX uses authored rendering. EchoField uses authored reverb and propagation hints. Steam Audio uses authored room, obstruction, routes and probe guidance. Vercidium uses authored listener reverb with SDK obstruction. Runtime changes are live. Steam bake selection requires map reload.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.audio.acoustic_data_eal),
            |app, value| App::cvar_set_s_acousticdata(app, APP_S_ACOUSTICDATA.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_s_acousticdata, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                settings.acoustic_data_eal = parse_bool(value).unwrap_or(settings.acoustic_data_eal);
            }),
            archive: Some((37213, |state| u8::from(state.audio.acoustic_data_eal).to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_s_acousticdata(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.audio.acoustic_data_eal = Self::parse_cvar_bool(name, value)?;
                    self.apply_positional_audio();
                    Ok(())
                }
            }
        ]
    }

    APP_S_EALFALLBACK {
        runtime: CvarDef::new(
            "s_ealFallback", "1", "0..2",
            "With s_positionalAudio 1 (EAX), what BSP-only mode or a map without an authored .eal file gets: 0 no reverb, 1 Echofield (reverb from the map's walls), 2 Steam Audio (its scene is prepared only on such maps). Changes apply live.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.audio.eal_fallback.index())),
            |app, value| App::cvar_set_s_ealfallback(app, APP_S_EALFALLBACK.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_s_ealfallback, None),
        config: CvarBinding {
            load_audio: Some(|settings, _, value| {
                if let Some(fallback) = value.trim().parse::<i64>().ok().and_then(jka_audio::audio::EalFallback::from_index) {
                    settings.eal_fallback = fallback;
                }
            }),
            archive: Some((430, |state| state.audio.eal_fallback.index().to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_s_ealfallback(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let index = Self::parse_cvar_finite(name, value)?;
                    let fallback = (index.fract() == 0.0)
                        .then(|| jka_audio::audio::EalFallback::from_index(index as i64))
                        .flatten()
                        .ok_or_else(|| format!("{name} must be 0 (off), 1 (Echofield) or 2 (Steam)"))?;
                    self.audio.eal_fallback = fallback;
                    self.apply_positional_audio();
                    Ok(())
                }
            }
        ]
    }

    APP_S_LATENCYTRACE {
        runtime: CvarDef::new("s_latencyTrace", "0", "0|1", "Log how long each started sound takes, in milliseconds: from the button press or the snapshot to the play call, on to the mixer, and to the end of the device buffer. Driver and hardware delay come on top. Not archived.", CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |_app: &App| CvarValue::Bool(crate::audio::latency::enabled()),
            |_app, value| {
                let CvarValue::Bool(on) = value else { unreachable!() };
                crate::audio::latency::set_enabled(on);
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_S_EALDEBUG {
        runtime: CvarDef::new(
                "s_ealDebug", "0", "0..9",
                "EAL transport: 0 normal EAX with callback PCM (legacy queue fallback if unsupported), 1 direct PCM (no OpenAL), 2 OpenAL dry, 3 cached EAX, 4 OpenAL non-spatial, 5 queue tone, 6 queue double preroll, 7 EAX callback, 8 callback tone, 9 original queue-based EAX (A/B only). Not archived.",
                CvarType::Int { min: 0, max: 9 }, CvarFlags::NONE, LatchScope::None,
                |app: &App| CvarValue::Int(i32::from(app.audio.eal_debug_mode)),
                |app, value| App::cvar_set_s_ealdebug(app, APP_S_EALDEBUG.entry.name, &value.to_string()),
            ).with_text_setter(App::cvar_set_s_ealdebug, None),
        config: CvarBinding::NONE,
        implementations: [
            impl App {
                fn cvar_set_s_ealdebug(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = Self::parse_cvar_finite(name, value)?;
                    if mode.fract() != 0.0 || !(0.0..=9.0).contains(&mode) {
                        return Err(format!("{name} must be an integer from 0 through 9"));
                    }
                    self.audio.eal_debug_mode = mode as u8;
                    if let Some(sound) = self.game_session.as_mut()
                        .and_then(|session| session.sound_presenter.as_mut()) {
                        sound.set_eal_debug_mode(mode as u8);
                    }
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_S_EALHRTF {
        runtime: CvarDef::new(
                "s_ealHrtf", "0", "0..1",
                "OpenAL Soft headphone HRTF for EAL, Echofield and Vercidium 3D. Independent of Steam Audio HRTF. Updates live.",
                CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_ealhrtf(app)),
                |app, value| App::cvar_set_s_ealhrtf(app, APP_S_EALHRTF.entry.name, &value.to_string()),
            ).with_text_setter(App::cvar_set_s_ealhrtf, None),
        config: CvarBinding {
            load_audio: Some(|settings, _name, value| {
                settings.eal_hrtf = parse_bool(value).unwrap_or(settings.eal_hrtf);
            }),
            archive: Some((431, |state| format!("{}", u8::from(state.audio.eal_hrtf)))),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_s_ealhrtf(&self) -> String { bool_value(self.audio.eal_hrtf) }
                fn cvar_set_s_ealhrtf(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.audio.eal_hrtf = enabled;
                    if let Some(sound) = self.game_session.as_mut()
                        .and_then(|session| session.sound_presenter.as_mut()) {
                        sound.set_eal_hrtf_enabled(enabled);
                    }
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_S_STEAMAUDIOBINAURAL {
        runtime: CvarDef::new(
                "s_steamAudioBinaural",
                "",
                "custom",
                "Controls s_steamAudioBinaural.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_steamaudiobinaural(app)),
                |app, value| {
                    App::cvar_set_s_steamaudiobinaural(
                        app,
                        APP_S_STEAMAUDIOBINAURAL.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_s_steamaudiobinaural, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.steam_audio_binaural =
                            parse_bool(value).unwrap_or(settings.steam_audio_binaural)
                    }
                }),
                archive: Some((393, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.steam_audio_binaural))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_steamaudiobinaural(&self) -> String {
                    bool_value(self.audio.steam_audio_binaural)
                }
                fn cvar_set_s_steamaudiobinaural(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let enabled = Self::parse_cvar_bool(name, value)?;
                        self.audio.steam_audio_binaural = enabled;
                        if let Some(sound) = self
                            .game_session
                            .as_mut()
                            .and_then(|session| session.sound_presenter.as_mut())
                        {
                            sound.set_steam_audio_binaural_enabled(enabled);
                        }
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_STEAMAUDIOHRTFINTERPOLATION {
        runtime: CvarDef::new(
                "s_steamAudioHrtfInterpolation",
                "",
                "nearest|bilinear",
                "Steam Audio HRTF direction interpolation: nearest (fast default) or bilinear (smoother, more audio-thread CPU).",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_steamaudiohrtfinterpolation(app)),
                |app, value| {
                    App::cvar_set_s_steamaudiohrtfinterpolation(
                        app,
                        APP_S_STEAMAUDIOHRTFINTERPOLATION.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_s_steamaudiohrtfinterpolation, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    settings.steam_audio_hrtf_interpolation =
                        match value.trim().to_ascii_lowercase().as_str() {
                            "1" | "bilinear" => 1,
                            "0" | "nearest" => 0,
                            _ => settings.steam_audio_hrtf_interpolation,
                        };
                }),
                archive: Some((394, |state| {
                    let audio = state.audio;
                    match audio.steam_audio_hrtf_interpolation {
                        1 => "bilinear".to_owned(),
                        _ => "nearest".to_owned(),
                    }
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_steamaudiohrtfinterpolation(&self) -> String {
                    match self.audio.steam_audio_hrtf_interpolation {
                        1 => "bilinear",
                        _ => "nearest",
                    }.to_owned()
                }
                fn cvar_set_s_steamaudiohrtfinterpolation(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    let interpolation = match value.trim().to_ascii_lowercase().as_str() {
                        "0" | "nearest" => 0,
                        "1" | "bilinear" => 1,
                        _ => return Err(format!("{name}: expected nearest|bilinear (or 0|1)")),
                    };
                    self.audio.steam_audio_hrtf_interpolation = interpolation;
                    if let Some(sound) = self
                        .game_session
                        .as_mut()
                        .and_then(|session| session.sound_presenter.as_mut())
                    {
                        sound.set_steam_audio_hrtf_interpolation(interpolation);
                    }
                    println!(
                        "Steam Audio HRTF interpolation: {} (live)",
                        if interpolation == 1 { "bilinear" } else { "nearest" },
                    );
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_S_STEAMAUDIOENVIRONMENTAL {
        runtime: CvarDef::new(
                "s_steamAudioEnvironmental",
                "",
                "custom",
                "Controls s_steamAudioEnvironmental.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_steamaudioenvironmental(app)),
                |app, value| {
                    App::cvar_set_s_steamaudioenvironmental(
                        app,
                        APP_S_STEAMAUDIOENVIRONMENTAL.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_s_steamaudioenvironmental, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    {
                        settings.steam_audio_environmental =
                            parse_bool(value).unwrap_or(settings.steam_audio_environmental)
                    }
                }),
                archive: Some((394, |state| {
                    let audio = state.audio;
                    format!("{}", u8::from(audio.steam_audio_environmental))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_steamaudioenvironmental(&self) -> String {
                    bool_value(self.audio.steam_audio_environmental)
                }
                fn cvar_set_s_steamaudioenvironmental(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        let enabled = Self::parse_cvar_bool(name, value)?;
                        self.audio.steam_audio_environmental = enabled;
                        if let Some(sound) = self
                            .game_session
                            .as_mut()
                            .and_then(|session| session.sound_presenter.as_mut())
                        {
                            sound.set_steam_audio_environmental_enabled(enabled);
                        }
                        println!(
                            "Steam Audio environmental acoustics: {} (live direct occlusion/transmission; no map reload or rebake required)",
                            if enabled { "enabled" } else { "disabled" },
                        );
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_VOLUME {
        runtime: CvarDef::new(
                "s_volume",
                "",
                "0..1",
                "OpenJK game/effects volume.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_volume(app)),
                |app, value| App::cvar_set_s_volume(app, APP_S_VOLUME.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_s_volume, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    let finite = || {
                        value
                            .parse::<f32>()
                            .ok()
                            .filter(|number| number.is_finite())
                    };
                    {
                        settings.effects_volume =
                            finite().unwrap_or(settings.effects_volume).clamp(0.0, 1.0)
                    }
                }),
                archive: Some((387, |state| {
                    let audio = state.audio;
                    format!("{:.3}", audio.effects_volume)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_volume(&self) -> String {
                    format!("{:.3}", self.audio.effects_volume)
                }
                fn cvar_set_s_volume(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.effects_volume = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                        self.apply_audio_mix();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_S_VOLUMEVOICE {
        runtime: CvarDef::new(
                "s_volumeVoice",
                "",
                "0..1",
                "OpenJK voice-channel volume.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_s_volumevoice(app)),
                |app, value| {
                    App::cvar_set_s_volumevoice(app, APP_S_VOLUMEVOICE.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_s_volumevoice, None),
        config: CvarBinding {
                load_audio: Some(|settings, _name, value| {
                    let finite = || {
                        value
                            .parse::<f32>()
                            .ok()
                            .filter(|number| number.is_finite())
                    };
                    {
                        settings.voice_volume = finite().unwrap_or(settings.voice_volume).clamp(0.0, 1.0)
                    }
                }),
                archive: Some((388, |state| {
                    let audio = state.audio;
                    format!("{:.3}", audio.voice_volume)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_s_volumevoice(&self) -> String {
                    format!("{:.3}", self.audio.voice_volume)
                }
                fn cvar_set_s_volumevoice(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.audio.voice_volume = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                        self.apply_audio_mix();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }
    APP_S_STEAMAUDIO_EALREVERB {
        runtime: CvarDef::new("s_steamAudioEalReverb", "1", "0|1", "Authored EAL decay replaces Steam room reflections (parametric approximation).", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::eal_reverb()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_EALREVERB.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37230, |_state| u8::from(jka_audio::audio::steam_room::eal_reverb()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_EALOBSTRUCTION {
        runtime: CvarDef::new("s_steamAudioEalObstruction", "1", "0|1", "Use EAL obstruction as an attenuation ceiling without double-counting native walls.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::eal_obstruction()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_EALOBSTRUCTION.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37231, |_state| u8::from(jka_audio::audio::steam_room::eal_obstruction()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_EALPATHS {
        runtime: CvarDef::new("s_steamAudioEalPaths", "1", "0|1", "Prefer live-validated authored aperture/diffraction routes; fall back to native pathing.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::eal_paths()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_EALPATHS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37232, |_state| u8::from(jka_audio::audio::steam_room::eal_paths()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_EALPROBES {
        runtime: CvarDef::new("s_steamAudioEalProbes", "1", "0|1", "Add EAL-guided bake probes within the existing cap. Reload map to switch bake.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::eal_probes()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_EALPROBES.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37233, |_state| u8::from(jka_audio::audio::steam_room::eal_probes()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_REFLECTIONS {
        runtime: CvarDef::new("s_steamAudioReflections", "1", "0|1", "Steam Audio room reverb: rays from the listener are traced through the level each pass and every positional sound rings with the room it is heard in.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::reflections()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_REFLECTIONS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37201, |_state| u8::from(jka_audio::audio::steam_room::reflections()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_REVERB {
        runtime: CvarDef::new("s_steamAudioReverb", "4", "0..4", "How loud the Steam Audio room reverb is. Default 4 (realism-tested); 1 is the original level.", CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Float(jka_audio::audio::steam_room::reverb_gain()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_REVERB.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37202, |_state| format!("{:.2}", jka_audio::audio::steam_room::reverb_gain()))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_RAYS {
        runtime: CvarDef::new("s_steamAudioRays", "2048", "256..8192", "Rays of a Steam Audio reflection pass. The simulator is made for exactly this many (fewer would cover one side of the listener only), so a change restarts the room acoustics.", CvarType::Int { min: 256, max: 8192 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Int(jka_audio::audio::steam_room::rays() as i32),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_RAYS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37203, |_state| jka_audio::audio::steam_room::rays().to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_REVERB_SECONDS {
        runtime: CvarDef::new("s_steamAudioReverbSeconds", "3", "0.5..8", "How long a room can ring with Steam Audio (seconds of simulated reverb). Default 3; 1.5 is the original tail; large hard rooms really ring longer. Convolution cost grows with it, and a change restarts the room acoustics. The baked echo mode (s_steamAudioEcho) keeps 1.5.", CvarType::Float { min: 0.5, max: 8.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Float(jka_audio::audio::steam_room::reverb_seconds()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_REVERB_SECONDS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37215, |_state| format!("{:.2}", jka_audio::audio::steam_room::reverb_seconds()))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_BOUNCES {
        runtime: CvarDef::new("s_steamAudioBounces", "64", "1..128", "How often a Steam Audio reflection ray is followed off a wall. Fewer cut the tail of a large room: 16 ends a large concrete hall's reverb after well under a second; 64+ lets it ring as long as a real one, at more simulation CPU.", CvarType::Int { min: 1, max: 128 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Int(jka_audio::audio::steam_room::bounces() as i32),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_BOUNCES.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37204, |_state| jka_audio::audio::steam_room::bounces().to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_PATHS {
        runtime: CvarDef::new("s_steamAudioPaths", "1", "0|1", "Steam Audio sound round corners: a sound the walls hide arrives along the baked probe paths of the level, from the direction of the last corner. Needs the map's path bake.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::paths()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_PATHS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37205, |_state| u8::from(jka_audio::audio::steam_room::paths()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_PATHLOSS {
        runtime: CvarDef::new("s_steamAudioPathLoss", "1", "0|1", "1: a sound round a corner loses what bending costs. 0: it only gets duller (path EQ normalized).", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::path_loss()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_PATHLOSS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37206, |_state| u8::from(jka_audio::audio::steam_room::path_loss()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_SOURCES {
        runtime: CvarDef::new("s_steamAudioSources", "8", "0..16", "How many of the loudest Steam Audio sounds have reflections of their own (off the walls round them); the rest ring with the room of the listener. A slot is about 7 MB. A change restarts the room acoustics.", CvarType::Int { min: 0, max: 16 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Int(jka_audio::audio::steam_room::sources() as i32),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_SOURCES.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37207, |_state| jka_audio::audio::steam_room::sources().to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_ECHO {
        runtime: CvarDef::new("s_steamAudioEcho", "0", "0|1", "Steam Audio echo: 0 worked out as you go (rays every pass, echoes of their own for the loudest sounds); 1 precalculated once per level in the background after the paths (16384 rays, 1024 diffuse samples, half the cores), kept in the level cache and looked up at the probes where you stand. Until that bake is done the echo stays live.", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::echo()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_ECHO.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37208, |_state| u8::from(jka_audio::audio::steam_room::echo()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_STEAMAUDIO_SHOCK {
        runtime: CvarDef::new("s_steamAudioShock", "1", "0..2", "How strong the thump of an explosion is with Steam Audio: its lows (below 120 Hz) once more in both ears, which HRTF data cannot place. 0 none, 2 twice as much.", CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Float(jka_audio::audio::steam_room::shock()),
            |app, value| App::cvar_set_steam_room(app, APP_S_STEAMAUDIO_SHOCK.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37209, |_state| format!("{:.2}", jka_audio::audio::steam_room::shock()))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_POSITIONALAUDIO_PHYSICAL {
        runtime: CvarDef::new("s_positionalAudioPhysical", "0", "0|1", "1: in every s_positionalAudio mode a sound fades with distance as a real one does (full volume as far as the game has it, then 1/r, silent below -50 dB) and a sound that starts arrives at the speed of sound. The reverb sends follow that range. With Steam Audio it also loses its highs in the air (Steam Audio's model; Echofield's is s_echoFieldAirAbsorption). The Echofield soundscape keeps its own ranges. 0: the game's linear fade (silent at about 38 m).", CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Bool(jka_audio::audio::steam_room::physical()),
            |app, value| App::cvar_set_steam_room(app, APP_S_POSITIONALAUDIO_PHYSICAL.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37210, |_state| u8::from(jka_audio::audio::steam_room::physical()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_DOPPLER {
        runtime: CvarDef::new("s_doppler", "1", "0..1", "Doppler for every positional sound, in every s_positionalAudio mode: 0 none, 1 full, in between that share of it. A sound rises in pitch as it and you close in and falls as you part (343 m/s, 0.5 to 2 times). Your speed is the player's, not the camera's: a third-person camera swinging round shifts no pitch. Teleports are no speed.", CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Float(jka_audio::audio::steam_room::doppler_scale()),
            |app, value| App::cvar_set_steam_room(app, APP_S_DOPPLER.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37211, |_state| format!("{}", jka_audio::audio::steam_room::doppler_scale()))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_S_LISTENERPOSITION {
        runtime: CvarDef::new("s_listenerPosition", "1", "0|1", "Where your ears are, in every s_positionalAudio mode: 0 at the camera (OpenJK), 1 at the head of the player you play or follow, so a third-person camera hears from the player and not from behind them. Facing stays the camera's. With no player (free spectating, intermission) it is the camera.", CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app: &App| CvarValue::Int(i32::from(App::listener_at_head())),
            |app, value| App::cvar_set_steam_room(app, APP_S_LISTENERPOSITION.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_steam_room, None),
        config: CvarBinding {
            load_audio: Some(|_settings, name, value| { let _ = App::apply_steam_room_cvar(name, value); }),
            archive: Some((37212, |_state| u8::from(App::listener_at_head()).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
}
