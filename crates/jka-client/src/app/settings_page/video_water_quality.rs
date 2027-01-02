//! The water, reflection, underwater, sea life and lava blocks of Setup > Video >
//! Environment quality: rendering method and cost. Their look is set on the Water pages.
use super::video::{act, step};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::renderer as r;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::ReflectionQuality;

/// `r_oceanType` values and their names. A build without the private Ninja assets has no Ninja ocean.
const RENDERERS: &[(u8, &str)] = if jka_ninja::INCLUDED {
    &[(0, "Vanilla"), (4, "Standard"), (5, "High"), (3, "Fluid Ninja")]
} else {
    &[(0, "Vanilla"), (4, "Standard"), (5, "High")]
};

const REFLECTIONS: [ReflectionQuality; 6] = [
    ReflectionQuality::Off, ReflectionQuality::Legacy, ReflectionQuality::Low,
    ReflectionQuality::Medium, ReflectionQuality::High, ReflectionQuality::Ultra,
];
const REFLECTION_LABELS: [&str; 6] = ["Off", "Legacy", "Low", "Medium", "High", "Ultra"];

impl App {
    /// The selected water quality's name, for the pages that depend on it.
    pub(super) fn water_renderer_name(&self) -> &'static str {
        RENDERERS.iter().find(|&&(kind, _)| kind == self.ocean_type()).map_or("unknown", |&(_, name)| name)
    }

    /// What the promoted water surfaces are doing right now.
    pub(super) fn water_status_note(&self, rows: &mut Rows) {
        if !self.video.ocean {
            rows.note("Stock JKA water is active; promoted-ocean simulation and shading are off.", Tone::Dim);
        } else if self.ocean_restart_required() {
            rows.note("The water surfaces of this map could not be built during play. Stock water shows until you press the update button in the footer.", Tone::Warning);
        } else {
            use crate::runtime::WaterSurfaceStatus as Status;
            match self.water_surface_status {
                Status::Preparing => rows.note("Building this map's water surfaces. Stock water shows until they are ready.", Tone::Warning),
                Status::Compiling => rows.note("Compiling this water quality's shaders. Stock water shows until they are ready.", Tone::Warning),
                Status::NoWater => rows.note("The loaded map has no water this setting can replace.", Tone::Dim),
                Status::Failed => rows.note("This water quality's shaders could not be built. Stock water stays; see latest.log.", Tone::Warning),
                Status::Off | Status::Ready => {}
            }
        }
    }

    pub(super) fn water_quality_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.section("Water");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&(kind, _)) = RENDERERS.get(k) {
                    if kind != app.ocean_type() { app.set_ocean_type(kind) }
                }
            }),
            "Water quality",
            "Vanilla keeps the map's own water. Standard gives all water noise waves, reflections and depth; cheap. High adds realistic ocean waves (FFT) that break on the shores, and costs more; lakes and ponds stay Standard. Fluid Ninja simulates waves and foam around you. Water that reaches the sky is an ocean.",
            "r_ocean", &RENDERERS.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
            RENDERERS.iter().position(|&(kind, _)| kind == self.ocean_type()).unwrap_or(usize::MAX));
        rows.pending_key("ocean");
        self.water_status_note(rows);

        let river = o.river;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                let _ = app.set_console_cvar("r_rivers", &k.to_string());
            }),
            "Rivers", "Vanilla keeps the map's water. Standard runs the lakes' water along the map's painted flow, without a simulation and much cheaper. Fluid Ninja simulates the river. Needs a map reload.",
            "r_rivers", &["Vanilla", "Standard", "Fluid Ninja"], usize::from(river.mode));

        if river.mode == crate::scene::river_promotion::NINJA {
            rows.cvar_switch("Moving parts push rivers",
                "Wheels and other moving parts of the map stir the river they turn in. The river keeps simulating while one moves in view. Off saves that cost.",
                "r_riverMovers", river.movers);
        }

        if self.video.ocean && o.backend == 4 && o.waves.height > 0.0 {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.fft_rate = n) }),
                "Wave updates (Hz)", "How often the wave FFT updates. 0 updates every frame. Between updates the last field is shown.",
                "r_tidewaterFftRate", o.tidewater.fft_rate, 0.0, 240.0, 1.0);
            rows.set_default(Some(Value::Number(d.tidewater.fft_rate)));
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.lod_wave_height = on) }),
                "Mesh detail follows wave height", "Larger ocean mesh cells when the waves are lower than the default sea. Off keeps the full mesh at any height.",
                "r_tidewaterLodWaveHeight", o.tidewater.lod_wave_height);
            rows.set_default(Some(Value::Bool(d.tidewater.lod_wave_height)));
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.tidewater.shore_break = on) }),
                "ShoreBreak", "Break incoming waves along mapped shores. Beach slopes carry the wash inland and steep banks throw spray.",
                "r_tidewaterShoreBreak", o.tidewater.shore_break);
            rows.set_default(Some(Value::Bool(d.tidewater.shore_break)));
        }
        if self.video.ocean && o.backend == 2 && o.ninja_preset == 1 {
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.ninja_optimized = k == 1) }),
                "Ninja simulation", "Full is the scene's own 2048 grid. Optimized runs it at 1024: faster, with coarser foam and wash and the same look otherwise. A change restarts the simulation.",
                "r_ninjaOceanOptimized", &["Full", "Optimized"], usize::from(o.ninja_optimized));
            rows.set_default(Some(Value::Index(usize::from(d.ninja_optimized))));
        }
        // The solver runs for placed fluids too, so the rate is not only for map rivers.
        let rate = f32::from(crate::river_runtime::sim_rate());
        rows.cvar_slider("River simulation rate",
            "Hydraulic update rate of Fluid Ninja rivers and placed fluids. 60 Hz is native: 10 substeps per 1/60 s solver frame. Lower rates run fewer, longer substeps (30 Hz = 5, half the cost); the surface still updates 60 times a second and sources, drains and the inlet are unchanged. The flow changes slightly.",
            "r_riverSimRate", rate, f32::from(crate::river_runtime::SIM_RATE_MIN), 60.0, 6.0);
        rows.display_last(&format!("{rate:.0} Hz ({} substeps)", crate::river_runtime::sim_rate_substeps(10)));
    }

    /// Master reflection policy, probes and what the promoted waters reflect.
    pub(super) fn reflection_quality_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let d = u::VideoSettings::default();
        let position = |q: ReflectionQuality| REFLECTIONS.iter().position(|&r| r == q).unwrap_or(4);
        rows.section("Reflections");
        let current = position(v.reflection_quality);
        rows.dropdown(step(u::VIDEO_ROW_SSR, current), "Reflection quality",
            "Master reflection policy. Off removes optional tcGen environment stages but keeps genuinely translucent authored effects (such as custom glass), and strips opaque environment bases that have a diffuse replacement. Legacy keeps authored environment maps with no enhanced reflections; Low enables probes, Medium adds screen-space reflections, High adds one dynamically selected planar reflector, and Ultra raises SSR quality with up to four planar reflectors. Changes apply live, except raising to High/Ultra or crossing Off needs the map prepared again; until the pending renderer update the renderer runs the nearest quality the loaded map supports. Expensive techniques fall back automatically.",
            "r_reflectionQuality", &REFLECTION_LABELS, current);
        rows.reset_by(REFLECTION_LABELS[position(d.reflection_quality)], vreset(u::VIDEO_ROW_SSR));
        rows.pending_key("reflections");
        rows.switch(step(u::VIDEO_ROW_PBR_CUBEMAPS, usize::from(v.pbr_cubemaps)), "Cubemap reflections",
            "Rend2-style PBR environment lighting. Uses authored probes, or captures the map at probe/player-spawn positions with GGX roughness filtering. Does not require SSR. Needs PBR on, and Reflection quality above Off.",
            "r_cubeMapping", v.pbr_cubemaps);
        rows.reset_by(on_off(d.pbr_cubemaps), vreset(u::VIDEO_ROW_PBR_CUBEMAPS));
        rows.disable_last(!v.pbr);
        if v.ocean {
            self.water_reflection_source_rows(rows);
        }
        self.underwater_reflections_row(rows);
    }

    /// What the promoted waters reflect, one setting for all of them. Its strength is on the Water page.
    fn water_reflection_source_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = crate::ocean::WaterReflections::default();
        let ninja = o.backend == 2;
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
            "Water reflections",
            "What the water reflects, for every water quality but Vanilla. Off: nothing, the sky included; sun glints stay. Cubemaps: the map captured once from several points over each pool, over the sky; no players or movers, and only roughly placed. Sky: the sky only. SSR: also what is on screen. Planar: the world drawn again from below, off-screen parts included; it assumes flat water. Map image: the environment image of the map's own water shader. Ninja has Off, Sky and SSR.",
            "r_waterReflections", labels, index(shown));
        rows.set_default(Some(Value::Index(index(d.mode))));
        if ninja || matches!(shown, R::OFF | R::SKY) { return; }
        if mode == R::MAP && !map_image {
            rows.note("This map's water has no environment image: it reflects the sky.", Tone::Dim);
        }
        if self.effective_frozen() > 0.0 {
            rows.note("The ice covers the water's reflections.", Tone::Dim);
        }
        if mode != R::MAP {
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.reflections.resolution = k.min(2) as u8) }),
                "Water reflection resolution", "Resolution of the reflected scene. Lower is softer; ripples stay sharp. On maps with their own mirrors, Planar is always full.",
                "r_waterReflectionResolution", &["Full", "Half", "Quarter"], usize::from(o.reflections.resolution));
            rows.set_default(Some(Value::Index(usize::from(d.resolution))));
        }
    }

    fn underwater_reflections_row(&self, rows: &mut Rows) {
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.reflections.underwater = on) }),
            "Underwater reflections",
            "The surface seen from below reflects too, fully outside Snell's window. Oceans and lakes use the reflection source, resolution and strength of Water reflections; rivers trace what is on screen.",
            "r_underwaterReflections", self.video.ocean_settings.reflections.underwater);
        rows.set_default(Some(Value::Bool(true)));
    }

    pub(super) fn underwater_quality_rows(&self, rows: &mut Rows) {
        let (o, d) = (&self.video.ocean_settings, OceanSettings::default());
        rows.section("Underwater");
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.underwater_effects = k.min(1) as u8) }),
            "Underwater effects", "What you see under water. Vanilla: the stock blue tint. Tidewater: water that absorbs and scatters light, in the water's own color. The waterline and lens droplets come with it; light shafts and marine snow need an ocean with Water quality High.",
            "r_underwaterEffects", &["Vanilla", "Tidewater"], usize::from(o.underwater_effects));
        rows.set_default(Some(Value::Index(usize::from(d.underwater_effects))));
        if o.caustics > 0.0 || o.reflected_light > 0.0 {
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.caustics_noise = k == 1) }),
                "Caustics pattern", "Also used by Reflected light. Waves: sunlight refracted through simulated waves. Noise: a moving noise pattern made to look the same, cheaper to draw; it does not follow the waves.",
                "r_waterCausticsNoise", &["Waves", "Noise"], usize::from(o.caustics_noise));
            rows.set_default(Some(Value::Index(0)));
        }
    }

    pub(super) fn sea_life_quality_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let (reef, seabed) = (o.reef, o.seabed);
        let fish = o.marine_fish > 0.0;
        if !self.video.ocean && !fish { return; }
        rows.section("Sea life");
        if self.video.ocean {
            rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.reef.distance = v) }),
                "Coral distance", "Coral draw distance in metres. 0 is as far as the water clarity lets you see. Far corals are impostors; they fade out at the end of the range.",
                "r_reefDistance", reef.distance, 0.0, crate::ocean::reef::Settings::DISTANCE_MAX, 5.0);
            rows.set_default(Some(Value::Number(crate::ocean::reef::Settings::default().distance)));
            rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.reef.skip_lods = k as u8) }),
                "Skip LODs", "Go straight from the full mesh to the impostor billboard, without the intermediate LOD meshes. Corals, or corals and map MD3 props.",
                "r_impostorSkipLods", &["Off", "Corals", "Corals + MD3"], reef.skip_lods as usize);
            if reef.enabled() || seabed > 0.0 {
                rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.reef_shadows = on) }),
                    "Coral and rock shadows", "Corals and seabed rocks shade the bed, models and each other where the sun reaches the water. In High oceans also the fish and the light shafts.",
                    "r_reefShadows", o.reef_shadows);
                rows.set_default(Some(Value::Bool(true)));
            }
        }
        if fish {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.marine_fish_shadows = on) }),
                "Fish shadows", "Fish shade the bed, models and corals below them where the sun reaches the water. In High oceans also each other and the light shafts.",
                "r_marineFishShadows", o.marine_fish_shadows);
            rows.set_default(Some(Value::Bool(true)));
        }
    }

    pub(super) fn lava_quality_rows(&self, rows: &mut Rows) {
        rows.section("Lava");
        rows.cvar_choice("Lava steam", "Low sprites, volumetric Fluid Ninja steam, JKA particle vents or wind-driven ground fog without player interaction. The measured cost applies to volumetric steam.",
            "r_lavaSteam", &[("0", "Off"), ("1", "Low sprites"), ("2", "Volumetric"),
                ("3", "JKA EFX"), ("4", "Ground fog")], &r::lava_steam_mode().to_string());
        rows.cvar_choice("Lava lights", "Light cast by lava. Bubble and upwelling event lights, optionally plus up to four lava area lights. Requires dynamic lighting.",
            "r_lavaLights", &[("0", "Off"), ("1", "Events"), ("2", "Events + area")], &r::lava_lights_mode().to_string());
        rows.cvar_switch("Lava heat haze",
            "Shimmer above exposed lava. Depth-aware, independent of fire and steam; fades with height and respects foreground depth.",
            "r_lavaHeatHaze", r::lava_haze_enabled());
        rows.cvar_switch("Bubble splash meshes",
            "Bursting bubbles throw up a molten rim and droplets. Independent of blood, fire and embers.",
            "r_lavaBubbleSpurts", r::lava_spurt_enabled());
    }
}
