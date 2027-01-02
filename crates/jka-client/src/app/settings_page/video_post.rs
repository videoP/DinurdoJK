//! Setup > Video > Post processing, natively: infrared vision, CRT, camera
//! effects, film emulation, color look and split toning (egui
//! `egui_post_processing`, `egui_film`, `egui_post_color_looks`,
//! `egui_split_toning`).
use super::video::{act, step};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;
use crate::ui::color_picker;
use crate::ui::{ColorLutPreset, CrtMask, CrtQuality, CrtReferenceResolution, CrtScope, CrtStyle, DofMode, DofQuality, GlowMode};

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn position<T: PartialEq>(options: &[T], value: &T, fallback: usize) -> usize {
    options.iter().position(|o| o == value).unwrap_or(fallback)
}

impl App {
    /// Split-toning tint from a picked colour: its hue and saturation (grey
    /// keeps the current hue, as the egui picker did).
    fn set_split_toning_tint(&mut self, highlight: bool, rgb: [f32; 3]) {
        let tone = self.video.split_toning;
        let (hue, cvars) = if highlight {
            (tone.highlight_hue, ["r_splitToningHighlightHue", "r_splitToningHighlightSaturation"])
        } else {
            (tone.shadow_hue, ["r_splitToningShadowHue", "r_splitToningShadowSaturation"])
        };
        let [h, s, _] = color_picker::rgb_to_hsv(rgb, hue / 360.0);
        for (cvar, value) in cvars.into_iter().zip([h * 360.0, s]) {
            if let Err(error) = self.set_console_cvar(cvar, &format!("{value:.3}")) {
                self.console_status = error;
            }
        }
    }
}

const VISION: [&str; 7] = ["Off", "Predator", "White hot", "Black hot", "Ironbow", "Heat debug", "Photo IR"];
pub(in crate::app) const CRT_SCOPES: [CrtScope; 4] = [CrtScope::Off, CrtScope::Scene, CrtScope::SceneHud, CrtScope::Everything];
const CRT_SCOPE_LABELS: [&str; 4] = ["Off", "Scene", "Scene + HUD", "Everything"];
pub(in crate::app) const CRT_STYLES: [CrtStyle; 2] = [CrtStyle::LottesFast, CrtStyle::Lottes];
const CRT_STYLE_LABELS: [&str; 2] = ["Lottes Fast", "Lottes"];
pub(in crate::app) const CRT_REFERENCES: [CrtReferenceResolution; 4] = [
    CrtReferenceResolution::P480, CrtReferenceResolution::P600, CrtReferenceResolution::P720, CrtReferenceResolution::Native,
];
const CRT_REFERENCE_LABELS: [&str; 4] = ["480p", "600p", "720p", "Native"];
pub(in crate::app) const CRT_QUALITIES: [CrtQuality; 2] = [CrtQuality::Fast, CrtQuality::Quality];
const CRT_QUALITY_LABELS: [&str; 2] = ["Fast (2 tap)", "Quality (8 tap)"];
pub(in crate::app) const CRT_MASKS: [CrtMask; 4] = [CrtMask::None, CrtMask::GrilleLite, CrtMask::Grille, CrtMask::Shadow];
const CRT_MASK_LABELS: [&str; 4] = ["Off", "Grille lite", "Grille", "Shadow"];
pub(in crate::app) const GLOWS: [GlowMode; 4] = [GlowMode::Off, GlowMode::JkaAuthored, GlowMode::ModernBloom, GlowMode::JkaAndBloom];
const GLOW_LABELS: [&str; 4] = ["Off", "JKA Authored", "Modern Bloom", "JKA + Bloom"];
const DOF_MODES: [DofMode; 3] = [DofMode::Off, DofMode::UnderwaterOnly, DofMode::On];
const DOF_MODE_LABELS: [&str; 3] = ["Off", "Underwater only", "On"];
const DOF_QUALITIES: [DofQuality; 3] = [DofQuality::Performance, DofQuality::Adaptive, DofQuality::High];
const DOF_QUALITY_LABELS: [&str; 3] = ["Performance", "Adaptive", "High"];

impl App {
    pub(super) fn post_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = u::VideoSettings::default();

        rows.section("Infrared vision");
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.video.thermal_vision = k.min(VISION.len() - 1) as u8;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }),
            "Vision mode",
            "Thermal or photographic infrared. Modes Predator to Heat debug show estimated heat. Photo IR is a reflected-light, monochrome near-IR approximation (the Dune: Part Two look): vegetation and skin lighten, water and sky darken, and scene shadows remain. RGB textures cannot provide measured IR reflectance. Each active mode uses its own lazy shaders; Off has no vision-specific work.",
            "r_thermalVision", &VISION, usize::from(v.thermal_vision).min(VISION.len() - 1));

        rows.section("Stylized look");
        let look = v.stylize;
        rows.cvar_dropdown("Look",
            "Redraws the finished scene as art; the HUD stays sharp. Pixelated uses big squares and 32 colors. Ukiyo-e is a woodblock print with ink lines, flat colors and paper. Off runs nothing. Infrared vision switches it off.",
            "r_stylize", &[("0", "Off"), ("1", "Pixelated"), ("2", "Ukiyo-e")], &look.look.to_string());
        if look.look != 0 {
            if look.look == 1 {
                rows.cvar_slider("Pixel size", "Side of each square, in pixels at 1080p. It scales with your resolution.",
                    "r_stylizePixelSize", look.pixel_size, 1.0, 16.0, 1.0);
            }
            rows.cvar_slider("Palette", "How far colors move to the look's own palette. 0% keeps the game's colors.",
                "r_stylizePalette", look.palette, 0.0, 1.0, 0.01);
            rows.display_last(&percent(look.palette));
            rows.cvar_slider("Outlines", "Strength of the ink lines around shapes. 0% draws none.",
                "r_stylizeOutline", look.outline, 0.0, 2.0, 0.05);
            rows.display_last(&percent(look.outline));
            if look.look == 1 {
                rows.cvar_slider("Dither", "Checker pattern that blends neighbouring palette colors.",
                    "r_stylizeDither", look.dither, 0.0, 1.0, 0.01);
                rows.display_last(&percent(look.dither));
            } else {
                rows.cvar_slider("Brush size", "How much texture detail is painted over. 0% keeps the textures.",
                    "r_stylizeBrush", look.brush, 0.0, 2.0, 0.05);
                rows.display_last(&percent(look.brush));
                rows.cvar_slider("Paper", "Wood grain and paper fibres over the picture.",
                    "r_stylizePaper", look.paper, 0.0, 1.0, 0.01);
                rows.display_last(&percent(look.paper));
            }
        }

        rows.section("CRT");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&scope) = CRT_SCOPES.get(k) { app.set_crt_scope(scope) }
            }),
            "CRT",
            "Timothy Lottes CRT filter and what it covers. Off skips the pass entirely. Scene keeps HUD/UI crisp; Scene + HUD filters gameplay HUD too; Everything filters the final composited window.",
            "r_crt", &CRT_SCOPE_LABELS, position(&CRT_SCOPES, &v.crt_scope, 0));
        rows.reset_by(CRT_SCOPE_LABELS[position(&CRT_SCOPES, &d.crt_scope, 0)], vreset(u::VIDEO_ROW_CRT_SCOPE));
        if v.crt_scope != CrtScope::Off {
            self.crt_rows(rows, &d);
        }

        rows.section("Camera effects");
        let current = position(&GLOWS, &v.glow, 0);
        rows.choice(step(u::VIDEO_ROW_GLOW, current), "Glow",
            "What feeds the shared glow pyramid. JKA Authored uses only shader stages explicitly marked glow; Modern Bloom uses HDR brightness; JKA + Bloom combines both.",
            "r_glow", &GLOW_LABELS, current);
        rows.reset_by(GLOW_LABELS[position(&GLOWS, &d.glow, 0)], vreset(u::VIDEO_ROW_GLOW));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_motion_blur_strength(n) }),
            "Motion blur",
            "Smears the frame along motion vectors. Small amounts smooth fast turns; large amounts hurt target tracking.",
            "r_motionBlur", v.motion_blur_strength, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.motion_blur_strength));
        rows.reset_by(&percent(d.motion_blur_strength), vreset(u::VIDEO_ROW_MOTION_BLUR));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&mode) = DOF_MODES.get(k) { app.set_dof_mode(mode) }
            }),
            "Depth of field mode",
            "When depth of field applies. Off disables blur; Underwater only focuses at a fixed 48 game units (no autofocus); On uses the normal focus behavior.",
            "r_dofMode", &DOF_MODE_LABELS, position(&DOF_MODES, &v.dof_mode, 0));
        rows.reset_by(DOF_MODE_LABELS[position(&DOF_MODES, &d.dof_mode, 0)], vreset(u::VIDEO_ROW_DOF_MODE));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_depth_of_field_strength(n) }),
            "Depth of field",
            "Blurs what is out of focus. Cinematic, but it softens distant players.",
            "r_depthOfField", v.depth_of_field_strength, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.depth_of_field_strength));
        rows.reset_by(&percent(d.depth_of_field_strength), vreset(u::VIDEO_ROW_DEPTH_OF_FIELD));
        if v.dof_mode == DofMode::On {
            rows.cvar_switch("Autofocus",
                "Focus on the surface under the crosshair. When depth of field is on, focus follows it continuously; off holds the current focus distance.",
                "r_dofAutoFocus", v.dof_autofocus);
            rows.preset_key(R::Video(u::VIDEO_ROW_DOF_AUTOFOCUS));
        }
        let current = position(&DOF_QUALITIES, &v.dof_quality, 1);
        rows.choice(step(u::VIDEO_ROW_DOF_QUALITY, current), "Depth of field quality",
            "Sample count of the blur kernel. Higher removes the ringing and banding visible in strong blur at Performance.",
            "r_dofQuality", &DOF_QUALITY_LABELS, current);
        rows.reset_by(DOF_QUALITY_LABELS[position(&DOF_QUALITIES, &d.dof_quality, 1)], vreset(u::VIDEO_ROW_DOF_QUALITY));

        rows.section("Film emulation");
        rows.switch(step(u::VIDEO_ROW_HALATION, usize::from(v.halation)), "Film halation",
            "Warm glow around bright light. Light scatters back off the film's backing layer: softer and redder than bloom.",
            "r_halation", v.halation);
        rows.reset_by(on_off(d.halation), vreset(u::VIDEO_ROW_HALATION));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_chromatic_aberration_strength(n) }),
            "Chromatic aberration",
            "Colour fringes toward the frame edges. Channels are offset slightly, as a real lens does.",
            "r_chromaticAberration", v.chromatic_aberration, 0.0, 100.0, 1.0);
        rows.display_last(&format!("{:.0}%", v.chromatic_aberration));
        rows.reset_by(&format!("{:.0}%", d.chromatic_aberration), vreset(u::VIDEO_ROW_CHROMATIC_ABERRATION));
        rows.switch(step(u::VIDEO_ROW_VIGNETTE, usize::from(v.vignette)), "Vignette",
            "Darkens the frame corners. The way a lens falls off toward its edges.",
            "r_vignette", v.vignette);
        rows.reset_by(on_off(d.vignette), vreset(u::VIDEO_ROW_VIGNETTE));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_film_grain_strength(n) }),
            "Film grain",
            "Animated noise over the frame. A little grain hides banding in dark gradients.",
            "r_filmGrain", v.film_grain_strength, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.film_grain_strength));
        rows.reset_by(&percent(d.film_grain_strength), vreset(u::VIDEO_ROW_FILM_GRAIN));

        rows.section("Color look");
        let luts = ColorLutPreset::all();
        let lut_labels: Vec<&str> = luts.iter().map(|preset| preset.label()).collect();
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if let Some(preset) = ColorLutPreset::all().get(k).copied() { app.set_color_lut(preset) }
            }),
            "Color LUT",
            "Film-style 3D lookup-table grade. Sets the overall mood of the image, the way a film print is graded.",
            "r_colorLut", &lut_labels, luts.iter().position(|p| *p == v.color_lut).unwrap_or(0));
        rows.reset_by(d.color_lut.label(), vreset(u::VIDEO_ROW_COLOR_LUT));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_color_lut_strength(n) }),
            "LUT strength",
            "How far the image moves toward the grade. 0% is the ungraded frame.",
            "r_colorLutStrength", v.color_lut_strength, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.color_lut_strength));
        rows.reset_by(&percent(d.color_lut_strength), vreset(u::VIDEO_ROW_LUT_STRENGTH));

        rows.section("Split toning");
        let tone = v.split_toning;
        rows.cvar_slider("Strength",
            "Shadow and highlight tint intensity. Zero disables split toning.",
            "r_splitToningStrength", tone.strength, 0.0, 1.0, 0.01);
        rows.display_last(&if tone.strength == 0.0 { "Off".to_owned() } else { percent(tone.strength) });
        rows.defer_last();
        let off = tone.strength <= 0.0;
        // Hue and saturation as one colour (full value), committed on release:
        // each commit rebuilds the grading LUT.
        let toning = |hue: f32, saturation: f32| color_picker::hsv_to_rgb([hue / 360.0, saturation, 1.0]);
        let ds = d.split_toning;
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.set_split_toning_tint(false, rgb);
            }),
            "Shadow tint", "Tint for dark areas: hue and saturation. Blue and cyan make cool shadows.",
            "r_splitToningShadowHue", toning(tone.shadow_hue, tone.shadow_saturation), &[]);
        rows.set_default(Some(Value::Color(toning(ds.shadow_hue, ds.shadow_saturation))));
        rows.defer_last();
        rows.disable_last(off);
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.set_split_toning_tint(true, rgb);
            }),
            "Highlight tint", "Tint for bright areas: hue and saturation. Yellow and orange make warm highlights.",
            "r_splitToningHighlightHue", toning(tone.highlight_hue, tone.highlight_saturation), &[]);
        rows.set_default(Some(Value::Color(toning(ds.highlight_hue, ds.highlight_saturation))));
        rows.defer_last();
        rows.disable_last(off);
        rows.cvar_slider("Balance", "Which tones the tint favors. Negative favors highlights; positive favors shadows; zero balances both.",
            "r_splitToningBalance", tone.balance, -1.0, 1.0, 0.01);
        rows.display_last(&percent(tone.balance));
        rows.defer_last();
        rows.disable_last(off);

        ("Post processing".to_owned(), "Lens effects, blur and film texture.".to_owned())
    }

    fn crt_rows(&self, rows: &mut Rows, d: &u::VideoSettings) {
        let v = &self.video;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&style) = CRT_STYLES.get(k) { app.set_crt_style(style) }
            }),
            "CRT style",
            "Which Lottes filter runs. Lottes Fast is the optimized 2/8-tap CRTS port. Lottes is Timothy Lottes' original full 42-fetch filter with its built-in bloom and upstream defaults.",
            "r_crtStyle", &CRT_STYLE_LABELS, position(&CRT_STYLES, &v.crt_style, 0));
        rows.reset_by(CRT_STYLE_LABELS[position(&CRT_STYLES, &d.crt_style, 0)], vreset(u::VIDEO_ROW_CRT_STYLE));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&reference) = CRT_REFERENCES.get(k) { app.set_crt_reference(reference) }
            }),
            "Reference resolution",
            "Virtual source resolution of the CRT reconstruction. Does not lower the renderer's actual resolution.",
            "r_crtReference", &CRT_REFERENCE_LABELS, position(&CRT_REFERENCES, &v.crt_reference, 0));
        rows.reset_by(CRT_REFERENCE_LABELS[position(&CRT_REFERENCES, &d.crt_reference, 0)], vreset(u::VIDEO_ROW_CRT_REFERENCE));
        if v.crt_style != CrtStyle::LottesFast {
            return;
        }
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&quality) = CRT_QUALITIES.get(k) { app.set_crt_quality(quality) }
            }),
            "Quality",
            "crt-lottes-fast reconstruction path. The real 2-tap path or the normal 8-fetch path.",
            "r_crtQuality", &CRT_QUALITY_LABELS, position(&CRT_QUALITIES, &v.crt_quality, 0));
        rows.reset_by(CRT_QUALITY_LABELS[position(&CRT_QUALITIES, &d.crt_quality, 0)], vreset(u::VIDEO_ROW_CRT_QUALITY));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&mask) = CRT_MASKS.get(k) { app.set_crt_mask(mask) }
            }),
            "Phosphor mask",
            "Lottes mask layout. Grille lite is the brighter default; Shadow uses a staggered RGB mask.",
            "r_crtMask", &CRT_MASK_LABELS, position(&CRT_MASKS, &v.crt_mask, 0));
        rows.reset_by(CRT_MASK_LABELS[position(&CRT_MASKS, &d.crt_mask, 0)], vreset(u::VIDEO_ROW_CRT_MASK));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_crt_scanline(n) }),
            "Scanline strength", "Scanline thinness and contrast. As in the original Lottes filter.",
            "r_crtScanline", v.crt_scanline, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.crt_scanline));
        rows.reset_by(&percent(d.crt_scanline), vreset(u::VIDEO_ROW_CRT_SCANLINE));
        if v.crt_quality == CrtQuality::Quality {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_crt_sharpness(n) }),
                "Horizontal sharpness", "Gaussian reconstruction sharpness of the 8-tap path. Higher is tighter and sharper.",
                "r_crtSharpness", v.crt_sharpness, 1.0, 6.0, 0.1);
            rows.reset_by(&format!("{:.1}", d.crt_sharpness), vreset(u::VIDEO_ROW_CRT_SHARPNESS));
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_crt_mask_intensity(n) }),
            "Mask strength", "Strength of the RGB phosphor mask. Zero makes the selected mask effectively neutral.",
            "r_crtMaskIntensity", v.crt_mask_intensity, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.crt_mask_intensity));
        rows.reset_by(&percent(d.crt_mask_intensity), vreset(u::VIDEO_ROW_CRT_MASK_INTENSITY));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_crt_curvature(n) }),
            "Curvature", "Curves the virtual CRT glass. Zero keeps the image flat.",
            "r_crtCurvature", v.crt_curvature, 0.0, 0.25, 0.005);
        rows.display_last(&format!("{:.3}", v.crt_curvature));
        rows.reset_by(&format!("{:.3}", d.crt_curvature), vreset(u::VIDEO_ROW_CRT_CURVATURE));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_crt_corner(n) }),
            "Corner rounding", "Softens the visible CRT corners. Lottes' CORNER parameter.",
            "r_crtCorner", v.crt_corner, 0.0, 11.0, 0.1);
        rows.reset_by(&format!("{:.1}", d.crt_corner), vreset(u::VIDEO_ROW_CRT_CORNER));
    }
}
