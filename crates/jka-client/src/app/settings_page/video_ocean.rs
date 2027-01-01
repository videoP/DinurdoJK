//! Setup > Video > Ocean, natively: water promotion and the Ninja, Lakes and Tidewater controls.
use super::video::{act, act_n};
use super::{Rows, Value};
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::ui::kit::Tone;

/// `r_oceanType` values and their names. A build without the private Ninja assets has no Ninja ocean.
const RENDERERS: &[(u8, &str)] = if jka_ninja::INCLUDED {
    &[(0, "JKA"), (3, "Ninja"), (4, "Lakes"), (5, "Tidewater")]
} else {
    &[(0, "JKA"), (4, "Lakes"), (5, "Tidewater")]
};

/// Whose view from below `underwater_rows` sets.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Water { Stock, Ninja, Lakes, Tidewater, River }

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
        let title = ("Ocean".to_owned(), "Stock JKA, Fluid Ninja, lakes / ponds or Tidewater.".to_owned());
        rows.section("Water promotion");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&(kind, _)) = RENDERERS.get(k) {
                    if kind != app.ocean_type() { app.set_ocean_type(kind) }
                }
            }),
            "Water renderer",
            "How map water is promoted. JKA keeps stock water. Ninja is the Fluid Ninja ocean: simulated waves and foam running up the shores around you. Lakes / ponds uses Half-Life 2 (Source) water over subtle noise relief, without ocean FFT or an infinite horizon. Tidewater combines ocean FFT waves with optional ShoreBreak surf on mapped shores. Sky and clouds are independent.",
            "r_ocean", &RENDERERS.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
            RENDERERS.iter().position(|&(kind, _)| kind == self.ocean_type()).unwrap_or(usize::MAX));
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
        // Lakes and the Tidewater ocean are one set of water controls.
        if self.video.ocean && matches!(self.video.ocean_settings.backend, 3 | 4) {
            self.water_look_rows(rows);
            self.wave_rows(rows);
        }
        if self.video.ocean && self.video.ocean_settings.backend == 2 { self.ninja_rows(rows); }
        if self.video.ocean { self.water_reflection_rows(rows); }
        self.underwater_rows(rows, match self.video.ocean_settings.backend {
            _ if !self.video.ocean => Water::Stock,
            2 => Water::Ninja,
            3 => Water::Lakes,
            _ => Water::Tidewater,
        });
        rows.section("Fish");
        rows.cvar_slider("Fish density", "Fish and other wildlife in suitable BSP water with any water renderer. 0 turns wildlife off and 1 gives the standard population. Changes apply live to whole schools.",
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
            if self.video.ocean_settings.backend == 4 { self.tidewater_feature_rows(rows); }
            self.marine_rows(rows);
        }
        self.reflected_light_rows(rows);
        title
    }

    /// What the promoted waters reflect, one setting for all of them.
    fn water_reflection_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = crate::ocean::WaterReflections::default();
        let ninja = o.backend == 2;
        rows.section("Water reflections");
        // Ninja has no planar, map image or cubemap lookup: a saved Planar is SSR there, the other two Sky.
        // Map image is offered where the map's water has one.
        use crate::ocean::WaterReflections as R;
        const MODES: [u8; 6] = [R::OFF, R::CUBEMAP, R::SKY, R::SSR, R::PLANAR, R::MAP];
        const LABELS: [&str; 6] = ["Off", "Cubemaps", "Sky", "SSR", "Planar", "Map image"];
        const NINJA_MODES: [u8; 3] = [R::OFF, R::SKY, R::SSR];
        const NINJA_LABELS: [&str; 3] = ["Off", "Sky", "SSR"];
        fn pick(app: &mut App, value: Value, modes: &[u8]) {
            let Value::Index(k) = value else { return };
            if let Some(&mode) = modes.get(k) { app.edit_shared_ocean(|o| o.reflections.mode = mode) }
        }
        let mode = o.reflections.mode;
        let map_image = self.promoted_oceans.iter().any(|pool| pool.environment.is_some());
        let (modes, labels): (&'static [u8], &[&str]) = if ninja { (&NINJA_MODES, &NINJA_LABELS) }
            else { (&MODES, &LABELS[..if map_image || mode == R::MAP { 6 } else { 5 }]) };
        let shown = match mode { R::PLANAR if ninja => R::SSR, R::MAP | R::CUBEMAP if ninja => R::SKY, mode => mode };
        let index = |mode: u8| modes.iter().position(|&m| m == mode).unwrap_or(usize::MAX);
        rows.choice(if ninja { act(|app, value| pick(app, value, &NINJA_MODES)) } else { act(|app, value| pick(app, value, &MODES)) },
            "Reflection",
            "What the water reflects, for every water renderer. Off: nothing, the sky included; sun glints stay. Cubemaps: the map captured once from several points over each pool, over the sky; no players or movers, and only roughly placed. Sky: the sky only. SSR: also what is on screen. Planar: the world drawn again from below, off-screen parts included; it assumes flat water. Map image: the environment image of the map's own water shader. Ninja has Off, Sky and SSR.",
            "r_waterReflections", labels, index(shown));
        rows.set_default(Some(Value::Index(index(d.mode))));
        if matches!(shown, R::OFF | R::SKY) { return; }
        self.underwater_reflections_row(rows);
        if ninja { return; }
        if mode == R::MAP && !map_image {
            rows.note("This map's water has no environment image: it reflects the sky.", Tone::Dim);
        }
        if self.effective_frozen() > 0.0 {
            rows.note("The ice covers the water's reflections.", Tone::Dim);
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

    /// The one Underwater section, for every water: what they share first, then what only some have.
    pub(super) fn underwater_rows(&self, rows: &mut Rows, water: Water) {
        let medium = self.video.ocean_settings.underwater_effects != crate::ocean::water_medium::VANILLA;
        rows.section("Underwater");
        self.underwater_effects_rows(rows);
        // Lakes and the Tidewater ocean set their color with the rest of their water.
        if medium && matches!(water, Water::Stock | Water::Ninja | Water::River) { self.tidewater_medium_rows(rows); }
        // The other waters have it with their reflections (`water_reflection_rows`).
        if water == Water::River { self.underwater_reflections_row(rows); }
        self.caustics_row(rows, water);
        self.dive_lamp_rows(rows);
        if matches!(water, Water::Ninja | Water::Lakes | Water::Tidewater) { self.underwater_saber_row(rows); }
        if water == Water::Tidewater { self.tidewater_underwater_rows(rows, medium); }
    }

    fn underwater_reflections_row(&self, rows: &mut Rows) {
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.reflections.underwater = on) }),
            "Underwater reflections",
            "The surface seen from below reflects too, fully outside Snell's window. Oceans and lakes use the reflection source, resolution and strength of Water reflections; rivers trace what is on screen.",
            "r_underwaterReflections", self.video.ocean_settings.reflections.underwater);
        rows.set_default(Some(Value::Bool(true)));
    }

    pub(super) fn sea_haze_row(&self, rows: &mut Rows) {
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.sea_haze = on) }),
            "Sea haze", "Blends distant water into the horizon. Shared by all water types and skyboxes.",
            "r_seaHaze", self.video.ocean_settings.sea_haze);
        rows.set_default(Some(Value::Bool(false)));
    }

    fn caustics_row(&self, rows: &mut Rows, water: Water) {
        let o = &self.video.ocean_settings;
        // Part of the Underwater lighting switch of the Tidewater ocean.
        if water == Water::Tidewater && o.tidewater.ab & 1 != 0 { return; }
        rows.cvar_slider("Caustics", "Moving lines of light on the bed. Softer indoors and on maps without a sun. 0 off, 1 is Tidewater's strength.",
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
            "Dive lamp", "A lamp held by the camera while underwater. Near surfaces keep their colour; the water turns them blue with distance. 0 off, 1 upstream strength. Works. It lights the Tidewater ocean's bed, models and corals; in other water, or with dynamic lights off, it brightens the picture.",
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
            "Underwater effects", "What you see under water. Vanilla: the stock blue tint. Tidewater: water that absorbs and scatters light, in the water's own color. The waterline and lens droplets come with it; light shafts and marine snow need the Tidewater ocean.",
            "r_underwaterEffects", &["Vanilla", "Tidewater"], usize::from(o.underwater_effects));
        rows.set_default(Some(Value::Index(usize::from(d.underwater_effects))));
        if o.underwater_effects == crate::ocean::water_medium::VANILLA { return; }
        self.ab_row(rows, crate::ocean::AB_NO_WATERLINE, "Waterline", "The water's edge across the lens when the camera is half under.");
        self.ab_row(rows, crate::ocean::AB_NO_LENS, "Lens droplets", "A sheet of water draining off the lens when the camera surfaces. Never in free spectator.");
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.shimmer = n) }),
            "Underwater shimmer", "Wobble and blur over the view while underwater. 1 the default, 2.5 is Half-Life 2, zero turns it off.",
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
            "Night glow", "Glowing blue plankton at night: along the shore, in surf and foam, and in wakes. Lakes and the Tidewater ocean. 0 is off. Off or by day it costs nothing.",
            "r_waterGlow", o.night_glow, 0.0, 2.0, 0.05);
        rows.set_default(Some(Value::Number(d.night_glow)));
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
                "Sea state", "Tidewater Calm, Breezy, Choppy and Storm waves. Sets the weather's wind, wave height and chop plus fetch and whitecaps. Automatic leaves the wind alone and sets the rest from it, between Calm and Storm, as it changes, with the swell running downwind. Leaves clarity alone.",
                "r_tidewaterAutoSea", &["Calm", "Breezy", "Choppy", "Storm", "Automatic"],
                if o.tidewater.auto_sea { TidewaterSettings::CONDITIONS.len() } else { TidewaterSettings::conditions_index(o, wind_mps) });
            // No default preset reset: archived shared settings can describe a custom sea.
            rows.set_default(None);
        }
        if !tidewater {
            tw!("Wave height (m)", "How far lake waves reach above and below the still water; 0 is flat. Above the default, taller waves are also longer and faster. Lakes only: the ocean keeps its own wave height. With Source shader hints on, each pool's shader scales it, up to 1 m.",
                "r_lakeWaveHeight", lake.wave_height; 0.0, crate::ocean::LakeSettings::MAX_WAVE_HEIGHT, 0.01);
            tw!("Wind foam lines", "Long thin lines of foam drifting downwind. Needs about 10 knots of wind, thicker as it rises. 0 removes them.", "r_lakeWindFoam", lake.wind_foam; 0.0, 2.0, 0.05);
            tw!("Wind spray", "Drops torn off the water near the camera, from 10 knots of wind, full at 25. None on flat lakes. 0 is off (no cost).", "r_lakeSpray", lake.spray; 0.0, 2.0, 0.05);
            self.frozen_rows(rows);
            return;
        }
        let max_height = TidewaterSettings::height_for_swell(2.0).min(60.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.waves.height = n) }),
            "Wave height (m)", "Ocean wave height; 0 is flat. Tidewater scales local and swell energy relative to the default, up to its upstream swell range. Lakes have their own. Higher saved values are kept but capped here.",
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

    /// r_waterFrozen, shared by lakes and Tidewater. Padlocked it follows `r_we snow`.
    fn frozen_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let locked = o.tidewater.frozen < 0.0;
        let shown = self.effective_frozen();
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.frozen = n) }),
            "Frozen water", "Slush covers lakes and the Tidewater ocean and calms them; the value is how much of it carries pancake floes, in patches (1 everywhere). Locked, the water freezes while it snows (r_we snow). Unlock to set your own; 0 is off (no cost).",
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
        let waves = self.video.ocean_settings.waves.height > 0.0;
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

    fn ninja_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.section("Ninja ocean");
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_preset = k.min(1) as u8) }),
            "Scene", "The Fluid Ninja demo scene the water comes from. Open sea is one even field of small waves and foam. Coast simulates the 100 m around you, with waves that run up the map's shores.",
            "r_ninjaOceanPreset", &["Open sea", "Coast"], usize::from(o.ninja_preset));
        rows.set_default(Some(Value::Index(usize::from(d.ninja_preset))));
        if o.ninja_preset == 1 {
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_optimized = k == 1) }),
                "Simulation", "Full is the scene's own 2048 grid. Optimized runs it at 1024: faster, with coarser foam and wash and the same look otherwise. A change restarts the simulation.",
                "r_ninjaOceanOptimized", &["Full", "Optimized"], usize::from(o.ninja_optimized));
            rows.set_default(Some(Value::Index(usize::from(d.ninja_optimized))));
        }
        if !self.authored_oceans.is_empty() {
            rows.note("This map has sailing waves. Only Tidewater draws them; here the sea looks flat while boats still ride the waves.", Tone::Warning);
        }
    }
}
