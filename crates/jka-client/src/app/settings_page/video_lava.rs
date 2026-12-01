//! Setup > Video > Lava and Slime, natively (egui `egui_lava`,
//! `egui_slime`). Every row writes its registered cvar.
use super::video::act_n;
use super::{Rows, Value};
use crate::app::App;
use crate::renderer as r;
use crate::ui::kit::Tone;

const WAKE: [(&str, &str); 3] = [("0", "Off"), ("1", "Reduced"), ("2", "Full")];

impl App {
    pub(super) fn lava_rows(&self, rows: &mut Rows) -> (String, String) {
        rows.section("Surface & mesh");
        rows.note("Fluid Ninja Lava_Sparse replaces surfaceparm lava sheets; collision and lava damage are unchanged.", Tone::Faint);
        rows.cvar_switch("Fluid Ninja lava", "Replace authored lava top sheets. Requires the local lava textures.",
            "r_lavaPromotion", self.video.lava_promotion);
        rows.cvar_switch("Mesh clipmap",
            "Camera-centred clipmap mesh. Shared lava/slime native Blue Water clipmap: the finest ring keeps the original lava mesh density, then each ring doubles its spacing. Off restores the original mesh everywhere.",
            "r_lavaClipmap", r::lava_clipmap_enabled());
        rows.cvar_switch("Dynamic mesh LOD rates",
            "Slower updates for distant vertices. With clipmap enabled, distant displacement uses 32/24 Hz half/quarter-resolution snapshots; near vertices, shading and fluid simulation stay live.",
            "r_lavaDynamicUpdates", r::lava_dynamic_updates());
        rows.cvar_choice("Lava wake",
            "Glowing furrows from wading players. Fluid Ninja PawnTrail: slow, closing furrows. Reduced = 800-cell window, Full = authored 1600 cells. Needs Water wake.",
            "r_lavaWake", &WAKE, &r::lava_wake_mode().to_string());
        rows.cvar_switch("Wake field noise",
            "Background motion in the wake sim. A small field-wide velocity plus texture variation inside furrows; subtle on lava. Off leaves only furrows from wading and impacts. Slime never uses it.",
            "r_lavaWakeNoise", r::lava_wake_noise());

        rows.section("Flow & activity");
        rows.cvar_slider("Upwelling", "Localized dome amplitude. 0 disables upwelling.", "r_lavaUpwelling", r::lava_upwelling(), 0.0, 1.0, 0.01);
        rows.cvar_slider("Bubbles", "Bubble domes, ruptures, fire pops and cooling. 0 disables bubbles.", "r_lavaBubbles", r::lava_bubbles(), 0.0, 1.0, 0.01);
        rows.cvar_slider("Crust flow", "Less flow-map motion in crust. Reduces material flow-map displacement in crust-like regions.", "r_lavaCrustFlow", r::lava_crust_flow(), 0.0, 1.0, 0.01);
        rows.cvar_slider("Crust viscosity", "Density-dependent velocity diffusion. In the lava tile solver.", "r_lavaCrustViscosity", r::lava_crust_viscosity(), 0.0, 1.0, 0.01);
        rows.cvar_switch("Bubble splash meshes",
            "Molten mesh launched by bursting bubbles. Requires Bubbles above 0 and the local spurt mesh PK3; independent of blood, fire and embers.",
            "r_lavaBubbleSpurts", r::lava_spurt_enabled());

        rows.section("Embers, steam & lighting");
        rows.cvar_choice("Lava embers", "Embers over the lava. Off, sparse scattered embers, continuous diagnostic vents, or occasional bursts.",
            "r_lavaEmbers", &[("0", "Off"), ("1", "Scattered"), ("2", "Continuous"), ("3", "Bursts")], &r::lava_embers_mode().to_string());
        rows.cvar_switch("Lava heat haze",
            "Shimmer above exposed lava. Depth-aware, independent of fire and steam; fades with height and respects foreground depth.",
            "r_lavaHeatHaze", r::lava_haze_enabled());
        rows.cvar_switch("Lava steam", "Glowing volumetric steam. Driven by the lava tile simulation.", "r_lavaSteam", r::lava_steam_enabled());
        rows.cvar_choice("Lava lights", "Light cast by lava. Bubble and upwelling event lights, optionally plus up to four lava area lights. Requires dynamic lighting.",
            "r_lavaLights", &[("0", "Off"), ("1", "Events"), ("2", "Events + area")], &r::lava_lights_mode().to_string());
        rows.cvar_slider("Lava light scale", "Intensity multiplier for every lava light.", "r_lavaLightScale", r::lava_light_scale(), 0.0, 10.0, 0.05);
        ("Lava".to_owned(), "Fluid Ninja lava mesh, material, lighting and activity.".to_owned())
    }

    pub(super) fn slime_rows(&self, rows: &mut Rows) -> (String, String) {
        rows.section("Surface");
        rows.note("Autonomous Fluid Ninja acid replaces surfaceparm slime sheets: no fire or thermal crust; collision and damage are unchanged.", Tone::Faint);
        rows.cvar_switch("Fluid Ninja slime",
            "Bubbling acid on slime sheets. Independent of lava promotion; requires the local lava textures.",
            "r_slimePromotion", r::slime_enabled());

        rows.section("Color");
        let hints = r::slime_source_hints();
        rows.cvar_switch("Source shader hints",
            "Each pool keeps its shader's hue. The most saturated colour stage, with the picked colour's brightness; off uses the picked colour everywhere.",
            "r_slimeSourceHints", hints);
        let color = r::slime_color();
        const DEFAULT: [f32; 3] = [0.34, 0.66, 0.03];
        for (channel, label) in ["Acid color red", "Acid color green", "Acid color blue"].into_iter().enumerate() {
            rows.slider(act_n(|app, channel, value| if let Value::Number(n) = value {
                    let mut c = r::slime_color();
                    c[channel as usize] = n;
                    app.set_cv("r_slimeColor", &format!("{} {} {}", c[0], c[1], c[2]));
                }, channel as u32),
                label, "Bright acid colour. While Source shader hints is on, only its brightness is used. The original brighter green is 0.48 0.92 0.035.",
                "r_slimeColor", color[channel], 0.0, 1.0, 0.01);
            rows.set_default(Some(Value::Number(DEFAULT[channel])));
            rows.disable_last(hints);
        }

        rows.section("Activity");
        rows.cvar_slider("Acid bubbles", "Local bubble and upwell amplitude. 0 leaves only the autonomous circulation.", "r_slimeBubbles", r::slime_bubbles(), 0.0, 1.0, 0.01);
        rows.cvar_slider("Acid emission", "Green surface glow gain. Not a scene light; 0 is lit only.", "r_slimeEmission", r::slime_emission(), 0.0, 1.0, 0.01);

        rows.section("Shared with lava");
        rows.note("Changing these also changes the Lava page.", Tone::Faint);
        rows.cvar_choice("Slime wake",
            "Closing furrows from wading and impacts. Shared with lava. Reduced = 800-cell window, Full = authored 1600 cells. Needs Water wake.",
            "r_lavaWake", &WAKE, &r::lava_wake_mode().to_string());
        rows.cvar_switch("Slime mesh clipmap",
            "Camera-centred clipmap mesh. Shared with lava: the finest ring keeps the original density, then each ring doubles its spacing.",
            "r_lavaClipmap", r::lava_clipmap_enabled());
        rows.cvar_switch("Slime dynamic mesh LOD rates",
            "Slower updates for distant vertices. Shared with lava; with clipmap enabled, distant displacement uses 32/24 Hz half/quarter-resolution snapshots.",
            "r_lavaDynamicUpdates", r::lava_dynamic_updates());
        ("Slime".to_owned(), "Fluid Ninja acid replacement for surfaceparm slime: bubbles and emission.".to_owned())
    }
}
