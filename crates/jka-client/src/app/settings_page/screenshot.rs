//! In-game menu > Screenshot, natively: capture options and the capture
//! itself on the Setup card (one "SCREENSHOT" tab, no rail sections).
//! Captures never change the gameplay HUD or camera.
use super::{Id, Rows, Value};
use crate::app::egui_menu::TOP_SCREENSHOT;
use crate::app::{App, OverlayMode};
use crate::renderer::{PhotoOptions, PhotoProjection, ScreenshotFormat};
use crate::ui::kit::Tone;
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;

const SUPERSAMPLE: [u32; 3] = [1, 2, 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum ShotId {
    Panorama,
    Projection,
    Width,
    CustomWidth,
    Format,
    MaxMsaa,
    Supersample,
    HideUi,
    HideWeapon,
    HidePlayer,
    Metadata,
    Capture,
    Cancel,
}

impl From<ShotId> for Id {
    fn from(id: ShotId) -> Self {
        Id::Screenshot(id)
    }
}

/// Width choices for the current mode (`0` is the current resolution).
fn widths(options: &PhotoOptions) -> Vec<u32> {
    let equi = options.panorama && options.projection == PhotoProjection::Equirectangular;
    let mut list = if options.panorama { Vec::new() } else { vec![0] };
    list.extend_from_slice(if equi { &PhotoOptions::EQUIRECT_WIDTHS[..] } else { &PhotoOptions::WIDTHS[..] });
    list
}

fn jpeg_allowed(options: &PhotoOptions) -> bool {
    let equi = options.panorama && options.projection == PhotoProjection::Equirectangular;
    !equi || options.panorama_width <= PhotoOptions::MAX_JPEG_PANORAMA_WIDTH
}

/// The same corrections the egui page made every frame: a non-equirect
/// panorama uses a listed width, and JPEG falls back to PNG past its limit.
fn normalize(options: &mut PhotoOptions) {
    let equi = options.panorama && options.projection == PhotoProjection::Equirectangular;
    if options.panorama && !equi && !PhotoOptions::WIDTHS.contains(&options.panorama_width) {
        options.panorama_width = 8192;
    }
    if !jpeg_allowed(options) {
        options.format = ScreenshotFormat::Png;
    }
}

impl App {
    /// The in-game menu shows the Screenshot page.
    pub(in crate::app) fn native_screenshot_visible(&self) -> bool {
        !self.front_end
            && self.egui_display_overlay() == OverlayMode::Game
            && self.menu_selected == TOP_SCREENSHOT
            && self.native_menu_bar_visible()
    }

    fn display_size(&self) -> [u32; 2] {
        self.window.as_ref().map(|window| {
            let size = window.inner_size();
            [size.width.max(1), size.height.max(1)]
        }).unwrap_or([1, 1])
    }

    pub(super) fn screenshot_rows(&self, rows: &mut Rows) -> (String, String) {
        let options = self.video.photo;
        let equi = options.panorama && options.projection == PhotoProjection::Equirectangular;

        rows.section("Image");
        rows.choice(ShotId::Panorama, "Type", "A standard frame or a 360\u{b0} panorama from this viewpoint.", "r_screenshotOptions",
            &["Standard", "360\u{b0} Panorama"], usize::from(options.panorama));
        if !options.panorama {
            rows.note("Standard captures inherit the Camera page view projection and projection strength. 360 panoramas use their own lens.", Tone::Faint);
        }
        if options.panorama {
            let labels: Vec<&str> = PhotoProjection::ALL.iter().map(|p| p.label()).collect();
            let coverage = match options.projection {
                PhotoProjection::Cylindrical => "360\u{b0} horizontal, 90\u{b0} vertical (excludes the poles).",
                PhotoProjection::Planet | PhotoProjection::Tunnel => {
                    "Stereographic artistic view; crops near the opposite pole."
                }
                _ => "Full 360\u{b0} \u{d7} 180\u{b0} spherical coverage.",
            };
            rows.dropdown(ShotId::Projection, "Projection", coverage, "r_screenshotOptions", &labels,
                PhotoProjection::ALL.iter().position(|p| *p == options.projection).unwrap_or(0));
        }
        let width = if options.panorama { options.panorama_width } else { options.width };
        let choices = widths(&options);
        let labels: Vec<String> = choices.iter()
            .map(|&w| if w == 0 { "Current resolution".to_owned() } else { format!("{w} px wide") }).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        rows.dropdown(ShotId::Width, "Resolution", "Output width. The height follows the view or projection.", "r_screenshotOptions",
            &labels, choices.iter().position(|&w| w == width).unwrap_or(usize::MAX));
        if equi {
            rows.text(ShotId::CustomWidth, "Custom width",
                "Any even width from 2048 to 131072. Equirectangular images are 2:1.", "r_screenshotOptions",
                &options.panorama_width.to_string(), "8192", None, false);
        }
        let jpeg = jpeg_allowed(&options);
        rows.choice(ShotId::Format, "Format",
            "JPEG is smaller; PNG is lossless. JPEG is limited to 65,500 pixels per axis, so the widest JPEG \
             panorama is 65,500 \u{d7} 32,750.", "r_screenshotOptions",
            &["JPEG", "PNG"], usize::from(options.format == ScreenshotFormat::Png));
        rows.disable_last(!jpeg);
        if !jpeg {
            rows.note("PNG selected: JPEG cannot store this image width.", Tone::Warning);
        }

        rows.section("Antialiasing");
        rows.choice(ShotId::MaxMsaa, "MSAA", "Use the gameplay MSAA level or the most this GPU supports.", "r_screenshotOptions",
            &["Gameplay", "Maximum supported"], usize::from(options.max_msaa));
        rows.choice(ShotId::Supersample, "Supersampling",
            "Render larger and downsample. 4\u{d7} linear renders 16 subpixels per output pixel; high MSAA and \
             large images can exhaust GPU memory.", "r_screenshotOptions",
            &["1\u{d7} linear", "2\u{d7} linear", "4\u{d7} linear"],
            SUPERSAMPLE.iter().position(|&f| f == options.supersample).unwrap_or(usize::MAX));
        let display = self.display_size();
        let [w, h] = options.output_size(display);
        rows.status(Id::None, "Output", "The saved image size.",
            &if options.panorama && options.projection == PhotoProjection::Faces {
                format!("Six {w} \u{d7} {h} images")
            } else {
                format!("{w} \u{d7} {h}")
            }, Tone::Text);
        if let Some([rw, rh]) = options.render_size(display) {
            let method = match options.estimated_plan() {
                Some(Ok(plan)) => format!(" Estimated method: {}. Chosen when the capture starts, from this GPU's \
                    limits and free VRAM.", plan.describe()),
                Some(Err(error)) => format!(" {error}"),
                None => String::new(),
            };
            rows.status(Id::None, "Internal render", &format!("The size rendered before downsampling.{method}"),
                &format!("{rw} \u{d7} {rh}{}", if options.panorama { " per face" } else { "" }), Tone::Dim);
            if let Some(Err(error)) = options.estimated_plan() {
                rows.note(&error, Tone::Warning);
            }
        }

        rows.section("Hide");
        rows.switch(Id::None, "Exclude menus and console", "Menus and the console are never captured.", "", true);
        rows.disable_last(true);
        rows.switch(ShotId::HideUi, "Hide all 2D UI", "Leave the HUD, chat and crosshair out of the image. \
            Panoramas always hide them.", "r_screenshotOptions", options.panorama || options.hide_ui);
        rows.disable_last(options.panorama);
        rows.switch(ShotId::HideWeapon, "Hide first-person weapon", "Leave the view weapon out of the image. \
            Panoramas always hide it.", "r_screenshotOptions", options.panorama || options.hide_weapon);
        rows.disable_last(options.panorama);
        rows.switch(ShotId::HidePlayer, "Hide viewed player model", "Leave out the player you are viewing from.", "r_screenshotOptions",
            options.hide_player);
        rows.switch(ShotId::Metadata, "Embed game metadata",
            "Save server, player names, scores, pings and match timers in the image's XMP. Map, mod, position and \
             view are always saved so Go To Spot works. Also applies to /screenshot and /screenshot_png.", "r_screenshotOptions",
            options.embed_game_metadata);

        rows.section("Capture");
        if self.pending_photo_capture.is_some() || self.photo_cancel.is_some() {
            let cancelling = self.photo_cancel.as_ref().is_some_and(|c| c.load(Ordering::Acquire));
            rows.action(ShotId::Cancel, "Capturing", "The capture runs in the background. Cancel stops it.",
                if cancelling { "Cancelling..." } else { "Cancel" }, false, !cancelling);
            if let Some(progress) = &self.photo_progress {
                if progress.total > 0 {
                    let fraction = (progress.completed as f64 / progress.total as f64).clamp(0.0, 1.0) as f32;
                    let eta = progress.eta_seconds
                        .map(|s| format!("  \u{b7}  phase ETA {}m {:02}s", s / 60, s % 60)).unwrap_or_default();
                    rows.progress(fraction, &format!("{:.0}%{eta}", fraction * 100.0));
                }
                if !progress.status.is_empty() {
                    rows.note(&progress.status, Tone::Dim);
                }
            }
        } else {
            let ready = self.prepared_map_cache.is_some() && self.render.is_some();
            rows.action(ShotId::Capture, "Take screenshot",
                "Capture the current viewpoint without menu chrome. Large captures allocate their own render \
                 targets; gameplay settings are not changed.", "Capture", true, ready);
        }
        if !self.console_status.is_empty() {
            rows.note(&self.console_status, Tone::Text);
        }
        rows.status(Id::None, "Save folder", "Where captures are written.",
            &self.game_write_path("screenshots").display().to_string(), Tone::Dim);

        ("Screenshot".to_owned(),
            "Capture the current viewpoint without menu chrome: a standard frame or a 360\u{b0} panorama.".to_owned())
    }

    pub(super) fn apply_screenshot_setting(&mut self, id: ShotId, value: Value) {
        let mut options = self.video.photo;
        match (id, value) {
            (ShotId::Panorama, Value::Index(k)) => options.panorama = k == 1,
            (ShotId::Projection, Value::Index(k)) => {
                if let Some(&projection) = PhotoProjection::ALL.get(k) {
                    options.projection = projection;
                }
            }
            (ShotId::Width, Value::Index(k)) => {
                if let Some(&width) = widths(&options).get(k) {
                    if options.panorama { options.panorama_width = width } else { options.width = width }
                }
            }
            (ShotId::Format, Value::Index(k)) => {
                options.format = if k == 1 { ScreenshotFormat::Png } else { ScreenshotFormat::Jpeg };
            }
            (ShotId::MaxMsaa, Value::Index(k)) => options.max_msaa = k == 1,
            (ShotId::Supersample, Value::Index(k)) => {
                if let Some(&factor) = SUPERSAMPLE.get(k) {
                    options.supersample = factor;
                }
            }
            (ShotId::HideUi, Value::Bool(on)) => options.hide_ui = on,
            (ShotId::HideWeapon, Value::Bool(on)) => options.hide_weapon = on,
            (ShotId::HidePlayer, Value::Bool(on)) => options.hide_player = on,
            (ShotId::Metadata, Value::Bool(on)) => options.embed_game_metadata = on,
            (ShotId::Capture, Value::Press) => {
                if self.prepared_map_cache.is_some() && self.render.is_some() {
                    self.request_photo_capture(options);
                }
            }
            (ShotId::Cancel, Value::Press) => self.cancel_photo_capture(),
            _ => {}
        }
        self.set_photo_options(options);
    }

    pub(super) fn apply_screenshot_text(&mut self, id: ShotId, text: &str) {
        if id != ShotId::CustomWidth {
            return;
        }
        let mut options = self.video.photo;
        if let Ok(width) = text.trim().parse::<u32>() {
            options.panorama_width = width.clamp(2048, 131072).div_ceil(2) * 2;
        }
        self.set_photo_options(options);
    }

    fn set_photo_options(&mut self, mut options: PhotoOptions) {
        normalize(&mut options);
        if options != self.video.photo {
            self.video.photo = options;
            self.mark_config_dirty();
        }
        self.publish_ui();
    }

    /// Republish while a capture reports progress or the status line changes.
    pub(super) fn tick_screenshot_page(&mut self) -> bool {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (self.pending_photo_capture.is_some(), self.photo_cancel.as_ref().map(|c| c.load(Ordering::Acquire)),
            &self.console_status, self.prepared_map_cache.is_some()).hash(&mut hasher);
        if let Some(progress) = &self.photo_progress {
            (&progress.status, progress.completed, progress.total, progress.eta_seconds).hash(&mut hasher);
        }
        let signature = hasher.finish();
        let changed = signature != self.settings_page.shot_signature;
        self.settings_page.shot_signature = signature;
        changed
    }
}
