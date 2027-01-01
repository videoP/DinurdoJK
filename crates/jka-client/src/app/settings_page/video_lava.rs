//! The Lava block of Setup > Video > Surface. Every row writes its registered cvar.
use super::Rows;
use crate::app::App;
use crate::renderer as r;


impl App {
    pub(super) fn lava_rows(&self, rows: &mut Rows) {
        rows.section("Lava");
        rows.cvar_switch("Fluid Ninja lava", "Replace authored lava top sheets. Requires the local lava textures.",
            "r_lavaPromotion", self.video.lava_promotion);
        rows.cvar_choice("Lava look", "Sea: black crust with thin bright veins. Pool: larger glowing spots between glossier crust.",
            "r_lavaMaterial", &[("0", "Sea"), ("1", "Pool")], &r::lava_material().to_string());
        rows.cvar_slider("Red light", "The melt's red light on its crust and steam.", "r_lavaRedLight", r::lava_red_light(), 0.0, 2.0, 0.05);
        rows.cvar_slider("Bloom", "Wide glow around lava. Needs authored or combined glow; at 0 lava has the ordinary narrow glow.",
            "r_lavaBloom", r::lava_bloom(), 0.0, 2.0, 0.05);
        rows.cvar_slider("Crust flow", "Less flow-map motion in crust. Reduces material flow-map displacement in crust-like regions.", "r_lavaCrustFlow", r::lava_crust_flow(), 0.0, 1.0, 0.01);
        rows.cvar_slider("Crust viscosity", "Density-dependent velocity diffusion. In the lava tile solver.", "r_lavaCrustViscosity", r::lava_crust_viscosity(), 0.0, 1.0, 0.01);
        rows.cvar_switch("Bubble splash meshes",
            "Bursting bubbles throw up a molten rim and droplets. Independent of blood, fire and embers.",
            "r_lavaBubbleSpurts", r::lava_spurt_enabled());
        rows.cvar_switch("Lava heat haze",
            "Shimmer above exposed lava. Depth-aware, independent of fire and steam; fades with height and respects foreground depth.",
            "r_lavaHeatHaze", r::lava_haze_enabled());
        rows.cvar_choice("Lava steam", "Low sprites, volumetric Fluid Ninja steam, JKA particle vents or wind-driven ground fog without player interaction. The measured cost applies to volumetric steam.",
            "r_lavaSteam", &[("0", "Off"), ("1", "Low sprites"), ("2", "Volumetric"),
                ("3", "JKA EFX"), ("4", "Ground fog")], &r::lava_steam_mode().to_string());
        rows.cvar_choice("Lava lights", "Light cast by lava. Bubble and upwelling event lights, optionally plus up to four lava area lights. Requires dynamic lighting.",
            "r_lavaLights", &[("0", "Off"), ("1", "Events"), ("2", "Events + area")], &r::lava_lights_mode().to_string());
        rows.cvar_slider("Lava light scale", "Intensity multiplier for every lava light.", "r_lavaLightScale", r::lava_light_scale(), 0.0, 10.0, 0.05);
    }
}
