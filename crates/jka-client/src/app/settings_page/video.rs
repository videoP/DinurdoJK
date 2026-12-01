//! Setup > Video, natively: the grouped section rail, which sections are
//! already native, row dispatch and the shared reset/apply plumbing. Each
//! rail section's rows live in `video_<section>.rs`. Sections not yet in
//! `NATIVE_SECTIONS` still draw the egui Video page (with its own rail).
use super::video_display::DisplayId;
use super::{Id, Rows, Value};
use crate::app::egui_menu::{VideoSection, SETUP_TAB_VIDEO};
use crate::app::egui_settings::preset_cvar_section;
use crate::app::quality::QualityPreset;
use crate::app::egui_theme::Reset;
use crate::app::App;
use crate::ui::settings_page::{ButtonView, Control, DialogView, Hit, ItemKind, PresetBar};

/// Video sections drawn by the native page.
const NATIVE_SECTIONS: &[VideoSection] = &[
    VideoSection::Display, VideoSection::Geometry, VideoSection::Lighting, VideoSection::Materials,
    VideoSection::Effects, VideoSection::PostProcessing, VideoSection::Color, VideoSection::DebugTools,
    VideoSection::Physics, VideoSection::Sun, VideoSection::Relighting, VideoSection::EnvironmentLooks,
    VideoSection::AdvancedEnvironment, VideoSection::Clouds, VideoSection::Weather, VideoSection::Surface,
    VideoSection::Water, VideoSection::BlueWater, VideoSection::River, VideoSection::Lava, VideoSection::Slime,
    VideoSection::Glass, VideoSection::Optimizations,
];

/// The rail: captioned groups, in the egui rail's order.
const GROUPS: [(&str, &[(VideoSection, &str)]); 4] = [
    ("Rendering", &VideoSection::RENDERING),
    ("Environment", &VideoSection::ENVIRONMENT),
    ("Optimizations", &VideoSection::OPTIMIZATIONS),
    ("Debug", &VideoSection::DEBUG),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum VideoId {
    Display(DisplayId),
    /// Reset button: the egui page's reset routine for this row
    /// (`apply_setting_reset`). Also the row's preset-preview key.
    Reset(Reset),
    /// A `change_video_setting` row (`ui::VIDEO_ROW_*`) showing option
    /// `.1`: picking option k steps by k - current; a switch steps by 1.
    Step(usize, usize),
    /// The same for `change_environment_setting` (`ui::ENV_ROW_*`).
    Env(usize, usize),
    /// A row with its own setter.
    Call(Act),
    /// A setter for item `.1` of a list (river, cascade, bit ...).
    CallN(ActN, u32),
    /// A text row's setter.
    Text(ActText),
    /// A text setter for item `.1` of a list.
    TextN(ActTextN, u32),
}

/// Setter of a `VideoId::Call` row. Compared by address: each row's
/// closure is its identity.
#[derive(Clone, Copy)]
pub(in crate::app) struct Act(pub(in crate::app) fn(&mut App, Value));
#[derive(Clone, Copy)]
pub(in crate::app) struct ActN(pub(in crate::app) fn(&mut App, u32, Value));
#[derive(Clone, Copy)]
pub(in crate::app) struct ActText(pub(in crate::app) fn(&mut App, &str));
#[derive(Clone, Copy)]
pub(in crate::app) struct ActTextN(pub(in crate::app) fn(&mut App, u32, &str));

macro_rules! fn_identity {
    ($($t:ident),*) => {$(
        impl PartialEq for $t {
            fn eq(&self, other: &Self) -> bool {
                self.0 as usize == other.0 as usize
            }
        }
        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({:#x})", stringify!($t), self.0 as usize)
            }
        }
    )*};
}
fn_identity!(Act, ActN, ActText, ActTextN);

impl From<VideoId> for Id {
    fn from(id: VideoId) -> Self {
        Id::Video(id)
    }
}

pub(super) fn act(f: fn(&mut App, Value)) -> VideoId {
    VideoId::Call(Act(f))
}

pub(super) fn act_n(f: fn(&mut App, u32, Value), n: u32) -> VideoId {
    VideoId::CallN(ActN(f), n)
}

pub(super) fn act_text(f: fn(&mut App, &str)) -> VideoId {
    VideoId::Text(ActText(f))
}

pub(super) fn act_text_n(f: fn(&mut App, u32, &str), n: u32) -> VideoId {
    VideoId::TextN(ActTextN(f), n)
}

pub(super) fn step(row: usize, current: usize) -> VideoId {
    VideoId::Step(row, current)
}

pub(super) fn env(row: usize, current: usize) -> VideoId {
    VideoId::Env(row, current)
}

/// "Off: ...  Low: ..." text explaining each option of a mode row.
pub(super) fn modes(options: &[(&str, &str)]) -> String {
    options.iter().map(|(label, note)| format!("{label}: {note}")).collect::<Vec<_>>().join(" ")
}

/// Every rail entry, flattened.
pub(super) fn rail() -> impl Iterator<Item = (VideoSection, &'static str)> {
    GROUPS.iter().flat_map(|(_, entries)| entries.iter().copied())
}

/// Group captions keyed by the rail index they precede.
pub(super) fn rail_heads() -> Vec<(usize, String)> {
    let mut at = 0;
    GROUPS.iter().map(|(caption, entries)| {
        let head = (at, (*caption).to_owned());
        at += entries.len();
        head
    }).collect()
}

/// Quality meter levels, lowest first (same table as the egui toolbar).
const PRESETS: [(QualityPreset, &str); 6] = [
    (QualityPreset::Shitter, "Shitter"),
    (QualityPreset::Minimal, "Minimal"),
    (QualityPreset::Low, "Low"),
    (QualityPreset::Medium, "Medium"),
    (QualityPreset::High, "High"),
    (QualityPreset::Ultra, "Ultra"),
];

fn preset_has_page_settings(preset: QualityPreset, section: VideoSection) -> bool {
    preset.settings().iter().any(|(name, _)| preset_cvar_section(name) == Some(section))
}

/// Sky, relighting and cloud sliders re-run static ray tracing per step;
/// the bake waits while one is held (the egui page does the same).
fn defers_relight_bake(section: VideoSection) -> bool {
    matches!(section, VideoSection::Sun | VideoSection::Relighting
        | VideoSection::AdvancedEnvironment | VideoSection::Clouds)
}

impl App {
    /// The selected Video section has a native page.
    pub(in crate::app) fn native_video_section(&self) -> bool {
        NATIVE_SECTIONS.contains(&self.video_section)
    }

    pub(super) fn video_rows(&self, rows: &mut Rows) -> (String, String) {
        match self.video_section {
            VideoSection::Display => self.display_rows(rows),
            VideoSection::Geometry => self.geometry_rows(rows),
            VideoSection::Lighting => self.lighting_rows(rows),
            VideoSection::Materials => self.materials_rows(rows),
            VideoSection::Effects => self.effects_rows(rows),
            VideoSection::PostProcessing => self.post_rows(rows),
            VideoSection::Color => self.color_hdr_rows(rows),
            VideoSection::DebugTools => self.debug_rows(rows),
            VideoSection::Physics => self.physics_rows(rows),
            VideoSection::Sun => self.sky_rows(rows),
            VideoSection::Relighting => self.relighting_rows(rows),
            VideoSection::EnvironmentLooks => self.looks_rows(rows),
            VideoSection::AdvancedEnvironment => self.advanced_environment_rows(rows),
            VideoSection::Clouds => self.clouds_rows(rows),
            VideoSection::Weather => self.weather_rows(rows),
            VideoSection::Surface => self.surface_rows(rows),
            VideoSection::Water | VideoSection::BlueWater => self.ocean_rows(rows),
            VideoSection::River => self.river_rows(rows),
            VideoSection::Lava => self.lava_rows(rows),
            VideoSection::Slime => self.slime_rows(rows),
            VideoSection::Glass => self.glass_rows(rows),
            VideoSection::Optimizations => self.optimization_rows(rows),
            _ => (String::new(), String::new()),
        }
    }

    pub(super) fn apply_video_setting(&mut self, id: VideoId, value: Value) {
        match id {
            VideoId::Display(id) => self.apply_display_setting(id, value),
            VideoId::Reset(reset) => {
                if value == Value::Press {
                    self.apply_setting_reset(reset);
                }
            }
            VideoId::Step(row, current) => match value {
                Value::Index(k) => self.step_video_row(row, current, k),
                Value::Bool(on) if on != (current != 0) => {
                    self.video_selected = row;
                    self.change_video_setting(1);
                }
                _ => {}
            },
            VideoId::Env(row, current) => {
                let target = match value {
                    Value::Index(k) => k,
                    Value::Bool(on) => usize::from(on),
                    _ => return,
                };
                if target != current {
                    let delta = if matches!(value, Value::Bool(_)) { 1 } else { target as i32 - current as i32 };
                    self.environment_selected = row;
                    self.change_environment_setting(delta);
                }
            }
            VideoId::Call(Act(f)) => f(self, value),
            VideoId::CallN(ActN(f), n) => f(self, n, value),
            VideoId::Text(_) | VideoId::TextN(..) => {}
        }
    }

    pub(super) fn apply_video_text(&mut self, id: VideoId, text: &str) {
        match id {
            VideoId::Display(id) => self.apply_display_text(id, text),
            VideoId::Text(ActText(f)) => f(self, text),
            VideoId::TextN(ActTextN(f), n) => f(self, n, text),
            _ => {}
        }
    }

    /// Current text of `cvar` (its registry getter).
    pub(super) fn cv(&self, cvar: &str) -> String {
        self.console_cvar_value(cvar).unwrap_or_default()
    }

    pub(super) fn cv_on(&self, cvar: &str) -> bool {
        super::truthy(&self.cv(cvar))
    }

    pub(super) fn cv_f(&self, cvar: &str) -> f32 {
        self.cv(cvar).trim().parse().unwrap_or(0.0)
    }

    /// Write a cvar from a native row; errors go to the console status.
    pub(super) fn set_cv(&mut self, cvar: &str, value: &str) {
        if let Err(error) = self.set_console_cvar(cvar, value) {
            self.console_status = error;
        }
    }

    /// Per-frame upkeep for the open Video section (state the egui page
    /// refreshed while drawing).
    pub(super) fn tick_video_page(&mut self) {
        match self.video_section {
            VideoSection::EnvironmentLooks => self.tick_environment_looks(),
            VideoSection::Water | VideoSection::BlueWater => self.tick_ocean_page(),
            _ => {}
        }
    }

    /// Step a `change_video_setting` row from option `current` to `target`.
    pub(super) fn step_video_row(&mut self, row: usize, current: usize, target: usize) {
        if current != target {
            self.video_selected = row;
            self.change_video_setting(target as i32 - current as i32);
        }
    }

    /// The pinned preset meter, plus its scope dialog when a level was
    /// clicked. While a level is hovered (or awaiting the dialog) the rows it
    /// would change show their target value and a warm marker; nothing is
    /// applied and no shader compiles.
    pub(super) fn video_preset_bar(&self, rows: &mut Rows) -> (Option<PresetBar>, Option<DialogView>) {
        let ui = &self.settings_page;
        let hovered = match ui.hover {
            Some(Hit::Preset(k)) => Some(k),
            _ => None,
        };
        let preview = ui.preset_dialog.or(hovered).filter(|&k| k < PRESETS.len());
        if let Some(preset) = preview.map(|k| PRESETS[k].0) {
            let targets = self.preset_row_preview(preset);
            for (item, key) in rows.items.iter_mut().zip(&rows.preset_keys) {
                let Some(target) = key.and_then(|key| targets.iter().find(|entry| entry.reset == key)) else { continue };
                let label = target.target_label.clone();
                if let (Some(label), ItemKind::Row { control, .. }) = (&label, &mut item.kind) {
                    match control {
                        Control::Segmented { options, selected } | Control::Dropdown { options, selected } => {
                            if let Some(k) = options.iter().position(|option| option == label) {
                                *selected = k;
                            }
                        }
                        Control::Switch(on) if label == "On" || label == "Off" => *on = label == "On",
                        _ => {}
                    }
                }
                item.values.preview = Some(label.unwrap_or_default());
            }
        }
        let active = self.active_quality_preset();
        let bar = PresetBar {
            options: PRESETS.iter().map(|(_, label)| (*label).to_owned()).collect(),
            selected: active.and_then(|preset| PRESETS.iter().position(|(p, _)| *p == preset)),
            preview,
        };
        let dialog = ui.preset_dialog.and_then(|k| PRESETS.get(k)).map(|&(preset, label)| {
            let section = self.video_section;
            let has_page = preset_has_page_settings(preset, section);
            let page = rail().find(|(entry, _)| *entry == section).map_or("", |(_, name)| name);
            let mut lines = vec![format!("Current page: {page}")];
            if !has_page {
                lines.push("This preset has no settings on this page.".to_owned());
            }
            DialogView {
                title: "Apply quality preset".to_owned(),
                subtitle: label.to_owned(),
                lines,
                buttons: vec![
                    ButtonView { label: "Apply to this page".to_owned(), primary: true, enabled: has_page },
                    ButtonView { label: "Apply to all pages".to_owned(), primary: true, enabled: true },
                    ButtonView { label: "Cancel".to_owned(), primary: false, enabled: true },
                ],
            }
        });
        (Some(bar), dialog)
    }

    /// Scope dialog button `k`: this page, all pages, or cancel.
    pub(super) fn video_preset_dialog_choice(&mut self, k: usize) {
        let Some(level) = self.settings_page.preset_dialog.take() else { return };
        let Some(&(preset, _)) = PRESETS.get(level) else { return };
        let section = self.video_section;
        match k {
            0 if preset_has_page_settings(preset, section) => self.apply_quality_preset_to_page(preset, section),
            1 => self.apply_quality_preset(preset),
            _ => {}
        }
        self.egui_repaint_requested = true;
    }

    /// Defer relight bakes while a native slider is held on a section that
    /// bakes; release clears it.
    pub(super) fn settings_sync_relight_defer(&mut self) {
        let defer = self.settings_page.drag.is_some()
            && self.setup_selected == SETUP_TAB_VIDEO
            && defers_relight_bake(self.video_section);
        if self.relight_bake_deferred != defer {
            self.relight_bake_deferred = defer;
            self.render_command(crate::renderer::RenderCommand::SetRelightBakeDeferred(defer));
        }
    }
}
