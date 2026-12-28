//! Setup > Video > Ocean, natively: water promotion and the Hybrid, Lakes and Tidewater controls.
use super::video::{act, act_n};
use super::{Rows, Value};
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::ui::kit::Tone;

const RENDERERS: [&str; 4] = ["JKA", "Hybrid", "Lakes", "Tidewater"];
const RENDERER_TYPES: [u8; 4] = [0, 3, 4, 5];

impl App {
    /// Edit the ocean settings.
    pub(super) fn edit_shared_ocean(&mut self, edit: impl FnOnce(&mut OceanSettings)) {
        let mut settings = self.video.ocean_settings;
        edit(&mut settings);
        self.video.ocean_settings = settings;
        self.commit_ocean_settings();
    }

    pub(super) fn ocean_rows(&self, rows: &mut Rows) -> (String, String) {
        let title = ("Ocean".to_owned(), "Stock JKA, Hybrid, lakes / ponds or Tidewater.".to_owned());
        rows.section("Water promotion");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&kind) = RENDERER_TYPES.get(k) {
                    if kind != app.ocean_type() { app.set_ocean_type(kind) }
                }
            }),
            "Water renderer",
            "How map water is promoted. JKA keeps stock water. Lakes / ponds uses Half-Life 2 (Source) water over subtle noise relief, without ocean FFT or an infinite horizon. Tidewater combines ocean FFT waves with optional ShoreBreak surf on mapped shores. Sky and clouds are independent.",
            "r_ocean", &RENDERERS, RENDERER_TYPES.iter().position(|&kind| kind == self.ocean_type()).unwrap_or(usize::MAX));
        rows.pending_key("ocean");
        if !self.video.ocean {
            rows.note("Stock JKA water is active; promoted-ocean simulation and shading are off.", Tone::Dim);
        } else if self.ocean_restart_required() {
            rows.note("This map was loaded without promoted water. Stock water shows until you press the update button in the footer.", Tone::Warning);
        } else {
            use crate::runtime::WaterSurfaceStatus as Status;
            match self.water_surface_status {
                Status::Compiling => rows.note("Compiling this water renderer's shaders. Stock water shows until they are ready.", Tone::Warning),
                Status::NoWater => rows.note("The loaded map has no water this renderer can replace.", Tone::Dim),
                Status::Failed => rows.note("This water renderer's shaders could not be built. Stock water stays; see latest.log.", Tone::Warning),
                Status::Off | Status::Ready => {}
            }
        }
        if !self.video.ocean || self.video.ocean_settings.backend != 2 {
            rows.section("Underwater view");
            self.underwater_effects_rows(rows);
            if !self.video.ocean && self.video.ocean_settings.underwater_effects != crate::ocean::water_medium::VANILLA {
                self.tidewater_medium_rows(rows);
            }
        }
        rows.section("Fish");
        rows.cvar_slider("Fish density", "Fish and other wildlife in suitable BSP water with JKA, Hybrid, Lakes or Tidewater. 0 turns wildlife off and 1 gives the standard population. Changes apply live to whole schools.",
            "r_marineFish", self.video.ocean_settings.marine_fish, 0.0, 4.0, 0.05);
        rows.segmented_last(1.0);
        rows.set_default(Some(Value::Number(0.0)));
        if self.video.ocean_settings.marine_fish > 0.0 {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.marine_fish_shadows = on) }),
                "Fish shadows", "Fish shade the bed, models and corals below them where the sun reaches the water. In Tidewater also each other and the light shafts.",
                "r_marineFishShadows", self.video.ocean_settings.marine_fish_shadows);
            rows.set_default(Some(Value::Bool(true)));
        }

        if self.video.ocean {
            match self.video.ocean_settings.backend {
                3 => self.lake_rows(rows),
                4 => self.tidewater_rows(rows),
                _ => self.hybrid_rows(rows),
            }
            self.marine_rows(rows);
        }
        self.reflected_light_rows(rows);
        title
    }

    /// One choice for stock water, lakes, rivers and the Tidewater ocean.
    pub(super) fn underwater_effects_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.underwater_effects = k.min(1) as u8) }),
            "Underwater effects", "What you see under water, in all water but the Hybrid ocean. Vanilla: the stock blue tint. Tidewater: water that absorbs and scatters light; lakes keep their own color. Light shafts, caustics, marine snow and the waterline need the Tidewater ocean.",
            "r_underwaterEffects", &["Vanilla", "Tidewater"], usize::from(o.underwater_effects));
        rows.set_default(Some(Value::Index(usize::from(d.underwater_effects))));
        if o.underwater_effects == crate::ocean::water_medium::VANILLA { return; }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.shimmer = n) }),
            "Underwater shimmer", "Wobble and blur over the view while underwater, in every water but Hybrid's. 1 the default, 2.5 is Half-Life 2, zero turns it off.",
            "r_tidewaterShimmer", o.tidewater.shimmer, 0.0, 2.5, 0.05);
        rows.set_default(Some(Value::Number(d.tidewater.shimmer)));
        if o.tidewater.shimmer > 0.0 {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.shimmer_distance = n) }),
                "Shimmer distance (feet)", "How far away the shimmer reaches full strength. The nearer half stays sharp and still. Zero shimmers everywhere.",
                "r_tidewaterShimmerDistance", o.tidewater.shimmer_distance, 0.0, 300.0, 1.0);
            rows.set_default(Some(Value::Number(d.tidewater.shimmer_distance)));
        }
    }

    /// The Tidewater medium's color and clarity, for the water that has none of its own.
    pub(super) fn tidewater_medium_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.water_color = rgb) }),
            "Water color", "Transmitted light through 5 m of water at clarity 1. Shared with the Tidewater ocean. Linear RGB.",
            "r_tidewaterWaterColor", o.tidewater.water_color, &[]);
        rows.set_default(Some(Value::Color(d.tidewater.water_color)));
        rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.scattering_color = rgb) }),
            "Scattering color", "Color and strength of in-scattered light. Shared with the Tidewater ocean. Linear RGB.",
            "r_tidewaterScatteringColor", o.tidewater.scattering_color, &[]);
        rows.set_default(Some(Value::Color(d.tidewater.scattering_color)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.hybrid_transparency = n) }),
            "Clarity", "Lower is murkier. Shared ocean transparency.",
            "r_hybridTransparency", o.hybrid_transparency.clamp(0.3, 2.0), 0.3, 2.0, 0.01);
        rows.set_default(Some(Value::Number(d.hybrid_transparency)));
    }

    /// Independent of the promoted water renderer: stock JKA water reflects too.
    fn reflected_light_rows(&self, rows: &mut Rows) {
        rows.section("Reflected sunlight");
        rows.cvar_slider("Reflected light", "Sunlight mirrored by the water onto walls, ceilings and models above it, as moving caustics. Works with stock water and every water renderer, with or without Relighting. 0 off; 1 is water's physical reflectance at the sun's angle (strongest when the sun is low). Covered water reflects nothing.",
            "r_waterReflectedLight", self.video.ocean_settings.reflected_light, 0.0, 8.0, 0.1);
        rows.set_default(Some(Value::Number(1.0)));
        if self.video.ocean_settings.reflected_light > 0.0 {
            rows.cvar_slider("Reflected light reach (m)", "How high above the water the reflected light reaches.",
                "r_waterReflectedLightReach", self.video.ocean_settings.reflected_light_reach, 2.0, 60.0, 1.0);
            rows.set_default(Some(Value::Number(20.0)));
        }
    }

    fn marine_rows(&self, rows: &mut Rows) {
        let reef = self.video.ocean_settings.reef;
        rows.section("Marine environment");
        rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.reef.density = v) }),
            "Coral reef", "Authored coral on submerged seabed. 0 is off, 1 the regular density, 5 as dense as the reef used to be. Enabling it on a map loaded without it needs Apply; after that it applies live.",
            "r_reef", reef.density, 0.0, 10.0, 0.1);
        rows.segmented_last(1.0);
        rows.set_default(Some(Value::Number(crate::ocean::reef::Settings::default().density)));
        rows.pending_key("reef");
        rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.reef.distance = v) }),
            "Coral distance", "Coral draw distance in metres. 0 is as far as the water clarity lets you see. Far corals are impostors; they fade out at the end of the range.",
            "r_reefDistance", reef.distance, 0.0, crate::ocean::reef::Settings::DISTANCE_MAX, 5.0);
        rows.set_default(Some(Value::Number(crate::ocean::reef::Settings::default().distance)));
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.reef.skip_lods = k as u8) }),
            "Skip LODs", "Go straight from the full mesh to the impostor billboard, without the intermediate LOD meshes. Corals, or corals and map MD3 props.",
            "r_impostorSkipLods", &["Off", "Corals", "Corals + MD3"], reef.skip_lods as usize);
        if self.video.ocean && self.video.ocean_settings.backend == 4 && reef.enabled() {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.reef_shadows = on) }),
                "Coral shadows", "Corals shade the sea bed, models, fish, each other and the light shafts.",
                "r_reefShadows", self.video.ocean_settings.reef_shadows);
            rows.set_default(Some(Value::Bool(true)));
        }
    }

    fn tidewater_rows(&self, rows: &mut Rows) {
        use crate::ocean::{TidewaterSettings, OCEAN_UNITS_PER_METER};
        let o = &self.video.ocean_settings;
        let d = OceanSettings::default();
        let wind = self.effective_weather_wind();
        let default_wind = crate::ui::VideoSettings::DEFAULT_WEATHER_WIND;
        let wind_mps = wind.speed / OCEAN_UNITS_PER_METER;
        rows.section("Sea state");
        macro_rules! tw {
            ($label:literal, $help:literal, $cvar:literal, $($f:ident).+ ; $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.$($f).+ = n) }),
                    $label, $help, $cvar, o.$($f).+, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$($f).+)));
            };
        }
        let max_height = TidewaterSettings::height_for_swell(2.0).min(60.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.blue_water_waves.height = n) }),
            "Swell size / wave height (m)", "Shared master wave height. Tidewater scales local and swell energy relative to the shared default; 0 is flat. This range corresponds to its upstream swell slider; higher saved values from Hybrid are retained but capped for Tidewater.",
            "r_blueWaterHeight", o.blue_water_waves.height.min(max_height), 0.0, max_height, 0.01);
        rows.set_default(Some(Value::Number(d.blue_water_waves.height)));
        // A flat sea has nothing for the wave, surf and foam controls to act on.
        let waves = o.blue_water_waves.height > 0.0;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(p) = TidewaterSettings::CONDITIONS.get(k) {
                    // Batch both settings into the existing shared wind setter:
                    // one coherent ocean snapshot plus weather/sky publication.
                    TidewaterSettings::apply_conditions(&mut app.video.ocean_settings, k);
                    app.video.ocean_settings = app.video.ocean_settings.sanitize();
                    app.set_weather_wind_speed(p.wind * OCEAN_UNITS_PER_METER);
                }
            }),
            "Conditions", "Tidewater Calm, Breezy, Choppy and Storm. Sets shared wind, wave height and chop plus fetch and whitecaps. Leaves headings and clarity alone.",
            "", &["Calm", "Breezy", "Choppy", "Storm"], TidewaterSettings::conditions_index(o, wind_mps));
        // No default preset reset: archived shared settings can describe a custom sea.
        rows.set_default(None);
        if waves {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_wind_speed(n * OCEAN_UNITS_PER_METER) }),
                "Wind speed (m/s)", "Shared atmospheric wind. Drives local wind waves and whitecaps. Tidewater's spectral range is 0.5..30 m/s.",
                "r_weatherWind", wind_mps.clamp(0.5, 30.0), 0.5, 30.0, 0.1);
            rows.set_default(Some(Value::Number(default_wind.speed / OCEAN_UNITS_PER_METER)));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_wind_direction(n) }),
                "Wind direction", "Shared atmospheric wind heading in degrees. The authored map ocean can override Tidewater's wave heading.",
                "r_weatherWind", wind.direction.rem_euclid(360.0), 0.0, 360.0, 1.0);
            rows.set_default(Some(Value::Number(default_wind.direction.rem_euclid(360.0))));
            tw!("Fetch (km)", "Distance the wind has blown over open water: longer fetch, longer and higher waves.", "r_tidewaterFetch", tidewater.fetch; 5.0, 2000.0, 1.0);
            rows.logarithmic_last();
            tw!("Choppiness", "Shared horizontal displacement strength. Tidewater maps the shared default to 0.9 and caps its own chop at 1.6.", "r_blueWaterChoppiness", blue_water_waves.choppiness; 0.0, 4.0, 0.01);
            tw!("Swell direction", "Shared ocean swell heading. The local wind sea follows Weather; the long swell follows this heading unless map authoring overrides it.", "r_blueWaterDirection", blue_water_waves.direction; -180.0, 180.0, 1.0);
            tw!("Whitecaps", "More whitecaps form at less compression and last longer. Independent of post-simulation foam brightness/gain.", "r_tidewaterWhitecaps", tidewater.whitecaps; 0.0, 1.0, 0.01);
            tw!("Calm streaks", "Smooth lanes along the wind where the fine ripples fade out. 1 is the original Tidewater strength; 0 removes them (no cost).", "r_tidewaterSlicks", tidewater.slicks; 0.0, 1.0, 0.05);
            tw!("Wave updates (Hz)", "How often the wave FFT updates. 0 updates every frame. Between updates the last field is shown.", "r_tidewaterFftRate", tidewater.fft_rate; 0.0, 240.0, 1.0);
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.lod_wave_height = on) }),
                "Mesh detail follows wave height", "Larger ocean mesh cells when the waves are lower than the default sea. Off keeps the full mesh at any height.",
                "r_tidewaterLodWaveHeight", o.tidewater.lod_wave_height);
            rows.set_default(Some(Value::Bool(d.tidewater.lod_wave_height)));
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.shore_break = on) }),
                "ShoreBreak", "Break incoming waves along mapped shores. Beach slopes carry the wash inland and steep banks throw spray.",
                "r_tidewaterShoreBreak", o.tidewater.shore_break);
            rows.set_default(Some(Value::Bool(d.tidewater.shore_break)));
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.tidewater.shore_full_sea = k == 1) }),
                "ShoreBreak shading", "Choose where ShoreBreak colors, reflections and sun glints appear. Shallows blends into the selected sea lighting offshore. Both keep Tidewater FFT waves.",
                "r_tidewaterShoreFullSea", &["Shallows", "Whole ocean"], usize::from(o.tidewater.shore_full_sea));
            rows.set_default(Some(Value::Index(usize::from(d.tidewater.shore_full_sea))));
            tw!("Breaker strength", "Scale the height of breaking waves and the energy of the wash. Zero disables surf.", "r_tidewaterShoreStrength", tidewater.shore_strength; 0.0, 3.0, 0.05);
            tw!("Foam gain", "Shared post-simulation foam strength. Changes visible coverage without regenerating the spectrum.", "r_oceanFoamGain", foam_gain; 0.0, 16.0, 0.05);
        }
        tw!("Frozen ocean", "0 off (no cost). Above 0, slush covers the whole sea, calms the waves and darkens the water below; the value is how much of it carries pancake floes, in patches (1 everywhere).", "r_tidewaterFrozen", tidewater.frozen; 0.0, 1.0, 0.05);
        if o.tidewater.frozen > 0.0 {
            tw!("Floe size", "Pancake floe size over the original study (1: 0.3-1.6 m floes repeating every 6 m; 3: 1-5 m, every 18 m).", "r_tidewaterFrozenFloeScale", tidewater.floe_scale; 0.25, 10.0, 0.05);
        }
        rows.section("Water");
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.tidewater.ponlai_sea = k == 1) }),
            "Sea lighting", "Tidewater: Tidewater's own water material. Ponlai: the same Tidewater waves, foam and simulation shaded with Ponlai's sea lighting (reflection lobe over the unresolved slopes, darkened horizon band, Beckmann sun glint, Lee et al. water body). Clarity and water colours apply to Tidewater lighting only.",
            "r_tidewaterPonlaiSea", &["Tidewater", "Ponlai"], usize::from(o.tidewater.ponlai_sea));
        rows.set_default(Some(Value::Index(usize::from(d.tidewater.ponlai_sea))));
        if jka_ninja::INCLUDED {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.ninja_wake = on) }),
                "Fluid Ninja wake", "Ripples and foam from players, NPCs, moving objects and shots, in a 50 m window around the camera. Needs Water wake (Effects) not Off.",
                "r_tidewaterNinjaWake", o.tidewater.ninja_wake);
            rows.set_default(Some(Value::Bool(d.tidewater.ninja_wake)));
            tw!("Wake height", "How far the Fluid Ninja wake raises the water surface. 1 is Fluid Ninja's own strength; 0 keeps the surface flat, with ripples and foam only.", "r_tidewaterNinjaWakeHeight", tidewater.ninja_wake_height; 0.0, 10.0, 0.25);
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.hybrid_transparency = n) }),
            "Clarity", "Shared ocean transparency. Lower means more suspended sediment and plankton (greener, murkier). Tidewater surface range: 0.3..2.",
            "r_hybridTransparency", o.hybrid_transparency.clamp(0.3, 2.0), 0.3, 2.0, 0.01);
        rows.set_default(Some(Value::Number(d.hybrid_transparency)));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.hybrid_ssr = on) }),
            "Water reflections (SSR)", "Shared with Hybrid. Trace scene reflections; the environment reflection remains when off.",
            "r_hybridSSR", o.hybrid_ssr);
        rows.set_default(Some(Value::Bool(d.hybrid_ssr)));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.source_hints = on) }),
            "Source shader hints", "Use each promoted JKA water shader's hue for default water, scattering, crest and underwater fog colors. Custom picker values override their individual hints. Off uses the shared colors; wave settings and clarity are unchanged.",
            "r_tidewaterSourceHints", o.tidewater.source_hints);
        rows.set_default(Some(Value::Bool(d.tidewater.source_hints)));
        for (target, label, help, cvar, rgb, default) in [
            (0u32, "Water color", "Transmitted light through 5 m of water at clarity 1. Darker channels are absorbed more; sky reflection stays independent. RGB values are linear.", "r_tidewaterWaterColor", o.tidewater.water_color, d.tidewater.water_color),
            (1, "Scattering color", "Color and strength of in-scattered light in the water. RGB 1 maps to 0.1 per metre at clarity 1. Also changes extinction; clarity still scales it.", "r_tidewaterScatteringColor", o.tidewater.scattering_color, d.tidewater.scattering_color),
            (2, "Wave crest color", "Sunlight scattered through thin wave crests. The original Tidewater crest-light strength is unchanged.", "r_tidewaterCrestColor", o.tidewater.crest_color, d.tidewater.crest_color),
        ] {
            rows.color(act_n(|app, n, value| if let Value::Color(rgb) = value {
                app.edit_shared_ocean(|o| match n {
                    0 => o.tidewater.water_color = rgb,
                    1 => o.tidewater.scattering_color = rgb,
                    _ => o.tidewater.crest_color = rgb,
                });
            }, target), label, help, cvar, rgb, &[]);
            rows.set_default(Some(Value::Color(default)));
        }
        if waves {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.map_authoring = on) }),
                "Map-authored sea state", "Let the first real map/server-authored ocean override wave headings and multiply wave height, chop and whitecaps without changing the saved shared controls.",
                "r_tidewaterMapAuthoring", o.tidewater.map_authoring);
            rows.set_default(Some(Value::Bool(d.tidewater.map_authoring)));
            if o.tidewater.map_authoring && !self.authored_oceans.is_empty() {
                rows.note("Map sea state active. Displayed sliders are saved shared values; the map modifies the effective Tidewater sea.", Tone::Dim);
            }
        }
        rows.section("Underwater");
        rows.switch(act(|_, value| if let Value::Bool(on) = value { crate::ocean::set_underwater_reflections(on) }),
            "Underwater reflections",
            "Surface mirrors the submerged scene from below, fully outside Snell's window. Screen traced: only what is on screen is mirrored, the rest is the water's color. Shared by oceans, lakes and rivers; this session.",
            "r_underwaterReflections", crate::ocean::underwater_reflections());
        rows.set_default(Some(Value::Bool(true)));
        let medium = o.underwater_effects != crate::ocean::water_medium::VANILLA;
        if medium {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_shared_ocean(|o| {
                    o.tidewater.shafts_strength = n;
                    // An explicit slider edit supersedes the old on/off menu bit.
                    o.tidewater.ab &= !32u16;
                });
            }), "Light shafts strength", "Moving sun rays underwater. 0 off, 0.5 the default. Applies live to Tidewater and Ponlai sea lighting. Requires underwater lighting, medium and waterline.",
                "r_tidewaterShaftsStrength", if o.tidewater.ab & 32 == 0 { o.tidewater.shafts_strength } else { 0.0 }, 0.0, 3.0, 0.1);
            rows.set_default(Some(Value::Number(d.tidewater.shafts_strength)));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.murk = n) }),
                "Drifting haze", "Cloudy water that drifts past, also with the camera still. 0 even, 1 the default. Requires underwater lighting, medium and waterline.",
                "r_tidewaterMurk", o.tidewater.murk, 0.0, 2.0, 0.05);
            rows.set_default(Some(Value::Number(d.tidewater.murk)));
        }
        // Part of the Underwater lighting switch below.
        if o.tidewater.ab & 1 == 0 {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.depth_darkening = n) }),
                "Depth darkening", "How fast sunlight fades with depth, on the seabed and everything under water. 1 the default, lower is brighter. Zero turns it off and shows the map's own painted depth fade.",
                "r_tidewaterDepthDarkening", o.tidewater.depth_darkening, 0.0, 2.0, 0.05);
            rows.set_default(Some(Value::Number(d.tidewater.depth_darkening)));
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.distortion = n) }),
            "Underwater distortion", "How far the waves bend what is above the surface, seen from below. 1 the default, about real water; zero draws it straight.",
            "r_tidewaterDistortion", o.tidewater.distortion, 0.0, 3.0, 0.05);
        rows.set_default(Some(Value::Number(d.tidewater.distortion)));
        if medium {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_shared_ocean(|o| {
                    o.tidewater.snow_density = n;
                    // An explicit slider edit supersedes the old on/off menu bit.
                    o.tidewater.ab &= !64u16;
                });
            }), "Marine snow density", "Number of drifting debris specks underwater. 0 disables the draw, 1 is the default (half the original density), 2 is the original density. Applies live to Tidewater and Ponlai sea lighting.",
                "r_tidewaterSnowDensity", if o.tidewater.ab & 64 == 0 { o.tidewater.snow_density } else { 0.0 }, 0.0, 4.0, 0.1);
            rows.set_default(Some(Value::Number(d.tidewater.snow_density)));
            rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.snow_color = rgb) }),
                "Marine snow color", "Tint of the drifting debris specks underwater, multiplying the light that reaches their depth. Linear RGB, so grays look lighter than the swatch. Default is mid gray; upstream is 0.9 1 0.95.",
                "r_tidewaterSnowColor", o.tidewater.snow_color, &[]);
            rows.set_default(Some(Value::Color(d.tidewater.snow_color)));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.underwater_tonemap = n) }),
                "Underwater tonemap", "Deeper contrast and no clipped highlights under water, without HDR. The Tonemap setting replaces it when on. 0 off, 1 full.",
                "r_tidewaterUnderwaterTonemap", o.tidewater.underwater_tonemap, 0.0, 1.0, 0.05);
            rows.set_default(Some(Value::Number(d.tidewater.underwater_tonemap)));
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.dive_lamp = n) }),
            "Dive lamp", "A lamp held by the camera while underwater. Near surfaces keep their colour; the water turns them blue with distance. 0 off, 1 upstream strength. With dynamic lights off it is a simple brightness overlay.",
            "r_tidewaterDiveLamp", o.tidewater.dive_lamp, 0.0, 10.0, 0.1);
        rows.set_default(Some(Value::Number(d.tidewater.dive_lamp)));
        if o.tidewater.dive_lamp > 0.0 {
            rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.dive_lamp_color = rgb) }),
                "Dive lamp color", "Color of the lamp's light. Linear RGB, so it lights paler than the swatch looks. Default is a warm torch.",
                "r_tidewaterDiveLampColor", o.tidewater.dive_lamp_color, &[]);
            rows.set_default(Some(Value::Color(d.tidewater.dive_lamp_color)));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.dive_lamp_range = n) }),
                "Dive lamp range (m)", "How far the dive lamp reaches.",
                "r_tidewaterDiveLampRange", o.tidewater.dive_lamp_range, 1.0, 50.0, 0.5);
            rows.set_default(Some(Value::Number(d.tidewater.dive_lamp_range)));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.dive_lamp_cone = n) }),
                "Dive lamp cone (degrees)", "Where the beam ends, measured from the view direction. Full strength inside 40% of it.",
                "r_tidewaterDiveLampCone", o.tidewater.dive_lamp_cone, 5.0, 85.0, 1.0);
            rows.set_default(Some(Value::Number(d.tidewater.dive_lamp_cone)));
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.saber_light_range = n) }),
            "Saber light range", "How far a saber lights the seabed, corals, fish and other players under water, times the stock reach. Needs dynamic lights. 1 is stock.",
            "r_tidewaterSaberLightRange", o.tidewater.saber_light_range, 1.0, 5.0, 0.1);
        rows.set_default(Some(Value::Number(d.tidewater.saber_light_range)));
        rows.section("A/B features");
        for (bit, label, help) in [
            (1u32, "Underwater lighting", "Caustics and the underwater light maps on the seabed, world and models."),
            (2, "Horizon extension", "Sea rings past the map out to the horizon."),
            (4, "Seabed refraction trace", "The refracted seabed seen through the surface from above."),
            (8, "Waterline", "Tidewater's lens split and meniscus."),
            (16, "Underwater medium", "Tidewater's participating medium below the waterline."),
            (128, "Sea haze", "Marine air haze and sun rays above water. Off automatically when map or native fog is active."),
            (256, "Lens droplets", "ShoreBreak's sheet of water draining off the lens when the camera surfaces. Never in free spectator."),
            (8192, "ShoreBreak lip LOD", "Fewer lip and curl triangles with distance. Off keeps full density everywhere."),
            (16384, "ShoreBreak crest light LOD", "Fewer steps for the sunlight through breaking crests far away. Off keeps 8 everywhere."),
            (32768, "ShoreBreak exit pass: shore only", "Draw the breaking-wave back faces only over the shore field. Off draws all water within 50 m."),
        ] {
            // The ShoreBreak bits have no surf to act on over a flat sea.
            if !waves && matches!(bit, 8192 | 16384 | 32768) { continue; }
            let mask = bit as u16;
            rows.switch(act_n(|app, bit, value| if let Value::Bool(on) = value {
                app.edit_shared_ocean(|o| if on { o.tidewater.ab &= !(bit as u16) } else { o.tidewater.ab |= bit as u16 });
            }, bit), label, help, "r_tidewaterAB", o.tidewater.ab & mask == 0);
            rows.set_default(Some(Value::Bool(true)));
        }
    }

    fn lake_rows(&self, rows: &mut Rows) {
        let lake = &self.video.ocean_settings.lake;
        let d = crate::ocean::LakeSettings::default();
        rows.section("Lakes & ponds");
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.lake.source_hints = on) }),
            "Source shader hints",
            "Pools inherit cues from their JKA shader. Color (above and below the surface), amplitude, roughness and movement; the color cue only applies while Water color is at its default. Off restores the shared Lake appearance for A/B tests.",
            "", lake.source_hints);
        rows.set_default(Some(Value::Bool(d.source_hints)));
        macro_rules! lake {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.lake.$field = n) }),
                    $label, $help, "", lake.$field, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$field)));
            };
        }
        lake!("Lake amplitude (inches)", "Movement above and below the map level. Zero draws each pool as one flat quad instead of the relief mesh; normal maps stay animated.", amplitude, 0.0, 12.0, 0.05);
        lake!("Lake movement speed", "How quickly the surface rolls. Also the normal-map animation rate (1 = HL2); zero freezes both. No FFT simulation is needed.", speed, 0.0, 3.0, 0.01);
        lake!("Lake relief direction", "Drift direction of the relief. Degrees from +X toward world +Z.", direction, -180.0, 180.0, 1.0);
        lake!("Fog distance (feet)", "One fog distance above and below the surface. From above: underwater distance where the bed reaches the fog color (Source $fogend), also the depth below which submerged geometry is culled. Underwater: where fog reaches 95%.", opaque_depth, 0.25, 300.0, 0.25);
        rows.logarithmic_last();
        lake!("Distortion", "Scales HL2 refraction and reflection amounts. Open water 0.5/0.25; the default 0.026 is exactly HL2. Fades out in shallow water. Surface only; Underwater shimmer is the view from below it.", cheap_refraction, 0.0, 0.05, 0.001);
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.edit_shared_ocean(|o| o.lake.deep_color = rgb);
            }),
            "Water color", "The lake's color above and below the surface. What deep or distant water fades to from above (Source $fogcolor), and the underwater fog.",
            "r_lakeDeepColor", lake.deep_color, &[]);
        rows.set_default(Some(Value::Color(d.deep_color)));
        if jka_ninja::INCLUDED {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.lake_ninja_wake = on) }),
                "Fluid Ninja wake", "Ripples and foam trails behind players. A Fluid Ninja water simulation (the Lake demo) follows the camera; off frees it. Needs Water wake (Effects) not Off.",
                "r_lakeNinjaWake", self.video.ocean_settings.lake_ninja_wake);
        }
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.lake.reflection_mode = k.min(2) as u8) }),
            "Lake reflection source",
            "What the lake reflects. Independent of global reflection settings. Sky uses the environment. SSR traces the visible scene and falls back to sky. Planar renders a reduced-resolution world view and can include off-screen objects.",
            "", &["Sky", "SSR", "Planar"], usize::from(lake.reflection_mode.min(2)));
        rows.set_default(Some(Value::Index(usize::from(d.reflection_mode.min(2)))));
        rows.switch(act(|_, value| if let Value::Bool(on) = value { crate::ocean::set_underwater_reflections(on) }),
            "Underwater reflections",
            "Surface mirrors the submerged scene from below, fully outside Snell's window. Screen traced: only what is on screen is mirrored, the rest is the water's color. Shared by oceans, lakes and rivers; this session.",
            "r_underwaterReflections", crate::ocean::underwater_reflections());
        rows.set_default(Some(Value::Bool(true)));
        rows.buttons("Restore every lake setting.", &[(act(|app, _| app.edit_shared_ocean(|o| o.lake = crate::ocean::LakeSettings::default())).into(), "Reset lake", false)]);
    }

    fn hybrid_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = OceanSettings::default();
        macro_rules! bw {
            ($label:literal, $help:literal, $($f:ident).+ ; $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.$($f).+ = n) }),
                    $label, $help, "", o.$($f).+, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$($f).+)));
            };
        }
        rows.section("Hybrid ocean");
        let count = if jka_ninja::INCLUDED { 6 } else { 4 };
        let labels = ["Original", "Optimized", "Sky only", "Adaptive + glints", "Ninja + FFT", "Ninja FFT (optimized)"];
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.hybrid_material = k.min(5) as u8) }),
            "Ocean quality",
            "Hybrid surface material. Adaptive (experimental) keeps native-resolution pixels and FFT geometry, restores near fine ripples and pixel-size sun sparkles, and skips fully filtered FFT reads farther away. Optimized removes those details. Sky only is optimized with SSR forced off. Original is the full Bluewater material. Ninja FFT (optimized) experiments with interpolated offshore slopes and fine noise. Changes apply live.",
            "r_hybridMaterial", &labels[..count], usize::from(o.hybrid_material));
        if o.hybrid_material == 5 && jka_ninja::INCLUDED {
            rows.section("Ninja FFT optimized (offshore)");
            let band_labels = ["Per-pixel FFT", "Vertex interpolation"];
            rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_ocean_heavy_shading = k.min(1) as u8) }),
                "Heavy waves", "Compare direct FFT shading to interpolated vertex attributes; geometry is unchanged.",
                "r_ninjaOceanHeavyShading", &band_labels, usize::from(o.ninja_ocean_heavy_shading));
            rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_ocean_medium_shading = k.min(1) as u8) }),
                "Medium waves", "Compare direct FFT shading to interpolated vertex attributes.",
                "r_ninjaOceanMediumShading", &band_labels, usize::from(o.ninja_ocean_medium_shading));
            rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_ocean_fine_shading = k.min(2) as u8) }),
                "Fine waves", "Replace fine FFT shading with moving noise, or keep only its unresolved roughness.",
                "r_ninjaOceanFineShading", &["Per-pixel FFT", "Noise ripples", "Roughness only"], usize::from(o.ninja_ocean_fine_shading));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.ninja_ocean_noise_strength = n) }),
                "Noise strength", "Slope strength relative to the fine FFT cascade.", "r_ninjaOceanNoiseStrength", o.ninja_ocean_noise_strength, 0.0, 2.0, 0.05);
        }
        if (o.hybrid_material == 5 || (o.hybrid_material == 4 && o.ninja_preset == 1)) && jka_ninja::INCLUDED {
            self.coast_rows(rows);
        }

        rows.section("Waves");
        bw!("Wave height", "Master wave height. Controls FFT and proportionally scales the Hybrid Gerstner swell; zero removes both. Gerstner height still sets relative strength.", blue_water_waves.height; 0.0, 60.0, 0.1);
        bw!("Swell direction", "Direction waves travel. Degrees from +X toward world +Z.", blue_water_waves.direction; -180.0, 180.0, 1.0);
        bw!("Peak wavelength (m)", "Dominant crest spacing in metres. Controls wave speed through the native dispersion relation.", blue_water_waves.wavelength; 2.0, 512.0, 0.5);
        bw!("Choppiness", "Horizontal displacement strength. Zero keeps only vertical waves.", blue_water_waves.choppiness; 0.0, 4.0, 0.01);
        bw!("Spectrum wind speed", "Reference wind in metres per second. Changes the spectral shape and fine roughness; independent of weather wind.", blue_water_waves.wind_speed; 0.1, 40.0, 0.1);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.long_waves = n.round().max(0.0) as u32) }),
            "Long-wave count (0 = off)",
            "Big waves from this many pieces. Instead of thousands, keeping the same height, wavelength and direction spread; short waves, chop and foam are unchanged. Find the lowest count that still looks like the original: that is how many waves the server would add up.",
            "r_oceanLongWaves", o.long_waves as f32, 0.0, 1024.0, 1.0);
        rows.set_default(Some(Value::Number(d.long_waves as f32)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.medium_waves = n.round().max(0.0) as u32) }),
            "Medium-wave count (0 = off)",
            "Medium waves from this many pieces. Shorter than the big ones, longer than the fine chop; keeps the same height and spread.",
            "r_oceanMediumWaves", o.medium_waves as f32, 0.0, 1024.0, 1.0);
        rows.set_default(Some(Value::Number(d.medium_waves as f32)));
        bw!("Medium-wave detail", "Strength of the medium waves. A few metres up to about 20 m; 1 = Blue Water's own spectrum.", medium_wave_detail; 0.0, 16.0, 0.05);
        bw!("Small-wave detail", "Strength of the fine chop. Visual only: the server never adds these up. 1 = Blue Water's own spectrum.", small_wave_detail; 0.0, 16.0, 0.05);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.hybrid_breaker = k.min(3) as u8) }),
            "Crest breaking (A/B)",
            "Crest behavior experiment. Original keeps the current waves. Limit is the conservative comparison. Folds keeps the previous spilling behavior. Spill uses the conservative compression budget and whitewater from the unbounded wave. Vertical height is preserved; not a physical breaking-wave simulation.",
            "", &["Original", "Limit", "Folds", "Spill"], usize::from(o.hybrid_breaker.min(3)));
        rows.section("Gerstner / FFT mix");
        bw!("Cross-sea / FFT blend", "Spectral versus authored swell. 1 = pure Blue Water FFT (original), 0 = authored Gerstner swell; between, both contribute. Does not rebuild the FFT.", hybrid_fft_blend; 0.0, 1.0, 0.01);
        if o.hybrid_fft_blend < 1.0 {
            bw!("Gerstner height (units)", "Base swell amplitude at the default Wave height. 40 JKA units = 1 metre; displacement also follows Wave height and the blend.", hybrid_swell.amplitude; 0.0, 1024.0, 1.0);
            let scale = crate::ocean::OCEAN_UNITS_PER_METER;
            let metres = (o.hybrid_swell.wavelength / scale).clamp(1.6, 256.0);
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.edit_shared_ocean(|o| o.hybrid_swell.wavelength = n * crate::ocean::OCEAN_UNITS_PER_METER);
                }),
                "Gerstner wavelength (m)", "Distance between crests, in metres.", "", metres, 1.6, 256.0, 0.1);
            rows.set_default(Some(Value::Number(d.hybrid_swell.wavelength / scale)));
            rows.display_last(&format!("{metres:.1} m"));
            bw!("Gerstner speed (units/s)", "Travel speed in JKA units per second. Negative reverses travel.", hybrid_swell.speed; -4096.0, 4096.0, 1.0);
            bw!("Gerstner steepness", "Horizontal choppiness of the authored swell.", hybrid_swell.steepness; 0.0, 1.0, 0.01);
        }
        rows.buttons("Back to pure FFT waves.", &[(act(|app, _| app.edit_shared_ocean(|o| {
            o.hybrid_fft_blend = 1.0;
            o.hybrid_swell = crate::ocean::OceanAuthoring::default();
        })).into(), "Reset Gerstner & blend", false)]);
        rows.buttons("Restore the Blue Water wave settings.", &[(act(|app, _| app.edit_shared_ocean(|o| {
            o.blue_water_waves = crate::ocean::BlueWaterWaves::default();
        })).into(), "Reset waves", false)]);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.updates_per_second = n) }),
            "FFT update rate", "How often the wave field advances. Zero removes the rate cap.",
            "", o.updates_per_second, 0.0, 60.0, 1.0);
        rows.set_default(Some(Value::Number(d.updates_per_second)));
        rows.display_last(&if o.updates_per_second == 0.0 { "Uncapped".to_owned() } else { format!("{:.0} Hz", o.updates_per_second) });
        rows.switch(act(|_, value| if let Value::Bool(on) = value { crate::ocean::set_update_spread(on) }),
            "Spread FFT updates",
            "Even FFT cost across frames. Each capped update's work is spread over the frames of its period (computed for the time it appears); off runs the whole update on its tick. Uncapped is unaffected. This session.",
            "r_oceanUpdateSpread", crate::ocean::update_spread());

        rows.section("Coastal waves & surf (A/B)");
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.blue_water_coast = on) }),
            "Blue Water coast & surf",
            "Blue Water's original coast model. Builds per-pool shore depth and wind-fetch maps in the background: waves shrink in shallow water and behind land, and surf bands follow the bank. Hybrid only.",
            "", o.blue_water_coast);
        if o.blue_water_coast {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.blue_water_coast_shelter = on) }),
                "Physical land shelter (advanced)",
                "Wind-fetch and swell shelter behind land. Low wind with long authored waves can become almost flat behind land; leave off for authored incoming waves with depth breaking and surf at real banks.",
                "", o.blue_water_coast_shelter);
            let status = self.prepared_map_cache.as_ref().and_then(|c| c.map.coastal_bathymetry.as_ref())
                .map_or("Load a BSP map with water promotion enabled to prepare its shores.", |j| j.upstream_shore.status());
            rows.note(status, Tone::Dim);
        }

        rows.section("Reflections & optics");
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.edit_shared_ocean(|o| o.hybrid_ssr = on);
            }),
            "Screen-space reflections", "Trace nearby scene reflections. Environment and sky remain when off.",
            "", o.hybrid_ssr);
        const HYBRID_CAUSTICS: [(u8, &str); 5] = [(3, "Wave curvature"), (4, "Animated"), (0, "Native"), (1, "Native FFT only"), (2, "Off")];
        let caustics: &[(u8, &str)] = &HYBRID_CAUSTICS;
        let current = o.hybrid_caustics_mode;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_shared_ocean(|o| {
                    if let Some(&(mode, _)) = HYBRID_CAUSTICS.get(k) { o.hybrid_caustics_mode = mode }
                });
            }),
            "Caustics", "Which caustics light the seabed. Wave curvature and Animated are inexpensive and seen through the water's transmission; native modes use their separate receiver pass.",
            "", &caustics.iter().map(|(_, l)| *l).collect::<Vec<_>>(), caustics.iter().position(|(m, _)| *m == current).unwrap_or(usize::MAX));
        const HYBRID_REFRACTION: [(u8, &str); 3] = [(1, "Screen offset"), (2, "Ray trace"), (0, "Off")];
        let refraction: &[(u8, &str)] = &HYBRID_REFRACTION;
        let current = o.hybrid_refraction_mode;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_shared_ocean(|o| {
                    if let Some(&(mode, _)) = HYBRID_REFRACTION.get(k) { o.hybrid_refraction_mode = mode }
                });
            }),
            "Refraction method", "How the seabed bends through the surface. Screen offset is inexpensive; Ray trace is the more expensive physical scene trace.",
            "", &refraction.iter().map(|(_, l)| *l).collect::<Vec<_>>(), refraction.iter().position(|(m, _)| *m == current).unwrap_or(usize::MAX));
        rows.switch(act(|_, value| if let Value::Bool(on) = value { crate::ocean::set_underwater_reflections(on) }),
            "Underwater reflections",
            "Surface mirrors the submerged scene from below. Screen traced outside Snell's window, in every underwater mode. Shared with Tidewater, lakes and rivers; this session.",
            "r_underwaterReflections", crate::ocean::underwater_reflections());
        const HYBRID_UNDERWATER: [(u8, &str); 4] = [(0, "Blue Water"), (3, "Only submerged"), (1, "No motes"), (2, "Off/test")];
        let modes: &[(u8, &str)] = &HYBRID_UNDERWATER;
        let current = o.hybrid_underwater_mode;
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if let Some(&(mode, _)) = HYBRID_UNDERWATER.get(k) {
                    app.edit_shared_ocean(|o| o.hybrid_underwater_mode = mode);
                }
            }),
            "Underwater effects",
            "Blue Water scattering and waterline while submerged.",
            "", &modes.iter().map(|(_, l)| *l).collect::<Vec<_>>(), modes.iter().position(|(m, _)| *m == current).unwrap_or(usize::MAX));

        rows.section("Ship wake & spray (A/B)");
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.blue_wake = u8::from(on)) }),
            "Ship wake",
            "Blue Water's wake field on this surface. Dispersive wake, trail foam and slick, bow waves, hull contact foam and impact rings; off keeps JKA's own water interaction. Needs hulls: 'oceanwake ship destroyer' or 'oceanwake strike'.",
            "", o.blue_wake != 0);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.spindrift = u8::from(on)) }),
            "Spindrift",
            "Spray torn off breaking crests. From a gale's wind (13 m/s; raise Spectrum wind speed); the surface's spray haze needs 17 m/s.",
            "", o.spindrift != 0);

        rows.section("Water appearance");
        let transparency = o.hybrid_transparency;
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_shared_ocean(|o| o.hybrid_transparency = n);
            }),
            "Transparency",
            "How far light travels through the water. 1x preserves native calibration.",
            "", transparency, 0.1, 10.0, 0.01);
        rows.set_default(Some(Value::Number(d.hybrid_transparency)));
        rows.display_last(&format!("{transparency:.2}x"));
        let colors = [(0, "Water color", o.hybrid_water_color, d.hybrid_water_color), (3, "Foam color", o.foam_color, d.foam_color)];
        for &(target, name, value, default) in &colors {
            rows.color(act_n(|app, n, value| if let Value::Color(rgb) = value {
                    app.edit_shared_ocean(|o| match n {
                        0 => o.hybrid_water_color = rgb,
                        _ => o.foam_color = rgb,
                    });
                }, target),
                name, "Surface and underwater tint. Applies live above and below the surface.", "", value, &[]);
            rows.set_default(Some(Value::Color(default)));
        }
        rows.buttons("Restore transparency and water colours.", &[(act(|app, _| app.edit_shared_ocean(|o| {
            o.hybrid_transparency = 1.0;
            o.hybrid_water_color = crate::ocean::BlueWaterOptics::default().water_color;
        })).into(), "Reset water appearance", false)]);
        if o.hybrid_caustics_mode == 4 {
            rows.section("Animated caustics");
            bw!("Pattern scale", "Finer light webs at larger values. Without more texture resolution or FFT cost.", hybrid_procedural_scale; 0.25, 4.0, 0.01);
            bw!("Animation speed", "Pattern evolution rate. Zero freezes the field; wave roughness also influences the animation.", hybrid_procedural_speed; 0.0, 3.0, 0.01);
        }
        if o.hybrid_caustics_mode == 3 {
            rows.section("Hybrid caustic shape");
            bw!("Pattern density", "Smaller caustic markings at higher values. Tiles the 181 m Blue Water slope texture.", hybrid_caustics_scale; 1.0, 6.0, 0.05);
            bw!("Focus gain", "Caustic brightness/contrast. Caustic strength is still the master control.", hybrid_caustics_gain; 0.0, 4.0, 0.01);
        }
        bw!("Surface refraction", "Wave distortion of the surface's scene transmission.", blue_water_refraction; 0.0, 0.15, 0.001);
        bw!("Caustic strength", "Strength of the selected caustics.", optics.caustics; 0.0, 4.0, 0.01);
        bw!("Caustic view distance", "Range of wave-curvature and animated caustics, in metres. The last 25% fades; 0 disables culling. Native caustics use their own height gate.", optics.caustic_max_distance_m; 0.0, 500.0, 1.0);
    }

    fn coast_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = OceanSettings::default();
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.ninja_coast_fft_detail = n) }),
            "Coast FFT shading detail", "Fades the finest wave bands first. 1 uses all three bands for shading; wave height, geometry and simulation rate stay the same.",
            "", o.ninja_coast_fft_detail, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(d.ninja_coast_fft_detail)));
        const SIM: [u8; 4] = [3, 2, 1, 0];
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&q) = SIM.get(k) { app.edit_shared_ocean(|o| o.ninja_coast_sim_quality = q) }
            }),
            "Coast sim quality",
            "Resolution of the Coast fluid sim. Swash, foam and sim ripples over its 100 m window. Full is the original port; UE uses the UE water actor's smaller output; Half and Quarter run at 1024 and 512 cells for coarser detail at a fraction of the cost. A change restarts the sim.",
            "r_ninjaCoastSimQuality", &["Full", "UE", "Half", "Quarter"], SIM.iter().position(|q| *q == o.ninja_coast_sim_quality).unwrap_or(usize::MAX));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.ninja_coast_tile_map = on) }),
            "Coast tile map", "Dark streaks across the water. The Coast material's passive tile map, its foam boost and mesh bumps; off also skips its texture reads.",
            "r_ninjaCoastTileMap", o.ninja_coast_tile_map);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_shared_ocean(|o| o.ninja_coast_shore_depth = if k == 0 { 8.0 } else { 0.0 });
            }),
            "Coast sim detail", "Where sim ripples, foam, swash and whitewater appear. Shore only keeps them over seabed shallower than 8 m; open ocean shows the plain sea.",
            "r_ninjaCoastShoreDepth", &["Shore only", "Everywhere"], usize::from(o.ninja_coast_shore_depth <= 0.0));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.ninja_coast_follow_swell = on) }),
            "Coast waves follow sliders", "Surf follows the wave sliders. Shores facing the swell get the strongest surf, wavelength sets how fast it arrives and wave height how strong; off uses the fixed Fluid Ninja waves.",
            "r_ninjaCoastFollowSwell", o.ninja_coast_follow_swell);
        const FOAM: [f32; 4] = [0.0, 2.0, 4.0, 8.0];
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&f) = FOAM.get(k) { app.edit_shared_ocean(|o| o.ninja_coast_open_foam = f) }
            }),
            "Open-sea foam", "Coast foam on open-sea FFT crests. It rides with them, also up close. Needs wave height above 0.",
            "r_ninjaCoastOpenFoam", &["Off", "Light", "Medium", "Heavy"], FOAM.iter().position(|f| (o.ninja_coast_open_foam - f).abs() < 0.01).unwrap_or(usize::MAX));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_shared_ocean(|o| o.ninja_coast_sim_distance = if k == 0 { 0.0 } else { 55.0 });
            }),
            "Coast sim when far", "Hold the sim far from water. Past 55 m (straight line) from the nearest water in its window the sim no longer shades visible water; only the swash height freezes until you come closer.",
            "r_ninjaCoastSimDistance", &["Always run", "Pause past 55 m"], usize::from(o.ninja_coast_sim_distance > 0.0));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.ninja_coast_tile_normals = on) }),
            "Coast tile normals", "The fine honeycomb ripple pattern. Off also skips their texture reads (~0.7 ms at 1440p over open sea).",
            "r_ninjaCoastTileNormals", o.ninja_coast_tile_normals);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_coast_wake_foam = k == 0) }),
            "Coast wake foam", "Velocity foam material. Lake adds the Fluid Ninja Lake material's textured velocity foam over shore and deep water (including fast swash); Coastline keeps the original Coastline material.",
            "r_ninjaCoastWakeFoam", &["Lake", "Coastline"], usize::from(!o.ninja_coast_wake_foam));
    }
}
