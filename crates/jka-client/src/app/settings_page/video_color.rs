//! Setup > Video > Color & HDR, natively: brightness, HDR and color
//! grading (egui `egui_color_settings`).
use super::video::{act, step, VideoId};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::gamma::GammaMethod;
use crate::ui as u;
use crate::ui::kit::Tone;

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

const HDR_LABELS: [&str; 3] = ["Off", "HDR Math Only", "Full HDR Output"];
const EXPOSURE: [&str; 3] = ["Off", "Balanced", "Sky-referenced"];

impl App {
    /// Whether HDR output `mode` (1..=3) is offered by the adapter in use.
    fn hdr_output_supported(&self, mode: u32) -> bool {
        let changing_adapter = self.video.renderer_backend != self.applied_renderer_backend
            || self.video.gpu_adapter != self.applied_gpu_adapter;
        (1..=3).contains(&mode) && self.hdr_modes_known && !changing_adapter
            && (self.hdr_available_modes & (1 << mode)) != 0
    }

    fn any_hdr_output(&self) -> bool {
        (1..=3).any(|mode| self.hdr_output_supported(mode))
    }

    /// The egui HDR meter: r_hdr 0/1/2, picking a supported output style
    /// first when the preferred one is unavailable.
    fn set_hdr_menu_mode(&mut self, mode: usize) {
        if mode == 2 && !self.any_hdr_output() {
            return;
        }
        if mode == 2 && !self.hdr_output_supported(self.video.hdr_style + 1) {
            if let Some(output) = (1..=3).find(|&output| self.hdr_output_supported(output)) {
                let _ = self.cvar_set_hdr_style("r_hdrStyle", &(output - 1).to_string());
            }
        }
        let _ = self.cvar_set_r_hdr("r_hdr", &mode.to_string());
    }

    fn auto_exposure_mode(&self) -> usize {
        let sky_ok = self.video.sky_backend == 1;
        if sky_ok && self.video.blue_water_environment.filmic {
            2
        } else if self.video.auto_exposure > 0.0 {
            1
        } else {
            0
        }
    }

    pub(super) fn color_hdr_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = u::VideoSettings::default();

        rows.section("Brightness");
        let labels: Vec<&str> = GammaMethod::ALL.iter().map(|method| method.label()).collect();
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if let Some(&method) = GammaMethod::ALL.get(k) {
                    if !(method.is_hardware() && app.native_hdr_blocks_hardware_gamma()) {
                        app.set_gamma_method(method);
                    }
                }
            }),
            "Brightness method",
            "How brightness is applied. Shader corrects the finished game image. Baked textures avoids the brightness pass but changes material colors before lighting and uses extra RAM. Hardware changes the Windows SDR display ramp (including menus, HUD and desktop). Hardware (scene only) keeps the fast hardware ramp and counter-adjusts the UI; it adds an overlay composite pass only while a menu is visible. Both hardware modes restore desktop brightness on focus loss and exit, and are unavailable while native HDR output is active.",
            "r_gammaMethod", &labels, GammaMethod::ALL.iter().position(|m| *m == v.gamma_method).unwrap_or(0));
        rows.reset_by(GammaMethod::default().label(), VideoId::Reset(R::Color("r_gammaMethod")));
        if let Some(message) = &self.gamma_runtime.message {
            rows.note(message, Tone::Faint);
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_gamma(n) }),
            "Brightness / gamma",
            "Brightness using the selected method. Texture baking and hardware updates finish in the background.",
            "r_gamma", v.gamma, 0.5, 3.0, 0.01);
        rows.reset_by(&format!("{:.2}", d.gamma), vreset(u::VIDEO_ROW_BRIGHTNESS));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.set_model_brightness_locked(on) }),
            "Model brightness follows master",
            "Players, NPCs and props use the master brightness. Unlock to set models brighter or darker than the rest of the scene; unlocked values sit on the master's scale, so unlocking never changes the picture.",
            "", v.model_brightness_locked);
        rows.reset_by(on_off(d.model_brightness_locked), vreset(u::VIDEO_ROW_MODEL_BRIGHTNESS));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_model_brightness(n) }),
            "Model brightness",
            "Brightness of players, NPCs and props. Like r_ambientScale; used while unlocked.",
            "", v.model_brightness, 0.5, 3.0, 0.01);
        rows.disable_last(v.model_brightness_locked);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.set_dynamic_light_brightness_locked(on) }),
            "Dynamic light brightness follows master",
            "Runtime lights use the master brightness. Unlock to make blaster, saber and explosion lights stronger or weaker than the rest of the scene.",
            "", v.dynamic_light_brightness_locked);
        rows.reset_by(on_off(d.dynamic_light_brightness_locked), vreset(u::VIDEO_ROW_DLIGHT_BRIGHTNESS));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_dynamic_light_brightness(n) }),
            "Dynamic light brightness",
            "Brightness of runtime lights. Blaster bolts, sabers and explosions; used while unlocked.",
            "", v.dynamic_light_brightness, 0.5, 3.0, 0.01);
        rows.disable_last(v.dynamic_light_brightness_locked);

        rows.section("HDR");
        let hdr = v.hdr_mode() as usize;
        let any_output = self.any_hdr_output();
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.set_hdr_menu_mode(k) }),
            "HDR",
            "Scene precision and HDR output. Off disables HDR math. HDR Math Only keeps the normal SDR output path. Full HDR Output requires a supported monitor, GPU and backend.",
            "r_hdr", &HDR_LABELS, hdr.min(2));
        if !any_output {
            rows.append_help("Full HDR Output is not available on this display, GPU and backend.");
        }
        rows.reset_to(R::Video(u::VIDEO_ROW_HDR), &["0", "1", "2"]);
        rows.pending_key("hdr_output");
        let style = v.hdr_style.min(2) as usize;
        let outputs = &crate::renderer::hdr_output::OUTPUT_LABELS;
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if app.hdr_output_supported(k as u32 + 1) {
                    let _ = app.cvar_set_hdr_style("r_hdrStyle", &k.to_string());
                }
            }),
            "HDR output style",
            "Encoding for Full HDR Output. Changing it in HDR Math Only does not change presentation. Styles this display does not accept are ignored.",
            "r_hdrStyle", &[outputs[1], outputs[2], outputs[3]], style);
        rows.reset_by(outputs[1], VideoId::Reset(R::Color("r_hdrStyle")));
        rows.disable_last(hdr == 0 || !any_output);
        let native = self.hdr_output_active || (v.hdr_mode() == 2 && self.hdr_output_supported(v.hdr_output));
        rows.cvar_slider("HDR paper white",
            "Brightness of ordinary whites and UI, in nits. Highlights have room above this level.",
            "r_hdrPaperWhite", v.hdr_paper_white, 80.0, 500.0, 1.0);
        rows.display_last(&format!("{:.0} nits", v.hdr_paper_white));
        rows.disable_last(!native);
        rows.cvar_slider("HDR peak brightness",
            "Display highlight ceiling, in nits. Zero uses reported display metadata, or 1000 nits when unavailable. Set your display's measured peak to calibrate manually.",
            "r_hdrPeak", v.hdr_peak, 0.0, 10000.0, 10.0);
        rows.display_last(&if v.hdr_peak == 0.0 { "Auto".to_owned() } else { format!("{:.0} nits", v.hdr_peak) });
        rows.disable_last(!native);
        rows.switch(step(u::VIDEO_ROW_FLOAT_LIGHTMAP, usize::from(v.float_lightmap)), "Float lightmaps",
            "Rend2-compatible HDR baked lighting. While HDR is on, loads maps/<map>/lm_XXXX.hdr companions into FP16 when they exist; ordinary JKA lightmaps are promoted to FP16 otherwise. With a map loaded, Apply Video Settings reloads it.",
            "r_floatLightmap", v.float_lightmap);
        rows.reset_by(on_off(d.float_lightmap), vreset(u::VIDEO_ROW_FLOAT_LIGHTMAP));
        rows.pending_key("float_lightmap");
        rows.disable_last(hdr == 0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_tone_mapping_strength(n) }),
            "Tone mapping",
            "Highlight rolloff strength. SDR ACES or native HDR; 0% disables the effect, 100% keeps the original appearance.",
            "r_tonemap", v.tone_mapping, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.tone_mapping));
        rows.reset_by(&percent(d.tone_mapping), vreset(u::VIDEO_ROW_TONE_MAPPING));
        rows.disable_last(hdr == 0);
        let exposure = self.auto_exposure_mode();
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if k != 2 || app.video.sky_backend == 1 {
                    app.set_auto_exposure_mode(k as u8);
                }
            }),
            "Auto exposure mode",
            "How exposure adapts. Off keeps exposure fixed. Balanced meters the whole image toward 18% grey (needs HDR and tone mapping) and lifts dark scenes toward daylight. Sky-referenced is the Blue Water eye: it meters against the sky's own brightness, closes on glare, stays dark at night, and brings AgX tone mapping and a night-readability lift with it. Sky-referenced needs the Blue Water sky.",
            "r_autoExposure", &EXPOSURE, exposure);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_auto_exposure_strength(n) }),
            "Balanced strength",
            "Amount of adaptive exposure correction. 0% disables metering; 100% keeps the original response speed and range.",
            "r_autoExposure", v.auto_exposure, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.auto_exposure));
        rows.reset_by(&percent(d.auto_exposure), vreset(u::VIDEO_ROW_AUTO_EXPOSURE));
        rows.disable_last(!(hdr != 0 && v.tone_mapping > 0.0 && exposure != 2));

        rows.section("Color grading");
        let grade = v.color_grade;
        rows.cvar_slider("Exposure",
            "Manual scene exposure in stops. Applied before tone mapping: +1 EV doubles scene light, -1 EV halves it. Auto exposure is added on top when enabled.",
            "r_colorExposure", grade.exposure_ev, -4.0, 4.0, 0.05);
        rows.display_last(&format!("{:+.2} EV", grade.exposure_ev));
        // The rest rebuild the 3-D LUT: applied once, on release.
        rows.cvar_slider("Contrast", "Global contrast around middle grey. 100% is neutral.",
            "r_colorContrast", grade.contrast, 0.0, 2.0, 0.01);
        rows.display_last(&percent(grade.contrast));
        rows.defer_last();
        rows.cvar_slider("Saturation", "Global color saturation. 100% is neutral; 0% is greyscale.",
            "r_colorSaturation", grade.saturation, 0.0, 2.0, 0.01);
        rows.display_last(&percent(grade.saturation));
        rows.defer_last();
        rows.cvar_slider("Vibrance",
            "Saturation that favors muted colors. Protects already-vivid colors such as sabers and neon.",
            "r_colorVibrance", grade.vibrance, -1.0, 1.0, 0.01);
        rows.display_last(&format!("{:+.0}%", grade.vibrance * 100.0));
        rows.defer_last();
        rows.cvar_slider("Temperature",
            "White-balance temperature. 6500 K is neutral; lower values warm the image and higher values cool it.",
            "r_colorTemperature", grade.temperature, 2000.0, 11000.0, 50.0);
        rows.display_last(&format!("{:.0} K", grade.temperature));
        rows.defer_last();
        rows.cvar_slider("Tint",
            "Green/magenta white-balance axis. Negative is greener; positive is more magenta.",
            "r_colorTint", grade.tint, -1.0, 1.0, 0.01);
        rows.display_last(&format!("{:+.0}%", grade.tint * 100.0));
        rows.defer_last();
        rows.cvar_slider("Shadows",
            "Lift or deepen dark tones. A monotonic tone curve: -100 to +100 is adjustment strength, not EV or percent brightness; 0 is neutral. Middle grey and the black/white endpoints stay fixed.",
            "r_colorShadows", grade.shadows, -100.0, 100.0, 1.0);
        rows.display_last(&format!("{:+.0}", grade.shadows));
        rows.defer_last();
        rows.cvar_slider("Highlights",
            "Recover or boost bright tones. A monotonic tone curve: -100 to +100 is adjustment strength, not EV or percent brightness; 0 is neutral. Shadows cannot overtake highlights on a grey ramp.",
            "r_colorHighlights", grade.highlights, -100.0, 100.0, 1.0);
        rows.display_last(&format!("{:+.0}", grade.highlights));
        rows.defer_last();

        ("Color & HDR".to_owned(), "HDR precision, grading, split toning and output brightness.".to_owned())
    }
}
