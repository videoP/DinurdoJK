//! Native Setup pages: state, view model, winit input and the hover fade.
//! Geometry and drawing live in `ui::settings_page`; drawing and hit testing
//! use the same layout. No egui. Ported tabs: Game, Movement, Camera,
//! Network, Audio, Interface, Streamer mode and the active mod's tab (one
//! file each), the Video sections listed in `video::NATIVE_SECTIONS` (one
//! `video_<section>.rs` each), Extensions, and the Package Manager's three
//! panes (`ui::settings_packages`). Render Studio's graphics window is this page too
//! (`studio.rs`): the Video sections plus the Studio profile and HUD. The
//! in-game Screenshot, Join and Vote menus and the Controls page (in game
//! and on the main menu) use the same card (`screenshot.rs`, `join.rs`,
//! `vote.rs`, `controls.rs`).
//!
//! The card is solid while the pointer is on it (or a list is open, a
//! slider is held, or search has focus) and fades to a ghost when the
//! pointer leaves, so the scene shows the effect of a change.
mod audio;
mod camera;
mod controls;
mod costs;
mod extensions;
mod game;
mod interface;
mod join;
mod mod_tab;
mod movement;
mod network;
mod packages;
pub(super) mod downloads;
mod screenshot;
mod streamer;
pub(in crate::app) mod studio;
mod video;
mod video_color;
mod video_conditions;
mod video_debug;
mod video_display;
mod video_effects;
mod video_environment_quality;
mod video_geometry;
mod video_glass;
mod video_lava;
mod video_lighting;
mod video_looks;
mod video_materials;
mod video_ocean;
mod video_optimizations;
mod video_physics;
mod video_post;
// Option order shared with the Render Studio Post processing track.
pub(in crate::app) use video_post::{CRT_MASKS, CRT_QUALITIES, CRT_REFERENCES, CRT_SCOPES, CRT_STYLES, GLOWS};
mod video_relighting;
mod video_river;
mod video_sea_life;
mod video_sky;
mod video_surface;
mod video_underwater;
mod video_water_quality;
mod video_weather;
mod vote;

pub(in crate::app) use vote::VoteMenuState;

use super::egui_menu::{
    select_setup_section, selected_setup_section, setup_sections, SetupSection, SETUP_TAB_AUDIO, SETUP_TAB_CAMERA,
    SETUP_TAB_EXTENSIONS, SETUP_TAB_GAME, SETUP_TAB_INTERFACE, SETUP_TAB_MOD, SETUP_TAB_MOVEMENT, SETUP_TAB_NETWORK,
    SETUP_TAB_PK3, SETUP_TAB_STREAMER, SETUP_TAB_VIDEO, VideoSection,
};
use super::*;
use crate::ui::color_picker::{self, Part};
use crate::ui::kit::{EditResult, FieldEdit, FieldView, Tone};
use crate::ui::kit::ScrollDrag;
use crate::ui::settings_packages::PackagesHit;
use crate::ui::settings_downloads::DownloadsHit;
use crate::ui::menu_bar::{self as bar, MenuBarView};
use crate::ui::settings_page::{self as page, ButtonView, Control, FooterView, Hit, Item, ItemKind, ItemValues,
    SettingsView};
use std::time::{Duration, Instant};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

const FADE_IN_SECS: f32 = 0.12;
const FADE_OUT_SECS: f32 = 0.32;
/// Brushing past the card edge should not flicker it.
const LEAVE_GRACE: Duration = Duration::from_millis(140);
const LABEL_DOUBLE_CLICK: Duration = Duration::from_millis(450);
const MAX_RESULTS: usize = 80;

/// What a row does when used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum Id {
    None,
    /// The row writes its own cvar: 1/0, the option's value, or the number.
    Cvar,
    Game(game::GameId),
    Movement(movement::MovementId),
    Camera(camera::CameraId),
    Network(network::NetworkId),
    Audio(audio::AudioId),
    Streamer(streamer::StreamerId),
    Interface(interface::InterfaceId),
    Mod(mod_tab::ModId),
    Video(video::VideoId),
    Extensions(extensions::ExtensionsId),
    Packages(packages::PackagesId),
    Downloads(downloads::DownloadsId),
    Studio(studio::StudioId),
    Screenshot(screenshot::ShotId),
    Join(join::JoinId),
    Vote(vote::VoteId),
    Controls(controls::ControlsId),
    /// Index into the ranked results for the current query.
    SearchResult(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum Value {
    Bool(bool),
    Index(usize),
    Number(f32),
    /// Display RGB 0..1 from a colour row (`Rows::color`).
    Color([f32; 3]),
    Press,
}

/// Index of the option whose cvar value matches `current`, or "Custom"
/// (no option selected) when none does.
fn option_index(options: &[(&str, &str)], current: &str) -> usize {
    options.iter().position(|(value, _)| super::quality::cvar_values_match(value, current)).unwrap_or(usize::MAX)
}

/// Item `i` is a colour row (its popup is the picker).
fn is_color(view: &SettingsView, i: usize) -> bool {
    matches!(view.items.get(i).map(|it| &it.kind), Some(ItemKind::Row { control: Control::Color { .. }, .. }))
}

/// Cvar text read as a switch.
pub(in crate::app) fn truthy(text: &str) -> bool {
    let text = text.trim();
    !(text.is_empty() || text == "0" || text.eq_ignore_ascii_case("off") || text.eq_ignore_ascii_case("false"))
        && text.parse::<f32>().map_or(true, |n| n != 0.0)
}

/// Decimals that show a slider step exactly (1, 0.5, 0.25, 0.0001 ...).
fn step_decimals(step: f32) -> usize {
    if !step.is_finite() || step <= 0.0 {
        return 2;
    }
    let mut scaled = step;
    for decimals in 0..=6 {
        let nearest = scaled.round();
        if nearest >= 1.0 && (scaled - nearest).abs() < 1e-4 {
            return decimals;
        }
        scaled *= 10.0;
    }
    6
}

#[derive(Clone, Copy)]
struct SliderRange {
    min: f32,
    max: f32,
    step: f32,
    current: f32,
    logarithmic: bool,
    /// Segmented track: this value sits at the middle of the track and is a
    /// detent, with `min..pivot` and `pivot..max` each linear over one half.
    pivot: Option<f32>,
}

impl SliderRange {
    // Shifted exponential/logarithmic pair: unlike a pure logarithmic slider,
    // this retains a true zero and both endpoints. Only the UI track is warped.
    const LOG_SPAN: f32 = 1000.0;
    /// Track fraction on each side of a segmented slider's detent that snaps to it.
    const DETENT: f32 = 0.025;

    fn fraction(self, value: f32) -> f32 {
        if self.max <= self.min {
            return 0.0;
        }
        if let Some(pivot) = self.pivot {
            let value = value.clamp(self.min, self.max);
            return if value <= pivot {
                0.5 * (value - self.min) / (pivot - self.min)
            } else {
                0.5 + 0.5 * (value - pivot) / (self.max - pivot)
            };
        }
        let t = (value - self.min) / (self.max - self.min);
        if self.logarithmic {
            (Self::LOG_SPAN * t.clamp(0.0, 1.0)).ln_1p() / Self::LOG_SPAN.ln_1p()
        } else {
            t
        }
    }

    /// The value `notches` further along the track: about fifty notches from end
    /// to end, and at least one step each.
    fn wheel(self, notches: f32) -> f32 {
        let far = self.value_at((self.fraction(self.current) + 0.02 * notches).clamp(0.0, 1.0));
        let near = (self.current + self.step.abs().max(1e-6) * notches.signum()).clamp(self.min, self.max);
        if notches > 0.0 { far.max(near) } else { far.min(near) }
    }

    fn value_at(self, fraction: f32) -> f32 {
        // Exact endpoints, even when the step is not an exact divisor.
        if self.logarithmic && fraction <= 0.0 {
            return self.min;
        }
        if self.logarithmic && fraction >= 1.0 {
            return self.max;
        }
        let mut value = if let Some(pivot) = self.pivot {
            if (fraction - 0.5).abs() <= Self::DETENT {
                return pivot;
            }
            if fraction < 0.5 {
                self.min + (pivot - self.min) * fraction * 2.0
            } else {
                pivot + (self.max - pivot) * (fraction - 0.5) * 2.0
            }
        } else {
            let t = if self.logarithmic {
                (fraction * Self::LOG_SPAN.ln_1p()).exp_m1() / Self::LOG_SPAN
            } else {
                fraction
            };
            self.min + (self.max - self.min) * t
        };
        if self.step > 0.0 {
            value = (value / self.step).round() * self.step;
        }
        value.clamp(self.min, self.max)
    }
}

/// A page's rows plus what each one does. Labels, help and cvar names are
/// literals at the `rows.*(` call sites so `settings_search_codegen.rs`
/// can index them for Settings search.
#[derive(Default)]
pub(in crate::app) struct Rows {
    items: Vec<Item>,
    ids: Vec<Id>,
    /// Slider range, current value and optional nonlinear track mapping.
    ranges: Vec<Option<SliderRange>>,
    buttons: Vec<Vec<Id>>,
    /// The value Reset applies, when the row's default is known.
    defaults: Vec<Option<Value>>,
    cvars: Vec<String>,
    /// Cvar value of each option of an `Id::Cvar` choice row.
    choice_values: Vec<Option<Vec<String>>>,
    /// Editable text rows: the stored value and how it edits.
    texts: Vec<Option<TextRow>>,
    /// Rows whose Reset runs an action (`Value::Press`) instead of applying
    /// a default value: settings with a dedicated reset routine.
    resets: Vec<Option<Id>>,
    /// `PendingVideoChange::key` of rows staged until Apply Video Settings.
    pending_keys: Vec<Option<&'static str>>,
    /// The row a quality preset's cvars map to (`preset_row_preview`).
    preset_keys: Vec<Option<super::egui_theme::Reset>>,
    /// Sliders that apply once, on release (expensive rebuilds per value).
    deferred: Vec<bool>,
    /// Sliders with a padlock: what the lock applies, and the cvar it
    /// writes when that is an `Id::Cvar` lock.
    locks: Vec<Option<(Id, String, bool)>>,
}

impl Rows {
    fn locked(&self, i: usize) -> bool {
        matches!(self.locks.get(i), Some(Some((_, _, true))))
    }

    /// The slider row with this action and cvar.
    fn slider_at(&self, (id, cvar): &(Id, String)) -> Option<usize> {
        (0..self.ids.len()).find(|&i| self.ids[i] == *id && self.cvars[i] == *cvar && self.ranges[i].is_some())
    }
}

#[derive(Clone, Debug)]
struct TextRow {
    value: String,
    default: Option<&'static str>,
    password: bool,
    multiline: bool,
    /// Leaving the field applies it (no Apply button).
    commit_on_blur: bool,
}

/// The text row being edited. The buffer survives losing focus on rows
/// with an Apply button, so typing is not lost by clicking elsewhere.
#[derive(Clone, Debug)]
struct TextEditing {
    id: Id,
    text: String,
    edit: FieldEdit,
    focused: bool,
    multiline: bool,
    commit_on_blur: bool,
    /// Every edit applies at once (the package filters).
    live: bool,
}

impl Rows {
    fn push(&mut self, kind: ItemKind, id: Id, help: &str, cvar: &str) {
        let current = match &kind {
            ItemKind::Row { control, .. } => match control {
                Control::Switch(on) => if *on { "On" } else { "Off" }.to_owned(),
                Control::Segmented { options, selected } | Control::Dropdown { options, selected } => {
                    options.get(*selected).cloned().unwrap_or_else(|| "Custom".to_owned())
                }
                Control::Slider { text, .. } => text.clone(),
                Control::Color { rgb, .. } => color_picker::hex(*rgb),
                Control::Status { .. } | Control::Text { .. }
                | Control::Toggles { .. } | Control::Action { .. } | Control::Actions(_) => String::new(),
            },
            _ => String::new(),
        };
        let values = ItemValues { current, ..Default::default() };
        self.items.push(Item { kind, help: help.to_owned(), cvar: cvar.to_owned(), values, indent: 0 });
        self.ids.push(id);
        self.ranges.push(None);
        self.buttons.push(Vec::new());
        self.defaults.push(None);
        self.cvars.push(cvar.to_owned());
        self.choice_values.push(None);
        self.texts.push(None);
        self.resets.push(None);
        self.pending_keys.push(None);
        self.preset_keys.push(None);
        self.deferred.push(false);
        self.locks.push(None);
    }

    /// A control row. Its default comes from the cvar's registered default
    /// (`set_default` overrides rows whose cvar is not a plain value).
    fn row(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str, control: Control) {
        let entry = (!cvar.is_empty()).then(|| crate::console::find(cvar)).flatten();
        let registered = entry.map(|entry| entry.default.trim());
        let default = registered.and_then(|text| match &control {
            Control::Switch(_) => Some(Value::Bool(!(text.is_empty() || text == "0"))),
            Control::Segmented { .. } | Control::Dropdown { .. } => text.parse().ok().map(Value::Index),
            Control::Slider { .. } => text.parse().ok().map(Value::Number),
            _ => None,
        });
        self.push(ItemKind::Row { label: label.to_owned(), control, enabled: true }, id.into(), help, cvar);
        if let Some(item) = self.items.last_mut() {
            item.values.cost = costs::gpu_cost(label, cvar);
            item.values.reload = entry.map_or(page::Reload::None, |entry| costs::latch_reload(entry.latch));
        }
        self.set_default(default);
    }

    /// Set the last row's default (what Reset applies and what is shown).
    pub(in crate::app) fn set_default(&mut self, default: Option<Value>) {
        let (Some(item), Some(slot)) = (self.items.last_mut(), self.defaults.last_mut()) else { return };
        let ItemKind::Row { control, .. } = &item.kind else { return };
        let text = match (control, default) {
            (Control::Switch(_), Some(Value::Bool(on))) => Some(if on { "On" } else { "Off" }.to_owned()),
            (Control::Segmented { options, .. } | Control::Dropdown { options, .. }, Some(Value::Index(k))) => {
                options.get(k).cloned()
            }
            (Control::Slider { text, .. }, Some(Value::Number(n))) => {
                let decimals = text.split('.').nth(1).map_or(0, str::len);
                Some(format!("{n:.decimals$}"))
            }
            (Control::Color { .. }, Some(Value::Color(rgb))) => Some(color_picker::hex(rgb)),
            _ => None,
        };
        item.values.resettable = text.is_some();
        item.values.modified = text.as_ref().is_some_and(|text| *text != item.values.current);
        item.values.default = text.unwrap_or_default();
        *slot = if item.values.resettable { default } else { None };
    }

    /// Reset the last row by pressing `reset` (its own reset routine);
    /// `default` is the text the row shows once reset.
    pub(in crate::app) fn reset_by(&mut self, default: &str, reset: impl Into<Id>) {
        let (Some(item), Some(slot), Some(action)) =
            (self.items.last_mut(), self.defaults.last_mut(), self.resets.last_mut()) else { return };
        item.values.resettable = true;
        item.values.modified = default != item.values.current;
        item.values.default = default.to_owned();
        *slot = None;
        let reset = reset.into();
        *action = Some(reset);
        // A Video row reset names the same row the preset preview targets.
        if let Id::Video(video::VideoId::Reset(key)) = reset {
            self.preset_key(key);
        }
    }

    /// Reset the last row through `reset` (the egui page's reset routine).
    /// The shown default comes from its cvar's registered default: on/off
    /// for a switch, the option whose cvar value in `values` matches it, or
    /// the number for a slider. Without one the row only gets the preset key.
    pub(in crate::app) fn reset_to(&mut self, reset: super::egui_theme::Reset, values: &[&str]) {
        let registered = self.cvars.last().filter(|cvar| !cvar.is_empty())
            .and_then(|cvar| crate::console::find(cvar)).map(|entry| entry.default.trim().to_owned());
        let text = match (self.items.last().map(|item| &item.kind), registered) {
            (Some(ItemKind::Row { control: Control::Switch(_), .. }), Some(text)) => {
                Some(if truthy(&text) { "On" } else { "Off" }.to_owned())
            }
            (Some(ItemKind::Row { control: Control::Segmented { options, .. } | Control::Dropdown { options, .. }, .. }),
                Some(text)) => values.iter().position(|value| super::quality::cvar_values_match(value, &text))
                .and_then(|k| options.get(k).cloned()),
            (Some(ItemKind::Row { control: Control::Slider { text: shown, .. }, .. }), Some(text)) => {
                let decimals = shown.split('.').nth(1).map_or(0, str::len);
                text.parse::<f32>().ok().map(|n| format!("{n:.decimals$}"))
            }
            _ => None,
        };
        match text {
            Some(text) => self.reset_by(&text, video::VideoId::Reset(reset)),
            None => self.preset_key(reset),
        }
    }

    /// The last slider applies when released rather than while dragged.
    pub(in crate::app) fn defer_last(&mut self) {
        if let Some(slot) = self.deferred.last_mut() {
            *slot = true;
        }
    }

    /// Add to the last row's detail text (after its subtitle sentence).
    pub(in crate::app) fn append_help(&mut self, text: &str) {
        if let Some(item) = self.items.last_mut() {
            if !item.help.is_empty() {
                item.help.push(' ');
            }
            item.help.push_str(text);
        }
    }

    /// The last row presents preset-owned cvars mapped to `key`.
    pub(in crate::app) fn preset_key(&mut self, key: super::egui_theme::Reset) {
        if let Some(slot) = self.preset_keys.last_mut() {
            *slot = Some(key);
        }
    }

    /// Set the current-value text of the last row (text fields show none).
    pub(in crate::app) fn current_last(&mut self, text: &str) {
        if let Some(item) = self.items.last_mut() {
            item.values.current = text.to_owned();
        }
    }

    /// The last row is staged until Apply Video Settings while
    /// `pending_video_changes()` lists `key`.
    pub(in crate::app) fn pending_key(&mut self, key: &'static str) {
        if let Some(slot) = self.pending_keys.last_mut() {
            *slot = Some(key);
        }
        let reload = costs::pending_reload(key);
        if let Some(item) = self.items.last_mut().filter(|_| reload != page::Reload::None) {
            item.values.reload = reload;
        }
    }

    /// Visually nest a group's rows under their parent control. All row IDs,
    /// resets, hit testing and preset mappings remain unchanged.
    pub(in crate::app) fn subsettings(&mut self, build: impl FnOnce(&mut Self)) {
        let start = self.items.len();
        build(self);
        for item in &mut self.items[start..] {
            item.indent = item.indent.saturating_add(1);
        }
    }

    pub(in crate::app) fn section(&mut self, title: &str) {
        self.push(ItemKind::Section(title.to_owned()), Id::None, "", "");
    }

    pub(in crate::app) fn switch(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str, on: bool) {
        self.row(id, label, help, cvar, Control::Switch(on));
    }

    /// Segmented choice (every option visible). `selected` is an index.
    pub(in crate::app) fn choice(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str,
        options: &[&str], selected: usize) {
        let options = options.iter().map(|o| (*o).to_owned()).collect();
        self.row(id, label, help, cvar, Control::Segmented { options, selected });
    }

    pub(in crate::app) fn dropdown(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str,
        options: &[&str], selected: usize) {
        let options = options.iter().map(|o| (*o).to_owned()).collect();
        self.row(id, label, help, cvar, Control::Dropdown { options, selected });
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn slider(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str,
        value: f32, min: f32, max: f32, step: f32) {
        let decimals = step_decimals(step);
        let range = SliderRange { min, max, step, current: value, logarithmic: false, pivot: None };
        let fraction = range.fraction(value);
        let text = format!("{value:.decimals$}");
        self.row(id, label, help, cvar, Control::Slider { fraction, text, lock: None, span: None, stop: None });
        if let Some(slot) = self.ranges.last_mut() {
            *slot = Some(range);
        }
        // A default outside the slider range is not offered as a reset.
        if let Some(Some(Value::Number(n))) = self.defaults.last() {
            if *n < min || *n > max {
                self.set_default(None);
            }
        }
    }

    /// Give the last slider finer control at the low end, keeping its actual
    /// values, numeric editing, step and reset semantics in linear units.
    pub(in crate::app) fn logarithmic_last(&mut self) {
        if let (Some(Some(range)), Some(Item { kind: ItemKind::Row { control: Control::Slider { fraction, .. }, .. }, .. })) =
            (self.ranges.last_mut(), self.items.last_mut())
        {
            range.logarithmic = true;
            *fraction = range.fraction(range.current);
        }
    }

    /// Split the last slider's track in two at `pivot` (strictly inside its
    /// range): each side gets half the track and `pivot` is a detent.
    pub(in crate::app) fn segmented_last(&mut self, pivot: f32) {
        if let (Some(Some(range)), Some(Item { kind: ItemKind::Row { control: Control::Slider { fraction, stop, .. }, .. }, .. })) =
            (self.ranges.last_mut(), self.items.last_mut())
        {
            range.pivot = Some(pivot);
            *fraction = range.fraction(range.current);
            *stop = Some(0.5);
        }
    }

    /// Give the last slider or colour row a padlock. Locked, the value follows its master
    /// and `id` receives `Value::Bool(locked)` when the padlock is clicked.
    /// Dragging or typing into a locked slider unlocks it first. Reset on the row relocks it (unless the row has
    /// its own reset routine, which then owns the lock).
    pub(in crate::app) fn lock_last(&mut self, id: impl Into<Id>, locked: bool) {
        self.set_lock(id.into(), "", locked);
    }

    /// The last slider shares its padlock with its neighbours: row `index` of
    /// `rows` consecutive sliders, each already given the same `lock_last`.
    pub(in crate::app) fn lock_span_last(&mut self, index: u8, rows: u8) {
        if let Some(Item { kind: ItemKind::Row { control: Control::Slider { span, .. }, .. }, .. }) = self.items.last_mut() {
            *span = Some((index, rows));
        }
    }

    /// Mark the last row changed (its reset dot) when `lock_last` alone would
    /// not, e.g. a locked slider following something the player changed.
    pub(in crate::app) fn modified_last(&mut self, modified: bool) {
        if let Some(item) = self.items.last_mut() {
            item.values.modified = modified;
        }
    }

    /// `lock_last` for a lock stored in a cvar (`1` = locked).
    pub(in crate::app) fn lock_cvar_last(&mut self, cvar: &str, locked: bool) {
        self.set_lock(Id::Cvar, cvar, locked);
    }

    fn set_lock(&mut self, id: Id, cvar: &str, locked: bool) {
        let (Some(item), Some(slot)) = (self.items.last_mut(), self.locks.last_mut()) else { return };
        let ItemKind::Row { control: Control::Slider { lock, .. } | Control::Color { lock, .. }, .. } = &mut item.kind else { return };
        *lock = Some(locked);
        *slot = Some((id, cvar.to_owned(), locked));
        item.values.resettable = true;
        item.values.default = "Locked".to_owned();
        if locked && matches!(item.kind, ItemKind::Row { control: Control::Color { .. }, .. }) {
            item.values.current = "Map default".to_owned();
        }
        item.values.modified = !locked;
    }

    /// Replace the value text the last slider shows (e.g. a percentage).
    pub(in crate::app) fn display_last(&mut self, text: &str) {
        if let Some(Item { kind: ItemKind::Row { control: Control::Slider { text: shown, .. }, .. }, values, .. }) =
            self.items.last_mut()
        {
            *shown = text.to_owned();
            values.current = text.to_owned();
        }
    }

    // `cvar_*` rows write their cvar directly (`Id::Cvar`); options are
    // (cvar value, label) pairs. Label, help and cvar are literals for the
    // Settings search index.

    pub(in crate::app) fn cvar_switch(&mut self, label: &str, help: &str, cvar: &str, on: bool) {
        self.switch(Id::Cvar, label, help, cvar, on);
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn cvar_slider(&mut self, label: &str, help: &str, cvar: &str,
        value: f32, min: f32, max: f32, step: f32) {
        self.slider(Id::Cvar, label, help, cvar, value, min, max, step);
    }

    pub(in crate::app) fn cvar_choice(&mut self, label: &str, help: &str, cvar: &str,
        options: &[(&str, &str)], current: &str) {
        let labels: Vec<&str> = options.iter().map(|(_, label)| *label).collect();
        self.choice(Id::Cvar, label, help, cvar, &labels, option_index(options, current));
        self.map_choice_values(cvar, options);
    }

    pub(in crate::app) fn cvar_dropdown(&mut self, label: &str, help: &str, cvar: &str,
        options: &[(&str, &str)], current: &str) {
        let labels: Vec<&str> = options.iter().map(|(_, label)| *label).collect();
        self.dropdown(Id::Cvar, label, help, cvar, &labels, option_index(options, current));
        self.map_choice_values(cvar, options);
    }

    fn map_choice_values(&mut self, cvar: &str, options: &[(&str, &str)]) {
        let registered = crate::console::find(cvar).map(|entry| entry.default.trim());
        let default = registered.and_then(|text| {
            options.iter().position(|(value, _)| super::quality::cvar_values_match(value, text))
        });
        self.set_default(default.map(Value::Index));
        if let Some(slot) = self.choice_values.last_mut() {
            *slot = Some(options.iter().map(|(value, _)| (*value).to_owned()).collect());
        }
    }

    pub(in crate::app) fn status(&mut self, id: impl Into<Id>, label: &str, help: &str, text: &str, tone: Tone) {
        self.row(id, label, help, "", Control::Status { text: text.to_owned(), tone });
    }

    /// A row of buttons: (action, label, primary).
    pub(in crate::app) fn buttons(&mut self, help: &str, buttons: &[(Id, &str, bool)]) {
        let views = buttons.iter()
            .map(|(_, label, primary)| ButtonView { label: (*label).to_owned(), primary: *primary, enabled: true })
            .collect();
        self.push(ItemKind::Buttons(views), Id::None, help, "");
        if let Some(ids) = self.buttons.last_mut() {
            *ids = buttons.iter().map(|(id, _, _)| *id).collect();
        }
    }

    pub(in crate::app) fn note(&mut self, text: &str, tone: Tone) {
        self.push(ItemKind::Note { text: text.to_owned(), tone }, Id::None, "", "");
    }

    pub(in crate::app) fn progress(&mut self, fraction: f32, text: &str) {
        self.push(ItemKind::Progress { fraction, text: text.to_owned() }, Id::None, "", "");
    }

    /// Enable or disable button `k` of the buttons row just added.
    pub(in crate::app) fn button_enabled(&mut self, k: usize, enabled: bool) {
        if let Some(Item { kind: ItemKind::Buttons(buttons), .. }) = self.items.last_mut() {
            if let Some(button) = buttons.get_mut(k) {
                button.enabled = enabled;
            }
        }
    }

    /// Single-line text field. With `action` (e.g. "Save") the text applies
    /// on that button or Enter; without it, also when the field loses focus.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn text(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str, value: &str,
        hint: &str, action: Option<&str>, password: bool) {
        let shown = if password { "*".repeat(value.chars().count()) } else { value.to_owned() };
        let id = id.into();
        self.row(id, label, help, cvar, Control::Text {
            field: FieldView { text: shown, ..Default::default() },
            hint: hint.to_owned(),
            action: action.map(str::to_owned),
        });
        let default = (!password && !cvar.is_empty()).then(|| super::cvar_registry().find(cvar)).flatten()
            .map(|def| def.entry.default);
        if let Some((default, item)) = default.zip(self.items.last_mut()) {
            item.values.current = value.to_owned();
            item.values.default = default.to_owned();
            item.values.modified = value != default && !matches!(
                (value.parse::<f64>(), default.parse::<f64>()),
                (Ok(value), Ok(default)) if value == default
            );
            item.values.resettable = true;
        }
        self.attach_text(TextRow {
            value: value.to_owned(), default, password, multiline: false, commit_on_blur: action.is_none(),
        });
        if action.is_some() {
            if let Some(ids) = self.buttons.last_mut() {
                *ids = vec![id];
            }
        }
    }

    /// Multi-line, word-wrapped text box `rows` lines tall.
    pub(in crate::app) fn text_area(&mut self, id: impl Into<Id>, help: &str, value: &str, hint: &str, rows: u8) {
        self.push(ItemKind::TextArea {
            field: FieldView { text: value.to_owned(), ..Default::default() },
            hint: hint.to_owned(),
            rows,
        }, id.into(), help, "");
        self.attach_text(TextRow {
            value: value.to_owned(), default: None, password: false, multiline: true, commit_on_blur: false,
        });
    }

    fn attach_text(&mut self, text: TextRow) {
        if let Some(slot) = self.texts.last_mut() {
            *slot = Some(text);
        }
    }

    /// Colour field that opens the shared picker; applies `Value::Color`
    /// (display RGB 0..1). `presets` show under the picker.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn color(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str,
        rgb: [f32; 3], presets: &[[f32; 3]]) {
        let rgb = rgb.map(|c| c.clamp(0.0, 1.0));
        let hsv = color_picker::rgb_to_hsv(rgb, 0.0);
        self.row(id, label, help, cvar, Control::Color { rgb, hsv, presets: presets.to_vec(), lock: None });
    }

    /// Independent on/off chips; applies `Value::Index(k)` to toggle chip k.
    pub(in crate::app) fn toggles(&mut self, id: impl Into<Id>, label: &str, help: &str, cvar: &str,
        options: &[&str], on: &[bool]) {
        let options = options.iter().map(|o| (*o).to_owned()).collect();
        self.row(id, label, help, cvar, Control::Toggles { options, on: on.to_vec() });
    }

    /// A labelled row whose control is one button (applies `Value::Press`).
    pub(in crate::app) fn action(&mut self, id: impl Into<Id>, label: &str, help: &str, button: &str,
        primary: bool, enabled: bool) {
        let id = id.into();
        self.row(id, label, help, "", Control::Action { label: button.to_owned(), primary, enabled });
        if let Some(ids) = self.buttons.last_mut() {
            *ids = vec![id];
        }
    }

    /// A labelled row of buttons: (action, label, primary, enabled).
    pub(in crate::app) fn actions(&mut self, label: &str, help: &str, buttons: &[(Id, &str, bool, bool)]) {
        let views = buttons.iter()
            .map(|(_, label, primary, enabled)| ButtonView { label: (*label).to_owned(), primary: *primary, enabled: *enabled })
            .collect();
        self.row(Id::None, label, help, "", Control::Actions(views));
        if let Some(ids) = self.buttons.last_mut() {
            *ids = buttons.iter().map(|(id, ..)| *id).collect();
        }
    }

    /// Crosshair picker tiles, one cg_drawCrosshair value each;
    /// picking applies `Value::Index(k)`.
    pub(in crate::app) fn crosshairs(&mut self, id: impl Into<Id>, help: &str, tiles: &[u8],
        selected: Option<usize>, base: crate::ui::CrosshairSettings, line_width: f32) {
        self.push(ItemKind::Crosshairs { tiles: tiles.to_vec(), selected, base, line_width }, id.into(), help, "");
    }

    /// Grey out the row just added (shown, not interactive).
    pub(in crate::app) fn disable_last(&mut self, disabled: bool) {
        if let Some(Item { kind: ItemKind::Row { enabled, .. }, .. }) = self.items.last_mut() {
            *enabled = !disabled;
        }
    }
}

/// The open colour picker: the HSV it shows (keeps the hue through grey
/// and black) and the part being dragged.
#[derive(Clone, Copy, Debug)]
struct PickerState {
    item: usize,
    hsv: [f32; 3],
    part: Option<Part>,
    /// A deferred row's drag: `hsv` applies on release.
    staged: bool,
}

/// A slider value being typed into its value box (`Hit::Value`).
#[derive(Clone, Debug)]
struct NumberEditing {
    item: usize,
    text: String,
    edit: FieldEdit,
}

/// A slider being turned with the mouse wheel.
#[derive(Clone, Copy, Debug)]
struct WheelEdit {
    /// A deferred slider's value, applied once the wheel rests.
    staged: Option<f32>,
    at: Instant,
}

/// How long the wheel has to rest.
const WHEEL_REST: std::time::Duration = std::time::Duration::from_millis(300);

/// The row a search match opened at.
struct SearchFlash {
    label: String,
    cvar: &'static str,
    /// The picked setting, when the current settings hide its row.
    hidden: Option<&'static str>,
    at: Instant,
    /// Not scrolled to yet (the tick does it once the page is up).
    scroll: bool,
}

impl SearchFlash {
    fn row(&self, items: &[Item]) -> Option<usize> {
        let labelled = |item: &Item| matches!(&item.kind, ItemKind::Row { label, .. } if *label == self.label);
        items.iter().position(|item| labelled(item) && !self.cvar.is_empty() && item.cvar.eq_ignore_ascii_case(self.cvar))
            .or_else(|| items.iter().position(labelled))
    }
}

#[derive(Clone, Copy)]
enum SettingsScroll {
    Rows,
    Packages(usize),
    Downloads,
}

#[derive(Default)]
pub(in crate::app) struct SettingsPageUi {
    /// The fluid editor shows its advanced source rows.
    fluid_advanced: bool,
    active: bool,
    pointer: [f32; 2],
    hover: Option<Hit>,
    label_click: Option<(usize, Id, Instant)>,
    open: Option<usize>,
    drag: Option<usize>,
    scroll_drag: Option<(SettingsScroll, ScrollDrag)>,
    scroll: f32,
    page_key: Option<(usize, Option<SetupSection>, Option<VideoSection>, Option<studio::StudioSection>, bool)>,
    search: String,
    focus: bool,
    edit: FieldEdit,
    reveal: f32,
    inside: bool,
    left_at: Option<Instant>,
    last_tick: Option<Instant>,
    flash: Option<SearchFlash>,
    text: Option<TextEditing>,
    /// Whether a translation API key is stored (read lazily by the tick).
    translation_key_saved: bool,
    /// The colour editor also lists every single shade.
    palette_all: bool,
    /// Random palette pool: any, dark or light.
    palette_filter: usize,
    /// Replaced palettes, newest last, with the scheme each had been rolled from.
    palette_history: Vec<(crate::palette::Profile, Option<usize>)>,
    /// Index of the last rolled scheme, for its credit line.
    palette_rolled: Option<usize>,
    /// The item the detail column keeps describing.
    detail: Option<usize>,
    bar_hover: Option<bar::BarHit>,
    /// The menu bar's EXIT dropdown is open.
    exit_open: bool,
    /// A deferred slider's dragged value, applied on release.
    staged: Option<(usize, f32)>,
    /// The slider the wheel changes: its action and cvar, as rows move.
    selected: Option<(Id, String)>,
    /// The selected slider is being turned with the wheel.
    wheel: Option<WheelEdit>,
    /// Part of a notch from a fine-grained wheel.
    wheel_rest: f32,
    /// The colour picker of the open colour row.
    picker: Option<PickerState>,
    /// A slider value being typed.
    number: Option<NumberEditing>,
    /// First visible row of the Disabled, Enabled and Contents lists.
    pk3_first: [usize; 3],
    /// What the Extensions page showed last (worker updates).
    ext_signature: u64,
    /// Studio graphics: a Studio rail entry, or `None` for `video_section`.
    studio: Option<studio::StudioSection>,
    /// What the Screenshot page showed last (capture progress).
    shot_signature: u64,
    /// What the Join page showed last (session, accounts).
    join_signature: u64,
    /// What the Vote page showed last (vote, roster).
    vote_signature: u64,
    /// Restore default bindings waits for a second click.
    controls_restore_armed: bool,
    #[cfg(windows)]
    link: Option<game::LinkState>,
}

impl App {
    /// The Setup overlay is showing a tab that has a native page.
    pub(in crate::app) fn native_settings_visible(&self) -> bool {
        let setup = self.egui_display_overlay() == OverlayMode::Video
            && (matches!(self.setup_selected, SETUP_TAB_GAME | SETUP_TAB_MOVEMENT | SETUP_TAB_CAMERA
                | SETUP_TAB_NETWORK | SETUP_TAB_AUDIO | SETUP_TAB_STREAMER | SETUP_TAB_INTERFACE | SETUP_TAB_MOD
                | SETUP_TAB_EXTENSIONS | SETUP_TAB_PK3)
                || (self.setup_selected == SETUP_TAB_VIDEO && self.native_video_section()));
        (setup || self.studio_graphics_native() || self.native_screenshot_visible() || self.native_join_visible()
            || self.native_vote_visible() || self.native_controls_visible() || self.native_downloads_visible())
            && self.video_confirmation.is_none()
            && self.loading.is_none()
            && !self.video.skip_ui
            && self.window.is_some()
    }

    /// One of the in-game/main-menu pages that borrow the Setup card
    /// (no Setup tabs, no Settings search).
    fn native_single_page(&self) -> bool {
        self.native_screenshot_visible() || self.native_join_visible() || self.native_vote_visible()
            || self.native_controls_visible() || self.native_downloads_visible()
    }

    pub(in crate::app) fn settings_page_snapshot(&self) -> Option<SettingsView> {
        self.settings_model().map(|(view, _)| view)
    }

    fn settings_window_size(&self) -> Option<(u32, u32)> {
        let size = self.window.as_ref()?.inner_size();
        Some((size.width, size.height))
    }

    fn settings_model(&self) -> Option<(SettingsView, Rows)> {
        if !self.native_settings_visible() {
            return None;
        }
        let (top, mut bottom) = self.menu_chrome_insets()?;
        // Studio graphics is an overlay on the Studio workspace: one tab,
        // the Studio rail group ahead of the Video groups, and a footer for
        // Apply Video Settings (Studio has no footer strip of its own).
        let studio = self.studio_graphics_native();
        if studio {
            let (_, h) = self.settings_window_size()?;
            bottom = h as f32 - (44.0 * h as f32 / 1125.0).max(30.0);
        }
        let screenshot = !studio && self.native_screenshot_visible();
        let join = !studio && !screenshot && self.native_join_visible();
        let vote = !studio && self.native_vote_visible();
        let controls = !studio && self.native_controls_visible();
        let downloads = !studio && self.native_downloads_visible();
        let single = screenshot || join || vote || controls || downloads;
        let tab = if studio { SETUP_TAB_VIDEO } else if single { usize::MAX } else { self.setup_selected };
        let sections = setup_sections(tab);
        let section = selected_setup_section(&self.egui_ctx, tab);
        let ui = &self.settings_page;
        let searchable = !single;
        let query = if searchable { ui.search.trim() } else { "" };
        let mut rows = Rows::default();
        let video = tab == SETUP_TAB_VIDEO;
        let studio_section = ui.studio.filter(|_| studio);
        let (title, mut summary) = if !query.is_empty() {
            self.settings_search_rows(&mut rows, query)
        } else if let Some(section) = studio_section {
            self.studio_rows(&mut rows, section)
        } else if screenshot {
            self.screenshot_rows(&mut rows)
        } else if join {
            self.join_rows(&mut rows)
        } else if vote {
            self.vote_rows(&mut rows)
        } else if controls {
            self.controls_rows(&mut rows)
        } else if downloads {
            self.downloads_rows(&mut rows)
        } else {
            match tab {
                SETUP_TAB_GAME => self.game_rows(&mut rows, section),
                SETUP_TAB_MOVEMENT => self.movement_rows(&mut rows),
                SETUP_TAB_CAMERA => self.camera_rows(&mut rows),
                SETUP_TAB_NETWORK => self.network_rows(&mut rows),
                SETUP_TAB_AUDIO => self.audio_rows(&mut rows, section),
                SETUP_TAB_STREAMER => self.streamer_rows(&mut rows),
                SETUP_TAB_INTERFACE => self.interface_rows(&mut rows, section),
                SETUP_TAB_MOD => self.mod_rows(&mut rows),
                SETUP_TAB_VIDEO => self.video_rows(&mut rows),
                SETUP_TAB_EXTENSIONS => self.extensions_rows(&mut rows),
                SETUP_TAB_PK3 => self.packages_rows(&mut rows),
                _ => (String::new(), String::new()),
            }
        };
        if studio && studio_section.is_none() && query.is_empty() {
            rows.filter_studio_video(self.video_section);
        }
        if let Some(editing) = &ui.text {
            if let Some(i) = rows.ids.iter().position(|id| *id == editing.id) {
                let password = rows.texts.get(i).cloned().flatten().is_some_and(|t| t.password);
                let mut view = if editing.focused { editing.edit.view(&editing.text) }
                    else { FieldView { text: editing.text.clone(), ..Default::default() } };
                if password {
                    let caret = view.caret.map(|c| editing.text[..c.min(editing.text.len())].chars().count());
                    view.text = "*".repeat(editing.text.chars().count());
                    view.caret = caret;
                }
                match &mut rows.items[i].kind {
                    ItemKind::Row { control: Control::Text { field, .. }, .. } | ItemKind::TextArea { field, .. } => {
                        *field = view;
                    }
                    _ => {}
                }
            }
        }
        if video && !self.video_apply_busy() {
            let pending = self.pending_video_changes();
            if !pending.is_empty() {
                for ((item, key), cvar) in rows.items.iter_mut().zip(&rows.pending_keys).zip(&rows.cvars) {
                    item.values.pending = pending.iter().any(|change| {
                        key.is_some_and(|key| change.key == key)
                            || (!cvar.is_empty() && self.latched_console_cvars.contains_key(&cvar.to_ascii_lowercase()))
                            || (!cvar.is_empty() && change.key.strip_prefix("cvar:")
                                .is_some_and(|name| name.eq_ignore_ascii_case(cvar)))
                    });
                }
            }
        }
        if let (Some((i, value)), Some(drag)) = (ui.staged, ui.drag) {
            if i == drag {
                if let (Some(Item { kind: ItemKind::Row { control: Control::Slider { fraction, text, .. }, .. }, values, .. }),
                    Some(Some(range))) = (rows.items.get_mut(i), rows.ranges.get(i).copied())
                {
                    *fraction = range.fraction(value);
                    let decimals = step_decimals(range.step);
                    *text = format!("{value:.decimals$}");
                    values.current = text.clone();
                }
            }
        }
        let selected = ui.selected.as_ref().and_then(|selected| rows.slider_at(selected));
        if let (Some(value), Some(i)) = (ui.wheel.and_then(|wheel| wheel.staged), selected) {
            if let (Some(Item { kind: ItemKind::Row { control: Control::Slider { fraction, text, .. }, .. }, values, .. }),
                Some(Some(range))) = (rows.items.get_mut(i), rows.ranges.get_mut(i))
            {
                range.current = value;
                *fraction = range.fraction(value);
                let decimals = step_decimals(range.step);
                *text = format!("{value:.decimals$}");
                values.current = text.clone();
            }
        }
        let picker = ui.picker.filter(|pick| ui.open == Some(pick.item));
        if let Some(pick) = picker {
            if let Some(Item { kind: ItemKind::Row { control: Control::Color { rgb, hsv, .. }, .. }, values, .. }) =
                rows.items.get_mut(pick.item)
            {
                if pick.staged {
                    *rgb = color_picker::hsv_to_rgb(pick.hsv);
                    values.current = color_picker::hex(*rgb);
                    *hsv = pick.hsv;
                } else {
                    *hsv = color_picker::hsv_for(*rgb, Some(pick.hsv));
                }
            }
        }
        let (preset_bar, dialog) = if video && !studio && query.is_empty() && studio_section.is_none() {
            self.video_preset_bar(&mut rows)
        } else {
            (None, None)
        };
        let count = rows.items.len();
        let flash = ui.flash.as_ref()
            .and_then(|flash| Some((flash.row(&rows.items)?, flash.at.elapsed().as_secs_f32())));
        let hidden = ui.flash.as_ref().and_then(|flash| flash.hidden).filter(|hidden| !rows.items.iter()
            .any(|item| matches!(&item.kind, ItemKind::Row { label, .. } if label == hidden)));
        if let Some(hidden) = hidden {
            // The first sentence is the highlighted row's subtitle.
            let why = format!("\"{hidden}\" is hidden by the current settings. ");
            match flash {
                Some((i, _)) => rows.items[i].help
                    .insert_str(0, &format!("{why}This is the closest setting shown on this page. ")),
                None => summary.insert_str(0, &why),
            }
        }
        let studio_rail = if studio { studio::STUDIO_RAIL.len() } else { 0 };
        let mut rail: Vec<String> = Vec::new();
        let mut rail_heads = Vec::new();
        if studio {
            rail.extend(studio::STUDIO_RAIL.iter().map(|(_, label)| (*label).to_owned()));
            rail_heads.push((0, "Studio profile".to_owned()));
        }
        if video {
            rail.extend(video::rail(studio).map(|(_, label)| label.to_owned()));
            rail_heads.extend(video::rail_heads(studio).into_iter().map(|(at, caption)| (at + studio_rail, caption)));
        } else if controls {
            rail = self.controls_rail();
        } else {
            rail.extend(sections.iter().map(|(_, label)| (*label).to_owned()));
        }
        let view = SettingsView {
            tabs: if studio {
                vec!["STUDIO GRAPHICS".to_owned()]
            } else if screenshot {
                vec!["SCREENSHOT".to_owned()]
            } else if vote {
                vec!["VOTE".to_owned()]
            } else if controls {
                vec!["CONTROLS".to_owned()]
            } else if downloads {
                vec!["DOWNLOADS".to_owned()]
            } else if join {
                Vec::new()
            } else {
                self.setup_tab_labels()
            },
            tab: if studio || single { 0 } else { tab },
            rail,
            rail_heads,
            rail_selected: if !query.is_empty() {
                None
            } else if controls {
                Some(self.controls_section_index())
            } else if let Some(section) = studio_section {
                studio::STUDIO_RAIL.iter().position(|(entry, _)| *entry == section)
            } else if video {
                video::rail(studio).position(|(entry, _)| entry == self.video_section).map(|k| k + studio_rail)
            } else {
                section.and_then(|s| sections.iter().position(|(entry, _)| *entry == s))
            },
            title,
            summary,
            items: std::mem::take(&mut rows.items),
            join,
            search: searchable.then(|| {
                if ui.focus { ui.edit.view(&ui.search) }
                else { FieldView { text: ui.search.clone(), ..Default::default() } }
            }),
            scroll: ui.scroll,
            pointer: ui.pointer,
            hover: ui.hover,
            focus: ui.drag.or(ui.open).or(ui.detail).filter(|&i| i < count),
            open: ui.open,
            drag: ui.drag,
            selected,
            number_edit: ui.number.as_ref().map(|n| (n.item, n.edit.view(&n.text))),
            picking: picker.and_then(|pick| pick.part),
            flash,
            reveal: ui.reveal,
            top,
            bottom,
            header_sign: (self.front_end && !studio).then(|| if controls { "Controls" } else { "Settings" }.to_owned()),
            footer: (!self.front_end || studio).then(|| if join || vote || controls || downloads { self.join_footer() }
                else { self.settings_footer() }),
            preset_bar,
            dialog,
            pending_note: if video { "Takes effect after the pending renderer update." }
                else { "Staged: takes effect when you press Apply." }.to_owned(),
            packages: (tab == SETUP_TAB_PK3 && query.is_empty()).then(|| self.packages_view()),
            downloads: downloads.then(|| self.downloads_view()),
        };
        Some((view, rows))
    }

    fn settings_footer(&self) -> FooterView {
        let busy = self.video_apply_busy();
        let restart = self.video_restart_required() && !busy;
        let changes = if restart { self.pending_video_changes() } else { Vec::new() };
        let action = self.video_update_action_label();
        let hint = if busy {
            "Updating renderer or awaiting display confirmation..."
        } else if restart {
            "Some settings need a renderer update. They remain pending until you use the footer."
        } else if self.water_surface_status == crate::runtime::WaterSurfaceStatus::Preparing {
            "Building this map's water surfaces. Stock water shows until they are ready."
        } else if self.water_surface_status == crate::runtime::WaterSurfaceStatus::Compiling {
            "Compiling water shaders. Stock water shows until they are ready."
        } else {
            "Settings apply immediately.  ESC closes Setup."
        };
        FooterView {
            hint: hint.to_owned(),
            warn: restart,
            apply: restart.then(|| (
                format!("{} ({})", action.to_uppercase(), changes.len()),
                changes.iter().map(|change| format!("{} - {}", change.label, change.detail)).collect(),
            )),
        }
    }

    fn join_footer(&self) -> FooterView {
        let hint = if self.console_status.is_empty() { "ESC returns to the game." } else { self.console_status.as_str() };
        FooterView { hint: hint.to_owned(), warn: false, apply: None }
    }

    // ------------------------------------------------- unapplied changes --

    fn settings_search_rows(&self, rows: &mut Rows, query: &str) -> (String, String) {
        let hits = self.settings_search_hits(query);
        if hits.is_empty() {
            rows.note("No matching settings. Try a shorter name or a cvar.", Tone::Dim);
        }
        for (index, hit) in hits.iter().take(MAX_RESULTS).enumerate() {
            rows.push(
                ItemKind::Result { label: hit.label.to_owned(), path: hit.path.clone(), preview: hit.preview.clone() },
                Id::SearchResult(index),
                hit.hint,
                hit.alias,
            );
        }
        if hits.len() > MAX_RESULTS {
            rows.note(&format!("Showing the first {MAX_RESULTS} matches. Type more to narrow the search."), Tone::Faint);
        }
        ("Search".to_owned(), format!("{} matching settings across Setup.", hits.len()))
    }

    // ------------------------------------------------------------- tick --

    /// Per frame while a menu is up: enter/leave, the hover fade and the
    /// search-jump highlight. Republishes only when something changed.
    pub(in crate::app) fn tick_settings_page(&mut self) {
        let visible = self.native_settings_visible();
        let now = Instant::now();
        if self.settings_page.wheel.is_some_and(|wheel| !visible || now.duration_since(wheel.at) >= WHEEL_REST) {
            self.settings_commit_wheel();
        }
        if !visible {
            let ui = &mut self.settings_page;
            if ui.active {
                ui.active = false;
                ui.label_click = None;
                ui.open = None;
                ui.picker = None;
                ui.number = None;
                ui.drag = None;
                ui.selected = None;
                ui.scroll_drag = None;
                ui.focus = false;
                ui.hover = None;
                ui.text = None;
                ui.search.clear();
            }
            return;
        }
        let studio = self.studio_graphics_native();
        let screenshot = !studio && self.native_screenshot_visible();
        let join = !studio && !screenshot && self.native_join_visible();
        let vote = !studio && self.native_vote_visible();
        let controls = !studio && self.native_controls_visible();
        let downloads = !studio && self.native_downloads_visible();
        if !studio && self.setup_selected == SETUP_TAB_VIDEO && self.video_section == VideoSection::Sun {
            self.detect_missing_map_sun();
        }
        if screenshot || join || vote || controls || downloads {
            self.settings_page.focus = false;
            self.settings_page.search.clear();
        }
        if studio {
            self.tick_video_page();
        } else if screenshot {
            if self.tick_screenshot_page() {
                self.publish_ui();
            }
        } else if join {
            if self.tick_join_page() {
                self.publish_ui();
            }
        } else if vote {
            if self.tick_vote_page() {
                self.publish_ui();
            }
        } else if downloads {
            if self.tick_downloads_page() {
                self.publish_ui();
            }
        } else if !controls {
            if self.setup_selected == SETUP_TAB_MOD && self.ui_mod().is_none() {
                self.setup_selected = SETUP_TAB_VIDEO;
                return;
            }
            if self.setup_selected == SETUP_TAB_INTERFACE {
                self.settings_page.translation_key_saved = self.chat_translation_has_key();
            }
            if self.setup_selected == SETUP_TAB_VIDEO {
                self.tick_video_page();
            }
            if self.setup_selected == SETUP_TAB_EXTENSIONS {
                self.tick_extensions_page();
            }
            if self.setup_selected == SETUP_TAB_PK3 && self.pk3_manager_inventory() {
                self.publish_ui();
            }
        }
        let tab = if studio {
            usize::MAX
        } else if screenshot {
            usize::MAX - 1
        } else if join {
            usize::MAX - 2
        } else if vote {
            usize::MAX - 3
        } else if downloads {
            usize::MAX - 4
        } else if controls {
            // Each rail entry is its own page (scroll and detail reset).
            usize::MAX - 8 - self.controls_section_index()
        } else {
            self.setup_selected
        };
        let key = (tab, selected_setup_section(&self.egui_ctx, self.setup_selected),
            (studio || self.setup_selected == SETUP_TAB_VIDEO).then_some(self.video_section),
            self.settings_page.studio.filter(|_| studio),
            !self.settings_page.search.trim().is_empty());
        let ui = &mut self.settings_page;
        let mut publish = false;
        if !ui.active {
            // Studio graphics opens on its profile.
            if studio {
                ui.studio = Some(studio::StudioSection::Profile);
            }
            ui.active = true;
            ui.reveal = 1.0;
            ui.inside = true;
            ui.left_at = None;
            ui.last_tick = Some(now);
            #[cfg(windows)]
            {
                ui.link = Some(game::LinkState::read());
            }
            publish = true;
        }
        if ui.page_key != Some(key) {
            ui.page_key = Some(key);
            ui.label_click = None;
            ui.detail = None;
            ui.text = None;
            ui.scroll = 0.0;
            ui.open = None;
            ui.picker = None;
            ui.number = None;
            ui.drag = None;
            ui.selected = None;
            ui.scroll_drag = None;
            // Leaving the page ends its search highlight.
            if ui.flash.as_ref().is_some_and(|flash| !flash.scroll) {
                ui.flash = None;
            }
            publish = true;
        }
        if self.settings_page.flash.as_ref().is_some_and(|flash| flash.scroll) {
            let target = self.settings_layout()
                .and_then(|(view, _, l)| view.flash.map(|(i, _)| (i, page::scroll_to(&l, &view, i))));
            let ui = &mut self.settings_page;
            if let Some((i, scroll)) = target {
                ui.scroll = scroll;
                ui.detail = Some(i);
                ui.hover = None;
            }
            if let Some(flash) = ui.flash.as_mut() {
                flash.scroll = false;
            }
            publish = true;
        }
        let ui = &mut self.settings_page;
        let dt = ui.last_tick.map_or(0.0, |at| now.duration_since(at).as_secs_f32()).min(0.1);
        ui.last_tick = Some(now);
        let hold = ui.inside || ui.drag.is_some() || ui.scroll_drag.is_some() || ui.open.is_some() || ui.focus || ui.number.is_some()
            || ui.flash.is_some() || ui.left_at.is_some_and(|at| now.duration_since(at) < LEAVE_GRACE);
        let before = ui.reveal;
        ui.reveal = if join {
            1.0
        } else if hold {
            (ui.reveal + dt / FADE_IN_SECS).min(1.0)
        } else {
            (ui.reveal - dt / FADE_OUT_SECS).max(0.0)
        };
        publish |= (ui.reveal - before).abs() > 1e-4;
        if let Some(age) = ui.flash.as_ref().map(|flash| now.duration_since(flash.at).as_secs_f32()) {
            if age >= page::FLASH_SECS {
                ui.flash = None;
                publish = true;
            } else {
                publish |= page::flash_moving(age);
            }
        }
        if publish {
            self.publish_ui();
        }
    }

    // ------------------------------------------------------------ input --

    /// Native winit input for the page. Pointer motion is shared with egui
    /// (header and footer chrome are still egui), everything else the page
    /// uses is consumed.
    pub(in crate::app) fn native_settings_event(&mut self, event: &WindowEvent) -> bool {
        if self.settings_update.is_some() && matches!(event,
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }) {
            return true;
        }
        let controls = self.native_controls_visible();
        if (self.overlay != OverlayMode::Video && !self.studio_graphics_native() && !self.native_screenshot_visible()
            && !self.native_join_visible() && !self.native_vote_visible() && !self.native_downloads_visible() && !controls)
            || !self.native_settings_visible()
        {
            return false;
        }
        // While a binding is being captured, keys, buttons and the wheel go
        // to the raw capture handler (`bind_control_key`), not the page.
        if controls && self.controls_waiting_for_key && matches!(event,
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. })
        {
            return false;
        }
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let p = [position.x as f32, position.y as f32];
                self.settings_page.pointer = p;
                if let Some((target, drag)) = self.settings_page.scroll_drag {
                    self.cursor_position = (position.x, position.y);
                    self.settings_scroll_to(target, drag, p[1]);
                    return true;
                }
                if let Some(i) = self.settings_page.drag {
                    self.settings_drag_to(i);
                }
                if self.settings_page.picker.is_some_and(|pick| pick.part.is_some()) {
                    self.settings_picker_drag();
                }
                self.settings_refresh_hover();
                false
            }
            WindowEvent::Focused(false) | WindowEvent::Resized(_) => {
                self.settings_page.scroll_drag = None;
                self.settings_page.label_click = None;
                false
            }
            WindowEvent::CursorLeft { .. } => {
                let ui = &mut self.settings_page;
                if ui.inside {
                    ui.left_at = Some(Instant::now());
                }
                ui.inside = false;
                ui.hover = None;
                ui.label_click = None;
                self.publish_ui();
                false
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.settings_click()
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Middle, .. } => {
                self.settings_middle_click()
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                if self.settings_page.scroll_drag.take().is_some() {
                    return true;
                }
                if let Some(pick) = self.settings_page.picker.filter(|pick| pick.part.is_some()) {
                    self.settings_page.picker = Some(PickerState { part: None, staged: false, ..pick });
                    if pick.staged && self.settings_page.open == Some(pick.item) {
                        if let Some((_, rows)) = self.settings_model() {
                            self.settings_apply_row(&rows, pick.item, Value::Color(color_picker::hsv_to_rgb(pick.hsv)));
                        }
                    }
                    self.settings_refresh_hover();
                    self.publish_ui();
                    return true;
                }
                if let Some(i) = self.settings_page.drag.take() {
                    if let Some((staged, value)) = self.settings_page.staged.take() {
                        if staged == i {
                            if let Some((_, rows)) = self.settings_model() {
                                self.settings_apply_row(&rows, i, Value::Number(value));
                            }
                        }
                    }
                    self.settings_sync_relight_defer();
                    self.settings_refresh_hover();
                    self.publish_ui();
                    return true;
                }
                false
            }
            WindowEvent::MouseWheel { delta, .. } => self.settings_wheel(delta),
            WindowEvent::KeyboardInput { event: key, .. } => self.settings_key(key),
            _ => false,
        }
    }

    fn settings_layout(&self) -> Option<(SettingsView, Rows, page::Layout)> {
        let (view, rows) = self.settings_model()?;
        let (w, h) = self.settings_window_size()?;
        let layout = page::layout(&view, w, h);
        Some((view, rows, layout))
    }

    fn settings_refresh_hover(&mut self) {
        let Some((view, _, l)) = self.settings_layout() else { return };
        let p = self.settings_page.pointer;
        let hover = page::hit(&l, &view, p);
        // Only the 3D world fades the page: the menu bar above it and the
        // footer strip below it are menu too.
        let inside = page::inside(&l, p) || p[1] < view.top || p[1] >= view.bottom
            || self.settings_page.exit_open;
        let ui = &mut self.settings_page;
        let mut changed = hover != ui.hover;
        ui.hover = hover;
        if let Some(item) = hover.and_then(Hit::item).filter(|_| !view.join) {
            changed |= ui.detail != Some(item);
            ui.detail = Some(item);
        }
        if inside != ui.inside {
            if !inside {
                ui.left_at = Some(Instant::now());
            }
            ui.inside = inside;
            changed = true;
        }
        if changed {
            self.publish_ui();
        }
    }

    fn settings_click(&mut self) -> bool {
        self.settings_commit_wheel();
        let previous_label = self.settings_page.label_click.take();
        let Some((view, rows, l)) = self.settings_layout() else { return false };
        let hit = page::hit(&l, &view, self.settings_page.pointer);
        let reset_label = if let Some(Hit::Label(i)) = hit {
            let id = rows.ids[i];
            let now = Instant::now();
            let double_click = previous_label.is_some_and(|(last, last_id, at)|
                last == i && last_id == id && now.duration_since(at) <= LABEL_DOUBLE_CLICK);
            if !double_click {
                self.settings_page.label_click = Some((i, id, now));
            }
            double_click
        } else {
            false
        };
        // A click anywhere on a slider's row selects it for the wheel.
        self.settings_page.selected = hit.and_then(Hit::item)
            .filter(|&i| rows.ranges.get(i).is_some_and(Option::is_some))
            .map(|i| (rows.ids[i], rows.cvars[i].clone()));
        self.settings_page.wheel_rest = 0.0;
        // Clicking anywhere but the value box being typed into applies it.
        if self.settings_page.number.as_ref().is_some_and(|n| hit != Some(Hit::Value(n.item))) {
            self.settings_commit_number(&rows);
        }
        let open_before = self.settings_page.open.take();
        if !matches!(hit, Some(Hit::Search | Hit::SearchClear)) {
            self.settings_page.focus = false;
        }
        // Clicking off a focused text field: apply it or keep its buffer.
        let clicked_text = match hit {
            Some(Hit::Text(i)) | Some(Hit::Button(i, 0)) => rows.ids.get(i).copied(),
            Some(Hit::Packages(PackagesHit::Filter | PackagesHit::FilterClear)) => {
                Some(Id::Packages(packages::PackagesId::Filter))
            }
            Some(Hit::Packages(PackagesHit::EntryFilter | PackagesHit::EntryFilterClear)) => {
                Some(Id::Packages(packages::PackagesId::EntriesFilter))
            }
            Some(Hit::Downloads(DownloadsHit::Search | DownloadsHit::SearchClear)) => {
                Some(Id::Downloads(downloads::DownloadsId::Search))
            }
            Some(Hit::Downloads(DownloadsHit::Repository)) => {
                Some(Id::Downloads(downloads::DownloadsId::Repository))
            }
            _ => None,
        };
        let blurred = self.settings_page.text.as_ref()
            .filter(|e| e.focused && Some(e.id) != clicked_text)
            .map(|e| e.commit_on_blur);
        match blurred {
            Some(true) => self.settings_commit_text(),
            Some(false) => {
                if let Some(editing) = self.settings_page.text.as_mut() {
                    editing.focused = false;
                }
            }
            None => {}
        }
        if matches!(hit, Some(Hit::Search | Hit::SearchClear)) {
            if let Some(editing) = self.settings_page.text.as_mut() {
                editing.focused = false;
            }
        }
        // An open list swallows the click that closes it.
        if open_before.is_some() && !matches!(hit, Some(Hit::Option(..) | Hit::Dropdown(_) | Hit::Picker(..))) {
            self.settings_page.picker = None;
            self.publish_ui();
            return true;
        }
        if open_before.is_none() && l.dialog.is_none() {
            let p = self.settings_page.pointer;
            let slop = 4.0 * l.scale;
            let grabbed = if let (Some(layout), Some(packages)) = (&l.packages, &view.packages) {
                (0..3).find_map(|k| {
                    layout.scrollbar(packages, k, l.scale)?.grab(p, slop)
                        .map(|drag| (SettingsScroll::Packages(k), drag))
                })
            } else if let (Some(layout), Some(downloads)) = (&l.downloads, &view.downloads) {
                layout.scrollbar(downloads).and_then(|bar| bar.grab(p, slop))
                    .map(|drag| (SettingsScroll::Downloads, drag))
            } else {
                page::scrollbar(&view, &l).and_then(|bar| bar.grab(p, slop))
                    .map(|drag| (SettingsScroll::Rows, drag))
            };
            if let Some((target, drag)) = grabbed {
                self.settings_page.scroll_drag = Some((target, drag));
                self.settings_scroll_to(target, drag, p[1]);
                return true;
            }
        }
        let Some(hit) = hit else { return false };
        let studio = self.studio_graphics_native();
        match hit {
            Hit::Tab(_) if studio || self.native_single_page() => {}
            Hit::Rail(index) if self.native_controls_visible() => self.select_controls_section(index),
            Hit::Tab(index) => self.settings_select_tab(index),
            Hit::Rail(index) if studio && index < studio::STUDIO_RAIL.len() => {
                self.settings_page.studio = Some(studio::STUDIO_RAIL[index].0);
                self.settings_page.search.clear();
            }
            Hit::Rail(index) if studio || self.setup_selected == SETUP_TAB_VIDEO => {
                let index = if studio { index - studio::STUDIO_RAIL.len() } else { index };
                if let Some((section, _)) = video::rail(studio).nth(index) {
                    self.video_section = section;
                    self.settings_page.studio = None;
                    self.settings_page.search.clear();
                    self.egui_repaint_requested = true;
                }
            }
            Hit::Rail(index) => {
                if let Some(&(section, _)) = setup_sections(self.setup_selected).get(index) {
                    select_setup_section(&self.egui_ctx, section);
                    self.settings_page.search.clear();
                    self.egui_repaint_requested = true;
                }
            }
            Hit::Search => {
                let ui = &mut self.settings_page;
                if !ui.focus {
                    ui.focus = true;
                    ui.edit = FieldEdit::at_end(&ui.search);
                }
            }
            Hit::SearchClear => {
                let ui = &mut self.settings_page;
                ui.search.clear();
                ui.focus = true;
                ui.edit = FieldEdit::default();
            }
            Hit::Switch(i) => {
                if let Some(ItemKind::Row { control: Control::Switch(on), .. }) = view.items.get(i).map(|it| &it.kind) {
                    self.settings_apply_row(&rows, i, Value::Bool(!on));
                }
            }
            Hit::Lock(i) => {
                if let Some(ItemKind::Row { control: Control::Slider { lock: Some(locked), .. }
                    | Control::Color { lock: Some(locked), .. }, .. }) = view.items.get(i).map(|it| &it.kind)
                {
                    self.settings_apply_lock(&rows, i, !locked);
                }
            }
            Hit::Option(i, k) if is_color(&view, i) => {
                // A preset: apply it and keep the picker open on it.
                if let Some(ItemKind::Row { control: Control::Color { presets, .. }, .. }) = view.items.get(i).map(|it| &it.kind) {
                    if let Some(&rgb) = presets.get(k) {
                        self.settings_apply_row(&rows, i, Value::Color(rgb));
                    }
                }
                self.settings_page.open = Some(i);
                self.settings_page.picker = None;
            }
            Hit::Segment(i, k) | Hit::Option(i, k) => self.settings_apply_row(&rows, i, Value::Index(k)),
            Hit::Dropdown(i) => {
                self.settings_page.picker = None;
                if open_before != Some(i) {
                    self.settings_page.open = Some(i);
                }
            }
            Hit::Value(i) => {
                if self.settings_page.number.as_ref().is_none_or(|n| n.item != i) {
                    if let Some(Some(range)) = rows.ranges.get(i).copied() {
                        let decimals = step_decimals(range.step);
                        let text = format!("{:.decimals$}", range.current);
                        let edit = FieldEdit { caret: text.len(), all_selected: true };
                        self.settings_page.number = Some(NumberEditing { item: i, text, edit });
                    }
                }
            }
            Hit::Picker(i, part) => {
                self.settings_page.open = Some(i);
                let hsv = match view.items.get(i).map(|it| &it.kind) {
                    Some(ItemKind::Row { control: Control::Color { hsv, .. }, .. }) => *hsv,
                    _ => [0.0; 3],
                };
                self.settings_page.picker = Some(PickerState { item: i, hsv, part: Some(part), staged: false });
                self.settings_picker_drag();
            }
            Hit::Slider(i) => {
                self.settings_page.drag = Some(i);
                self.settings_sync_relight_defer();
                self.settings_drag_to(i);
            }
            Hit::Button(i, k) => {
                let text_row = matches!(view.items.get(i).map(|it| &it.kind),
                    Some(ItemKind::Row { control: Control::Text { .. }, .. }));
                if text_row {
                    self.settings_start_text(&rows, i, false);
                    self.settings_commit_text();
                } else if let Some(&id) = rows.buttons.get(i).and_then(|ids| ids.get(k)) {
                    self.settings_apply(id, Value::Press);
                }
            }
            Hit::Text(i) => self.settings_start_text(&rows, i, true),
            Hit::Packages(hit) => self.packages_hit(hit),
            Hit::Downloads(hit) => self.downloads_hit(hit),
            Hit::Result(i) => self.settings_apply(rows.ids[i], Value::Press),
            Hit::Label(i) if reset_label => self.settings_reset_row(&rows, i),
            Hit::Reset => {
                if let Some(i) = view.focus {
                    self.settings_reset_row(&rows, i);
                }
            }
            Hit::Preset(k) => self.video_select_preset(k),
            Hit::Dialog(_) => {},
            Hit::Apply => {
                self.egui_apply_video_requested = true;
                self.egui_repaint_requested = true;
            }
            Hit::Discard => self.discard_video_changes(),
            Hit::Label(_) | Hit::Row(_) | Hit::Card => {}
        }
        self.settings_refresh_hover();
        self.publish_ui();
        true
    }

    fn settings_middle_click(&mut self) -> bool {
        self.settings_commit_wheel();
        self.settings_page.label_click = None;
        let Some((view, rows, l)) = self.settings_layout() else { return false };
        let Some(hit) = page::hit(&l, &view, self.settings_page.pointer) else { return false };
        let Some(i) = hit.item() else { return false };
        if matches!(hit, Hit::Option(..) | Hit::Picker(..)) || !view.items[i].values.resettable {
            return false;
        }
        self.settings_reset_row(&rows, i);
        self.settings_refresh_hover();
        self.publish_ui();
        true
    }

    fn settings_reset_row(&mut self, rows: &Rows, i: usize) {
        let id = rows.ids[i];
        let ui = &mut self.settings_page;
        if ui.number.as_ref().is_some_and(|edit| edit.item == i) {
            ui.number = None;
        }
        if rows.texts[i].is_some() && ui.text.as_ref().is_some_and(|edit| edit.id == id) {
            ui.text = None;
        }
        if ui.open == Some(i) {
            ui.open = None;
            ui.picker = None;
        }
        if ui.drag == Some(i) {
            ui.drag = None;
            ui.staged = None;
            self.settings_sync_relight_defer();
        }
        if let Some(reset) = rows.resets[i] {
            self.settings_apply(reset, Value::Press);
        } else if rows.locks[i].is_some() {
            self.settings_apply_lock(rows, i, true);
        } else if let Some(default) = rows.defaults[i] {
            self.settings_apply_row(rows, i, default);
        } else if let Some(default) = rows.texts[i].as_ref().and_then(|text| text.default) {
            self.settings_apply_text(id, default.to_owned());
        }
    }

    fn settings_drag_to(&mut self, i: usize) {
        let Some((_, rows, l)) = self.settings_layout() else { return };
        let (Some(fraction), Some(Some(range))) =
            (page::slider_fraction(&l, i, self.settings_page.pointer[0]), rows.ranges.get(i).copied())
        else {
            return;
        };
        let value = range.value_at(fraction);
        if rows.deferred.get(i).copied().unwrap_or(false) {
            self.settings_page.staged = Some((i, value));
            self.publish_ui();
            return;
        }
        // A console/config value may be finer than the UI step. Still let the
        // logarithmic slider explicitly reach its exact endpoints.
        let unchanged = if (range.logarithmic && (value == range.min || value == range.max))
            || range.pivot == Some(value) {
            value == range.current
        } else {
            (value - range.current).abs() < (range.step * 0.5).max(1e-5)
        };
        if unchanged {
            return;
        }
        self.settings_apply_row(&rows, i, Value::Number(value));
        // Opening a padlock can add or drop rows above the held slider.
        if rows.locked(i) {
            let held = (rows.ids[i], rows.cvars[i].clone());
            if let Some(at) = self.settings_model().and_then(|(_, rows)| rows.slider_at(&held)) {
                self.settings_page.drag = Some(at);
            }
        }
        self.publish_ui();
    }

    /// Apply the typed slider value (clamped to the slider's range) and end
    /// typing; text that is not a number is dropped.
    fn settings_commit_number(&mut self, rows: &Rows) {
        let Some(number) = self.settings_page.number.take() else { return };
        let (Some(value), Some(Some(range))) =
            (crate::ui::kit::parse_number(&number.text), rows.ranges.get(number.item).copied())
        else {
            return;
        };
        // Leaving a locked slider's box as it opened must not unlock it.
        let decimals = step_decimals(range.step);
        if rows.locked(number.item) && number.text == format!("{:.decimals$}", range.current) {
            return;
        }
        let value = value.clamp(range.min.min(range.max), range.max.max(range.min));
        if value != range.current {
            self.settings_apply_row(rows, number.item, Value::Number(value));
        }
        self.publish_ui();
    }

    /// Drag the open picker's held part to the pointer.
    fn settings_picker_drag(&mut self) {
        let Some(mut pick) = self.settings_page.picker else { return };
        let Some(part) = pick.part else { return };
        if self.settings_page.open != Some(pick.item) {
            self.settings_page.picker = None;
            return;
        }
        let Some((view, rows, l)) = self.settings_layout() else { return };
        let (Some(pl), Some(ItemKind::Row { control: Control::Color { hsv, .. }, .. })) =
            (page::picker_layout(&l, &view, pick.item), view.items.get(pick.item).map(|it| &it.kind))
        else {
            return;
        };
        let next = color_picker::drag(&pl, part, self.settings_page.pointer, *hsv);
        if next == *hsv && pick.hsv == next {
            return;
        }
        let deferred = rows.deferred.get(pick.item).copied().unwrap_or(false);
        pick.hsv = next;
        pick.staged = deferred;
        self.settings_page.picker = Some(pick);
        if !deferred {
            self.settings_apply_row(&rows, pick.item, Value::Color(color_picker::hsv_to_rgb(next)));
        }
        self.publish_ui();
    }

    fn settings_scroll_to(&mut self, target: SettingsScroll, drag: ScrollDrag, y: f32) {
        match target {
            SettingsScroll::Rows => self.settings_page.scroll = drag.offset(y),
            SettingsScroll::Packages(k) => self.settings_page.pk3_first[k] = drag.first(y),
            SettingsScroll::Downloads => self.downloads_page.first_row = drag.first(y),
        }
        self.settings_refresh_hover();
        self.publish_ui();
    }

    fn settings_wheel_slider(&mut self, rows: &Rows, i: usize, notches: f32) {
        let ui = &mut self.settings_page;
        ui.wheel_rest += notches;
        let whole = ui.wheel_rest.trunc();
        ui.wheel_rest -= whole;
        let Some(range) = rows.ranges.get(i).copied().flatten().filter(|_| whole != 0.0) else { return };
        ui.number = None;
        let value = range.wheel(whole);
        let deferred = rows.deferred.get(i).copied().unwrap_or(false);
        ui.wheel = Some(WheelEdit { staged: deferred.then_some(value), at: Instant::now() });
        self.settings_sync_relight_defer();
        if !deferred && value != range.current {
            self.settings_apply_row(rows, i, Value::Number(value));
        }
        self.publish_ui();
    }

    /// The wheel came to rest: apply a deferred slider and let bakes run.
    fn settings_commit_wheel(&mut self) {
        let Some(wheel) = self.settings_page.wheel.take() else { return };
        if let (Some(value), Some(selected)) = (wheel.staged, self.settings_page.selected.clone()) {
            if let Some((_, rows)) = self.settings_model() {
                if let Some(i) = rows.slider_at(&selected) {
                    self.settings_apply_row(&rows, i, Value::Number(value));
                }
            }
        }
        self.settings_sync_relight_defer();
        self.publish_ui();
    }

    fn settings_wheel(&mut self, delta: &MouseScrollDelta) -> bool {
        self.settings_page.label_click = None;
        let Some((view, rows, l)) = self.settings_layout() else { return false };
        let p = self.settings_page.pointer;
        if self.settings_page.open.is_some() {
            return true;
        }
        if !page::inside(&l, p) {
            return false;
        }
        if let (Some(pl), Some(Hit::Packages(PackagesHit::List(k) | PackagesHit::Row(k, _) | PackagesHit::Move(k, _)))) =
            (&l.packages, page::hit(&l, &view, p))
        {
            let notches = match delta {
                MouseScrollDelta::LineDelta(_, y) => *y,
                MouseScrollDelta::PixelDelta(d) => (d.y / 40.0) as f32,
            };
            self.packages_wheel(k, notches, pl.visible(k));
            self.settings_refresh_hover();
            return true;
        }
        if let (Some(dl), Some(Hit::Downloads(DownloadsHit::Grid | DownloadsHit::Tile(_) | DownloadsHit::Remove(_)))) =
            (&l.downloads, page::hit(&l, &view, p))
        {
            let notches = match delta {
                MouseScrollDelta::LineDelta(_, y) => *y,
                MouseScrollDelta::PixelDelta(d) => (d.y / 40.0) as f32,
            };
            self.downloads_wheel(notches, dl.visible_rows());
            self.settings_refresh_hover();
            return true;
        }
        let notches = match delta {
            MouseScrollDelta::LineDelta(_, y) => *y,
            MouseScrollDelta::PixelDelta(d) => (d.y / 60.0) as f32,
        };
        // Over the selected slider the wheel changes it; elsewhere it scrolls.
        let turned = page::hit(&l, &view, p).and_then(Hit::item).filter(|&i| view.selected == Some(i)
            && matches!(&view.items[i].kind, ItemKind::Row { control: Control::Slider { lock, .. }, enabled: true, .. }
                if *lock != Some(true)));
        if let Some(i) = turned {
            if self.settings_page.drag.is_none() {
                self.settings_wheel_slider(&rows, i, notches);
            }
            return true;
        }
        if !crate::ui::kit::contains(l.list, p) || l.max_scroll <= 0.0 {
            return true;
        }
        let ui = &mut self.settings_page;
        ui.scroll = (ui.scroll - notches * 64.0 * l.scale).clamp(0.0, l.max_scroll);
        self.settings_refresh_hover();
        self.publish_ui();
        true
    }

    fn settings_key(&mut self, key: &KeyEvent) -> bool {
        self.settings_commit_wheel();
        let searchable = !self.native_single_page();
        let PhysicalKey::Code(code) = key.physical_key else {
            return (searchable && self.settings_page.focus) || self.settings_page.number.is_some();
        };
        let control = self.modifiers.control_key();
        if self.settings_page.number.is_some() {
            if key.state != ElementState::Pressed {
                return code != KeyCode::Backquote;
            }
            match code {
                KeyCode::Backquote => return false,
                KeyCode::Escape => self.settings_page.number = None,
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Tab => {
                    if let Some((_, rows)) = self.settings_model() {
                        self.settings_commit_number(&rows);
                    }
                }
                _ => {
                    let alt = self.modifiers.alt_key();
                    if let Some(number) = self.settings_page.number.as_mut() {
                        let mut edit = number.edit;
                        if edit.key(&mut number.text, code, control) == EditResult::Ignored && !control && !alt {
                            if let Some(typed) = key.text.as_ref() {
                                edit.insert(&mut number.text, typed);
                            }
                        }
                        number.edit = edit;
                    }
                }
            }
            self.publish_ui();
            return true;
        }
        if self.settings_page.text.as_ref().is_some_and(|e| e.focused) {
            if key.state != ElementState::Pressed {
                return code != KeyCode::Backquote;
            }
            let multiline = self.settings_page.text.as_ref().is_some_and(|e| e.multiline);
            match code {
                KeyCode::Backquote => return false,
                KeyCode::Escape => self.settings_page.text = None,
                KeyCode::Enter | KeyCode::NumpadEnter if !multiline => self.settings_commit_text(),
                KeyCode::Tab => {}
                _ => {
                    let alt = self.modifiers.alt_key();
                    let mut live = None;
                    if let Some(editing) = self.settings_page.text.as_mut() {
                        let mut edit = editing.edit;
                        let mut result = if multiline && matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) {
                            edit.insert_raw(&mut editing.text, "\n");
                            EditResult::Changed
                        } else if multiline && code == KeyCode::KeyV && control {
                            if let Ok(value) = crate::clipboard::get_text() {
                                edit.insert_raw(&mut editing.text, &value.replace("\r\n", "\n"));
                            }
                            EditResult::Changed
                        } else {
                            edit.key(&mut editing.text, code, control)
                        };
                        if result == EditResult::Ignored && !control && !alt {
                            if let Some(typed) = key.text.as_ref() {
                                edit.insert(&mut editing.text, typed);
                                result = EditResult::Changed;
                            }
                        }
                        editing.edit = edit;
                        if result == EditResult::Changed && editing.live {
                            live = Some((editing.id, editing.text.clone()));
                        }
                    }
                    if let Some((id, text)) = live {
                        self.settings_apply_text(id, text);
                    }
                }
            }
            self.publish_ui();
            return true;
        }
        if searchable && self.settings_page.focus {
            if key.state != ElementState::Pressed {
                return code != KeyCode::Backquote;
            }
            match code {
                // The console key stays global, as on every other page.
                KeyCode::Backquote => return false,
                KeyCode::Escape => {
                    let ui = &mut self.settings_page;
                    if ui.search.is_empty() {
                        ui.focus = false;
                    } else {
                        ui.search.clear();
                        ui.edit = FieldEdit::default();
                    }
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    self.settings_page.focus = false;
                    // Enter opens the best match.
                    if !self.settings_page.search.trim().is_empty() {
                        self.settings_apply(Id::SearchResult(0), Value::Press);
                    }
                }
                KeyCode::Tab => {}
                _ => {
                    let alt = self.modifiers.alt_key();
                    let ui = &mut self.settings_page;
                    let mut edit = ui.edit;
                    let mut result = edit.key(&mut ui.search, code, control);
                    if result == EditResult::Ignored && !control && !alt {
                        if let Some(typed) = key.text.as_ref() {
                            edit.insert(&mut ui.search, typed);
                            result = EditResult::Changed;
                        }
                    }
                    ui.edit = edit;
                    if result == EditResult::Changed {
                        ui.scroll = 0.0;
                        ui.hover = None;
                    }
                }
            }
            self.publish_ui();
            return true;
        }
        if key.state != ElementState::Pressed {
            return false;
        }
        if searchable && code == KeyCode::KeyF && control {
            let ui = &mut self.settings_page;
            ui.focus = true;
            ui.edit = FieldEdit::at_end(&ui.search);
            ui.edit.all_selected = !ui.search.is_empty();
            self.publish_ui();
            return true;
        }
        if code == KeyCode::Escape && self.settings_page.open.take().is_some() {
            self.publish_ui();
            return true;
        }
        // Native settings own Escape before the Studio workspace sees it.
        if code == KeyCode::Escape && self.studio_graphics_native() {
            if key.state == ElementState::Pressed && !key.repeat {
                self.render_studio.graphics_settings_open = false;
                self.egui_repaint_requested = true;
                self.publish_ui();
            }
            return true;
        }
        false
    }

    // --------------------------------------------------------- menu bar --

    /// The in-game menu chrome is showing (header + page), not a dialog.
    pub(in crate::app) fn native_menu_bar_visible(&self) -> bool {
        !self.front_end
            && self.egui_menu_active()
            && matches!(self.egui_display_overlay(), OverlayMode::Game | OverlayMode::Video)
            && self.siege_dialog.is_none()
            && self.demo_missing_map_prompt.is_none()
            && self.server_password_prompt.is_none()
            && self.missing_map_prompt.is_none()
            && self.live_join_ui.is_none()
            && self.live_download.is_none()
    }

    pub(in crate::app) fn menu_bar_snapshot(&self) -> Option<MenuBarView> {
        if !self.native_menu_bar_visible() {
            return None;
        }
        let (height, _) = self.menu_chrome_insets()?;
        Some(MenuBarView {
            items: super::egui_menu::top_items().iter().map(|item| (*item).to_owned()).collect(),
            selected: self.selected_top_item(),
            hover: self.settings_page.bar_hover,
            exit_open: self.settings_page.exit_open,
            height,
        })
    }

    /// Pointer input for the menu bar. Motion is shared with egui.
    pub(in crate::app) fn native_menu_bar_event(&mut self, event: &WindowEvent) -> bool {
        if self.overlay == OverlayMode::Console {
            return false;
        }
        let Some(view) = self.menu_bar_snapshot() else {
            self.settings_page.bar_hover = None;
            self.settings_page.exit_open = false;
            return false;
        };
        let Some((w, h)) = self.settings_window_size() else { return false };
        let l = bar::layout(&view, w, h);
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let hover = bar::hit(&l, [position.x as f32, position.y as f32]);
                if hover != self.settings_page.bar_hover {
                    self.settings_page.bar_hover = hover;
                    self.publish_ui();
                }
                false
            }
            WindowEvent::CursorLeft { .. } => {
                if self.settings_page.bar_hover.take().is_some() {
                    self.publish_ui();
                }
                false
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                let p = [self.cursor_position.0 as f32, self.cursor_position.1 as f32];
                if !bar::contains(&l, p) {
                    // A click away closes the EXIT dropdown and is used up by it.
                    if std::mem::take(&mut self.settings_page.exit_open) {
                        self.settings_page.bar_hover = None;
                        self.publish_ui();
                        return true;
                    }
                    return false;
                }
                let Some(hit) = bar::hit(&l, p) else { return true };
                self.settings_page.bar_hover = None;
                let was_open = std::mem::take(&mut self.settings_page.exit_open);
                match hit {
                    bar::BarHit::Item(index) => self.select_top_menu(index),
                    bar::BarHit::Exit => self.settings_page.exit_open = !was_open,
                    bar::BarHit::ExitOption(0) => self.disconnect_to_main_menu(),
                    bar::BarHit::ExitOption(_) => self.request_quit(),
                }
                self.publish_ui();
                true
            }
            _ => false,
        }
    }

    // ---------------------------------------------------------- actions --

    /// Focus text row `i`, starting its buffer from the stored value.
    fn settings_start_text(&mut self, rows: &Rows, i: usize, focus: bool) {
        let (Some(&id), Some(Some(row))) = (rows.ids.get(i), rows.texts.get(i)) else { return };
        let ui = &mut self.settings_page;
        ui.focus = false;
        match ui.text.as_mut().filter(|e| e.id == id) {
            Some(editing) => editing.focused |= focus,
            None => {
                let text = row.value.clone();
                ui.text = Some(TextEditing {
                    id, edit: FieldEdit::at_end(&text), text, focused: focus,
                    multiline: row.multiline, commit_on_blur: row.commit_on_blur, live: false,
                });
            }
        }
    }

    /// The live buffer of text row `id`, if it is being edited.
    pub(in crate::app) fn settings_text_buffer(&self, id: Id) -> Option<&str> {
        self.settings_page.text.as_ref().filter(|e| e.id == id).map(|e| e.text.as_str())
    }

    /// Drop the edit buffer of `id` (after a page applied it itself).
    pub(in crate::app) fn settings_text_done(&mut self, id: Id) {
        if self.settings_page.text.as_ref().is_some_and(|e| e.id == id) {
            self.settings_page.text = None;
        }
    }

    /// Apply the edited text to its row and end editing.
    fn settings_commit_text(&mut self) {
        let Some(editing) = self.settings_page.text.take() else { return };
        self.settings_apply_text(editing.id, editing.text.trim().to_owned());
    }

    fn settings_apply_text(&mut self, id: Id, text: String) {
        match id {
            Id::Movement(id) => self.apply_movement_text(id, &text),
            Id::Interface(id) => self.apply_interface_text(id, text),
            Id::Video(id) => self.apply_video_text(id, &text),
            Id::Extensions(id) => self.apply_extensions_text(id, &text),
            Id::Packages(id) => self.apply_packages_text(id, &text),
            Id::Downloads(id) => self.apply_downloads_text(id, &text),
            Id::Studio(id) => self.apply_studio_text(id, &text),
            Id::Screenshot(id) => self.apply_screenshot_text(id, &text),
            Id::Join(id) => self.apply_join_text(id, &text),
            Id::Vote(id) => self.apply_vote_text(id, &text),
            Id::Controls(id) => self.apply_controls_text(id, &text),
            _ => {}
        }
    }

    fn settings_select_tab(&mut self, index: usize) {
        if self.setup_selected == index {
            return;
        }
        self.setup_selected = index;
        super::egui_menu::settings_search::clear_query(&self.egui_ctx);
        self.settings_page.search.clear();
        self.settings_page.focus = false;
        self.controls_waiting_for_key = false;
        self.egui_repaint_requested = true;
    }

    /// Apply `value` to row `i`: `Id::Cvar` rows write their own cvar. A
    /// number for a locked slider opens its padlock first.
    fn settings_apply_row(&mut self, rows: &Rows, i: usize, value: Value) {
        let Some(&id) = rows.ids.get(i) else { return };
        if matches!(value, Value::Number(_)) && rows.locked(i) {
            self.settings_apply_lock(rows, i, false);
        }
        if id != Id::Cvar {
            self.settings_apply(id, value);
            return;
        }
        let Some(cvar) = rows.cvars.get(i).filter(|cvar| !cvar.is_empty()) else { return };
        let text = match value {
            Value::Bool(on) => if on { "1" } else { "0" }.to_owned(),
            Value::Index(k) => rows.choice_values.get(i).cloned().flatten()
                .and_then(|values| values.get(k).cloned())
                .unwrap_or_else(|| k.to_string()),
            Value::Number(n) => {
                let decimals = rows.ranges.get(i).copied().flatten().map_or(2, |range| step_decimals(range.step));
                format!("{n:.decimals$}")
            }
            Value::Color([r, g, b]) => format!("{r:.3} {g:.3} {b:.3}"),
            Value::Press => return,
        };
        if let Err(error) = self.set_settings_cvar(cvar, &text) {
            self.console_status = error;
        }
    }

    /// Set row `i`'s padlock: locked (`true`) or free.
    fn settings_apply_lock(&mut self, rows: &Rows, i: usize, locked: bool) {
        let Some((id, cvar, _)) = rows.locks.get(i).and_then(Option::as_ref) else { return };
        if *id != Id::Cvar {
            self.settings_apply(*id, Value::Bool(locked));
        } else if !cvar.is_empty() {
            if let Err(error) = self.set_settings_cvar(cvar, if locked { "1" } else { "0" }) {
                self.console_status = error;
            }
        }
    }

    fn settings_apply(&mut self, id: Id, value: Value) {
        match id {
            Id::None | Id::Cvar => {}
            Id::Game(id) => self.apply_game_setting(id, value),
            Id::Movement(id) => self.apply_movement_setting(id, value),
            Id::Camera(id) => self.apply_camera_setting(id, value),
            Id::Network(id) => self.apply_network_setting(id, value),
            Id::Audio(id) => self.apply_audio_setting(id, value),
            Id::Streamer(id) => self.apply_streamer_setting(id, value),
            Id::Interface(id) => self.apply_interface_setting(id, value),
            Id::Mod(id) => self.apply_mod_setting(id, value),
            Id::Video(id) => self.apply_video_setting(id, value),
            Id::Extensions(id) => self.apply_extensions_setting(id, value),
            Id::Packages(id) => self.apply_packages_setting(id, value),
            Id::Downloads(id) => self.apply_downloads_setting(id, value),
            Id::Studio(id) => self.apply_studio_setting(id, value),
            Id::Screenshot(id) => self.apply_screenshot_setting(id, value),
            Id::Join(id) => self.apply_join_setting(id, value),
            Id::Vote(id) => self.apply_vote_setting(id, value),
            Id::Controls(id) => self.apply_controls_setting(id, value),
            Id::SearchResult(index) => {
                let query = self.settings_page.search.trim().to_owned();
                if let Some(target) = self.open_settings_search_hit(&query, index) {
                    let ui = &mut self.settings_page;
                    ui.studio = None;
                    ui.search.clear();
                    ui.focus = false;
                    ui.hover = None;
                    ui.flash = None;
                    // The page as it now stands decides which row can be shown.
                    let items = self.settings_model().map(|(view, _)| view.items).unwrap_or_default();
                    let shown = |wanted: &str| items.iter()
                        .any(|item| matches!(&item.kind, ItemKind::Row { label, .. } if label == wanted));
                    let label = std::iter::once(target.label).chain(target.nearby.iter().copied())
                        .find(|label| shown(label));
                    self.settings_page.flash = Some(SearchFlash {
                        label: label.unwrap_or(target.wanted).to_owned(),
                        cvar: if label == Some(target.label) { target.cvar } else { "" },
                        hidden: (label != Some(target.wanted)).then_some(target.wanted),
                        at: Instant::now(),
                        scroll: true,
                    });
                }
            }
        }
    }
}
