//! Setup > Video > Lava & slime. Steam, lights, haze and splashes are on Environment quality.
use super::video::act;
use super::video_underwater::quality_page_button;
use super::{Rows, Value};
use crate::app::App;
use crate::renderer as r;


impl App {
    pub(super) fn lava_slime_rows(&self, rows: &mut Rows) -> (String, String) {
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
        rows.cvar_slider("Lava light scale", "Intensity multiplier for every lava light.", "r_lavaLightScale", r::lava_light_scale(), 0.0, 10.0, 0.05);

        rows.section("Slime");
        rows.cvar_switch("Fluid Ninja slime",
            "Bubbling acid on slime sheets. Independent of lava promotion; requires the local lava textures.",
            "r_slimePromotion", r::slime_enabled());

        let hints = r::slime_source_hints();
        rows.cvar_switch("Source shader hints",
            "Each pool keeps its shader's hue. The most saturated colour stage, with the picked colour's brightness; off uses the picked colour everywhere.",
            "r_slimeSourceHints", hints);
        let color = r::slime_color();
        const DEFAULT: [f32; 3] = [0.34, 0.66, 0.03];
        rows.color(act(|app, value| if let Value::Color(c) = value {
                app.set_cv("r_slimeColor", &format!("{} {} {}", c[0], c[1], c[2]));
            }),
            "Acid color", "Bright acid colour. While Source shader hints is on, only its brightness is used. The original brighter green is 0.48 0.92 0.035.",
            "r_slimeColor", color, &[DEFAULT, [0.48, 0.92, 0.035]]);
        rows.set_default(Some(Value::Color(DEFAULT)));
        rows.disable_last(hints);

        rows.cvar_slider("Acid emission", "Green surface glow gain. Not a scene light; 0 is lit only.", "r_slimeEmission", r::slime_emission(), 0.0, 1.0, 0.01);
        quality_page_button(rows);

        ("Lava & slime".to_owned(), "Fluid Ninja lava and slime.".to_owned())
    }
}
