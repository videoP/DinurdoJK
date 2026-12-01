//! Setup > Video > Ocean, natively: water promotion and the Godot, Blue
//! Water / Hybrid and Lakes controls (egui `egui_water`, `egui_blue_water`,
//! `egui_lakes`).
use super::video::{act, act_n, act_text, VideoId};
use super::{step_decimals, Rows, Value};
use crate::app::egui_settings::{
    OCEAN_FOAM_COLOR, OCEAN_MAP_SIZE, OCEAN_MESH_QUALITY, OCEAN_NORMAL_STRENGTH, OCEAN_ROUGHNESS, OCEAN_SEA_SPRAY,
    OCEAN_UPDATES, OCEAN_WATER_COLOR, OCEAN_WIND_FOAM,
};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ocean::{links, OceanSettings};
use crate::ui::kit::Tone;

const RENDERERS: [&str; 5] = ["Off / JKA", "Godot", "Blue Water", "Hybrid", "Lakes / ponds"];
const MAP_SIZES: [u32; 4] = [128, 256, 512, 1024];
const CASCADE_FIELDS: [(&str, &str, f32, f32); 12] = [
    ("Tile length X", "Repeat size along X, in metres. Larger values carry broader waves and repeat less often.", 1.0, 2000.0),
    ("Tile length Y", "Repeat size along Y, in metres. Keeping X and Y different makes repetition less obvious.", 1.0, 2000.0),
    ("Displacement scale", "Geometric displacement multiplier. Reduce it on higher-frequency cascades to avoid over-busy silhouettes.", 0.0, 2.0),
    ("Normal scale", "Shading-normal multiplier. Adds small-scale sparkle/chop without the same amount of geometry displacement.", 0.0, 2.0),
    ("Spectrum wind speed", "Reference wind of this TMA/JONSWAP spectrum, in m/s. Changes spectrum energy and peak frequency; separate from live weather wind.", 0.0001, 60.0),
    ("Spectrum angle offset", "Offset from the authored swell heading, in degrees. Lets cascades cross rather than stack in one direction.", -360.0, 360.0),
    ("Fetch length", "Distance from shoreline / wind fetch, in kilometres. Longer fetch gives more developed waves.", 0.1, 1000.0),
    ("Directional concentration", "Energy around the preferred heading. GodotOceanWaves calls this swell; it is not your authored swell height.", 0.0, 2.0),
    ("Spread", "Directional versus isotropic wave energy. Higher allows more energy away from the preferred heading.", 0.0, 1.0),
    ("Detail", "Small-wave suppression. Lower attenuates high-frequency waves; 1 keeps the full tail.", 0.0, 1.0),
    ("Whitecap threshold", "How readily crests foam. Higher makes whitecaps trigger more readily in this implementation.", 0.0, 2.0),
    ("Foam amount", "Per-cascade foam growth multiplier. Lifetime is the main Foam lifetime setting.", 0.0, 10.0),
];

fn text_for(value: f32, step: f32) -> String {
    let decimals = step_decimals(step);
    format!("{value:.decimals$}")
}

fn cascade_field(c: &mut crate::ocean::CascadeSettings, field: usize) -> Option<&mut f32> {
    Some(match field {
        0 => &mut c.tile_length[0],
        1 => &mut c.tile_length[1],
        2 => &mut c.displacement_scale,
        3 => &mut c.normal_scale,
        4 => &mut c.wind_speed,
        5 => &mut c.wind_direction,
        6 => &mut c.fetch_length,
        7 => &mut c.swell,
        8 => &mut c.spread,
        9 => &mut c.detail,
        10 => &mut c.whitecap,
        11 => &mut c.foam_amount,
        _ => return None,
    })
}

/// Water (0), foam (1) and underwater fog (2) colour channels of the
/// Godot ocean, as `color * 3 + channel`.
fn godot_color(s: &mut OceanSettings, n: u32) -> Option<&mut f32> {
    let channel = (n % 3) as usize;
    Some(match n / 3 {
        0 => &mut s.water_color[channel],
        1 => &mut s.foam_color[channel],
        2 => &mut s.optics.fog_color[channel],
        _ => return None,
    })
}

impl App {
    /// The Godot ocean settings the page shows: the selected promoted pool's
    /// effective settings, or the shared ones (with authored waves when an
    /// authored ocean is targeted). `Some(index)` for a promoted pool.
    fn ocean_view(&self) -> (OceanSettings, Option<usize>) {
        let promoted = self.promoted_oceans.iter().position(|p| self.ocean_settings_target == p.index as i32);
        let mut settings = if let Some(index) = promoted {
            let pool = &self.promoted_oceans[index];
            let local = self.promoted_ocean_overrides.iter().find(|(slot, _)| *slot == pool.index).map(|(_, s)| *s);
            crate::ocean::appearance::surface_settings(self.video.ocean_settings, pool, local)
        } else {
            let mut shared = self.video.ocean_settings;
            if self.ocean_settings_target > -2 {
                shared.apply_links(false);
            }
            shared
        };
        if self.ocean_settings_target <= -2 && !self.authored_ocean_preview {
            if let Some(ocean) = self.authored_oceans.get(self.authored_ocean_selected.min(self.authored_oceans.len().saturating_sub(1))) {
                settings.authored = ocean.waves;
            }
        }
        (settings, promoted)
    }

    /// Edit the Godot ocean exactly as the egui page commits a change: a
    /// promoted pool gets a local override, otherwise the shared settings.
    pub(super) fn edit_ocean(&mut self, edit: impl FnOnce(&mut OceanSettings, &mut u8)) {
        let (mut settings, promoted) = self.ocean_view();
        let mut link_bits = self.video.ocean_settings.links;
        edit(&mut settings, &mut link_bits);
        settings.links = link_bits;
        if link_bits != self.video.ocean_settings.links {
            self.video.ocean_settings.links = link_bits;
            if promoted.is_some() {
                self.commit_ocean_settings();
            }
        }
        if let Some(index) = promoted {
            let slot = self.promoted_oceans[index].index;
            self.promoted_ocean_overrides.retain(|(i, _)| *i != slot);
            self.promoted_ocean_overrides.push((slot, settings));
            self.render_command(crate::renderer::RenderCommand::SetPromotedOceanSettings(self.promoted_ocean_overrides.clone()));
            self.publish_ui();
        } else {
            self.video.ocean_settings = settings;
            self.commit_ocean_settings();
        }
    }

    /// Edit the shared ocean settings (Blue Water, Hybrid, Lakes).
    pub(super) fn edit_shared_ocean(&mut self, edit: impl FnOnce(&mut OceanSettings)) {
        let mut settings = self.video.ocean_settings;
        edit(&mut settings);
        self.video.ocean_settings = settings;
        self.commit_ocean_settings();
    }

    /// Per-frame upkeep the egui page did while drawing: an authored ocean
    /// target shows (and edits) its server waves unless previewing.
    pub(super) fn tick_ocean_page(&mut self) {
        if self.ocean_settings_target <= -2 && !self.authored_oceans.is_empty() {
            self.authored_ocean_selected = self.authored_ocean_selected.min(self.authored_oceans.len() - 1);
            if !self.authored_ocean_preview {
                let waves = self.authored_oceans[self.authored_ocean_selected].waves;
                if self.video.ocean_settings.authored != waves {
                    self.video.ocean_settings.authored = waves;
                }
            }
        }
    }

    pub(super) fn ocean_rows(&self, rows: &mut Rows) -> (String, String) {
        let title = ("Ocean".to_owned(), "Stock JKA, Godot, Blue Water or Hybrid promoted water.".to_owned());
        rows.section("Water promotion");
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if k as u8 != app.ocean_type() { app.set_ocean_type(k.min(4) as u8) }
            }),
            "Water renderer",
            "How map water is promoted. Off keeps stock JKA water. Lakes / ponds uses Half-Life 2 (Source) water over subtle noise relief, without ocean FFT or an infinite horizon. Switch live to compare; sky and clouds are independent.",
            "r_ocean", &RENDERERS, usize::from(self.ocean_type()).min(4));
        if !self.video.ocean {
            rows.note("Stock JKA water is active; promoted-ocean simulation and shading are off.", Tone::Dim);
            return title;
        }
        if !self.applied_ocean {
            rows.note("Ocean resources need Apply: this renderer started without them.", Tone::Warning);
        }
        match self.video.ocean_settings.backend {
            3 => self.lake_rows(rows),
            0 => self.godot_ocean_rows(rows),
            _ => self.blue_water_rows(rows),
        }
        title
    }

    fn lake_rows(&self, rows: &mut Rows) {
        let lake = &self.video.ocean_settings.lake;
        let d = crate::ocean::LakeSettings::default();
        rows.section("Blue Water lakes & ponds");
        rows.note("Half-Life 2 water: refraction and reflection blended by Fresnel, with depth fog, over gentle moving relief. Pools keep their level and outline.", Tone::Faint);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.lake.source_hints = on) }),
            "Source shader hints",
            "Pools inherit cues from their JKA shader. Color, amplitude, roughness and movement; the color cue only applies while Water color is at its default. Off restores the shared Lake appearance for A/B tests.",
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
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.lake.source_style = k.min(1) as u8) }),
            "Water type",
            "HL2 water material. Canal: water_canals_water2 (animated normal, 128-unit tiles, strong refraction). Open water: water_coast01 (static normal, three scrolling layers, 768-unit tiles, gentle refraction).",
            "r_lakeSourceStyle", &["Canal", "Open water"], usize::from(lake.source_style.min(1)));
        rows.set_default(Some(Value::Index(usize::from(d.source_style.min(1)))));
        lake!("Cubemap fade (m)", "Distance where reflections fade to the sky cubemap. Fully at 1.5x (HL2 canals: 50/75 m); 0 keeps real reflections everywhere.", source_cubemap_fade, 0.0, 500.0, 1.0);
        lake!("Fog distance (feet)", "One fog distance above and below the surface. From above: underwater distance where the bed reaches the fog color (Source $fogend), also the depth below which submerged geometry is culled. Underwater (Source effects): where fog reaches 95%.", opaque_depth, 0.25, 100.0, 0.25);
        lake!("Distortion", "Scales HL2 refraction and reflection amounts. Canal 2.1/0.3, open water 0.5/0.25; the default 0.026 is exactly HL2. Fades out in shallow water.", cheap_refraction, 0.0, 0.05, 0.001);
        for (channel, label) in ["Water color red", "Water color green", "Water color blue"].into_iter().enumerate() {
            rows.slider(act_n(|app, channel, value| if let Value::Number(n) = value {
                    app.edit_shared_ocean(|o| o.lake.deep_color[channel as usize] = n);
                }, channel as u32),
                label, "The lake's color above and below the surface. What deep or distant water fades to from above (Source $fogcolor), and the underwater fog in every mode.",
                "r_lakeDeepColor", lake.deep_color[channel], 0.0, 1.0, 0.01);
            rows.set_default(Some(Value::Number(d.deep_color[channel])));
        }
        let source_underwater = lake.underwater_mode == crate::ocean::SOURCE_UNDERWATER_MODE;
        if !source_underwater {
            lake!("Underwater visibility", "How far you see while submerged. For Godot fog and Fluid Ninja; also their cull distance. Higher is clearer.", transparency, 0.1, 10.0, 0.05);
        }
        let mut modes: Vec<(u8, &str)> = vec![(4, "Godot fog")];
        if jka_ninja::INCLUDED {
            modes.push((crate::ocean::NINJA_UNDERWATER_MODE, "Fluid Ninja"));
        }
        modes.push((crate::ocean::SOURCE_UNDERWATER_MODE, "Source"));
        let labels: Vec<&str> = modes.iter().map(|(_, label)| *label).collect();
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                let mut modes = vec![4u8];
                if jka_ninja::INCLUDED { modes.push(crate::ocean::NINJA_UNDERWATER_MODE); }
                modes.push(crate::ocean::SOURCE_UNDERWATER_MODE);
                if let Some(&mode) = modes.get(k) { app.edit_shared_ocean(|o| o.lake.underwater_mode = mode) }
            }),
            "Underwater effects",
            "View while submerged. Godot fog is the shared Hybrid submerged fog in the lake's Water color. Fluid Ninja uses the Ninja river's look: distortion, distance tint, waterline meniscus and caustics. Source is HL2's underwater view from the chosen material. Each costs only while underwater.",
            "r_lakeUnderwaterMode", &labels, modes.iter().position(|(m, _)| *m == lake.underwater_mode).unwrap_or(usize::MAX));
        if jka_ninja::INCLUDED && source_underwater {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.lake.underwater_caustics = on) }),
                "Underwater caustics", "Fluid Ninja caustics below the surface. With Source underwater effects, on the lakebed and everything submerged, dimmed by the water fog.",
                "r_lakeUnderwaterCaustics", lake.underwater_caustics);
        }
        if jka_ninja::INCLUDED {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.lake.caustics = on) }),
                "Caustics", "Animated caustics on the lakebed. The Fluid Ninja ocean's caustics seen through the water, dimmed by depth and faded past 30-50 m; your wake distorts and brightens them.",
                "r_lakeCaustics", lake.caustics);
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.lake_ninja_wake = on) }),
                "Fluid Ninja wake", "Ripples and foam trails behind players. A Fluid Ninja water simulation (the Lake demo) follows the camera; off frees it. Needs Water wake (Effects) not Off.",
                "r_lakeNinjaWake", self.video.ocean_settings.lake_ninja_wake);
        }
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.lake.reflection_mode = k.min(2) as u8) }),
            "Lake reflection source",
            "What the lake reflects. Independent of global reflection settings. Sky uses the environment. SSR traces the visible scene and falls back to sky. Planar renders a reduced-resolution world view and can include off-screen objects.",
            "", &["Sky", "SSR", "Planar"], usize::from(lake.reflection_mode.min(2)));
        rows.set_default(Some(Value::Index(usize::from(d.reflection_mode.min(2)))));
        rows.buttons("Restore every lake setting.", &[(act(|app, _| app.edit_shared_ocean(|o| o.lake = crate::ocean::LakeSettings::default())).into(), "Reset lake", false)]);
    }

    fn blue_water_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = OceanSettings::default();
        let hybrid = o.backend == 2;
        macro_rules! bw {
            ($label:literal, $help:literal, $($f:ident).+ ; $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.$($f).+ = n) }),
                    $label, $help, "", o.$($f).+, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$($f).+)));
            };
        }
        rows.section(if hybrid { "Hybrid ocean" } else { "Blue Water ocean" });
        rows.note(if hybrid { "Native Blue Water surface above; JKA/Godot optics and surface while submerged." }
            else { "Original Blue Water ocean surface, waves and optical material." }, Tone::Faint);
        if hybrid {
            let count = if jka_ninja::INCLUDED { 5 } else { 4 };
            let labels = ["Original", "Optimized", "Sky only", "Adaptive + glints", "Ninja + FFT"];
            rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.hybrid_material = k.min(4) as u8) }),
                "Ocean quality",
                "Hybrid surface material. Adaptive (experimental) keeps native-resolution pixels and FFT geometry, restores near fine ripples and pixel-size sun sparkles, and skips fully filtered FFT reads farther away. Optimized removes those details. Sky only is optimized with SSR forced off. Original is the full Bluewater material. Changes apply live.",
                "r_hybridMaterial", &labels[..count], usize::from(o.hybrid_material));
            if o.hybrid_material == 4 && o.ninja_preset == 1 && jka_ninja::INCLUDED {
                self.coast_rows(rows);
            }
        }

        rows.section("Waves");
        if hybrid {
            bw!("Wave height", "Master wave height. Controls Blue Water FFT and proportionally scales the Hybrid Gerstner swell; zero removes both. Gerstner height still sets relative strength.", blue_water_waves.height; 0.0, 60.0, 0.1);
        } else {
            bw!("Wave height", "Significant wave height in metres. Four times the surface height standard deviation; zero is flat.", blue_water_waves.height; 0.0, 60.0, 0.1);
        }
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
        if hybrid {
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
        }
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
            "Blue Water's original coast model. Builds per-pool shore depth and wind-fetch maps in the background: waves shrink in shallow water and behind land, and surf bands follow the bank. Native / Hybrid only; the JKA shallow-bank solver stays available through r_coastal.",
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
                app.edit_shared_ocean(|o| if o.backend == 2 { o.hybrid_ssr = on } else { o.blue_water_ssr = on });
            }),
            "Screen-space reflections", "Trace nearby scene reflections. Environment and sky remain when off.",
            "", if hybrid { o.hybrid_ssr } else { o.blue_water_ssr });
        const HYBRID_CAUSTICS: [(u8, &str); 5] = [(3, "Godot"), (4, "Animated"), (0, "Native"), (1, "Native FFT only"), (2, "Off")];
        const NATIVE_CAUSTICS: [(u8, &str); 3] = [(0, "Native"), (1, "Native FFT only"), (2, "Off")];
        let caustics: &[(u8, &str)] = if hybrid { &HYBRID_CAUSTICS } else { &NATIVE_CAUSTICS };
        let current = if hybrid { o.hybrid_caustics_mode } else { o.blue_water_caustics_mode };
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_shared_ocean(|o| if o.backend == 2 {
                    if let Some(&(mode, _)) = HYBRID_CAUSTICS.get(k) { o.hybrid_caustics_mode = mode }
                } else if let Some(&(mode, _)) = NATIVE_CAUSTICS.get(k) { o.blue_water_caustics_mode = mode });
            }),
            "Caustics", "Which caustics light the seabed. Godot carries the inexpensive optics caustics into BlueWater transmission; native modes use their separate receiver pass.",
            "", &caustics.iter().map(|(_, l)| *l).collect::<Vec<_>>(), caustics.iter().position(|(m, _)| *m == current).unwrap_or(usize::MAX));
        const HYBRID_REFRACTION: [(u8, &str); 3] = [(1, "Screen offset"), (2, "Ray trace"), (0, "Off")];
        const NATIVE_REFRACTION: [(u8, &str); 3] = [(2, "Ray trace"), (1, "Screen offset"), (0, "Off")];
        let refraction: &[(u8, &str)] = if hybrid { &HYBRID_REFRACTION } else { &NATIVE_REFRACTION };
        let current = if hybrid { o.hybrid_refraction_mode } else { o.blue_water_refraction_mode };
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_shared_ocean(|o| if o.backend == 2 {
                    if let Some(&(mode, _)) = HYBRID_REFRACTION.get(k) { o.hybrid_refraction_mode = mode }
                } else if let Some(&(mode, _)) = NATIVE_REFRACTION.get(k) { o.blue_water_refraction_mode = mode });
            }),
            "Refraction method", "How the seabed bends through the surface. Screen offset is the inexpensive Godot approach; Ray trace is the more expensive physical scene trace.",
            "", &refraction.iter().map(|(_, l)| *l).collect::<Vec<_>>(), refraction.iter().position(|(m, _)| *m == current).unwrap_or(usize::MAX));
        rows.switch(act(|_, value| if let Value::Bool(on) = value { crate::ocean::set_underwater_reflections(on) }),
            "Underwater reflections",
            "Surface mirrors the submerged scene from below. Screen traced outside Snell's window, in every underwater mode. Shared with rivers; this session.",
            "r_underwaterReflections", crate::ocean::underwater_reflections());
        let modes = self.ocean_underwater_modes(hybrid);
        let current = if hybrid { o.hybrid_underwater_mode } else { o.blue_water_underwater_mode };
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                let hybrid = app.video.ocean_settings.backend == 2;
                if let Some(&(mode, _)) = app.ocean_underwater_modes(hybrid).get(k) {
                    app.edit_shared_ocean(|o| if hybrid { o.hybrid_underwater_mode = mode } else { o.blue_water_underwater_mode = mode });
                }
            }),
            "Underwater effects",
            "View while submerged. Hybrid uses the Godot surface and underwater optics while submerged; native modes keep Blue Water scattering and waterline. Fluid Ninja uses the Ninja river's look (distortion, distance tint, meniscus, caustics). Above water, Hybrid keeps its own surface.",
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
        let transparency = if hybrid { o.hybrid_transparency } else { o.blue_water_optics.transparency };
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_shared_ocean(|o| if o.backend == 2 { o.hybrid_transparency = n } else { o.blue_water_optics.transparency = n });
            }),
            "Transparency",
            "How far light travels through the water. 1x preserves native calibration; in Hybrid it controls both native surface transmission and Godot underwater fog distance.",
            "", transparency, 0.1, 10.0, 0.01);
        rows.set_default(Some(Value::Number(if hybrid { d.hybrid_transparency } else { d.blue_water_optics.transparency })));
        rows.display_last(&format!("{transparency:.2}x"));
        // Colour channels: 0 hybrid water, 1 native water, 2 native fog, 3 foam.
        let colors: &[(u32, &str, [f32; 3], [f32; 3])] = &if hybrid {
            vec![(0, "Water color", o.hybrid_water_color, d.hybrid_water_color), (3, "Foam color", o.foam_color, d.foam_color)]
        } else {
            vec![(1, "Water color", o.blue_water_optics.water_color, d.blue_water_optics.water_color),
                (2, "Underwater fog color", o.blue_water_optics.fog_color, d.blue_water_optics.fog_color),
                (3, "Foam color", o.foam_color, d.foam_color)]
        };
        for &(target, name, value, default) in colors {
            for (channel, suffix) in ["red", "green", "blue"].into_iter().enumerate() {
                rows.slider(act_n(|app, n, value| if let Value::Number(v) = value {
                        let channel = (n % 3) as usize;
                        app.edit_shared_ocean(|o| match n / 3 {
                            0 => o.hybrid_water_color[channel] = v,
                            1 => o.blue_water_optics.water_color[channel] = v,
                            2 => o.blue_water_optics.fog_color[channel] = v,
                            _ => o.foam_color[channel] = v,
                        });
                    }, target * 3 + channel as u32),
                    &format!("{name} {suffix}"), "Surface and underwater tint. Applies live above and below the surface.",
                    "", value[channel], 0.0, 1.0, 0.01);
                rows.set_default(Some(Value::Number(default[channel])));
            }
        }
        rows.buttons("Restore transparency and water colours.", &[(act(|app, _| app.edit_shared_ocean(|o| if o.backend == 2 {
            o.hybrid_transparency = 1.0;
            o.hybrid_water_color = crate::ocean::BlueWaterOptics::default().water_color;
        } else {
            o.blue_water_optics = crate::ocean::BlueWaterOptics::default();
        })).into(), "Reset water appearance", false)]);
        if hybrid && o.hybrid_caustics_mode == 4 {
            rows.section("Animated caustics");
            bw!("Pattern scale", "Finer light webs at larger values. Without more texture resolution or FFT cost.", hybrid_procedural_scale; 0.25, 4.0, 0.01);
            bw!("Animation speed", "Pattern evolution rate. Zero freezes the field; wave roughness also influences the animation.", hybrid_procedural_speed; 0.0, 3.0, 0.01);
        }
        if hybrid && o.hybrid_caustics_mode == 3 {
            rows.section("Hybrid caustic shape");
            bw!("Pattern density", "Smaller caustic markings at higher values. Tiles the Blue Water slope texture; 3x roughly compensates for its 181 m versus Godot's 57 m tile.", hybrid_caustics_scale; 1.0, 6.0, 0.05);
            bw!("Focus gain", "Hybrid-only caustic brightness/contrast. Godot caustic strength is still the master control.", hybrid_caustics_gain; 0.0, 4.0, 0.01);
        }
        bw!("Surface refraction", "Wave distortion of the surface's scene transmission.", blue_water_refraction; 0.0, 0.15, 0.001);
        bw!("Caustic strength", "Strength of the selected Godot or native caustics.", optics.caustics; 0.0, 4.0, 0.01);
        if hybrid {
            bw!("Caustic view distance", "Range of Godot-style Hybrid caustics, in metres. The last 25% fades; 0 disables culling. Native caustics use their own height gate.", optics.caustic_max_distance_m; 0.0, 500.0, 1.0);
        }
        rows.note("Use render_perf_capture for ocean GPU timings; r_showtris 32 draws this backend's mesh.", Tone::Faint);
    }

    fn ocean_underwater_modes(&self, hybrid: bool) -> Vec<(u8, &'static str)> {
        let all: &[(u8, &str)] = if hybrid {
            &[(4, "Godot submerged"), (0, "Native"), (3, "Native submerged"), (1, "No motes"), (2, "Off/test"), (5, "Fluid Ninja")]
        } else {
            &[(0, "Native"), (3, "Native submerged"), (1, "No motes"), (2, "Off/test"), (5, "Fluid Ninja")]
        };
        all.iter().copied().filter(|(mode, _)| *mode != crate::ocean::NINJA_UNDERWATER_MODE || jka_ninja::INCLUDED).collect()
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

    fn godot_ocean_rows(&self, rows: &mut Rows) {
        let (s, promoted) = self.ocean_view();
        let shared = promoted.is_none();
        let d = OceanSettings::default();
        let da = d.authored;
        let link_bits = self.video.ocean_settings.links;

        // Settings target: shared, a promoted pool or an authored ocean.
        let mut targets = vec!["Shared simulation / optics".to_owned()];
        targets.extend(self.promoted_oceans.iter().map(|p| p.label()));
        targets.extend(self.authored_oceans.iter().map(|o| format!("Authored ocean {}", o.index)));
        let target_refs: Vec<&str> = targets.iter().map(String::as_str).collect();
        let target = self.ocean_settings_target;
        let selected = if target >= 0 {
            self.promoted_oceans.iter().position(|p| p.index as i32 == target).map_or(0, |k| k + 1)
        } else if target <= -2 {
            1 + self.promoted_oceans.len() + (-target - 2) as usize
        } else {
            0
        };
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                let pools = app.promoted_oceans.len();
                let target = if k == 0 { -1 } else if k <= pools { app.promoted_oceans[k - 1].index as i32 } else { -2 - (k - 1 - pools) as i32 };
                if target != app.ocean_settings_target {
                    app.ocean_settings_target = target;
                    app.authored_ocean_preview = false;
                    if target <= -2 { app.authored_ocean_selected = (-target - 2) as usize; }
                    app.publish_authored_oceans();
                }
            }),
            "Ocean settings target",
            "Pool to edit, by texture and JKA coordinates. Pool tuning is local to this map; FFT quality and underwater optics are shared.",
            "", &target_refs, selected);
        if let Some(index) = promoted {
            let pool = &self.promoted_oceans[index];
            rows.note(&format!("Local pool tuning / image variation {:.0}% / amplitude default {:.1}u. Manual changes override these estimates.",
                pool.heuristic.variation * 100.0, pool.heuristic.amplitude), Tone::Dim);
        } else {
            rows.note("FFT spectrum, quality and underwater optics are shared. Select a pool to edit its wave height, chop, foam and surface.", Tone::Dim);
        }
        let authored = target <= -2 && !self.authored_oceans.is_empty();
        if authored {
            rows.switch(act(|app, value| if let Value::Bool(on) = value {
                    app.authored_ocean_preview = on;
                    app.publish_authored_oceans();
                }),
                "Local preview override", "Edit map-authored swell locally. The server values are not changed.",
                "", self.authored_ocean_preview);
            rows.action(act(|app, _| {
                    app.authored_ocean_preview = false;
                    app.publish_authored_oceans();
                    let selected = app.authored_ocean_selected.min(app.authored_oceans.len().saturating_sub(1));
                    if let Some(ocean) = app.authored_oceans.get(selected) {
                        app.video.ocean_settings.authored = ocean.waves;
                    }
                }),
                "Server ocean values", "Discard the local preview. Restores the selected server/map-authored values.",
                "Restore server values", false, true);
        }

        rows.section("Simulation");
        rows.note("Distances and speeds use JKA map units (40 units = 1 metre).", Tone::Faint);
        let waves_editable = promoted.is_some() || (target <= -2 && self.authored_ocean_preview);
        macro_rules! wave {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.authored.$field = n) }),
                    $label, $help, "", s.authored.$field, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(da.$field)));
                rows.disable_last(!waves_editable);
            };
        }
        macro_rules! linked {
            ($label:literal, $help:literal, $lock:literal, $field:ident, $bit:expr, $lo:expr, $hi:expr, $step:expr) => {
                wave!($label, $help, $field, $lo, $hi, $step);
                rows.disable_last(!waves_editable || link_bits & $bit != 0);
                rows.switch(act_n(|app, bit, value| if let Value::Bool(on) = value {
                        app.edit_ocean(|_, links| if on { *links |= bit as u8 } else { *links &= !(bit as u8) });
                    }, u32::from($bit)),
                    $lock, "Follows the swell amplitude while locked. Unlock to set it yourself.", "", link_bits & $bit != 0);
                rows.disable_last(!waves_editable);
            };
        }
        let min_amplitude = if promoted.is_some() { crate::ocean::appearance::MIN_PROMOTED_AMPLITUDE } else { 0.0 };
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.authored.amplitude = n) }),
            "Swell amplitude",
            "Master sea state, in map units. Wavelength, speed, choppiness, wind chop, foam, spray and roughness follow it while locked. Promoted pools keep a small nonzero ripple.",
            "", s.authored.amplitude, min_amplitude, 5000.0, 1.0);
        rows.set_default(Some(Value::Number(da.amplitude)));
        rows.disable_last(!waves_editable);
        linked!("Swell wavelength", "Distance between swell crests, in map units.", "Wavelength follows swell", wavelength, links::WAVELENGTH, 64.0, 32768.0, 1.0);
        wave!("Swell travel direction", "Heading of the authored swell. In degrees.", direction, -180.0, 180.0, 1.0);
        linked!("Primary wave speed", "Travel speed of the swell. Map units per second.", "Speed follows swell", speed, links::SPEED, -4096.0, 4096.0, 1.0);
        linked!("Base choppiness", "Horizontal steepness of the swell.", "Choppiness follows swell", steepness, links::STEEPNESS, 0.0, 1.0, 0.01);
        wave!("Cross-sea / FFT blend", "How much the first two FFT cascades roughen and cross the swell.", slosh, 0.0, 1.0, 0.01);
        linked!("Wind chop", "Scales the weather-driven fine chop cascade.", "Wind chop follows swell", wind_chop, links::WIND_CHOP, 0.0, 4.0, 0.01);
        linked!("Foam amount", "Foam strength of the selected ocean.", "Foam follows swell", foam, links::FOAM, 0.0, 4.0, 0.01);
        linked!("Spray amount", "Spray strength of the selected ocean.", "Spray follows swell", spray, links::SPRAY, 0.0, 4.0, 0.01);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.authored.foam_lifetime = n) }),
            "Foam lifetime", "How long crest foam persists before decaying.", "", s.authored.foam_lifetime, 0.1, 30.0, 0.1);
        rows.set_default(Some(Value::Number(da.foam_lifetime)));
        rows.disable_last(!shared);
        rows.text(act_text(|app, text| if let Ok(seed) = text.trim().parse() { app.edit_ocean(|s, _| s.authored.seed = seed) }),
            "Wave seed", "Seed of the repeatable FFT spectrum phases.", "", &s.authored.seed.to_string(), "", None, false);
        rows.current_last(&s.authored.seed.to_string());
        rows.disable_last(!shared);
        rows.action(act(|app, _| {
                let a = app.ocean_view().0.authored;
                let text = format!("\"amplitude\" \"{}\"\n\"wavelength\" \"{}\"\n\"speed\" \"{}\"\n\"waveAngle\" \"{}\"\n\"steepness\" \"{}\"\n\"slosh\" \"{}\"\n\"waveSeed\" \"{}\"\n\"waveModel\" \"1\"\n\"windChop\" \"{}\"\n\"foamAmount\" \"{}\"\n\"foamLifetime\" \"{}\"\n\"sprayAmount\" \"{}\"\n",
                    a.amplitude, a.wavelength, a.speed, a.direction, a.steepness, a.slosh, a.seed, a.wind_chop, a.foam, a.foam_lifetime, a.spray);
                if let Err(error) = crate::clipboard::set_text(&text) {
                    app.console_status = error;
                }
            }),
            "Mapper export", "Copies the current values as map entity keys.", "Copy ocean keys", false, true);

        rows.section("Quality");
        rows.note("FFT resolution, mesh quality and update rate apply to all oceans.", Tone::Faint);
        let labels: Vec<String> = MAP_SIZES.iter().map(u32::to_string).collect();
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&size) = MAP_SIZES.get(k) { app.edit_ocean(|s, _| s.map_size = size) }
            }),
            "FFT resolution",
            "Per-cascade simulation texture size. Displacement/normal/foam textures and FFT input; NOT the water mesh grid (Mesh quality controls geometry). Higher resolves finer ripples; memory grows with N² and FFT work roughly with N² log N.",
            "r_oceanMapSize", &labels.iter().map(String::as_str).collect::<Vec<_>>(), MAP_SIZES.iter().position(|m| *m == s.map_size).unwrap_or(1));
        rows.reset_by(&d.map_size.to_string(), VideoId::Reset(R::Ocean(OCEAN_MAP_SIZE)));
        rows.disable_last(!shared);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_ocean(|s, _| s.mesh_quality = k.min(1) as u8) }),
            "Mesh quality", "Tessellation of the water surface. The mesh the displacement is applied to.",
            "r_oceanMeshQuality", &["Low", "High"], usize::from(s.mesh_quality.min(1)));
        rows.reset_by(["Low", "High"][usize::from(d.mesh_quality.min(1))], VideoId::Reset(R::Ocean(OCEAN_MESH_QUALITY)));
        rows.disable_last(!shared);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.updates_per_second = n) }),
            "Simulation updates", "How often the spectrum is stepped. Independent of frame rate; lower saves GPU time and makes motion choppier.",
            "r_oceanUpdates", s.updates_per_second, 0.0, 60.0, 1.0);
        rows.reset_by(&text_for(d.updates_per_second, 1.0), VideoId::Reset(R::Ocean(OCEAN_UPDATES)));
        rows.display_last(&format!("{:.0} Hz", s.updates_per_second));
        rows.disable_last(!shared);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_ocean(|s, _| s.sea_spray = on) }),
            "Sea spray", "GodotOceanWaves-style crest spray. Samples the same FFT foam/normal field and emits only from breaking whitecaps.",
            "r_oceanSeaSpray", s.sea_spray);
        if shared { rows.reset_by(if d.sea_spray { "On" } else { "Off" }, VideoId::Reset(R::Ocean(OCEAN_SEA_SPRAY))); }
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_ocean(|s, _| s.wind_foam_streaks = on) }),
            "Wind foam streaks",
            "Gale foam streaks. Reuses real FFT whitecaps, advects them with weather wind, and concentrates them into long wind-aligned streaks.",
            "r_oceanWindFoam", s.wind_foam_streaks);
        if shared { rows.reset_by(if d.wind_foam_streaks { "On" } else { "Off" }, VideoId::Reset(R::Ocean(OCEAN_WIND_FOAM))); }

        rows.section("Surface");
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.roughness = n) }),
            "Roughness",
            "Microfacet roughness. Low is glassy and mirror-like, high a dull matte sheet. Locked, it follows the swell amplitude (calm water glossy, a full sea at the upstream 0.65).",
            "", s.roughness, 0.0, 1.0, 0.01);
        if shared { rows.reset_by(&text_for(d.roughness, 0.01), VideoId::Reset(R::Ocean(OCEAN_ROUGHNESS))); }
        rows.disable_last(link_bits & links::ROUGHNESS != 0);
        rows.switch(act_n(|app, bit, value| if let Value::Bool(on) = value {
                app.edit_ocean(|_, links| if on { *links |= bit as u8 } else { *links &= !(bit as u8) });
            }, u32::from(links::ROUGHNESS)),
            "Roughness follows swell", "Follows the swell amplitude while locked. Unlock to set it yourself.", "", link_bits & links::ROUGHNESS != 0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.normal_strength = n) }),
            "Normal strength", "How strongly ripple normals perturb the lighting.",
            "", s.normal_strength, 0.0, 1.0, 0.01);
        if shared { rows.reset_by(&text_for(d.normal_strength, 0.01), VideoId::Reset(R::Ocean(OCEAN_NORMAL_STRENGTH))); }
        for (color, name, value, default, field) in [
            (0u32, "Water color", s.water_color, d.water_color, OCEAN_WATER_COLOR),
            (1, "Foam color", s.foam_color, d.foam_color, OCEAN_FOAM_COLOR),
        ] {
            for (channel, suffix) in ["red", "green", "blue"].into_iter().enumerate() {
                rows.slider(act_n(|app, n, value| if let Value::Number(v) = value {
                        app.edit_ocean(|s, _| if let Some(slot) = godot_color(s, n) { *slot = v });
                    }, color * 3 + channel as u32),
                    &format!("{name} {suffix}"), "Water body and foam tint. Before reflection.", "", value[channel], 0.0, 1.0, 0.01);
                if shared { rows.reset_by(&text_for(default[channel], 0.01), VideoId::Reset(R::Ocean(field))); }
            }
        }

        rows.section("Water optics");
        for (channel, suffix) in ["red", "green", "blue"].into_iter().enumerate() {
            rows.slider(act_n(|app, n, value| if let Value::Number(v) = value {
                    app.edit_ocean(|s, _| if let Some(slot) = godot_color(s, n) { *slot = v });
                }, 6 + channel as u32),
                &format!("Fog color {suffix}"), "Scattered underwater light. Converted to linear color.", "", s.optics.fog_color[channel], 0.0, 1.0, 0.01);
            if shared { rows.reset_by(&text_for(d.optics.fog_color[channel], 0.01), VideoId::Reset(R::Ocean(9))); }
            rows.disable_last(!shared);
        }
        macro_rules! optic {
            ($label:literal, $help:literal, $field:ident, $reset:expr, $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_ocean(|s, _| s.optics.$field = n) }),
                    $label, $help, "", s.optics.$field, $lo, $hi, $step);
                match $reset {
                    Some(field) if shared => rows.reset_by(&text_for(d.optics.$field, $step), VideoId::Reset(R::Ocean(field))),
                    _ => rows.set_default(Some(Value::Number(d.optics.$field))),
                }
                rows.disable_last(!shared);
            };
        }
        optic!("Transparency", "How far light travels before absorption, in game units. Lower is murkier above and below the surface.", transparency, Some(10u8), 1.0, 30000.0, 1.0);
        optic!("Depth darkening", "Sunlight penetration multiplier. Larger values stay bright deeper.", depth_darkening, Some(12u8), 0.01, 8.0, 0.01);
        optic!("Refraction", "Wave distortion of objects seen through water. Zero disables distortion.", refraction, Some(13u8), 0.0, 0.15, 0.001);
        optic!("Caustics", "Wave-curvature sunlight focusing (experimental). Not shadow-aware yet; zero disables.", caustics, Some(14u8), 0.0, 4.0, 0.01);
        optic!("Caustic view distance", "Camera-to-terrain caustic range in metres. Fades over the final 25%; 0 disables distance culling. Fog and refraction are unchanged.", caustic_max_distance_m, None::<u8>, 0.0, 500.0, 1.0);
        optic!("Underwater cull", "Skips geometry the water hides. A multiple of the absorption distance (never below 2, where 0.2% of light is left). Underwater: everything beyond it (never closer than 256) plus the far ocean sheet; from above: anything under that much water. Murkier water culls more; zero disables.", underwater_cull, Some(15u8), 0.0, 8.0, 0.01);

        rows.section("Advanced spectrum");
        rows.note("Shared by all pools: three layered FFT spectra reduce tiling, in native GodotOceanWaves units (metres, m/s, km).", Tone::Faint);
        for (index, cascade) in s.cascades.iter().enumerate() {
            let role = match index { 0 => "broad swell", 1 => "mid-scale cross sea", _ => "fine wind chop" };
            rows.section(&format!("Cascade {} · {role}", index + 1));
            let mut copy = *cascade;
            for (field, &(label, help, lo, hi)) in CASCADE_FIELDS.iter().enumerate() {
                if index >= 2 && matches!(field, 4 | 5) {
                    continue;
                }
                let value = cascade_field(&mut copy, field).map_or(0.0, |v| *v);
                let step = if hi - lo > 100.0 { 1.0 } else if hi - lo > 5.0 { 0.1 } else { 0.01 };
                rows.slider(act_n(|app, n, value| if let Value::Number(v) = value {
                        let (index, field) = ((n / 16) as usize, (n % 16) as usize);
                        app.edit_ocean(|s, _| if let Some(slot) = s.cascades.get_mut(index).and_then(|c| cascade_field(c, field)) { *slot = v });
                    }, (index * 16 + field) as u32),
                    label, help, "", value, lo, hi, step);
                let mut default = d.cascades[index];
                let default = cascade_field(&mut default, field).map_or(0.0, |v| *v);
                if shared {
                    rows.reset_by(&text_for(default, step), VideoId::Reset(R::OceanCascade(index as u8, field as u8)));
                }
                rows.disable_last(!shared);
            }
            if index >= 2 {
                rows.note("This cascade follows the weather wind speed and direction.", Tone::Faint);
            }
            if cascade.displacement_scale <= 0.001 {
                rows.note("Displacement 0: this cascade affects normals/foam, not the mesh silhouette.", Tone::Faint);
            }
            if cascade.foam_amount <= 0.001 {
                rows.note("Foam amount 0: whitecap changes here add no visible foam until it is raised.", Tone::Faint);
            }
        }
        rows.buttons("Restore the ocean defaults (or drop this pool's local override).", &[(act(|app, _| {
            if let Some(index) = app.ocean_view().1 {
                let slot = app.promoted_oceans[index].index;
                app.promoted_ocean_overrides.retain(|(i, _)| *i != slot);
                app.render_command(crate::renderer::RenderCommand::SetPromotedOceanSettings(app.promoted_ocean_overrides.clone()));
                app.publish_ui();
            } else {
                app.edit_ocean(|s, _| *s = OceanSettings::default());
            }
        }).into(), "Reset ocean defaults", false)]);
    }
}
