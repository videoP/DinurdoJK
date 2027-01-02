//! Setup > Video > Water: how the water looks, map rivers and wakes. The renderer, reflections and
//! cost are on Environment quality.
use super::video::{act, act_n};
use super::video_underwater::quality_page_button;
use super::{Rows, Value};
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::ui::kit::Tone;

impl App {
    /// Edit the ocean settings.
    pub(in crate::app) fn edit_shared_ocean(&mut self, edit: impl FnOnce(&mut OceanSettings)) {
        let mut settings = self.video.ocean_settings;
        let sea = |o: &OceanSettings| [o.waves.height, o.waves.choppiness, o.waves.direction, o.tidewater.fetch, o.tidewater.whitecaps];
        let before = sea(&settings);
        edit(&mut settings);
        // A hand-set sea replaces the automatic one.
        if sea(&settings) != before { settings.tidewater.auto_sea = false; }
        self.video.ocean_settings = settings;
        self.commit_ocean_settings();
    }

    pub(super) fn ocean_rows(&self, rows: &mut Rows) -> (String, String) {
        rows.section("Quality");
        rows.note(&format!("Water quality: {}. Quality, reflections and cost are on Environment quality.", self.water_renderer_name()), Tone::Dim);
        self.water_status_note(rows);
        quality_page_button(rows);
        // Lakes and the Tidewater ocean are one set of water controls.
        if self.video.ocean && matches!(self.video.ocean_settings.backend, 3 | 4) {
            self.water_look_rows(rows);
            self.wave_rows(rows);
            if self.video.ocean_settings.backend == 4 { self.lake_wave_rows(rows); }
            if self.video.ocean_settings.backend == 4 { self.tidewater_feature_rows(rows); }
        }
        if self.video.ocean && self.video.ocean_settings.backend == 2 { self.ninja_rows(rows); }
        self.map_river_rows(rows);
        self.water_wake_rows(rows);
        self.reflected_light_rows(rows);
        ("Water".to_owned(), "Colour, waves, map rivers and wakes.".to_owned())
    }

    fn map_river_rows(&self, rows: &mut Rows) {
        use crate::scene::river_promotion::{NINJA, SOURCE, VANILLA};
        let river = self.video.ocean_settings.river;
        rows.section("Rivers");
        if river.mode == VANILLA {
            rows.note("Map rivers keep the map's water. Change Rivers on Environment quality.", Tone::Dim);
        } else {
            let found: &[&str] = if river.mode == SOURCE { &["Conservative", "Aggressive"] } else { &["Conservative", "Aggressive", "Preview"] };
            rows.choice(act(|app, value| if let Value::Index(k) = value {
                    let _ = app.set_console_cvar("r_riverDetection", &k.to_string());
                }),
                "Detection", "Conservative takes clear rivers, Aggressive also slow wide water. Preview simulates them and keeps the map's water visible. Needs a map reload.",
                "r_riverDetection", found, usize::from(river.detection).min(found.len() - 1));
        }
        if river.mode == SOURCE {
            rows.cvar_slider("River waves (m)", "Height of the waves that run downstream. 0 is flat.",
                "r_riverWaves", river.waves, 0.0, crate::ocean::source_river::RiverSettings::MAX_WAVES, 0.01);
            rows.cvar_slider("River foam", "Foam the water carries downstream, most on steep parts, at the banks and around rocks. 0 is off.",
                "r_riverFoam", river.foam, 0.0, 2.0, 0.05);
        }
        if river.mode == NINJA {
            rows.cvar_slider("River flow",
                "How hard the map's rivers flow. Applies at once, but a long river takes a minute to reach full speed.",
                "r_riverPromotionFlow", crate::river_runtime::promotion_flow(), 0.0, crate::river_runtime::PROMOTION_FLOW_MAX, 0.5);
        }
        rows.cvar_switch("River shader hints",
            "Give each promoted river the colour and clarity of the map's own water shader. Off gives every river the same water.",
            "r_riverSourceHints", crate::river_runtime::source_hints());
        rows.cvar_switch("Whitewater spray",
            "Spray where water bends over drops. Unreal's river secondary emitter in fast water; uses the foam minimum depth.",
            "r_riverWhitewater", crate::river_runtime::whitewater());
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                let _ = app.set_console_cvar("r_riverPromotionDebug", if on { "1" } else { "0" });
            }),
            "Show found rivers", "Blue river, orange rejected river, gray other water, green source, red drain. The console lists positions and reasons.",
            "r_riverPromotionDebug", self.river_promotion_debug);
    }

    pub(super) fn sea_haze_row(&self, rows: &mut Rows) {
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.sea_haze = on) }),
            "Sea haze", "Blends distant water into the horizon. Shared by all water types and skyboxes.",
            "r_seaHaze", self.video.ocean_settings.sea_haze);
        rows.set_default(Some(Value::Bool(false)));
    }

    /// One bit of r_tidewaterAB: set turns the feature off.
    pub(super) fn ab_row(&self, rows: &mut Rows, bit: u16, label: &'static str, help: &'static str) {
        rows.switch(act_n(|app, bit, value| if let Value::Bool(on) = value {
            app.edit_shared_ocean(|o| if on { o.tidewater.ab &= !(bit as u16) } else { o.tidewater.ab |= bit as u16 });
        }, u32::from(bit)), label, help, "r_tidewaterAB", self.video.ocean_settings.tidewater.ab & bit == 0);
        rows.set_default(Some(Value::Bool(true)));
    }

    /// Player wakes on every water type.
    fn water_wake_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let ocean = &v.ocean_settings;
        rows.section("Water wake");
        rows.cvar_choice("Water wake",
            "Player wakes on every water type. Off disables all player wakes, including the Fluid Ninja river and ocean wake. Legacy uses the animated JKA wake on unpromoted water and the shared Fluid Ninja wake on lakes, High oceans, Ninja rivers and Ninja ocean. Enhanced applies lake ripple normals to vanilla water instead of the wake shader and enables promoted-water deformation (lakes). Enhanced also enables full-resolution lava and slime wakes. Ambient wave foam is unchanged.",
            "cg_waterwake", &[("0", "Off"), ("1", "Legacy"), ("2", "Enhanced")], &v.water_wake.to_string());
        if v.water_wake == 0 {
            return;
        }
        rows.cvar_slider("Bullet / explosion ripples",
            "Ripples from shots and explosions. Bullets and explosions disturb water and lava through the player wake (japro sailing route). 1 = japro's strengths, 0 off. Needs Water wake on; lava and slime require Enhanced.",
            "cg_waterImpactStrength", v.water_impact_strength, 0.0, 4.0, 0.05);
        rows.display_last(&format!("{:.2}x", v.water_impact_strength));
        if jka_ninja::INCLUDED {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.ninja_wake_height = n) }),
                "Wake height", "How far the Fluid Ninja wake raises a High ocean's surface. 1 is Fluid Ninja's own strength; 0 keeps the surface flat, with ripples and foam only. Lakes and rivers draw ripples and foam without it.",
                "r_tidewaterNinjaWakeHeight", ocean.tidewater.ninja_wake_height, 0.0, 10.0, 0.25);
            rows.set_default(Some(Value::Number(crate::ocean::OceanSettings::default().tidewater.ninja_wake_height)));
        }
        if v.water_wake != 2 {
            return;
        }
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.video.ocean_settings.interaction = on;
                app.commit_ocean_settings();
            }),
            "Player water deformation",
            "Players push the water surface. Lake surfaces. Requires Enhanced wake.",
            "r_oceanInteraction", ocean.interaction);
        rows.set_default(Some(Value::Bool(OceanSettings::default().interaction)));
        if ocean.interaction {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.video.ocean_settings.interaction_strength = n.max(0.0);
                    app.commit_ocean_settings();
                }),
                "Deformation strength",
                "How far players push the water. Applies to every water quality but Vanilla. In Fluid Ninja rivers 1 makes you a solid wall the river piles up against, lower values only drag the water along, and 0 leaves it alone.",
                "r_oceanInteractionStrength", ocean.interaction_strength, 0.0, 20.0, 0.1);
            rows.set_default(Some(Value::Number(OceanSettings::default().interaction_strength)));
        }
    }

    /// Independent of the promoted water renderer: stock JKA water reflects too.
    fn reflected_light_rows(&self, rows: &mut Rows) {
        rows.section("Reflected light");
        rows.cvar_slider("Reflected light", "Light mirrored by the water onto walls, ceilings and models above it, as moving caustics. Works with every water quality, with or without Relighting. Under open sky it is the sun, and 2 is physical (strongest when the sun is low). Indoors, or on a map without a sun, it is the map's own light around the water, made stronger than real. 0 off.",
            "r_waterReflectedLight", self.video.ocean_settings.reflected_light, 0.0, 8.0, 0.1);
        rows.set_default(Some(Value::Number(1.0)));
        if self.video.ocean_settings.reflected_light > 0.0 {
            rows.cvar_slider("Reflected light reach (m)", "How high above the water the reflected light reaches.",
                "r_waterReflectedLightReach", self.video.ocean_settings.reflected_light_reach, 2.0, 60.0, 1.0);
            rows.set_default(Some(Value::Number(8.0)));
        }
    }

    /// What lakes and the Tidewater ocean look like, one set of controls for both.
    fn water_look_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        let tidewater = o.backend == 4;
        rows.section("Look");
        if tidewater {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.ponlai_reflection = on) }),
                "Ponlai reflection", "Reflection averaged over the wave slopes too small to see, with a darkened band at the horizon.",
                "r_tidewaterPonlaiReflection", o.tidewater.ponlai_reflection);
            rows.set_default(Some(Value::Bool(d.tidewater.ponlai_reflection)));
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.ponlai_glint = on) }),
                "Ponlai glint", "Sun glint, and a softer colorless moon glint at night.",
                "r_tidewaterPonlaiGlint", o.tidewater.ponlai_glint);
            rows.set_default(Some(Value::Bool(d.tidewater.ponlai_glint)));
        }
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.source_hints = on) }),
            "Source shader hints", "Give each water the colour and clarity of the map's own water shader; lakes also take its ripple height and roughness. A custom water color overrides the hint. Off uses the shared settings; wave settings and clarity are unchanged.",
            "r_tidewaterSourceHints", o.tidewater.source_hints);
        rows.set_default(Some(Value::Bool(d.tidewater.source_hints)));
        rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.water_color = rgb) }),
            "Water color", "Transmitted light through 5 m of water at clarity 1. Darker channels are absorbed more; scattering and wave crest colors follow it. Linear RGB.",
            "r_tidewaterWaterColor", o.tidewater.water_color, &[]);
        rows.set_default(Some(Value::Color(d.tidewater.water_color)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.hybrid_transparency = n) }),
            "Clarity", "Shared ocean transparency. Lower means more suspended sediment and plankton (greener, murkier). Surface range: 0.3..2.",
            "r_hybridTransparency", o.hybrid_transparency.clamp(0.3, 2.0), 0.3, 2.0, 0.01);
        rows.set_default(Some(Value::Number(d.hybrid_transparency)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.night_glow = n) }),
            "Night glow", "Glowing blue plankton at night: along the shore, in surf and foam, and in wakes. Every water but Vanilla and Fluid Ninja. 0 is off. Off or by day it costs nothing.",
            "r_waterGlow", o.night_glow, 0.0, 2.0, 0.05);
        rows.set_default(Some(Value::Number(d.night_glow)));
        use crate::ocean::WaterReflections as R;
        if !matches!(o.reflections.mode, R::OFF | R::SKY) {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.reflections.strength = n) }),
                "Reflection strength", "How much of the reflected scene, cubemap or map image replaces the reflected sky, or the water's own color from below.",
                "r_waterReflectionStrength", o.reflections.strength, 0.0, 1.0, 0.05);
            rows.set_default(Some(Value::Number(d.reflections.strength)));
        }
    }

    /// Wave height for lakes and the Tidewater ocean, and the rest of the latter's sea.
    fn wave_rows(&self, rows: &mut Rows) {
        use crate::ocean::{TidewaterSettings, OCEAN_UNITS_PER_METER};
        let o = &self.video.ocean_settings;
        let d = OceanSettings::default();
        let tidewater = o.backend == 4;
        rows.section("Waves");
        macro_rules! tw {
            ($label:literal, $help:literal, $cvar:literal, $($f:ident).+ ; $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.$($f).+ = n) }),
                    $label, $help, $cvar, o.$($f).+, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$($f).+)));
            };
        }
        if tidewater {
            let wind_mps = self.effective_weather_wind().speed / OCEAN_UNITS_PER_METER;
            rows.choice(act(|app, value| if let Value::Index(k) = value {
                    if k == TidewaterSettings::CONDITIONS.len() {
                        app.edit_shared_ocean(|o| o.tidewater.auto_sea = true);
                    } else if let Some(p) = TidewaterSettings::CONDITIONS.get(k) {
                        // Batch both settings into the existing shared wind setter:
                        // one coherent ocean snapshot plus weather/sky publication.
                        TidewaterSettings::apply_conditions(&mut app.video.ocean_settings, k);
                        app.video.ocean_settings = app.video.ocean_settings.sanitize();
                        app.set_weather_wind_speed(p.wind * OCEAN_UNITS_PER_METER);
                    }
                }),
                "Sea state", "Calm, breezy, choppy or storm waves. Sets the weather's wind, wave height and chop plus fetch and whitecaps. Automatic leaves the wind alone and sets the rest from it, between Calm and Storm, as it changes, with the swell running downwind. Leaves clarity alone.",
                "r_tidewaterAutoSea", &["Calm", "Breezy", "Choppy", "Storm", "Automatic"],
                if o.tidewater.auto_sea { TidewaterSettings::CONDITIONS.len() } else { TidewaterSettings::conditions_index(o, wind_mps) });
            // No default preset reset: archived shared settings can describe a custom sea.
            rows.set_default(None);
        }
        if !tidewater {
            self.lake_wave_rows(rows);
            self.frozen_rows(rows);
            return;
        }
        let max_height = TidewaterSettings::height_for_swell(2.0).min(60.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.waves.height = n) }),
            "Wave height (m)", "Ocean wave height; 0 is flat. Scales local and swell energy relative to the default, up to its upstream swell range. Lakes have their own. Higher saved values are kept but capped here.",
            "r_blueWaterHeight", o.waves.height.min(max_height), 0.0, max_height, 0.01);
        rows.set_default(Some(Value::Number(d.waves.height)));
        // A flat sea has nothing for the wave, surf and foam controls to act on.
        let waves = o.waves.height > 0.0;
        if waves {
            tw!("Fetch (km)", "Distance the wind has blown over open water: longer fetch, longer and higher waves.", "r_tidewaterFetch", tidewater.fetch; 5.0, 2000.0, 1.0);
            rows.logarithmic_last();
            tw!("Choppiness", "Shared horizontal displacement strength. Tidewater maps the shared default to 0.9 and caps its own chop at 1.6.", "r_blueWaterChoppiness", waves.choppiness; 0.0, 4.0, 0.01);
            tw!("Swell direction", "Shared ocean swell heading. The local wind sea follows Weather; the long swell follows this heading unless map authoring overrides it. Sea state Automatic sets it downwind.", "r_blueWaterDirection", waves.direction; -180.0, 180.0, 1.0);
            tw!("Whitecaps", "More whitecaps form at less compression and last longer. Independent of post-simulation foam brightness/gain.", "r_tidewaterWhitecaps", tidewater.whitecaps; 0.0, 1.0, 0.01);
            tw!("Calm streaks", "Smooth lanes along the wind where the fine ripples fade out. 1 is the original Tidewater strength; 0 removes them (no cost).", "r_tidewaterSlicks", tidewater.slicks; 0.0, 1.0, 0.05);
            tw!("Wind foam lines", "Long thin lines of foam drawn out by the wind, thicker as it rises. Needs about 5 m/s. 0 removes them (no cost).", "r_tidewaterWindFoam", tidewater.wind_foam; 0.0, 2.0, 0.05);
            tw!("Wind sea spray", "Drops and mist torn off breaking crests, from 5 m/s of wind. 0 is off (no cost).", "r_tidewaterSpray", tidewater.spray; 0.0, 2.0, 0.05);
            tw!("Vehicle wakes", "Spray, splashes and a wake of foam from vehicles in the water. 0 is off (no cost).", "r_tidewaterVehicleWake", tidewater.vehicle_wake; 0.0, 2.0, 0.05);
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.tidewater.shore_full_sea = k == 1) }),
                "ShoreBreak shading", "Choose where ShoreBreak colors, reflections and sun glints appear. Shallows blends into the sea's own lighting offshore. Both keep Tidewater FFT waves.",
                "r_tidewaterShoreFullSea", &["Shallows", "Whole ocean"], usize::from(o.tidewater.shore_full_sea));
            rows.set_default(Some(Value::Index(usize::from(d.tidewater.shore_full_sea))));
            tw!("Breaker strength", "Scale the height of breaking waves and the energy of the wash. Zero disables surf.", "r_tidewaterShoreStrength", tidewater.shore_strength; 0.0, 3.0, 0.05);
            tw!("Foam gain", "Shared post-simulation foam strength. Changes visible coverage without regenerating the spectrum.", "r_oceanFoamGain", foam_gain; 0.0, 16.0, 0.05);
        }
        self.frozen_rows(rows);
        if waves {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.map_authoring = on) }),
                "Map-authored sea state", "Use the first authored ocean's swell direction and scale wave height, chop and whitecaps. Wind direction always follows Weather.",
                "r_tidewaterMapAuthoring", o.tidewater.map_authoring);
            rows.set_default(Some(Value::Bool(d.tidewater.map_authoring)));
            if o.tidewater.map_authoring && !self.authored_oceans.is_empty() {
                rows.note("Map sea state active. Displayed sliders are saved shared values; the map modifies the effective Tidewater sea.", Tone::Dim);
            }
        }
    }

    /// The waves of lakes, and of every water with Water quality Standard.
    fn lake_wave_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        if o.backend == 4 { rows.section("Lake waves"); }
        macro_rules! tw {
            ($label:literal, $help:literal, $cvar:literal, $($f:ident).+ ; $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.$($f).+ = n) }),
                    $label, $help, $cvar, o.$($f).+, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$($f).+)));
            };
        }
        tw!("Wave height (m)", "How far lake waves reach above and below the still water; 0 is flat. Above the default, taller waves are also longer and faster. With Water quality High the ocean has its own. With Source shader hints on, each pool's shader scales it, up to 1 m.",
            "r_lakeWaveHeight", lake.wave_height; 0.0, crate::ocean::LakeSettings::MAX_WAVE_HEIGHT, 0.01);
        tw!("Wind foam lines", "Long thin lines of foam drifting downwind. Needs about 10 knots of wind, thicker as it rises. 0 removes them.", "r_lakeWindFoam", lake.wind_foam; 0.0, 2.0, 0.05);
        tw!("Wind spray", "Drops torn off the water near the camera, from 10 knots of wind, full at 25. None on flat lakes. 0 is off (no cost).", "r_lakeSpray", lake.spray; 0.0, 2.0, 0.05);
    }

    /// r_waterFrozen, shared by lakes and Tidewater. Padlocked it follows `r_we snow`.
    fn frozen_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let locked = o.tidewater.frozen < 0.0;
        let shown = self.effective_frozen();
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.frozen = n) }),
            "Frozen water", "Slush covers lakes and oceans and calms them; the value is how much of it carries pancake floes, in patches (1 everywhere). Locked, the water freezes while it snows (r_we snow). Unlock to set your own; 0 is off (no cost).",
            "r_waterFrozen", shown, 0.0, 1.0, 0.05);
        rows.display_last(&if shown > 0.0 { format!("{shown:.2}") } else { "Off".to_owned() });
        rows.lock_last(act(|app, value| if let Value::Bool(on) = value {
            let frozen = if on { crate::ocean::FROZEN_BY_WEATHER } else { app.effective_frozen() };
            app.edit_shared_ocean(|o| o.tidewater.frozen = frozen)
        }), locked);
        if shown > 0.0 {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.floe_scale = n) }),
                "Floe size", "Pancake floe size over the original study (1: 0.3-1.6 m floes repeating every 6 m; 3: 1-5 m, every 18 m).",
                "r_waterFrozenFloeScale", o.tidewater.floe_scale, 0.25, 10.0, 0.05);
            rows.set_default(Some(Value::Number(crate::ocean::OceanSettings::default().tidewater.floe_scale)));
        }
    }

    fn tidewater_feature_rows(&self, rows: &mut Rows) {
        self.ab_row(rows, 2, "Horizon extension", "Sea rings past the map out to the horizon.");
        self.ab_row(rows, 4, "Seabed refraction trace", "The refracted seabed seen through the surface from above.");
    }

    fn ninja_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.section("Ninja ocean");
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_preset = k.min(1) as u8) }),
            "Scene", "The Fluid Ninja demo scene the water comes from. Open sea is one even field of small waves and foam. Coast simulates the 100 m around you, with waves that run up the map's shores.",
            "r_ninjaOceanPreset", &["Open sea", "Coast"], usize::from(o.ninja_preset));
        rows.set_default(Some(Value::Index(usize::from(d.ninja_preset))));
        if !self.authored_oceans.is_empty() {
            rows.note("This map has sailing waves. Only Water quality High draws them; here the sea looks flat while boats still ride the waves.", Tone::Warning);
        }
    }
}
