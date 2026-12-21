//! Renderer world-effect compatibility glue.

use crate::{
    app::App,
    ocean::{authoring::{parse_weather_wind, CS_WEATHER}, AtmosphericWind},
    ui::{RainIntensity, VideoSettings},
    world_effects::{ApplyResult, WeatherType},
};

impl App {
    pub(in crate::app) fn sync_echofield_weather(&mut self) {
        if !self.audio.may_use_echofield() { return; }
        let weather = self.effective_weather_type();
        let wind = self.effective_weather_wind();
        let temperature = match weather {
            WeatherType::Snow => 0.1,
            WeatherType::Sand => 1.5,
            _ => 0.7,
        };
        if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
            sound.set_echofield_weather(
                self.video.relight_time, weather.is_rain(),
                matches!(weather, WeatherType::HeavyRain | WeatherType::HeavyRainFog),
                wind.speed / crate::ocean::OCEAN_UNITS_PER_METER, temperature,
            );
        }
    }
    pub(in crate::app) fn reset_world_effects(&mut self) {
        self.world_effects = crate::world_effects::LegacyWorldEffects::default();
        self.world_effects.force_weather(self.video.weather_type);
        self.sync_post_effects();
    }

    /// Shared equivalent of TaystJK/OpenJK `RE_WorldEffectCommand`. Manual
    /// `/r_we` and game-provided `CS_EFFECTS "*..."` strings both enter here.
    pub(in crate::app) fn apply_world_effect_command(&mut self, command: &str, echo: bool) {
        match self.world_effects.apply(command) {
            Ok(ApplyResult::Applied) => {
                if echo {
                    self.console_status = format!("WORLD EFFECT: {}", command.trim());
                }
            }
            Ok(ApplyResult::Placeholder(kind)) => {
                if echo {
                    self.console_status = format!(
                        "WORLD EFFECT: {} ({kind} placeholder wired)",
                        command.trim()
                    );
                }
            }
            Ok(ApplyResult::Capacity(kind)) => {
                if echo {
                    self.console_status = format!("WORLD EFFECT: maximum {kind} reached");
                }
            }
            Err(error) => {
                if echo {
                    for line in error.lines() {
                        self.push_console_line(format!("^3{line}"));
                    }
                    self.console_status = "WORLD EFFECT COMMAND ERROR".to_owned();
                } else {
                    devprintln!(1, "WORLD EFFECT command ignored: {error}");
                }
                return;
            }
        }
        self.sync_post_effects();
    }

    /// World-effect state drives on-screen weather: the player's Weather type
    /// override, else what the map and server authored.
    pub(in crate::app) fn effective_weather_type(&self) -> WeatherType {
        self.world_effects.weather_type()
    }

    /// The wind every weather, water and foliage consumer uses: the player's own
    /// when Wind is Custom, else the map's, else the default.
    pub(in crate::app) fn effective_weather_wind(&self) -> AtmosphericWind {
        if self.video.weather_wind_custom {
            return self.video.weather_wind.sanitize();
        }
        self.world_effects
            .wind_override()
            .or_else(|| self.map_weather_wind())
            .unwrap_or(VideoSettings::DEFAULT_WEATHER_WIND)
    }

    /// jaPRO `misc_dynamic_weather`: the server's `CS_WEATHER`, else the wind the
    /// map's own ocean markers carry.
    fn map_weather_wind(&self) -> Option<AtmosphericWind> {
        self.game_session
            .as_ref()
            .and_then(|session| session.client_game.configstring(CS_WEATHER))
            .and_then(parse_weather_wind)
            .or_else(|| self.authored_oceans.iter().find(|ocean| ocean.server_wind).map(|ocean| ocean.wind))
    }

    /// Select the Weather type, `None` for "Map authored". It overrides only
    /// particle weather, so the authored weather and wind zones survive.
    pub(in crate::app) fn set_weather_choice(&mut self, choice: Option<WeatherType>) {
        self.world_effects.force_weather(choice);
        self.video.weather_type = choice;
        self.video.rain = choice.is_some_and(WeatherType::is_rain);
        self.video.rain_intensity = match choice {
            Some(WeatherType::LightRain) => RainIntensity::Light,
            Some(WeatherType::HeavyRain) => RainIntensity::Heavy,
            Some(WeatherType::Rain | WeatherType::AcidRain) => RainIntensity::Rain,
            _ => self.video.rain_intensity,
        };
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Called after CGame has executed reliable commands for a frame. This is
    /// the Rust equivalent of CG_ParseWeatherEffect -> trap->R_WorldEffectCommand.
    pub(in crate::app) fn process_server_world_effects(&mut self) {
        let commands = match self.game_session.as_mut() {
            Some(session) => session.client_game.drain_world_effect_commands(),
            None => return,
        };
        if commands.is_empty() {
            return;
        }
        for command in commands {
            self.apply_world_effect_command(&command, false);
        }
    }
}
