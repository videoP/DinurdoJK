//! Renderer world-effect compatibility glue.

use crate::{
    app::{App, RenderCommand},
    ocean::{authoring::{parse_weather_wind, CS_WEATHER}, AtmosphericWind},
    ui::{RainIntensity, WindSource},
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
        self.apply_weather_override();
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

    fn apply_weather_override(&mut self) {
        self.applied_weather_override = self.video.weather_type;
        self.world_effects.force_weather(self.applied_weather_override);
    }

    /// Per frame: the Precipitation choice reaches the world effects, then Automatic
    /// clouds and wind follow whatever weather that leaves on screen.
    pub(in crate::app) fn sync_weather_override(&mut self) {
        let overridden = self.video.weather_type != self.applied_weather_override;
        if overridden { self.apply_weather_override(); }
        let weather = self.effective_weather_type();
        let clouds = self.video.follow_weather(weather);
        // Every wind source: the choice, the weather on screen and a map's own wind.
        if self.applied_wind != Some(self.effective_weather_wind()) {
            self.push_weather_wind();
            self.publish_ui();
        }
        // Snow starting or stopping freezes or thaws the water.
        let frozen = self.effective_frozen();
        if self.applied_frozen != frozen {
            self.applied_frozen = frozen;
            self.render_command(RenderCommand::SetOceanSettings(self.effective_ocean_settings()));
            self.publish_ui();
        }
        if !overridden && !clouds { return; }
        self.sync_post_effects();
        self.publish_ui();
    }

    /// The wind every weather, water and foliage consumer uses: the map's, else `r_weatherWindSource`'s.
    pub(in crate::app) fn effective_weather_wind(&self) -> AtmosphericWind {
        if let Some(wind) = self.map_weather_wind() { return wind; }
        match self.video.weather_wind_source {
            // The map's constant wind (fx_wind, fx_snow) belongs to its own weather: a chosen
            // Weather type brings that weather's wind instead.
            WindSource::Automatic => self.video.weather_type.is_none()
                .then(|| self.world_effects.wind_override()).flatten()
                .map(AtmosphericWind::sanitize)
                .unwrap_or_else(|| self.effective_weather_type().automatic_wind()),
            WindSource::Custom => self.video.weather_wind.sanitize(),
        }
    }

    /// r_waterFrozen as drawn: only the lakes and Tidewater freeze, and padlocked they do in snow.
    pub(in crate::app) fn effective_frozen(&self) -> f32 {
        if !self.video.ocean || !matches!(self.video.ocean_settings.backend, 3 | 4) { return 0.0; }
        self.video.ocean_settings.tidewater.frozen_under(self.world_effects.snow_override().is_some())
    }

    /// The Tidewater sea of this map, for its audio (`TidewaterSettings::open_sea_winds`).
    pub(in crate::app) fn open_sea_winds(&self) -> Option<[f32; 2]> {
        (self.video.ocean && self.applied_ocean && self.video.ocean_settings.backend == 4
            && self.map_has_water(crate::ocean::water_kind::WaterKind::Salt))
            .then(|| {
                let mut ocean = self.video.ocean_settings;
                ocean.tidewater.frozen = self.effective_frozen();
                ocean.tidewater.open_sea_winds(&ocean, self.effective_weather_wind())
            })
    }

    /// jaPRO `misc_dynamic_weather`: the server's `CS_WEATHER`, else the wind the
    /// map's own ocean markers carry.
    pub(in crate::app) fn map_weather_wind(&self) -> Option<AtmosphericWind> {
        self.game_session
            .as_ref()
            .and_then(|session| session.client_game.configstring(CS_WEATHER))
            .and_then(parse_weather_wind)
            .or_else(|| self.authored_oceans.iter().find(|ocean| ocean.server_wind).map(|ocean| ocean.wind))
    }

    /// Select the Weather type, `None` for "Map authored". It overrides only
    /// particle weather, so the authored weather and wind zones survive.
    pub(in crate::app) fn set_weather_choice(&mut self, choice: Option<WeatherType>) {
        self.video.weather_type = choice;
        self.apply_weather_override();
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
