//! Setup > Video > Lava. Every row writes its registered cvar.
use super::Rows;
use crate::app::App;
use crate::renderer as r;
use crate::ui::kit::Tone;


impl App {
    pub(super) fn lava_rows(&self, rows: &mut Rows) -> (String, String) {
        rows.section("Surface & mesh");
        rows.note("Fluid Ninja Lava_Sparse replaces surfaceparm lava sheets; collision and lava damage are unchanged.", Tone::Faint);
        rows.cvar_switch("Fluid Ninja lava", "Replace authored lava top sheets. Requires the local lava textures.",
            "r_lavaPromotion", self.video.lava_promotion);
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
}
