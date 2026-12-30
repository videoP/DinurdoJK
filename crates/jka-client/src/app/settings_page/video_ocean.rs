//! Setup > Video > Ocean, natively: water promotion and the Hybrid, Lakes and Tidewater controls.
use super::video::{act, act_n};
use super::{Rows, Value};
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::ui::kit::Tone;

const RENDERERS: [&str; 4] = ["JKA", "Hybrid", "Lakes", "Tidewater"];
const RENDERER_TYPES: [u8; 4] = [0, 3, 4, 5];

/// Whose view from below `underwater_rows` sets.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Water { Stock, Lakes, Tidewater, River }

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
            rows.note("The water surfaces of this map could not be built during play. Stock water shows until you press the update button in the footer.", Tone::Warning);
        } else {
            use crate::runtime::WaterSurfaceStatus as Status;
            match self.water_surface_status {
                Status::Preparing => rows.note("Building this map's water surfaces. Stock water shows until they are ready.", Tone::Warning),
                Status::Compiling => rows.note("Compiling this water renderer's shaders. Stock water shows until they are ready.", Tone::Warning),
                Status::NoWater => rows.note("The loaded map has no water this renderer can replace.", Tone::Dim),
                Status::Failed => rows.note("This water renderer's shaders could not be built. Stock water stays; see latest.log.", Tone::Warning),
                Status::Off | Status::Ready => {}
            }
        }
        self.sea_haze_row(rows);
        // Lakes and the Tidewater ocean are one set of water controls.
        if self.video.ocean && matches!(self.video.ocean_settings.backend, 3 | 4) {
            self.water_look_rows(rows);
            self.wave_rows(rows);
        }
        if self.video.ocean { self.water_reflection_rows(rows); }
        if !self.video.ocean || self.video.ocean_settings.backend != 2 {
            self.underwater_rows(rows, match self.video.ocean_settings.backend {
                _ if !self.video.ocean => Water::Stock,
                3 => Water::Lakes,
                _ => Water::Tidewater,
            });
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
                3 => {}
                4 => self.tidewater_feature_rows(rows),
                _ => self.hybrid_rows(rows),
            }
            self.marine_rows(rows);
        }
        self.reflected_light_rows(rows);
        title
    }

    /// What the promoted waters reflect, one setting for all of them.
    fn water_reflection_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = crate::ocean::WaterReflections::default();
        let hybrid = o.backend == 2;
        rows.section("Water reflections");
        // Hybrid has no planar, map image or cubemap lookup: a saved Planar is SSR there, the other two Sky.
        // Map image is offered where the map's water has one.
        use crate::ocean::WaterReflections as R;
        const MODES: [u8; 6] = [R::OFF, R::CUBEMAP, R::SKY, R::SSR, R::PLANAR, R::MAP];
        const LABELS: [&str; 6] = ["Off", "Cubemaps", "Sky", "SSR", "Planar", "Map image"];
        const HYBRID_MODES: [u8; 3] = [R::OFF, R::SKY, R::SSR];
        const HYBRID_LABELS: [&str; 3] = ["Off", "Sky", "SSR"];
        fn pick(app: &mut App, value: Value, modes: &[u8]) {
            let Value::Index(k) = value else { return };
            if let Some(&mode) = modes.get(k) { app.edit_shared_ocean(|o| o.reflections.mode = mode) }
        }
        let mode = o.reflections.mode;
        let map_image = self.promoted_oceans.iter().any(|pool| pool.environment.is_some());
        let (modes, labels): (&'static [u8], &[&str]) = if hybrid { (&HYBRID_MODES, &HYBRID_LABELS) }
            else { (&MODES, &LABELS[..if map_image || mode == R::MAP { 6 } else { 5 }]) };
        let shown = match mode { R::PLANAR if hybrid => R::SSR, R::MAP | R::CUBEMAP if hybrid => R::SKY, mode => mode };
        let index = |mode: u8| modes.iter().position(|&m| m == mode).unwrap_or(usize::MAX);
        rows.choice(if hybrid { act(|app, value| pick(app, value, &HYBRID_MODES)) } else { act(|app, value| pick(app, value, &MODES)) },
            "Reflection",
            "What the water reflects, for every water renderer. Off: nothing, the sky included; sun glints stay. Cubemaps: the map captured once from several points over each pool, over the sky; no players or movers, and only roughly placed. Sky: the sky only. SSR: also what is on screen. Planar: the world drawn again from below, off-screen parts included; it assumes flat water. Map image: the environment image of the map's own water shader. Hybrid has Off, Sky and SSR.",
            "r_waterReflections", labels, index(shown));
        rows.set_default(Some(Value::Index(index(d.mode))));
        if matches!(shown, R::OFF | R::SKY) { return; }
        self.underwater_reflections_row(rows);
        if hybrid { return; }
        if mode == R::MAP && !map_image {
            rows.note("This map's water has no environment image: it reflects the sky.", Tone::Dim);
        }
        if o.backend == 4 && o.tidewater.frozen > 0.0 {
            rows.note("The frozen sea covers its reflections.", Tone::Dim);
        }
        if mode != R::MAP {
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.reflections.resolution = k.min(2) as u8) }),
                "Reflection resolution", "Resolution of the reflected scene. Lower is softer; ripples stay sharp. On maps with their own mirrors, Planar is always full.",
                "r_waterReflectionResolution", &["Full", "Half", "Quarter"], usize::from(o.reflections.resolution));
            rows.set_default(Some(Value::Index(usize::from(d.resolution))));
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.reflections.strength = n) }),
            "Reflection strength", "How much of the reflected scene, cubemap or map image replaces the reflected sky, or the water's own color from below.",
            "r_waterReflectionStrength", o.reflections.strength, 0.0, 1.0, 0.05);
        rows.set_default(Some(Value::Number(d.strength)));
    }

    /// The one Underwater section, for every water but Hybrid's: what they share first, then what only some have.
    pub(super) fn underwater_rows(&self, rows: &mut Rows, water: Water) {
        let medium = self.video.ocean_settings.underwater_effects != crate::ocean::water_medium::VANILLA;
        rows.section("Underwater");
        self.underwater_effects_rows(rows);
        // Lakes and the Tidewater ocean set their color with the rest of their water.
        if medium && matches!(water, Water::Stock | Water::River) { self.tidewater_medium_rows(rows); }
        // The other waters have it with their reflections (`water_reflection_rows`).
        if water == Water::River { self.underwater_reflections_row(rows); }
        self.caustics_row(rows, water);
        self.dive_lamp_rows(rows);
        if matches!(water, Water::Lakes | Water::Tidewater) { self.underwater_saber_row(rows); }
        if water == Water::Tidewater { self.tidewater_underwater_rows(rows, medium); }
    }

    fn underwater_reflections_row(&self, rows: &mut Rows) {
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.reflections.underwater = on) }),
            "Underwater reflections",
            "The surface seen from below reflects too, fully outside Snell's window. Oceans and lakes use the reflection source, resolution and strength of Water reflections; rivers trace what is on screen.",
            "r_underwaterReflections", self.video.ocean_settings.reflections.underwater);
        rows.set_default(Some(Value::Bool(true)));
    }

    /// One switch per kind of water: on by default over the Tidewater ocean, off over lakes and stock water.
    fn sea_haze_row(&self, rows: &mut Rows) {
        const HELP: &str = "Tidewater's marine air haze and sun rays above water, over the Tidewater ocean, lakes and stock water. Off automatically when map or native fog is active.";
        let backend = self.video.ocean_settings.backend;
        if self.video.ocean && backend == 4 {
            self.ab_row(rows, crate::ocean::AB_NO_HAZE, "Sea haze", HELP);
        } else if !self.video.ocean || backend == 3 {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.sea_haze = on) }),
                "Sea haze", HELP, "r_seaHaze", self.video.ocean_settings.sea_haze);
            rows.set_default(Some(Value::Bool(false)));
        }
    }

    fn caustics_row(&self, rows: &mut Rows, water: Water) {
        let o = &self.video.ocean_settings;
        // Part of the Underwater lighting switch of the Tidewater ocean.
        if water == Water::Tidewater && o.tidewater.ab & 1 != 0 { return; }
        rows.cvar_slider("Caustics", "Moving lines of light on the bed, in every water but the Hybrid ocean. Softer indoors and on maps without a sun. 0 off, 1 is Tidewater's strength.",
            "r_waterCaustics", o.caustics, 0.0, 2.0, 0.05);
        rows.set_default(Some(Value::Number(OceanSettings::default().caustics)));
        if o.caustics > 0.0 || o.reflected_light > 0.0 {
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.caustics_noise = k == 1) }),
                "Caustics pattern", "Also used by Reflected light. Waves: sunlight refracted through simulated waves. Noise: a moving noise pattern made to look the same, cheaper to draw; it does not follow the waves.",
                "r_waterCausticsNoise", &["Waves", "Noise"], usize::from(o.caustics_noise));
            rows.set_default(Some(Value::Index(0)));
        }
    }

    /// One bit of r_tidewaterAB: set turns the feature off.
    fn ab_row(&self, rows: &mut Rows, bit: u16, label: &'static str, help: &'static str) {
        rows.switch(act_n(|app, bit, value| if let Value::Bool(on) = value {
            app.edit_shared_ocean(|o| if on { o.tidewater.ab &= !(bit as u16) } else { o.tidewater.ab |= bit as u16 });
        }, u32::from(bit)), label, help, "r_tidewaterAB", self.video.ocean_settings.tidewater.ab & bit == 0);
        rows.set_default(Some(Value::Bool(true)));
    }

    fn dive_lamp_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.dive_lamp = n) }),
            "Dive lamp", "A lamp held by the camera while underwater. Near surfaces keep their colour; the water turns them blue with distance. 0 off, 1 upstream strength. Works in every water but the Hybrid ocean. It lights the Tidewater ocean's bed, models and corals; in other water, or with dynamic lights off, it brightens the picture.",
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
    }

    fn underwater_saber_row(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.saber_light_range = n) }),
            "Saber light range", "How far a saber lights the seabed, corals, fish and other players under water, times the stock reach. Needs dynamic lights. 1 is stock.",
            "r_tidewaterSaberLightRange", o.tidewater.saber_light_range, 1.0, 5.0, 0.1);
        rows.set_default(Some(Value::Number(d.tidewater.saber_light_range)));
    }

    /// What needs the Tidewater ocean's own simulation, receivers or composite.
    fn tidewater_underwater_rows(&self, rows: &mut Rows, medium: bool) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        if medium {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_shared_ocean(|o| {
                    o.tidewater.shafts_strength = n;
                    // An explicit slider edit supersedes the old on/off menu bit.
                    o.tidewater.ab &= !32u16;
                });
            }), "Light shafts strength", "Moving sun rays underwater. 0 off, 0.5 the default. Applies live. Requires underwater lighting, medium and waterline.",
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
        if medium {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_shared_ocean(|o| {
                    o.tidewater.snow_density = n;
                    // An explicit slider edit supersedes the old on/off menu bit.
                    o.tidewater.ab &= !64u16;
                });
            }), "Marine snow density", "Number of drifting debris specks underwater. 0 disables the draw, 1 is the default (half the original density), 2 is the original density. Applies live.",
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
    }

    /// One choice for stock water, lakes, rivers and the Tidewater ocean.
    fn underwater_effects_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.underwater_effects = k.min(1) as u8) }),
            "Underwater effects", "What you see under water, in all water but the Hybrid ocean. Vanilla: the stock blue tint. Tidewater: water that absorbs and scatters light, in the water's own color. The waterline and lens droplets come with it; light shafts and marine snow need the Tidewater ocean.",
            "r_underwaterEffects", &["Vanilla", "Tidewater"], usize::from(o.underwater_effects));
        rows.set_default(Some(Value::Index(usize::from(d.underwater_effects))));
        if o.underwater_effects == crate::ocean::water_medium::VANILLA { return; }
        self.ab_row(rows, crate::ocean::AB_NO_WATERLINE, "Waterline", "The water's edge across the lens when the camera is half under, in every water but the Hybrid ocean.");
        self.ab_row(rows, crate::ocean::AB_NO_LENS, "Lens droplets", "A sheet of water draining off the lens when the camera surfaces, in every water but the Hybrid ocean. Never in free spectator.");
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
    fn tidewater_medium_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.water_color = rgb) }),
            "Water color", "Transmitted light through 5 m of water at clarity 1. Shared with the Tidewater ocean. Linear RGB.",
            "r_tidewaterWaterColor", o.tidewater.water_color, &[]);
        rows.set_default(Some(Value::Color(d.tidewater.water_color)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.hybrid_transparency = n) }),
            "Clarity", "Lower is murkier. Shared ocean transparency.",
            "r_hybridTransparency", o.hybrid_transparency.clamp(0.3, 2.0), 0.3, 2.0, 0.01);
        rows.set_default(Some(Value::Number(d.hybrid_transparency)));
    }

    /// Independent of the promoted water renderer: stock JKA water reflects too.
    fn reflected_light_rows(&self, rows: &mut Rows) {
        rows.section("Reflected light");
        rows.cvar_slider("Reflected light", "Light mirrored by the water onto walls, ceilings and models above it, as moving caustics. Works with stock water and every water renderer, with or without Relighting. Under open sky it is the sun, and 1 is physical (strongest when the sun is low). Indoors, or on a map without a sun, it is the map's own light around the water, made stronger than real. 0 off.",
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
        let seabed = self.video.ocean_settings.seabed;
        rows.section("Marine environment");
        rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.seabed = v) }),
            "Sandy seabed", "Sand, seagrass and rubble over the ground under the ocean, with small rocks and pebbles. 0 is off, higher adds more rocks and pebbles.",
            "r_seabed", seabed, 0.0, 3.0, 0.1);
        rows.set_default(Some(Value::Number(OceanSettings::default().seabed)));
        rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.reef.density = v) }),
            "Coral reef", "Authored coral on submerged seabed. 0 is off, 1 the regular density, 5 as dense as the reef used to be. Applies live; the first time on a map it is built in the background.",
            "r_reef", reef.density, 0.0, 10.0, 0.1);
        rows.segmented_last(1.0);
        rows.set_default(Some(Value::Number(crate::ocean::reef::Settings::default().density)));
        rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.reef.distance = v) }),
            "Coral distance", "Coral draw distance in metres. 0 is as far as the water clarity lets you see. Far corals are impostors; they fade out at the end of the range.",
            "r_reefDistance", reef.distance, 0.0, crate::ocean::reef::Settings::DISTANCE_MAX, 5.0);
        rows.set_default(Some(Value::Number(crate::ocean::reef::Settings::default().distance)));
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.reef.skip_lods = k as u8) }),
            "Skip LODs", "Go straight from the full mesh to the impostor billboard, without the intermediate LOD meshes. Corals, or corals and map MD3 props.",
            "r_impostorSkipLods", &["Off", "Corals", "Corals + MD3"], reef.skip_lods as usize);
        if reef.enabled() || seabed > 0.0 {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.reef_shadows = on) }),
                "Coral and rock shadows", "Corals and seabed rocks shade the bed, models and each other where the sun reaches the water. In Tidewater also the fish and the light shafts.",
                "r_reefShadows", self.video.ocean_settings.reef_shadows);
            rows.set_default(Some(Value::Bool(true)));
        }
    }

    /// What lakes and the Tidewater ocean look like, one set of controls for both.
    fn water_look_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        let tidewater = o.backend == 4;
        if tidewater {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.ponlai_reflection = on) }),
                "Ponlai reflection", "Reflection averaged over the wave slopes too small to see, with a darkened band at the horizon.",
                "r_tidewaterPonlaiReflection", o.tidewater.ponlai_reflection);
            rows.set_default(Some(Value::Bool(d.tidewater.ponlai_reflection)));
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.ponlai_glint = on) }),
                "Ponlai glint", "Sun glint, and a softer colorless moon glint at night.",
                "r_tidewaterPonlaiGlint", o.tidewater.ponlai_glint);
            rows.set_default(Some(Value::Bool(d.tidewater.ponlai_glint)));
            let v = &self.video;
            if v.sky_backend == 2 && v.fast_sky == 0 && !v.sky_fractal_override {
                rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.ponlai_haze = on) }),
                    "Ponlai haze on the sea", "The Ponlai sky's own haze over the water.",
                    "r_tidewaterPonlaiHaze", o.tidewater.ponlai_haze);
                rows.set_default(Some(Value::Bool(d.tidewater.ponlai_haze)));
            }
        }
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.source_hints = on) }),
            "Source shader hints", "Use each promoted JKA water shader's hue for the default water color and what follows it; lakes also take its ripple height and roughness. A custom water color overrides the hint. Off uses the shared settings; wave settings and clarity are unchanged.",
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
                    if let Some(p) = TidewaterSettings::CONDITIONS.get(k) {
                        // Batch both settings into the existing shared wind setter:
                        // one coherent ocean snapshot plus weather/sky publication.
                        TidewaterSettings::apply_conditions(&mut app.video.ocean_settings, k);
                        app.video.ocean_settings = app.video.ocean_settings.sanitize();
                        app.set_weather_wind_speed(p.wind * OCEAN_UNITS_PER_METER);
                    }
                }),
                "Sea state", "Tidewater Calm, Breezy, Choppy and Storm waves. Sets the weather's wind, wave height and chop plus fetch and whitecaps. Leaves headings and clarity alone.",
                "", &["Calm", "Breezy", "Choppy", "Storm"], TidewaterSettings::conditions_index(o, wind_mps));
            // No default preset reset: archived shared settings can describe a custom sea.
            rows.set_default(None);
        }
        if !tidewater {
            tw!("Wave height (m)", "How far lake waves reach above and below the still water; 0 is flat. Above the default, taller waves are also longer and faster. Lakes only: the ocean keeps its own wave height. With Source shader hints on, each pool's shader scales it, up to 1 m.",
                "r_lakeWaveHeight", lake.wave_height; 0.0, crate::ocean::LakeSettings::MAX_WAVE_HEIGHT, 0.01);
            return;
        }
        let max_height = TidewaterSettings::height_for_swell(2.0).min(60.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.blue_water_waves.height = n) }),
            "Wave height (m)", "Ocean wave height; 0 is flat. Tidewater scales local and swell energy relative to the default, up to its upstream swell range. Lakes have their own. Higher saved values are kept but capped here.",
            "r_blueWaterHeight", o.blue_water_waves.height.min(max_height), 0.0, max_height, 0.01);
        rows.set_default(Some(Value::Number(d.blue_water_waves.height)));
        // A flat sea has nothing for the wave, surf and foam controls to act on.
        let waves = o.blue_water_waves.height > 0.0;
        if waves {
            tw!("Fetch (km)", "Distance the wind has blown over open water: longer fetch, longer and higher waves.", "r_tidewaterFetch", tidewater.fetch; 5.0, 2000.0, 1.0);
            rows.logarithmic_last();
            tw!("Choppiness", "Shared horizontal displacement strength. Tidewater maps the shared default to 0.9 and caps its own chop at 1.6.", "r_blueWaterChoppiness", blue_water_waves.choppiness; 0.0, 4.0, 0.01);
            tw!("Swell direction", "Shared ocean swell heading. The local wind sea follows Weather; the long swell follows this heading unless map authoring overrides it.", "r_blueWaterDirection", blue_water_waves.direction; -180.0, 180.0, 1.0);
            tw!("Whitecaps", "More whitecaps form at less compression and last longer. Independent of post-simulation foam brightness/gain.", "r_tidewaterWhitecaps", tidewater.whitecaps; 0.0, 1.0, 0.01);
            tw!("Calm streaks", "Smooth lanes along the wind where the fine ripples fade out. 1 is the original Tidewater strength; 0 removes them (no cost).", "r_tidewaterSlicks", tidewater.slicks; 0.0, 1.0, 0.05);
            tw!("Wind foam lines", "Long thin lines of foam drawn out by the wind, thicker as it rises. Needs about 5 m/s. 0 removes them (no cost).", "r_tidewaterWindFoam", tidewater.wind_foam; 0.0, 2.0, 0.05);
            tw!("Foam line angle", "Degrees between the wind and its foam lines. 90 is across the wind; 0 is along it, as real windrows.", "r_tidewaterWindFoamAngle", tidewater.wind_foam_angle; 0.0, 90.0, 5.0);
            tw!("Wind sea spray", "Drops and mist torn off breaking crests, from 5 m/s of wind. 0 is off (no cost).", "r_tidewaterSpray", tidewater.spray; 0.0, 2.0, 0.05);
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
                "ShoreBreak shading", "Choose where ShoreBreak colors, reflections and sun glints appear. Shallows blends into the sea's own lighting offshore. Both keep Tidewater FFT waves.",
                "r_tidewaterShoreFullSea", &["Shallows", "Whole ocean"], usize::from(o.tidewater.shore_full_sea));
            rows.set_default(Some(Value::Index(usize::from(d.tidewater.shore_full_sea))));
            tw!("Breaker strength", "Scale the height of breaking waves and the energy of the wash. Zero disables surf.", "r_tidewaterShoreStrength", tidewater.shore_strength; 0.0, 3.0, 0.05);
            tw!("Foam gain", "Shared post-simulation foam strength. Changes visible coverage without regenerating the spectrum.", "r_oceanFoamGain", foam_gain; 0.0, 16.0, 0.05);
        }
        tw!("Frozen ocean", "0 off (no cost). Above 0, slush covers the whole sea, calms the waves and darkens the water below; the value is how much of it carries pancake floes, in patches (1 everywhere).", "r_tidewaterFrozen", tidewater.frozen; 0.0, 1.0, 0.05);
        if o.tidewater.frozen > 0.0 {
            tw!("Floe size", "Pancake floe size over the original study (1: 0.3-1.6 m floes repeating every 6 m; 3: 1-5 m, every 18 m).", "r_tidewaterFrozenFloeScale", tidewater.floe_scale; 0.25, 10.0, 0.05);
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
    }

    fn tidewater_feature_rows(&self, rows: &mut Rows) {
        let waves = self.video.ocean_settings.blue_water_waves.height > 0.0;
        rows.section("A/B features");
        for (bit, label, help) in [
            (1u16, "Underwater lighting", "Caustics and the underwater light maps on the seabed, world and models."),
            (2, "Horizon extension", "Sea rings past the map out to the horizon."),
            (4, "Seabed refraction trace", "The refracted seabed seen through the surface from above."),
            (16, "Faster caustics", "In waves over 0.6 m, draw the wide parts of the caustics at half size. Off draws them as upstream does."),
            (8192, "ShoreBreak lip LOD", "Fewer lip and curl triangles with distance. Off keeps full density everywhere."),
            (16384, "ShoreBreak crest light LOD", "Fewer steps for the sunlight through breaking crests far away. Off keeps 8 everywhere."),
            (32768, "ShoreBreak exit pass: shore only", "Draw the breaking-wave back faces only over the shore field. Off draws all water within 50 m."),
        ] {
            // The ShoreBreak bits have no surf to act on over a flat sea.
            if !waves && matches!(bit, 8192 | 16384 | 32768) { continue; }
            self.ab_row(rows, bit, label, help);
        }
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

        rows.section("Optics");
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
