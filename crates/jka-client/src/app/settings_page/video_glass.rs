//! Setup > Video > Glass, natively (egui `egui_glass`). Every change goes
//! through `set_glass_menu_cvar`; resets use the style preset like egui.
use super::video::{act, act_n, VideoId};
use super::{step_decimals, Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::glass::{Settings, Style};
use crate::ui::kit::Tone;

/// (section index, label, cvar, min, max, step, help)
const SLIDERS: [(u8, &str, &str, f32, f32, f32, &str); 25] = [
    (0, "Effect strength", "r_glassEffectStrength", 0.0, 1.0, 0.01, "Overall visibility of the effect. Zero shows the unchanged scene; turn promotion off and Apply to restore the authored shader."),
    (0, "Blur radius", "r_glassBlur", 0.0, 64.0, 0.5, "Background blur in screen pixels. Larger values soften more detail."),
    (0, "Frost strength", "r_glassFrost", 0.0, 1.0, 0.01, "Mix of sharp and blurred transmission. Zero keeps refraction sharp; one uses the full blur."),
    (0, "Haze opacity", "r_glassOpacity", 0.0, 1.0, 0.01, "Fill with the tint color. Independent of frosting: zero adds no fill, one covers the background. Adds no render pass."),
    (1, "Tint absorption", "r_glassTintStrength", 0.0, 1.0, 0.01, "How strongly tint filters light. Both the tint and the authored glass color filter transmitted light."),
    (1, "Surface roughness", "r_glassRoughness", 0.0, 1.0, 0.01, "Extra transmission blur. Based on roughness and viewing distance."),
    (1, "Reflection strength", "r_glassReflection", 0.0, 1.0, 0.01, "Environment reflection, strongest at grazing angles. Lower it for a clearer view through the glass."),
    (1, "Edge frosting", "r_glassEdgeBlur", 0.0, 64.0, 0.5, "Extra blur near the pane boundaries. The bevel width sets how far inward it extends."),
    (2, "Index of refraction", "r_glassIOR", 1.0, 2.5, 0.01, "How strongly light bends. Ordinary glass is around 1.5; one removes physical refraction."),
    (2, "Glass thickness", "r_glassThickness", 0.1, 128.0, 0.1, "Approximate thickness in map units. Thicker glass refracts more."),
    (2, "Body distortion", "r_glassDistortion", 0.0, 8.0, 0.01, "Refraction across the pane body. Bevel refraction has its own strength."),
    (2, "Chromatic separation", "r_glassDispersion", 0.0, 0.25, 0.005, "Red/blue split along the refraction. Zero removes the colored fringe."),
    (2, "Chromatic multiplier", "r_glassDispersionBase", 0.0, 4.0, 0.01, "Extra multiplier for chromatic separation. Zero disables it."),
    (2, "Maximum displacement", "r_glassMaxDisplacement", 0.0, 128.0, 0.5, "Refraction cap in screen pixels. Smaller values limit extreme distortion."),
    (2, "Magnification", "r_glassMagnification", -1.0, 1.0, 0.01, "Zoom toward the visible pane centre. Zero disables it; nonzero adds sampling work."),
    (2, "Bevel width", "r_glassEdgeWidth", 0.0, 128.0, 0.5, "Width of the refractive edge. Inward from the pane boundary, in screen pixels."),
    (2, "Bevel refraction", "r_glassEdgeStrength", 0.0, 8.0, 0.01, "Refraction along the beveled edge. Zero disables it."),
    (3, "Rim strength", "r_glassRimStrength", 0.0, 2.0, 0.01, "Brightness of edge highlights. Zero disables them."),
    (3, "Rim width", "r_glassRimWidth", 0.0, 32.0, 0.1, "Highlight width in screen pixels."),
    (3, "Rim softness", "r_glassRimSoftness", 0.1, 32.0, 0.1, "Highlight feather in screen pixels."),
    (3, "Light direction", "r_glassRimAngle", 0.0, 360.0, 1.0, "Rim light direction in screen degrees."),
    (3, "Rim color saturation", "r_glassRimSaturation", 0.0, 4.0, 0.01, "Saturation of Color enhanced rims. One preserves saturation; White rims ignore it."),
    (4, "Waviness", "r_glassWaviness", 0.0, 4.0, 0.01, "Wave distortion. Zero keeps the surface flat."),
    (4, "Animation speed", "r_glassAnimationSpeed", 0.0, 4.0, 0.01, "Wave animation rate. Zero freezes the waves."),
    (5, "Foreground guard", "r_glassForegroundGuard", 0.0, 1.0, 0.01, "Less refraction at foreground silhouettes. Where the hidden background cannot be recovered."),
];
const STYLES: [Style; 4] = [Style::Bevy, Style::Frosted, Style::Liquid, Style::Ocean];
const PROFILES: [&str; 4] = ["convex", "squircle", "concave", "lip"];

impl App {
    fn glass_sliders(&self, rows: &mut Rows, section: u8) {
        let preset = Settings::preset(crate::glass::settings().style);
        for (index, &(group, label, cvar, lo, hi, step, help)) in SLIDERS.iter().enumerate() {
            if group != section {
                continue;
            }
            rows.slider(act_n(|app, index, value| if let Value::Number(n) = value {
                    if let Some(&(_, _, cvar, ..)) = SLIDERS.get(index as usize) {
                        app.set_glass_menu_cvar(cvar, &n.to_string());
                    }
                }, index as u32),
                label, help, cvar, crate::glass::value(cvar), lo, hi, step);
            let decimals = step_decimals(step);
            rows.reset_by(&format!("{:.decimals$}", preset.value(cvar)), VideoId::Reset(R::Glass(cvar)));
        }
    }

    pub(super) fn glass_rows(&self, rows: &mut Rows) -> (String, String) {
        let g = crate::glass::settings();
        let preset = Settings::preset(g.style);
        let promotion = self.latched_console_cvars.get("r_glasspromotion")
            .and_then(|value| Self::parse_cvar_bool("r_glassPromotion", value).ok())
            .unwrap_or_else(crate::materials::glass_promotion_enabled);
        rows.section("Glass");
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_glass_menu_cvar("r_glassPromotion", if on { "1" } else { "0" });
            }),
            "Glass promotion",
            "Enhance surfaces the map marks as glass. Off restores their original shaders. Apply Video Settings or reload the map after changing it.",
            "r_glassPromotion", promotion);
        rows.reset_by("Off", VideoId::Reset(R::Glass("r_glassPromotion")));
        rows.pending_key("glass_promotion");
        let labels = ["Bevy", "Frosted", "Liquid", "Ocean"];
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(style) = STYLES.get(k) { app.set_glass_menu_cvar("r_glassStyle", style.name()) }
            }),
            "Glass style",
            "Look preset. Bevy: physical transmission. Frosted: soft blur. Liquid: refractive bevels and colored separation. Ocean: animated waves. Changing style resets all tuning below.",
            "r_glassStyle", &labels, STYLES.iter().position(|s| *s == g.style).unwrap_or(0));
        rows.reset_by("Liquid", VideoId::Reset(R::Glass("r_glassStyle")));
        rows.action(act(|app, _| {
                let style = crate::glass::settings().style;
                app.set_glass_menu_cvar("r_glassStyle", style.name());
            }),
            "Style tuning", "Tuning updates live. Restore the current style's preset values.", "Reset style tuning", false, true);

        rows.section("Appearance");
        self.glass_sliders(rows, 0);
        for (channel, label) in ["Glass tint red", "Glass tint green", "Glass tint blue"].into_iter().enumerate() {
            rows.slider(act_n(|app, channel, value| if let Value::Number(n) = value {
                    let mut tint = crate::glass::settings().tint;
                    tint[channel as usize] = n;
                    app.set_glass_menu_cvar("r_glassTint", &format!("{} {} {}", tint[0], tint[1], tint[2]));
                }, channel as u32),
                label, "Colour of transmitted light and haze. White keeps neutral glass.", "r_glassTint", g.tint[channel], 0.0, 1.0, 0.01);
            rows.reset_by(&format!("{:.2}", preset.tint[channel]), VideoId::Reset(R::Glass("r_glassTint")));
        }
        self.glass_sliders(rows, 1);
        let mode = |cvar: &str| usize::from(crate::glass::value(cvar) >= 0.5);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_glass_menu_cvar("r_glassEdgeBlurMode", &(k.min(1) as f32).to_string());
            }),
            "Edge frosting direction", "Where edge frosting applies. Around the whole pane, or emphasized on edges facing up and down.",
            "r_glassEdgeBlurMode", &["All edges", "Top / bottom"], mode("r_glassEdgeBlurMode"));
        rows.reset_by(["All edges", "Top / bottom"][usize::from(preset.value("r_glassEdgeBlurMode") >= 0.5)],
            VideoId::Reset(R::Glass("r_glassEdgeBlurMode")));

        rows.section("Refraction & edges");
        self.glass_sliders(rows, 2);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(profile) = PROFILES.get(k) { app.set_glass_menu_cvar("r_glassEdgeProfile", profile) }
            }),
            "Bevel profile", "Shape of the refractive pane edge.",
            "r_glassEdgeProfile", &["Convex", "Squircle", "Concave", "Lip"], PROFILES.iter().position(|p| *p == g.edge_profile.name()).unwrap_or(0));
        rows.reset_by(["Convex", "Squircle", "Concave", "Lip"][PROFILES.iter().position(|p| *p == preset.edge_profile.name()).unwrap_or(0)],
            VideoId::Reset(R::Glass("r_glassEdgeProfile")));

        rows.section("Rim highlights");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_glass_menu_cvar("r_glassRimType", &(k.min(1) as f32).to_string());
            }),
            "Rim style", "White highlights, or enhanced background colours. Color enhanced boosts the background at the rim first.",
            "r_glassRimType", &["Color enhanced", "White"], mode("r_glassRimType"));
        rows.reset_by(["Color enhanced", "White"][usize::from(preset.value("r_glassRimType") >= 0.5)],
            VideoId::Reset(R::Glass("r_glassRimType")));
        self.glass_sliders(rows, 3);

        rows.section("Animation");
        self.glass_sliders(rows, 4);

        rows.section("Foreground handling");
        self.glass_sliders(rows, 5);
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_glass_menu_cvar("r_glassBackgroundRecovery", if on { "1" } else { "0" });
            }),
            "Background recovery",
            "Fewer contours around foreground players. Saves the world before opaque models draw: one fullscreen capture and an 8-byte-per-pixel texture when needed. Off by default; off removes the capture and frees its texture.",
            "r_glassBackgroundRecovery", g.background_recovery > 0.5);
        rows.reset_by(if preset.background_recovery > 0.5 { "On" } else { "Off" }, VideoId::Reset(R::Glass("r_glassBackgroundRecovery")));
        if self.latched_console_cvars.contains_key("r_glasspromotion") {
            rows.note("Glass promotion needs Apply Video Settings or a map reload.", Tone::Warning);
        }
        ("Glass".to_owned(), "Glass promotion, transmission, frosting and refractive edges.".to_owned())
    }
}
