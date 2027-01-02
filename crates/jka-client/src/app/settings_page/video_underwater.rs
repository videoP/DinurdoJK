//! Setup > Video > Underwater: the look under every kind of water. The method and its cost are on
//! Environment quality.
use super::video::{act, VideoId};
use super::{Rows, Value};
use crate::app::egui_menu::VideoSection;
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::ui::kit::Tone;

/// Jump to the page that holds the rendering method and cost of what this page tunes.
pub(super) fn quality_page_button(rows: &mut Rows) {
    let open: VideoId = act(|app, _| app.video_section = VideoSection::EnvironmentQuality);
    rows.buttons("", &[(open.into(), "Environment quality", false)]);
}

impl App {
    pub(super) fn underwater_rows(&self, rows: &mut Rows) -> (String, String) {
        let o = &self.video.ocean_settings;
        let d = OceanSettings::default();
        let medium = o.underwater_effects != crate::ocean::water_medium::VANILLA;
        // The selected promoted water: 2 Ninja, 3 Lakes, 4 Tidewater. None is stock.
        let backend = self.video.ocean.then_some(o.backend);
        let tidewater = backend == Some(4);

        rows.section("Underwater");
        if !medium {
            rows.note("Vanilla underwater is selected. The waterline, haze and light controls need Tidewater underwater effects.", Tone::Dim);
        }
        quality_page_button(rows);
        if medium {
            // Lakes and the Tidewater ocean set their color with the rest of their water.
            if !matches!(backend, Some(3 | 4)) { self.tidewater_medium_rows(rows); }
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
        if tidewater {
            self.ab_row(rows, 1, "Underwater lighting", "Caustics and the underwater light maps on the seabed, world and models.");
        }
        // Part of the Underwater lighting switch of the Tidewater ocean.
        if !(tidewater && o.tidewater.ab & 1 != 0) {
            rows.cvar_slider("Caustics", "Moving lines of light on the bed. Softer indoors and on maps without a sun. 0 off, 1 is Tidewater's strength.",
                "r_waterCaustics", o.caustics, 0.0, 2.0, 0.05);
            rows.set_default(Some(Value::Number(d.caustics)));
        }
        self.dive_lamp_rows(rows);
        if backend.is_some() { self.underwater_saber_row(rows); }
        if tidewater { self.tidewater_underwater_rows(rows, medium); }

        // A viewer preference of the fluid editor's rivers: the selected fluid's, and the default.
        let river = self.river_view();
        let river_default = crate::river_settings::Settings::default();
        rows.section("Inside lava and slime");
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_river(|s| s.underwater_visibility = n) }),
            "Lava and slime visibility", "How far you see inside river lava and slime, in map units: an eighth of this.",
            "r_riverUnderwaterVisibility", river.underwater_visibility, 1.0, 65536.0, 1.0);
        rows.set_default(Some(Value::Number(river_default.underwater_visibility)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_river(|s| s.underwater_darkening = n) }),
            "Lava and slime darkening depth", "How deep light reaches inside river lava and slime, in map units: an eighth of this. Larger values darken more slowly.",
            "r_riverUnderwaterDarkening", river.underwater_darkening, 1.0, 65536.0, 1.0);
        rows.set_default(Some(Value::Number(river_default.underwater_darkening)));

        ("Underwater".to_owned(), "What you see under water, lava and slime.".to_owned())
    }

    fn dive_lamp_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.dive_lamp = n) }),
            "Dive lamp", "A lamp held by the camera while underwater. Near surfaces keep their colour; the water turns them blue with distance. 0 off, 1 upstream strength. Works. It lights a High ocean's bed, models and corals; in other water, or with dynamic lights off, it brightens the picture.",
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
        // Part of the Underwater lighting switch above.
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

    /// The Tidewater medium's color and clarity, for the water that has none of its own.
    fn tidewater_medium_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.color(act(|app, value| if let Value::Color(rgb) = value { app.edit_shared_ocean(|o| o.tidewater.water_color = rgb) }),
            "Water color", "Transmitted light through 5 m of water at clarity 1. Shared with High oceans. Linear RGB.",
            "r_tidewaterWaterColor", o.tidewater.water_color, &[]);
        rows.set_default(Some(Value::Color(d.tidewater.water_color)));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.hybrid_transparency = n) }),
            "Clarity", "Lower is murkier. Shared ocean transparency.",
            "r_hybridTransparency", o.hybrid_transparency.clamp(0.3, 2.0), 0.3, 2.0, 0.01);
        rows.set_default(Some(Value::Number(d.hybrid_transparency)));
    }
}
