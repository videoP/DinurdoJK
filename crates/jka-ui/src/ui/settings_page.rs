//! Native Settings (Setup) page: shared geometry, WGPU vertices and the hit
//! testing that `app::settings_page` uses. No egui.
//!
//! One card on one grid. The tab strip sits on the card's top edge; inside,
//! the section rail (search, sections), the page column (neon
//! title, then each section as a lifted group of two-line rows whose
//! controls share one right-hand column) and a detail column that keeps the
//! last setting you pointed at: its help, current and default values, cvar
//! and a reset. The card hugs its content, is nearly opaque while the
//! pointer is on it, and fades to a ghost when the pointer leaves so the
//! scene behind shows the effect of a change.
//!
//! Neon lettering (title, frontend header) is drawn by the
//! main menu's HDR tube shader from `neon_labels`, after these vertices.
//!
//! Units are physical pixels; nominal sizes are points at a 1125-line
//! reference height, multiplied by `scale`.
use super::{
    flex::{self, Bounds},
    kit::{alpha, inset, mix, size, FieldView, Painter, Rgba, Tone},
    UiSnapshot, UiVertex,
};
use std::{borrow::Cow, ops::Range};

pub mod join_menu;

// ------------------------------------------------------------ view model --

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Switch(bool),
    /// Segmented choice; every option is visible.
    Segmented { options: Vec<String>, selected: usize },
    /// Field that opens a list.
    Dropdown { options: Vec<String>, selected: usize },
    /// `fraction` 0..1 along the track; `text` is the formatted value.
    /// `lock` adds a padlock at the row's right end: locked (`Some(true)`)
    /// means the value follows something else, so the track is inert.
    /// `span` is `(index, rows)` when consecutive rows share one bracketed
    /// padlock; each of them carries the same `lock`.
    /// `stop` is the track fraction of a segmented slider's detent.
    Slider { fraction: f32, text: String, lock: Option<bool>, span: Option<(u8, u8)>, stop: Option<f32> },
    /// Read-only state text.
    Status { text: String, tone: Tone },
    /// Single-line text field; `action` is an optional button beside it.
    Text { field: FieldView, hint: String, action: Option<String> },
    /// Colour field that opens the shared picker (`ui::color_picker`):
    /// display RGB 0..1, the HSV the picker shows, and preset swatches.
    /// `lock` as for `Slider`: locked, the colour follows its master and reads "Map default".
    Color { rgb: [f32; 3], hsv: [f32; 3], presets: Vec<[f32; 3]>, lock: Option<bool> },
    /// Independent on/off chips (bit flags).
    Toggles { options: Vec<String>, on: Vec<bool> },
    /// One button in the control column.
    Action { label: String, primary: bool, enabled: bool },
    /// Several buttons, right-aligned; the label column narrows to fit.
    Actions(Vec<ButtonView>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ButtonView {
    pub label: String,
    pub primary: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    Section(String),
    Row { label: String, control: Control, enabled: bool },
    Note { text: String, tone: Tone },
    Buttons(Vec<ButtonView>),
    Progress { fraction: f32, text: String },
    /// A Settings search hit.
    Result { label: String, path: String, preview: String },
    /// Crosshair tiles, one `cg_drawCrosshair` value each; drawn
    /// with the HUD's own crosshair routine on `base`.
    Crosshairs { tiles: Vec<u8>, selected: Option<usize>, base: crate::ui::CrosshairSettings, line_width: f32 },
    /// Multi-line text box, `rows` lines tall, word-wrapped.
    TextArea { field: FieldView, hint: String, rows: u8 },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemValues {
    pub current: String,
    pub default: String,
    pub modified: bool,
    pub resettable: bool,
    /// Staged until "Apply Video Settings" (distinct from `modified`).
    pub pending: bool,
    /// A hovered quality preset would change this row: the value it would
    /// become (empty when the row has no single target label).
    pub preview: Option<String>,
    /// GPU cost of the feature, where it has one worth naming.
    pub cost: Option<Cost>,
    pub reload: Reload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostLevel {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub level: CostLevel,
    /// Timed on a GPU, rather than judged from what the feature draws.
    pub measured: bool,
}

impl Cost {
    fn name(self) -> &'static str {
        match self.level {
            CostLevel::Low => "Low",
            CostLevel::Medium => "Medium",
            CostLevel::High => "High",
        }
    }
}

/// What has to be loaded again before a change of this row shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reload {
    #[default]
    None,
    /// Any change.
    Map,
    /// Only turning the feature on.
    MapToEnable,
    /// Only going to a higher step.
    MapToRaise,
    /// The renderer restarts (and loads the map again).
    Renderer,
}

impl Reload {
    fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Map => "needs map reload",
            Self::MapToEnable => "map reload to turn on",
            Self::MapToRaise => "map reload to raise",
            Self::Renderer => "needs video restart",
        }
    }
}

/// Pinned quality-preset meter above the list (Video). Hovering a level
/// previews it on the rows; clicking opens the scope dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetBar {
    pub options: Vec<String>,
    /// The active preset; `None` is "Custom".
    pub selected: Option<usize>,
    /// The level being previewed (hovered, or awaiting the dialog).
    pub preview: Option<usize>,
}

/// A modal choice drawn over the card.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogView {
    pub title: String,
    pub subtitle: String,
    pub lines: Vec<String>,
    pub buttons: Vec<ButtonView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    /// First sentence is the row's subtitle; all of it is shown in the
    /// detail column.
    pub help: String,
    pub cvar: String,
    pub values: ItemValues,
    /// Nesting beneath a feature selector (native settings only).
    pub indent: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FooterView {
    pub hint: String,
    pub warn: bool,
    /// Apply button label and the pending changes listed on hover.
    pub apply: Option<(String, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsView {
    pub tabs: Vec<String>,
    pub tab: usize,
    /// Sections of the selected tab.
    pub rail: Vec<String>,
    /// Captions drawn before rail entry `.0` (grouped rails such as Video).
    pub rail_heads: Vec<(usize, String)>,
    pub rail_selected: Option<usize>,
    pub title: String,
    /// Detail-column text before any setting has been pointed at.
    pub summary: String,
    pub items: Vec<Item>,
    pub join: bool,
    pub search: Option<FieldView>,
    pub scroll: f32,
    pub pointer: [f32; 2],
    pub hover: Option<Hit>,
    /// The item the detail column describes (sticky: the last one pointed at).
    pub focus: Option<usize>,
    pub open: Option<usize>,
    pub drag: Option<usize>,
    /// The slider the mouse wheel changes while the pointer is on its row.
    pub selected: Option<usize>,
    /// The slider whose value box is being typed into, and its text.
    pub number_edit: Option<(usize, FieldView)>,
    /// The colour-picker part being dragged (in the open picker).
    pub picking: Option<super::color_picker::Part>,
    /// Item highlighted after a search jump, and the seconds since then.
    pub flash: Option<(usize, f32)>,
    /// 0 = ghosted (pointer away), 1 = solid.
    pub reveal: f32,
    /// Header bottom and footer top owned by the surrounding chrome.
    pub top: f32,
    pub bottom: f32,
    /// Neon page name in the header band (frontend; in game the native
    /// menu bar owns the header).
    pub header_sign: Option<String>,
    /// In-game footer strip (the frontend's neon footer is drawn elsewhere).
    pub footer: Option<FooterView>,
    pub preset_bar: Option<PresetBar>,
    pub dialog: Option<DialogView>,
    /// Detail-column note for rows flagged `pending`.
    pub pending_note: String,
    /// Package Manager: three panes in place of the list and detail column.
    pub packages: Option<super::settings_packages::PackagesView>,
    /// Downloads: an icon grid in place of the list and detail column.
    pub downloads: Option<super::settings_downloads::DownloadsView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tab(usize),
    Rail(usize),
    Search,
    SearchClear,
    /// The label of a row that can be reset.
    Label(usize),
    /// Anywhere on an item without its own action (hover only).
    Row(usize),
    Switch(usize),
    Segment(usize, usize),
    Dropdown(usize),
    Option(usize, usize),
    Slider(usize),
    /// A slider's value box: click to type a value.
    Value(usize),
    /// A slider's padlock: toggles whether the value follows its master.
    Lock(usize),
    /// The open colour picker of item `.0`.
    Picker(usize, super::color_picker::Part),
    Button(usize, usize),
    Result(usize),
    /// A text field or text area.
    Text(usize),
    /// Reset the focused setting to its default.
    Reset,
    /// Quality preset level k.
    Preset(usize),
    /// Dialog button k.
    Dialog(usize),
    Apply,
    /// Drop the staged changes (beside Apply).
    Discard,
    /// Package Manager (`settings_packages`).
    Packages(super::settings_packages::PackagesHit),
    /// Downloads (`settings_downloads`).
    Downloads(super::settings_downloads::DownloadsHit),
    /// Inside the page but on nothing interactive.
    Card,
}

impl Hit {
    pub fn item(self) -> Option<usize> {
        match self {
            Hit::Label(i) | Hit::Row(i) | Hit::Switch(i) | Hit::Segment(i, _) | Hit::Dropdown(i) | Hit::Option(i, _)
            | Hit::Slider(i) | Hit::Value(i) | Hit::Lock(i) | Hit::Picker(i, _) | Hit::Button(i, _) | Hit::Result(i) | Hit::Text(i) => Some(i),
            _ => None,
        }
    }
}

/// How long a search jump stays highlighted: it pulses, holds, then fades.
pub const FLASH_SECS: f32 = 6.0;
const FLASH_PULSE: f32 = 0.7;
const FLASH_PULSES: f32 = 3.0;
const FLASH_FADE: f32 = 0.6;

/// The highlight changes from frame to frame at this age.
pub fn flash_moving(age: f32) -> bool {
    age < FLASH_PULSE * FLASH_PULSES + 0.1 || age > FLASH_SECS - FLASH_FADE - 0.1
}

/// The scroll offset that brings item `i` just above the list's middle.
pub fn scroll_to(l: &Layout, v: &SettingsView, i: usize) -> f32 {
    let scroll = v.scroll.clamp(0.0, l.max_scroll);
    l.items.get(i).map_or(scroll, |il| {
        let middle = il.bounds[1] + il.bounds[3] * 0.5 - l.list[1] + scroll;
        (middle - l.list[3] * 0.4).clamp(0.0, l.max_scroll)
    })
}

/// First sentence of a help text: the row subtitle.
pub fn subtitle(help: &str) -> &str {
    help.find(". ").map_or(help.trim_end_matches('.'), |end| &help[..end])
}

/// Advance estimate for the clean UI font, for sizing boxes only (text is
/// centred in them with its measured width, so an estimate never
/// misaligns drawing against hit testing).
pub fn approx_width(text: &str, size: f32, scale: f32) -> f32 {
    let px = size * 1.2 * scale;
    text.chars().map(|c| match c {
        ' ' => 0.22,
        'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 0.18,
        'f' | 't' | 'r' => 0.26,
        'm' | 'w' => 0.48,
        'M' | 'W' => 0.62,
        c if c.is_ascii_uppercase() => 0.50,
        c if c.is_ascii_digit() => 0.42,
        _ => 0.31,
    }).sum::<f32>() * px
}

// --------------------------------------------------------------- layout --

const GUTTER: f32 = 40.0;
const STRIP_H: f32 = 46.0;
const CARD_MAX_W: f32 = 1320.0;
const MIN_CARD_H: f32 = 600.0;
const RAIL_W: f32 = 252.0;
const DETAIL_W: f32 = 330.0;
const PAD_X: f32 = 36.0;
const HEADER_H: f32 = 76.0;
const HEAD_H: f32 = 28.0;
const HEAD_GAP: f32 = 10.0;
const GROUP_PAD_X: f32 = 6.0;
const GROUP_PAD_Y: f32 = 2.0;
const ROW_H: f32 = 46.0;
const ROW_PLAIN_H: f32 = 36.0;
const CONTROL_W: f32 = 300.0;
const CONTROL_H: f32 = 28.0;
/// Width reserved at a lockable slider's right end for its padlock.
const LOCK_W: f32 = 30.0;
const OPTION_H: f32 = 28.0;
const RAIL_ITEM_H: f32 = 36.0;
/// Grouped rails compress their entries down to this to fit the card.
const RAIL_ITEM_MIN_H: f32 = 26.0;
const RAIL_HEAD_H: f32 = 28.0;
const PRESET_BAR_H: f32 = 48.0;
const PRESET_CAPTION_W: f32 = 150.0;
const PRESET_READOUT_W: f32 = 110.0;
const DIALOG_W: f32 = 430.0;
const ROW_TEXT: f32 = 13.5;
const TAB_TEXT: f32 = 12.0;
const BUTTON_TEXT: f32 = 10.5;
const BUTTON_TRACKING: f32 = 1.3;
const DISCARD_LABEL: &str = "Discard";

/// Ghosted alpha multipliers: fills (panels, lines) and ink (text).
const FADED_FILL: f32 = 0.07;
const FADED_INK: f32 = 0.22;
const FADED_TAB_INK: f32 = 0.55;

#[derive(Clone, Debug, Default)]
pub struct ItemLayout {
    pub bounds: Bounds,
    pub label: Bounds,
    pub control: Bounds,
    /// Segments, buttons, or the slider/switch track.
    pub parts: Vec<Bounds>,
    /// Hairline under the row (not on a group's last row).
    pub divider: bool,
    pub visible: bool,
}

impl ItemLayout {
    fn label_bounds(&self, has_subtitle: bool, scale: f32) -> Bounds {
        let [x, y, w, _] = self.label;
        if has_subtitle { [x, y + 5.0 * scale, w, 19.0 * scale] } else { self.label }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub scale: f32,
    pub strip: Bounds,
    pub tabs: Vec<Bounds>,
    pub card: Bounds,
    pub rail: Bounds,
    pub search: Option<Bounds>,
    pub rail_items: Vec<Bounds>,
    /// Caption bands of `SettingsView::rail_heads`, in order.
    pub rail_heads: Vec<Bounds>,
    pub content: Bounds,
    pub title: Bounds,
    pub list: Bounds,
    pub items: Vec<ItemLayout>,
    /// Lifted panels behind each section's rows (clipped to the list).
    pub groups: Vec<Bounds>,
    pub max_scroll: f32,
    pub detail: Option<Bounds>,
    pub reset: Option<Bounds>,
    pub popup: Option<(usize, Bounds, Vec<Bounds>)>,
    pub footer: Option<Bounds>,
    pub apply: Option<Bounds>,
    pub discard: Option<Bounds>,
    /// Preset bar and its level segments.
    pub preset_bar: Option<(Bounds, Vec<Bounds>)>,
    /// Dialog box and its buttons.
    pub dialog: Option<(Bounds, Vec<Bounds>)>,
    pub packages: Option<super::settings_packages::PackagesLayout>,
    pub downloads: Option<super::settings_downloads::DownloadsLayout>,
}

fn item_height(item: &Item) -> f32 {
    match &item.kind {
        ItemKind::Section(_) => HEAD_H,
        ItemKind::Row { .. } => if subtitle(&item.help).is_empty() { ROW_PLAIN_H } else { ROW_H },
        ItemKind::Note { .. } => 26.0,
        ItemKind::Buttons(_) => 42.0,
        ItemKind::Progress { .. } => 40.0,
        ItemKind::Result { .. } => 50.0,
        ItemKind::Crosshairs { .. } => 60.0,
        ItemKind::TextArea { rows, .. } => f32::from(*rows) * TEXT_LINE + 34.0,
    }
}

/// Text-area line height (nominal points).
const TEXT_LINE: f32 = 19.0;
/// Colour field width, and the picker popup's width, padding and presets.
const COLOR_FIELD_W: f32 = 150.0;
const PICKER_W: f32 = 280.0;
const PICKER_PAD: f32 = 12.0;
const PRESET: f32 = 22.0;

pub fn button_width(label: &str, s: f32) -> f32 {
    approx_width(&label.to_uppercase(), BUTTON_TEXT, s) + label.chars().count() as f32 * BUTTON_TRACKING * s + 44.0 * s
}

/// Detail column rows at fixed offsets from its top, so the reset button
/// can be hit tested without measuring text.
const DETAIL_PAD: f32 = 30.0;
const DETAIL_LABEL_Y: f32 = 62.0;
const DETAIL_VALUES_Y: f32 = 118.0;
const DETAIL_RESET_Y: f32 = 176.0;

pub fn layout(v: &SettingsView, width: u32, height: u32) -> Layout {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let s = h / 1125.0;
    let g = (GUTTER * s).min(w * 0.03);
    let card_w = (w - 2.0 * g).min(CARD_MAX_W * s).max(1.0);
    let strip = if v.join { [0.0; 4] } else { [g, v.top, card_w, STRIP_H * s] };

    let mut tabs = Vec::with_capacity(v.tabs.len());
    let mut x = g;
    for tab in &v.tabs {
        let tw = approx_width(tab, TAB_TEXT, s) + 36.0 * s;
        tabs.push([x, strip[1], tw, strip[3]]);
        x += tw;
    }

    // Item positions relative to the list top, and the section groups.
    let mut groups_rel = Vec::new();
    let (rel, content_h) = if v.join {
        join_menu::rows(v, s)
    } else {
        let mut rel = Vec::with_capacity(v.items.len());
        let mut open_group: Option<f32> = None;
        let mut y = 0.0;
        for (index, item) in v.items.iter().enumerate() {
            if matches!(item.kind, ItemKind::Section(_)) {
                if let Some(start) = open_group.take() {
                    y += GROUP_PAD_Y * s;
                    groups_rel.push((start, y));
                }
                if index > 0 {
                    y += HEAD_GAP * s;
                }
                rel.push((y, false));
                y += HEAD_H * s;
                open_group = Some(y);
                y += GROUP_PAD_Y * s;
            } else {
                rel.push((y, open_group.is_some()));
                y += item_height(item) * s;
            }
        }
        if let Some(start) = open_group {
            y += GROUP_PAD_Y * s;
            groups_rel.push((start, y));
        }
        (rel, y)
    };

    let card_y = strip[1] + strip[3];
    let available = (v.bottom - 18.0 * s - card_y).max(1.0);
    let search_rel = 22.0 * s;
    let rail_rel = search_rel + if v.search.is_some() { 48.0 * s } else { 0.0 };
    // Long grouped rails (Video) shrink their entries to stay on the card.
    let heads_h = v.rail_heads.len() as f32 * RAIL_HEAD_H * s;
    let rail_fixed = rail_rel + heads_h + 28.0 * s;
    let rail_item_h = if v.rail.is_empty() { RAIL_ITEM_H * s } else {
        ((available - rail_fixed) / v.rail.len() as f32).clamp(RAIL_ITEM_MIN_H * s, RAIL_ITEM_H * s)
    };
    let rail_need = rail_fixed + v.rail.len() as f32 * rail_item_h;
    let bar_h = if v.preset_bar.is_some() { PRESET_BAR_H * s } else { 0.0 };
    let custom = v.packages.is_some() || v.downloads.is_some();
    let card_h = if custom { available }
        else { (HEADER_H * s + bar_h + content_h + 30.0 * s).max(rail_need).max(MIN_CARD_H * s).min(available) };
    let join_frame = v.join.then(|| join_menu::frame(v, w, g, content_h, s));
    let card = join_frame.map_or([g, card_y, card_w, card_h], |(card, _, _)| card);

    let rail_w = if v.search.is_some() || !v.rail.is_empty() { RAIL_W * s } else { 0.0 };
    let rail = [card[0], card[1], rail_w, card[3]];
    let search = v.search.as_ref().map(|_| [rail[0] + 20.0 * s, card[1] + search_rel, rail_w - 40.0 * s, 36.0 * s]);
    let mut rail_items = Vec::with_capacity(v.rail.len());
    let mut rail_heads = Vec::with_capacity(v.rail_heads.len());
    let mut ry = card[1] + rail_rel;
    for i in 0..v.rail.len() {
        for _ in v.rail_heads.iter().filter(|(at, _)| *at == i) {
            rail_heads.push([rail[0], ry, rail[2] - 1.0, RAIL_HEAD_H * s]);
            ry += RAIL_HEAD_H * s;
        }
        rail_items.push([rail[0], ry, rail[2] - 1.0, rail_item_h]);
        ry += rail_item_h;
    }

    // The detail column folds away when the card is too narrow for it.
    let detail_w = if !v.join && card[2] >= 1120.0 * s && !custom { DETAIL_W * s } else { 0.0 };
    let content = [rail[0] + rail[2], card[1], card[2] - rail[2] - detail_w, card[3]];
    let detail = (detail_w > 0.0).then(|| [content[0] + content[2], card[1], detail_w, card[3]]);
    let (title, list) = if let Some((_, title, list)) = join_frame {
        (title, list)
    } else {
        let x = content[0] + PAD_X * s;
        let width = (content[2] - 2.0 * PAD_X * s).max(1.0);
        ([x, card[1] + 14.0 * s, width, HEADER_H * s - 24.0 * s],
         [x, card[1] + HEADER_H * s + bar_h, width, (card[3] - HEADER_H * s - bar_h - 20.0 * s).max(1.0)])
    };
    let [inner_x, _, inner_w, _] = list;
    let preset_bar = v.preset_bar.as_ref().map(|bar| {
        let b = [inner_x, card[1] + HEADER_H * s, inner_w, bar_h - 10.0 * s];
        let x0 = b[0] + PRESET_CAPTION_W * s;
        let track_w = (b[2] - (PRESET_CAPTION_W + PRESET_READOUT_W) * s).max(1.0);
        let n = bar.options.len().max(1);
        let gap = 3.0 * s;
        let seg_w = ((track_w - gap * (n - 1) as f32) / n as f32).max(1.0);
        let segments = (0..bar.options.len())
            .map(|k| [x0 + k as f32 * (seg_w + gap), b[1] + 6.0 * s, seg_w, b[3] - 12.0 * s])
            .collect();
        (b, segments)
    });
    let max_scroll = (content_h - list[3]).max(0.0);
    let top = list[1] - v.scroll.clamp(0.0, max_scroll);

    let mut items = Vec::with_capacity(v.items.len());
    for (index, (item, &(ry, grouped))) in v.items.iter().zip(&rel).enumerate() {
        let ih = if v.join { join_menu::row_height(item) } else { item_height(item) } * s;
        let (x0, w0) = if grouped { (inner_x + GROUP_PAD_X * s, inner_w - 2.0 * GROUP_PAD_X * s) } else { (inner_x, inner_w) };
        let inset = (f32::from(item.indent) * 18.0 * s).min(w0 * 0.18);
        let w0 = (w0 - inset).max(1.0);
        let b = [x0 + inset, top + ry, w0, ih];
        let control_w = (CONTROL_W * s).min(w0 * 0.5);
        let right = b[0] + b[2] - 16.0 * s;
        let next_is_row = v.items.get(index + 1)
            .is_some_and(|next| !matches!(next.kind, ItemKind::Section(_)));
        let mut il = ItemLayout {
            bounds: b,
            label: [b[0] + 18.0 * s, b[1], (b[2] - control_w - 52.0 * s).max(1.0), ih],
            divider: grouped && next_is_row,
            visible: b[1] >= list[1] - 0.5 && b[1] + b[3] <= list[1] + list[3] + 0.5,
            ..Default::default()
        };
        let control = [right - control_w, b[1] + (ih - CONTROL_H * s) * 0.5, control_w, CONTROL_H * s];
        match &item.kind {
            ItemKind::Row { control: kind, .. } => {
                il.control = control;
                match kind {
                    Control::Switch(_) => {
                        il.parts.push([right - 48.0 * s, control[1] + 3.0 * s, 48.0 * s, 22.0 * s]);
                    }
                    Control::Segmented { options, .. } => {
                        // Share the width by label length so long names fit.
                        let weights: Vec<f32> = options.iter().map(|o| o.chars().count() as f32 + 5.0).collect();
                        let total: f32 = weights.iter().sum::<f32>().max(1.0);
                        let mut px = control[0];
                        for weight in weights {
                            let pw = control[2] * weight / total;
                            il.parts.push([px, control[1], pw, control[3]]);
                            px += pw;
                        }
                    }
                    Control::Slider { lock, span, .. } => {
                        let value_w = 58.0 * s;
                        let lock_w = if lock.is_some() { LOCK_W * s } else { 0.0 };
                        il.parts.push([control[0] + 8.0 * s, control[1] + control[3] * 0.5 - 2.0 * s,
                            control[2] - value_w - 22.0 * s - lock_w, 4.0 * s]);
                        il.parts.push([right - lock_w - value_w, control[1], value_w, control[3]]);
                        if lock.is_some() {
                            // A shared padlock sits between rows: take the whole row height.
                            let (y, h) = if span.is_some() { (b[1], ih) } else { (control[1], control[3]) };
                            il.parts.push([right - lock_w + 4.0 * s, y, lock_w - 4.0 * s, h]);
                        }
                    }
                    // State text may be longer than a control: give it the
                    // row's right half, still right-aligned.
                    Control::Status { .. } => {
                        let x = b[0] + b[2] * 0.42;
                        il.control = [x, control[1], right - x, control[3]];
                    }
                    Control::Text { action, .. } => {
                        let action_w = action.as_ref().map_or(0.0, |label| button_width(label, s));
                        let gap = if action_w > 0.0 { 10.0 * s } else { 0.0 };
                        let field_w = (control_w + 60.0 * s).min(b[2] * 0.58);
                        il.control = [right - field_w, control[1], field_w, control[3]];
                        il.parts.push([right - field_w, control[1], field_w - action_w - gap, control[3]]);
                        if action_w > 0.0 {
                            il.parts.push([right - action_w, control[1], action_w, control[3]]);
                        }
                    }
                    Control::Color { lock, .. } => {
                        let fw = (COLOR_FIELD_W * s).min(control_w);
                        let lock_w = if lock.is_some() { LOCK_W * s } else { 0.0 };
                        il.control = [right - lock_w - fw, control[1], fw, control[3]];
                        if lock.is_some() {
                            il.parts.push([right - lock_w + 4.0 * s, control[1], lock_w - 4.0 * s, control[3]]);
                        }
                    }
                    Control::Toggles { options, .. } => {
                        let pw = control[2] / options.len().max(1) as f32;
                        for k in 0..options.len() {
                            il.parts.push([control[0] + k as f32 * pw, control[1], pw, control[3]]);
                        }
                    }
                    Control::Action { label, .. } => {
                        let bw = button_width(label, s);
                        il.parts.push([right - bw, control[1], bw, control[3]]);
                    }
                    Control::Actions(buttons) => {
                        let widths: Vec<f32> = buttons.iter().map(|button| button_width(&button.label, s)).collect();
                        let gap = 8.0 * s;
                        let total: f32 = widths.iter().sum();
                        let gaps = gap * widths.len().saturating_sub(1) as f32;
                        let shrink = if v.join { ((w0 * 0.64 - gaps) / total.max(1.0)).clamp(0.0, 1.0) } else { 1.0 };
                        let mut px = right - total * shrink - gaps;
                        il.control = [px, control[1], right - px, control[3]];
                        il.label[2] = il.label[2].min((px - 12.0 * s - il.label[0]).max(1.0));
                        for bw in widths {
                            let bw = bw * shrink;
                            il.parts.push([px, control[1], bw, control[3]]);
                            px += bw + gap;
                        }
                    }
                    Control::Dropdown { .. } => {}
                }
            }
            ItemKind::Crosshairs { tiles, .. } => {
                let n = tiles.len().max(1) as f32;
                let gap = 6.0 * s;
                let size = ((b[2] - 36.0 * s - gap * (n - 1.0)) / n).clamp(20.0 * s, 48.0 * s);
                let mut px = b[0] + 18.0 * s;
                for _ in tiles {
                    il.parts.push([px, b[1] + (ih - size) * 0.5, size, size]);
                    px += size + gap;
                }
            }
            ItemKind::TextArea { .. } => {
                il.parts.push([b[0] + 18.0 * s, b[1] + 10.0 * s, b[2] - 36.0 * s, ih - 20.0 * s]);
            }
            ItemKind::Buttons(buttons) if v.join => {
                il.parts = join_menu::action_bounds(b, buttons.len(), s);
            }
            ItemKind::Buttons(buttons) => {
                // Actions sit in the control column, right-aligned.
                let widths: Vec<f32> = buttons.iter().map(|button| button_width(&button.label, s)).collect();
                let gap = 10.0 * s;
                let mut px = right - widths.iter().sum::<f32>() - gap * widths.len().saturating_sub(1) as f32;
                for bw in widths {
                    il.parts.push([px, b[1] + (ih - 30.0 * s) * 0.5, bw, 30.0 * s]);
                    px += bw + gap;
                }
            }
            ItemKind::Progress { .. } => {
                il.parts.push([b[0] + 18.0 * s, b[1] + 28.0 * s, b[2] - 34.0 * s, 5.0 * s]);
            }
            _ => {}
        }
        items.push(il);
    }
    let groups = groups_rel.iter().filter_map(|&(start, end)| {
        let y0 = (top + start).max(list[1]);
        let y1 = (top + end).min(list[1] + list[3]);
        (y1 - y0 > 2.0).then(|| [inner_x, y0, inner_w, y1 - y0])
    }).collect();

    let reset = detail.and_then(|d| {
        let item = v.items.get(v.focus?)?;
        (item.values.resettable && item.values.modified).then(|| {
            [d[0] + DETAIL_PAD * s, d[1] + DETAIL_RESET_Y * s, button_width("Reset to default", s), 32.0 * s]
        })
    });

    let popup = v.open.and_then(|i| {
        let (ItemKind::Row { control, .. }, Some(il)) = (&v.items.get(i)?.kind, items.get(i)) else { return None };
        let c = il.control;
        if let Control::Color { presets, lock, .. } = control {
            if *lock == Some(true) {
                return None;
            }
            // The picker area first, then one row of preset swatches.
            let pad = PICKER_PAD * s;
            let pw = PICKER_W * s;
            let picker_h = super::color_picker::HEIGHT * s;
            let preset_h = if presets.is_empty() { 0.0 } else { (PRESET + 10.0) * s };
            let ph = 2.0 * pad + picker_h + preset_h;
            let below = c[1] + c[3] + 4.0 * s;
            let py = if below + ph <= v.bottom - 8.0 * s { below } else { (c[1] - 4.0 * s - ph).max(card[1]) };
            let px = (c[0] + c[2] - pw).max(card[0]);
            let mut parts = vec![[px + pad, py + pad, pw - 2.0 * pad, picker_h]];
            let gap = 6.0 * s;
            let n = presets.len() as f32;
            let size = (PRESET * s).min((pw - 2.0 * pad - gap * (n - 1.0).max(0.0)) / n.max(1.0));
            for k in 0..presets.len() {
                parts.push([px + pad + k as f32 * (size + gap), py + ph - pad - size, size, size]);
            }
            return Some((i, [px, py, pw, ph], parts));
        }
        let Control::Dropdown { options, .. } = control else { return None };
        // Long lists wrap into columns rather than running off the screen.
        let room = (v.bottom - card[1] - 24.0 * s).max(OPTION_H * s);
        let per_column = ((room - 8.0 * s) / (OPTION_H * s)).floor().max(1.0) as usize;
        let columns = options.len().div_ceil(per_column).max(1);
        let rows_shown = options.len().div_ceil(columns);
        let column_w = if v.join { c[2].max(200.0 * s).min((w - 2.0 * g) / columns as f32) }
            else { c[2].max(200.0 * s) };
        let pw = column_w * columns as f32;
        let ph = rows_shown as f32 * OPTION_H * s + 8.0 * s;
        let below = c[1] + c[3] + 4.0 * s;
        let py = if below + ph <= v.bottom - 8.0 * s { below } else { (c[1] - 4.0 * s - ph).max(card[1]) };
        let px = if v.join { (c[0] + c[2] - pw).clamp(g, (w - g - pw).max(g)) }
            else if columns > 1 { (c[0] + c[2] - pw).max(card[0]) } else { c[0] };
        let pb = [px, py, pw, ph];
        let rows = (0..options.len())
            .map(|k| {
                let (col, row) = (k / rows_shown, k % rows_shown);
                [pb[0] + 4.0 * s + col as f32 * column_w, pb[1] + 4.0 * s + row as f32 * OPTION_H * s,
                    column_w - 8.0 * s, OPTION_H * s]
            })
            .collect();
        Some((i, pb, rows))
    });

    let footer = v.footer.as_ref().map(|_| [0.0, v.bottom, w, (h - v.bottom).max(0.0)]);
    let apply = v.footer.as_ref().and_then(|f| f.apply.as_ref()).zip(footer).map(|((label, _), fb)| {
        let bh = (30.0 * s).min(fb[3] - 6.0).max(1.0);
        let bw = button_width(label, s);
        [card[0] + card[2] - bw, fb[1] + (fb[3] - bh) * 0.5, bw, bh]
    });
    // Discard sits just left of Apply and exists exactly when it does.
    let discard = apply.map(|a: Bounds| {
        let bw = button_width(DISCARD_LABEL, s);
        [a[0] - bw - 10.0 * s, a[1], bw, a[3]]
    });

    let dialog = v.dialog.as_ref().map(|d| {
        let dw = (DIALOG_W * s).min(card[2] - 40.0 * s);
        let button_h = 34.0 * s;
        let dh = 44.0 * s + 30.0 * s + 22.0 * s * d.lines.len() as f32 + 16.0 * s
            + (button_h + 10.0 * s) * d.buttons.len() as f32 + 24.0 * s;
        let b = [card[0] + (card[2] - dw) * 0.5, card[1] + (card[3] - dh).max(0.0) * 0.4, dw, dh];
        let mut y = b[1] + dh - 24.0 * s - (button_h + 10.0 * s) * d.buttons.len() as f32 + 10.0 * s;
        let buttons = d.buttons.iter().map(|_| {
            let bb = [b[0] + 26.0 * s, y, dw - 52.0 * s, button_h];
            y += button_h + 10.0 * s;
            bb
        }).collect();
        (b, buttons)
    });

    Layout {
        packages: v.packages.as_ref().map(|view| super::settings_packages::layout(view, content, card, s)),
        downloads: v.downloads.as_ref().map(|view| super::settings_downloads::layout(view, content, card, s)),
        scale: s, strip, tabs, card, rail, search, rail_items, rail_heads, content, title, list,
        items, groups, max_scroll, detail, reset, popup, footer, apply, discard, preset_bar, dialog,
    }
}

/// Whether `p` is over the page itself (tabs, card or an open list); the
/// card stays solid while it is.
pub fn inside(l: &Layout, p: [f32; 2]) -> bool {
    flex::contains(l.card, p) || flex::contains(l.strip, p)
        || l.popup.as_ref().is_some_and(|(_, b, _)| flex::contains(*b, p))
        || l.dialog.is_some()
}

pub fn hit(l: &Layout, v: &SettingsView, p: [f32; 2]) -> Option<Hit> {
    let on = |b: Bounds| flex::contains(b, p);
    // A dialog is modal: only its buttons respond.
    if let (Some((_, buttons)), Some(d)) = (&l.dialog, &v.dialog) {
        return Some(buttons.iter().zip(&d.buttons)
            .position(|(b, button)| button.enabled && on(*b))
            .map_or(Hit::Card, Hit::Dialog));
    }
    if let Some((i, pb, rows)) = &l.popup {
        if let Some(pl) = picker_layout(l, v, *i) {
            if let Some(part) = super::color_picker::part_at(&pl, p, l.scale) {
                return Some(Hit::Picker(*i, part));
            }
            // Preset swatches follow the picker area.
            if let Some(k) = rows.iter().skip(1).position(|b| on(*b)) {
                return Some(Hit::Option(*i, k));
            }
        } else if let Some(k) = rows.iter().position(|b| on(*b)) {
            return Some(Hit::Option(*i, k));
        }
        if on(*pb) {
            return Some(Hit::Card);
        }
    }
    if l.apply.is_some_and(on) {
        return Some(Hit::Apply);
    }
    if l.discard.is_some_and(on) {
        return Some(Hit::Discard);
    }
    if let Some(i) = l.tabs.iter().position(|b| on(*b)) {
        return Some(Hit::Tab(i));
    }
    if !on(l.card) {
        return on(l.strip).then_some(Hit::Card);
    }
    if l.reset.is_some_and(on) {
        return Some(Hit::Reset);
    }
    if let Some((b, field)) = l.search.filter(|b| on(*b)).zip(v.search.as_ref()) {
        let clear = Painter::field_clear_rect(b, l.scale);
        return Some(if !field.text.is_empty() && on(clear) { Hit::SearchClear } else { Hit::Search });
    }
    if let Some(i) = l.rail_items.iter().position(|b| on(*b)) {
        return Some(Hit::Rail(i));
    }
    if let (Some(dl), Some(view)) = (&l.downloads, &v.downloads) {
        return Some(super::settings_downloads::hit(dl, view, p).map_or(Hit::Card, Hit::Downloads));
    }
    if let (Some(pl), Some(view)) = (&l.packages, &v.packages) {
        return Some(super::settings_packages::hit(pl, view, p).map_or(Hit::Card, Hit::Packages));
    }
    if let Some((bar, segments)) = &l.preset_bar {
        if let Some(k) = segments.iter().position(|b| on(*b)) {
            return Some(Hit::Preset(k));
        }
        if on(*bar) {
            return Some(Hit::Card);
        }
    }
    if on(l.list) {
        for (i, (il, item)) in l.items.iter().zip(&v.items).enumerate() {
            if !il.visible || !on(il.bounds) {
                continue;
            }
            if item.values.resettable && matches!(item.kind, ItemKind::Row { .. })
                && on(il.label_bounds(!subtitle(&item.help).is_empty(), l.scale))
            {
                return Some(Hit::Label(i));
            }
            return Some(match &item.kind {
                ItemKind::Row { control, enabled: true, .. } => match control {
                    Control::Switch(_) if on(il.control) => Hit::Switch(i),
                    Control::Segmented { .. } => {
                        il.parts.iter().position(|b| on(*b)).map_or(Hit::Row(i), |k| Hit::Segment(i, k))
                    }
                    Control::Color { lock: Some(_), .. } if il.parts.first().is_some_and(|b| on(*b)) => Hit::Lock(i),
                    Control::Color { lock: Some(true), .. } => Hit::Row(i),
                    Control::Dropdown { .. } | Control::Color { .. } if on(il.control) => Hit::Dropdown(i),
                    Control::Slider { lock: Some(_), .. } if il.parts.get(2).is_some_and(|b| on(*b)) => Hit::Lock(i),
                    // The value box beside the track takes a typed value; a
                    // click there must not drag the slider to its end.
                    Control::Slider { .. } if il.parts.get(1).is_some_and(|b| on(*b)) => Hit::Value(i),
                    Control::Slider { .. } if on(inset(il.control, 0.0, -4.0 * l.scale))
                        && !il.parts.get(1).is_some_and(|b| on(*b)) => Hit::Slider(i),
                    Control::Text { .. } => {
                        if il.parts.first().is_some_and(|b| on(*b)) {
                            Hit::Text(i)
                        } else if il.parts.get(1).is_some_and(|b| on(*b)) {
                            Hit::Button(i, 0)
                        } else {
                            Hit::Row(i)
                        }
                    }
                    Control::Toggles { .. } => {
                        il.parts.iter().position(|b| on(*b)).map_or(Hit::Row(i), |k| Hit::Segment(i, k))
                    }
                    Control::Action { enabled: true, .. } if il.parts.first().is_some_and(|b| on(*b)) => Hit::Button(i, 0),
                    Control::Actions(buttons) => il.parts.iter().zip(buttons)
                        .position(|(b, button)| button.enabled && on(*b))
                        .map_or(Hit::Row(i), |k| Hit::Button(i, k)),
                    _ => Hit::Row(i),
                },
                ItemKind::Crosshairs { .. } => {
                    il.parts.iter().position(|b| on(*b)).map_or(Hit::Row(i), |k| Hit::Segment(i, k))
                }
                ItemKind::TextArea { .. } if il.parts.first().is_some_and(|b| on(*b)) => Hit::Text(i),
                ItemKind::Buttons(buttons) => il.parts.iter().zip(buttons)
                    .position(|(b, button)| button.enabled && on(*b))
                    .map_or(Hit::Row(i), |k| Hit::Button(i, k)),
                ItemKind::Result { .. } => Hit::Result(i),
                ItemKind::Section(_) => Hit::Card,
                _ => Hit::Row(i),
            });
        }
    }
    Some(Hit::Card)
}

/// The colour picker's square and hue strip while item `i` has it open.
pub fn picker_layout(l: &Layout, v: &SettingsView, i: usize) -> Option<super::color_picker::Picker> {
    let (open, _, parts) = l.popup.as_ref()?;
    let is_color = matches!(v.items.get(i)?.kind, ItemKind::Row { control: Control::Color { .. }, .. });
    (*open == i && is_color).then(|| parts.first().map(|b| super::color_picker::layout(*b, l.scale)))?
}

/// Fraction 0..1 along item `i`'s slider track for pointer x.
pub fn slider_fraction(l: &Layout, i: usize, x: f32) -> Option<f32> {
    let track = *l.items.get(i)?.parts.first()?;
    Some(((x - track[0]) / track[2].max(1.0)).clamp(0.0, 1.0))
}

// ----------------------------------------------------------- neon signs --

/// A neon sign drawn by the main menu's HDR tube shader and bloom (renderer
/// `neon_menu::chrome::Labels`), after the native UI. Positions are
/// fractions of the target size, like the frontend footer's signs.
#[derive(Clone, Debug, PartialEq)]
pub struct NeonLabel {
    pub text: String,
    pub x: f32,
    pub baseline: f32,
    pub cap: f32,
    pub gas: [f32; 3],
    pub power: f32,
}

/// Same gases as the frontend footer: BACK's cyan and a pink like QUIT;
/// the wordmark's white-blue for header signs.
const TITLE_GAS: [f32; 3] = [1.0, 0.24, 0.56];
pub const HEADER_GAS: [f32; 3] = [0.80, 0.88, 1.0];

/// The neon text lettered out: the outline font has no ampersand.
pub fn sign_text(text: &str) -> String {
    text.replace('&', "and")
}

pub fn neon_labels(v: &SettingsView, width: u32, height: u32) -> Vec<NeonLabel> {
    if v.join {
        return Vec::new();
    }
    let l = layout(v, width, height);
    let (w, h, s) = (width.max(1) as f32, height.max(1) as f32, l.scale);
    // Ghosted signs dim like the rest of the card instead of vanishing.
    let lit = 0.10 + 0.90 * smooth(v.reveal);
    let mut labels = Vec::with_capacity(2);
    let t = l.title;
    let title = sign_text(&v.title);
    if !title.trim().is_empty() {
        let mut cap = 22.0 * s;
        let tw = crate::neon_menu::font::measure(&title) * cap;
        if tw > t[2] - 8.0 * s {
            cap *= (t[2] - 8.0 * s) / tw.max(1.0);
        }
        labels.push(NeonLabel {
            text: title,
            x: (t[0] + 4.0 * s) / w,
            baseline: (t[1] + t[3] * 0.5 + cap * 0.5) / h,
            cap: cap / h,
            gas: TITLE_GAS,
            power: 0.95 * lit,
        });
    }
    if let Some(sign) = &v.header_sign {
        let cap = (v.top * 0.32).max(8.0);
        labels.push(NeonLabel {
            text: sign_text(sign),
            x: l.card[0] / w,
            baseline: (v.top * 0.5 + cap * 0.5) / h,
            cap: cap / h,
            gas: HEADER_GAS,
            power: 0.85,
        });
    }
    labels
}

// ---------------------------------------------------------------- build --

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn fade(vertices: &mut [UiVertex], reveal: f32, fill: f32, ink: f32) {
    if reveal >= 0.999 {
        return;
    }
    let fill = fill + (1.0 - fill) * reveal;
    let ink = ink + (1.0 - ink) * reveal;
    for v in vertices {
        let k = if v.textured == 0.0 { fill } else { ink };
        v.color[3] = (f32::from(v.color[3]) * k).round() as u8;
    }
}

fn spaced_width(p: &Painter, text: &str, size: f32, tracking: f32) -> f32 {
    let px = p.px(size);
    let mut buf = [0u8; 4];
    let sum: f32 = text.chars().map(|ch| p.font.width(ch.encode_utf8(&mut buf), px)).sum();
    sum + tracking * text.chars().count().saturating_sub(1) as f32
}

/// Letter-spaced single line, vertically centred in `b`; returns its width.
pub(in crate::ui) fn spaced(p: &mut Painter, b: Bounds, text: &str, size: f32, color: Rgba, tracking: f32) -> f32 {
    let font = p.font;
    let px = p.px(size);
    let baseline = font.baseline_in(b, px);
    let mut x = b[0];
    let mut buf = [0u8; 4];
    for ch in text.chars() {
        let glyph = ch.encode_utf8(&mut buf);
        font.draw(p.out, glyph, x, baseline, px, color);
        x += font.width(glyph, px) + tracking;
    }
    (x - b[0] - tracking).max(0.0)
}

/// Letter-spaced line centred in `b`.
pub(in crate::ui) fn spaced_center(p: &mut Painter, b: Bounds, text: &str, size: f32, color: Rgba, tracking: f32) {
    let tw = spaced_width(p, text, size, tracking);
    spaced(p, [b[0] + (b[2] - tw) * 0.5, b[1], tw + tracking, b[3]], text, size, color, tracking);
}

/// Greedy word wrap at `max` pixels.
fn wrap(p: &Painter, text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if !line.is_empty() && p.width(&candidate, size) > max {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Draw wrapped lines from `y` until `bottom`; returns the y below the last.
#[allow(clippy::too_many_arguments)]
fn lines(p: &mut Painter, x: f32, y: f32, max: f32, bottom: f32, text: &str, size: f32, color: Rgba, leading: f32) -> f32 {
    let line_h = p.px(size) * leading;
    let mut y = y;
    for line in wrap(p, text, size, max) {
        if y + line_h > bottom {
            break;
        }
        p.text([x, y, max, line_h], &line, size, color);
        y += line_h;
    }
    y
}

/// Small sci-fi corner brackets around `b`.
fn brackets(p: &mut Painter, b: Bounds, color: Rgba) {
    let s = p.scale;
    let (len, t) = (18.0 * s, (2.0 * s).max(1.0));
    let (x0, y0, x1, y1) = (b[0], b[1], b[0] + b[2], b[1] + b[3]);
    for (x, y, dx, dy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x0, y1, 1.0, -1.0), (x1, y1, -1.0, -1.0)] {
        let hx = if dx > 0.0 { x } else { x - len };
        let vy = if dy > 0.0 { y } else { y - len };
        p.fill([hx, if dy > 0.0 { y } else { y - t }, len, t], color);
        p.fill([if dx > 0.0 { x } else { x - t }, vy, t, len], color);
    }
}

fn magnifier(p: &mut Painter, b: Bounds, color: Rgba, field: Rgba) {
    let s = p.scale;
    let c = [b[0] + b[2] - 22.0 * s, b[1] + b[3] * 0.5 - 1.5 * s];
    p.dot(c, 6.5 * s, color);
    p.dot(c, 4.8 * s, field);
    p.polyline(&[[c[0] + 4.4 * s, c[1] + 4.4 * s], [c[0] + 9.0 * s, c[1] + 9.0 * s]], 2.0 * s, color);
}

/// Padlock icon: closed and lit while the value follows its master, open
/// (shackle lifted off one side) once it is free.
fn padlock(p: &mut Painter, b: Bounds, locked: bool, enabled: bool, hot: bool) {
    let c = p.c;
    let s = p.scale;
    let color = if !enabled { alpha(c.faint, 0.5) } else if locked { c.cyan } else if hot { c.bright } else { c.dim };
    let (cx, cy) = (b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
    if hot && enabled {
        p.dot([cx, cy], 12.0 * s, alpha(c.cyan, 0.14));
    }
    let top = cy - 1.0 * s;
    p.fill([cx - 6.0 * s, top, 12.0 * s, 9.0 * s], color);
    p.fill([cx - 1.0 * s, top + 2.5 * s, 2.0 * s, 3.5 * s], c.field);
    let r = 3.6 * s;
    let lift = if locked { 0.0 } else { 2.5 * s };
    let arc_y = top - 3.0 * s - lift;
    let mut points = vec![[cx - r, top], [cx - r, arc_y]];
    const STEPS: usize = 8;
    for k in 1..STEPS {
        let a = std::f32::consts::PI + std::f32::consts::PI * k as f32 / STEPS as f32;
        points.push([cx + r * a.cos(), arc_y + r * a.sin()]);
    }
    points.push([cx + r, arc_y]);
    points.push([cx + r, if locked { top } else { arc_y + 2.0 * s }]);
    p.polyline(&points, 1.8 * s, color);
}

fn chevron(p: &mut Painter, center: [f32; 2], up: bool, color: Rgba) {
    let s = p.scale;
    let (dx, dy) = (5.0 * s, if up { -3.0 * s } else { 3.0 * s });
    p.triangle([center[0] - dx, center[1] - dy], [center[0] + dx, center[1] - dy], [center[0], center[1] + dy], color);
}

/// Theme button: primary is a lit neon slab, secondary a ghost outline.
/// Labels are letter-spaced capitals.
pub(in crate::ui) fn neon_button(p: &mut Painter, b: Bounds, label: &str, primary: bool, enabled: bool, hot: bool) {
    let c = p.c;
    let s = p.scale;
    let text = label.to_uppercase();
    let tracking = BUTTON_TRACKING * s;
    if !enabled {
        p.outline(b, 1.0, alpha(c.faint, 0.30));
        spaced_center(p, b, &text, BUTTON_TEXT, alpha(c.faint, 0.75), tracking);
        return;
    }
    if primary {
        p.fill(inset(b, -3.0 * s, -3.0 * s), alpha(c.cyan, if hot { 0.14 } else { 0.07 }));
        p.vgradient(b, alpha(c.cyan, if hot { 0.46 } else { 0.32 }), alpha(c.cyan, if hot { 0.26 } else { 0.16 }));
        p.outline(b, 1.0, alpha(c.cyan, 0.95));
        p.fill([b[0] + 1.0, b[1] + 1.0, b[2] - 2.0, 1.0], alpha(c.bright, 0.45));
        spaced_center(p, b, &text, BUTTON_TEXT, c.bright, tracking);
    } else {
        p.fill(b, if hot { alpha(c.cyan, 0.09) } else { [1.0, 1.0, 1.0, 0.015] });
        p.outline(b, 1.0, if hot { alpha(c.cyan, 0.75) } else { alpha(c.dim, 0.38) });
        spaced_center(p, b, &text, BUTTON_TEXT, if hot { c.bright } else { c.text }, tracking);
    }
}

pub fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(v) = ui.settings_page.as_ref() else { return };
    let l = layout(v, w, h);
    if v.join {
        let mut p = Painter::new(out, ui, l.scale, v.pointer, w, h);
        join_menu::draw(&mut p, v, &l);
        draw_popup(&mut p, v, &l);
        return;
    }
    let reveal = smooth(v.reveal);

    if v.header_sign.is_some() {
        // Backdrop under the neon page name (the sign itself is GPU neon).
        let mut p = Painter::new(out, ui, l.scale, v.pointer, w, h);
        let c = p.c;
        p.vgradient([0.0, 0.0, w as f32, v.top], alpha(c.body_top, 0.92), alpha(c.body_top, 0.0));
    }
    let strip_start = out.len();
    {
        let mut p = Painter::new(out, ui, l.scale, v.pointer, w, h);
        draw_strip(&mut p, v, &l);
    }
    let card_start = out.len();
    {
        let mut p = Painter::new(out, ui, l.scale, v.pointer, w, h);
        draw_card(&mut p, &l);
        draw_rail(&mut p, v, &l);
        draw_content(&mut p, v, &l);
        if let Some(detail) = l.detail {
            draw_detail(&mut p, v, &l, detail);
        }
        if let (Some(bar), Some(bl)) = (&v.preset_bar, &l.preset_bar) {
            draw_preset_bar(&mut p, v, bar, bl);
        }
        if let (Some(view), Some(pl)) = (&v.packages, &l.packages) {
            super::settings_packages::draw(&mut p, v, view, pl);
        }
        if let (Some(view), Some(dl)) = (&v.downloads, &l.downloads) {
            super::settings_downloads::draw(&mut p, v, view, dl);
        }
        draw_popup(&mut p, v, &l);
        if let (Some(dialog), Some(dl)) = (&v.dialog, &l.dialog) {
            draw_dialog(&mut p, v, dialog, dl);
        }
    }
    let footer_start = out.len();
    if let (Some(footer), Some(fb)) = (&v.footer, l.footer) {
        let mut p = Painter::new(out, ui, l.scale, v.pointer, w, h);
        draw_footer(&mut p, v, &l, footer, fb);
    }
    fade(&mut out[strip_start..card_start], reveal, FADED_FILL, FADED_TAB_INK);
    fade(&mut out[card_start..footer_start], reveal, FADED_FILL, FADED_INK);
}

fn draw_strip(p: &mut Painter, v: &SettingsView, l: &Layout) {
    let c = p.c;
    let s = p.scale;
    let b = l.strip;
    p.vgradient(b, alpha(c.body_top, 0.80), alpha(c.body_top, 0.94));
    p.fill([b[0], b[1] + b[3] - 1.0, b[2], 1.0], alpha(c.cyan, 0.16));
    for (i, (tb, label)) in l.tabs.iter().zip(&v.tabs).enumerate() {
        let selected = i == v.tab;
        let hovered = v.hover == Some(Hit::Tab(i));
        let tw = p.width(label, TAB_TEXT);
        let tx = tb[0] + (tb[2] - tw) * 0.5;
        if selected {
            // The lit tab: a framed plate on a full-width neon edge. It is the
            // only place the page names its category.
            let plate = [tb[0] + 2.0 * s, tb[1] + 5.0 * s, tb[2] - 4.0 * s, tb[3] - 5.0 * s];
            p.vgradient(plate, alpha(c.cyan, 0.12), alpha(c.cyan, 0.38));
            p.outline(plate, 1.0, alpha(c.cyan, 0.75));
            let y = tb[1] + tb[3] - 4.0 * s;
            p.hgradient([plate[0], y - 4.0 * s, plate[2], 4.0 * s], alpha(c.cyan, 0.35), alpha(c.magenta, 0.35));
            p.hgradient([plate[0], y, plate[2], 4.0 * s], c.cyan, c.magenta);
        } else if hovered {
            p.fill([tx, tb[1] + tb[3] - 2.0 * s, tw, s.max(1.0)], alpha(c.dim, 0.7));
        }
        let color = if selected { c.bright } else if hovered { c.text } else { c.dim };
        p.text([tx, tb[1], tw + 2.0, tb[3] - 2.0 * s], label, TAB_TEXT, color);
    }
}

/// Card body: the console panel, a fine scanline texture, the light the
/// neon signs throw on it, and corner brackets.
fn draw_card(p: &mut Painter, l: &Layout) {
    let c = p.c;
    let s = p.scale;
    let card = l.card;
    p.panel(card);
    let step = (3.0 * s).max(2.0);
    let mut y = card[1] + step;
    while y < card[1] + card[3] - 1.0 {
        p.fill([card[0] + 1.0, y, card[2] - 2.0, 1.0], [0.0, 0.0, 0.0, 0.16]);
        y += step;
    }
    let ct = l.content;
    p.vgradient([ct[0], card[1], ct[2], 150.0 * s], alpha(c.magenta, 0.075), alpha(c.magenta, 0.0));
    brackets(p, inset(card, -5.0 * s, -5.0 * s), alpha(c.cyan, 0.55));
}

fn draw_rail(p: &mut Painter, v: &SettingsView, l: &Layout) {
    let c = p.c;
    let s = p.scale;
    let r = l.rail;
    if r[2] <= 0.0 {
        return;
    }
    p.fill(r, [0.0, 0.0, 0.01, 0.30]);
    p.fill([r[0] + r[2] - 1.0, r[1], 1.0, r[3]], alpha(c.cyan, 0.10));

    if let Some((b, field)) = l.search.zip(v.search.as_ref()) {
        p.field(b, field, "Search", false);
        if field.text.is_empty() {
            let color = if v.hover == Some(Hit::Search) || field.caret.is_some() { c.cyan } else { c.faint };
            magnifier(p, b, color, c.field);
        }
    }

    for (b, (_, caption)) in l.rail_heads.iter().zip(&v.rail_heads) {
        let band = [b[0] + 26.0 * s, b[1] + b[3] - 20.0 * s, b[2] - 36.0 * s, 16.0 * s];
        spaced(p, band, &caption.to_uppercase(), size::MICRO, alpha(c.magenta, 0.85), 2.0 * s);
    }
    for (i, (b, label)) in l.rail_items.iter().zip(&v.rail).enumerate() {
        let selected = v.rail_selected == Some(i);
        let hovered = v.hover == Some(Hit::Rail(i));
        if selected {
            p.hgradient(*b, alpha(c.cyan, 0.17), alpha(c.cyan, 0.0));
            p.hgradient([b[0], b[1] + 6.0 * s, 10.0 * s, b[3] - 12.0 * s], alpha(c.cyan, 0.30), alpha(c.cyan, 0.0));
            p.fill([b[0], b[1] + 6.0 * s, 3.0 * s, b[3] - 12.0 * s], c.cyan);
        } else if hovered {
            p.hgradient(*b, alpha(c.text, 0.06), alpha(c.text, 0.0));
        }
        let color = if selected { c.bright } else if hovered { c.text } else { c.dim };
        p.text([b[0] + 26.0 * s, b[1], b[2] - 36.0 * s, b[3]], label, ROW_TEXT, color);
    }
}

fn draw_content(p: &mut Painter, v: &SettingsView, l: &Layout) {
    let c = p.c;
    let s = p.scale;

    // The page title is a GPU neon sign (`neon_labels`); this is its rule.
    let t = l.title;
    let rule_y = t[1] + t[3] - 2.0 * s;
    p.hgradient([t[0], rule_y, t[2], 1.0], alpha(c.magenta, 0.45), alpha(c.cyan, 0.0));

    // Section groups: a lifted panel with a lit top edge.
    for g in &l.groups {
        p.fill(*g, [0.55, 0.75, 1.0, 0.028]);
        p.outline(*g, 1.0, alpha(c.cyan, 0.085));
        p.hgradient([g[0], g[1], g[2], 1.0], alpha(c.cyan, 0.55), alpha(c.cyan, 0.04));
        p.vgradient([g[0] + 1.0, g[1] + 1.0, g[2] - 2.0, 18.0 * s], alpha(c.cyan, 0.05), alpha(c.cyan, 0.0));
    }

    let hovered_item = v.drag.or_else(|| v.hover.and_then(Hit::item));
    for (i, (il, item)) in l.items.iter().zip(&v.items).enumerate() {
        if !il.visible {
            continue;
        }
        let b = il.bounds;
        let hot = hovered_item == Some(i);
        if let Some((_, age)) = v.flash.filter(|(at, _)| *at == i) {
            // A frame that closes in on the row, pulses, holds and fades.
            let pulse = if age < FLASH_PULSE * FLASH_PULSES {
                0.65 + 0.35 * (age / FLASH_PULSE * std::f32::consts::TAU).cos()
            } else { 1.0 };
            let k = pulse * ((FLASH_SECS - age) / FLASH_FADE).clamp(0.0, 1.0);
            let out = 16.0 * s * (1.0 - age / 0.35).clamp(0.0, 1.0).powi(2);
            p.hgradient(b, alpha(c.amber, 0.34 * k), alpha(c.amber, 0.12 * k));
            p.outline(inset(b, -out, -out), (2.0 * s).max(1.0), alpha(c.amber, 0.95 * k));
            p.fill([b[0], b[1], 4.0 * s, b[3]], alpha(c.amber, k));
        }
        if il.divider {
            p.fill([b[0] + 18.0 * s, b[1] + b[3] - 1.0, b[2] - 36.0 * s, 1.0], alpha(c.faint, 0.15));
        }
        match &item.kind {
            ItemKind::Section(title) => {
                let band = [b[0], b[1] + b[3] - 24.0 * s, b[2], 20.0 * s];
                let mid = [band[0] + 5.0 * s, band[1] + band[3] * 0.5];
                let d = 4.0 * s;
                p.triangle([mid[0] - d, mid[1]], [mid[0], mid[1] - d], [mid[0] + d, mid[1]], c.magenta);
                p.triangle([mid[0] - d, mid[1]], [mid[0] + d, mid[1]], [mid[0], mid[1] + d], c.magenta);
                spaced(p, [band[0] + 18.0 * s, band[1], band[2], band[3]],
                    &title.to_uppercase(), size::SMALL, mix(c.cyan, c.bright, 0.25), 2.2 * s);
            }
            ItemKind::Row { label, control, enabled } => {
                if hot && *enabled {
                    p.hgradient(b, alpha(c.cyan, 0.08), alpha(c.cyan, 0.015));
                    p.fill([b[0], b[1] + 10.0 * s, 2.0 * s, b[3] - 20.0 * s], alpha(c.cyan, 0.85));
                }
                if v.selected == Some(i) {
                    p.hgradient(b, alpha(c.cyan, 0.14), alpha(c.cyan, 0.04));
                    p.outline(b, 1.0, alpha(c.cyan, 0.7));
                }
                let lb = il.label;
                let sub = subtitle(&item.help);
                let pending = item.values.pending;
                let preview = item.values.preview.is_some();
                if pending {
                    // Staged for Apply Video Settings: a warm edge, distinct
                    // from the amber "changed from default" dot.
                    p.hgradient(b, alpha(c.amber, 0.10), alpha(c.amber, 0.0));
                    p.fill([b[0], b[1] + 6.0 * s, 3.0 * s, b[3] - 12.0 * s], c.amber);
                } else if preview {
                    // A hovered preset would move this row (nothing applied).
                    p.fill([b[0], b[1] + 6.0 * s, 2.0 * s, b[3] - 12.0 * s], c.amber);
                }
                let warm = pending || preview;
                let color = if !enabled { c.faint } else if warm { c.amber } else if hot { c.bright } else { c.text };
                p.text(il.label_bounds(!sub.is_empty(), s), label, ROW_TEXT, color);
                draw_cost_tag(p, il.label_bounds(!sub.is_empty(), s), label, &item.values, *enabled);
                if !sub.is_empty() {
                    p.text([lb[0], lb[1] + 24.0 * s, lb[2], 16.0 * s], sub, size::SMALL,
                        if *enabled { alpha(c.dim, 0.85) } else { alpha(c.faint, 0.7) });
                }
                if item.values.modified && item.values.resettable {
                    // Changed from the default.
                    let y = if sub.is_empty() { lb[1] + lb[3] * 0.5 } else { lb[1] + 14.5 * s };
                    p.dot([b[0] + 9.0 * s, y], 2.6 * s, c.amber);
                }
                if warm {
                    // Staged or previewed controls read in the warm accent.
                    let saved = p.c;
                    p.c.cyan = c.amber;
                    draw_control(p, v, il, i, control, *enabled);
                    p.c = saved;
                } else {
                    draw_control(p, v, il, i, control, *enabled);
                }
            }
            ItemKind::Note { text, tone } => {
                p.text([b[0] + 18.0 * s, b[1], b[2] - 36.0 * s, b[3]], text, size::SMALL + 0.5, c.tone(*tone));
            }
            ItemKind::Buttons(buttons) => {
                for (k, (bb, button)) in il.parts.iter().zip(buttons).enumerate() {
                    let hot = v.hover == Some(Hit::Button(i, k));
                    neon_button(p, *bb, &button.label, button.primary, button.enabled, hot);
                }
            }
            ItemKind::Progress { fraction, text } => {
                p.text([b[0] + 18.0 * s, b[1] + 3.0 * s, b[2] - 36.0 * s, 20.0 * s], text, size::SMALL, c.dim);
                if let Some(track) = il.parts.first().copied() {
                    p.fill(track, c.field);
                    let f = fraction.clamp(0.0, 1.0);
                    p.hgradient([track[0], track[1], track[2] * f, track[3]], c.cyan, mix(c.cyan, c.magenta, f));
                }
            }
            ItemKind::Crosshairs { tiles, selected, base, line_width } => {
                for (k, (tb, &style)) in il.parts.iter().zip(tiles).enumerate() {
                    let sel = *selected == Some(k);
                    let tile_hot = v.hover == Some(Hit::Segment(i, k));
                    p.fill(*tb, c.field);
                    if sel {
                        p.fill(inset(*tb, -2.0 * s, -2.0 * s), alpha(c.cyan, 0.22));
                        p.fill(*tb, mix(c.field, c.cyan, 0.12));
                    }
                    p.outline(*tb, if sel { (2.0 * s).max(1.0) } else { 1.0 },
                        if sel { c.cyan } else if tile_hot { alpha(c.cyan, 0.6) } else { alpha(c.faint, 0.4) });
                    let sample = crate::ui::CrosshairSettings { style, size: 40.0, ..*base };
                    p.crosshair(*tb, sample, *line_width);
                }
            }
            ItemKind::TextArea { field, hint, .. } => {
                if let Some(bx) = il.parts.first().copied() {
                    draw_text_area(p, bx, field, hint, v.hover == Some(Hit::Text(i)));
                }
            }

            ItemKind::Result { label, path, preview } => {
                if hot {
                    p.hgradient(b, alpha(c.cyan, 0.085), alpha(c.cyan, 0.015));
                    p.fill([b[0], b[1] + 8.0 * s, 2.0 * s, b[3] - 16.0 * s], c.cyan);
                }
                p.fill([b[0] + 14.0 * s, b[1] + b[3] - 1.0, b[2] - 14.0 * s, 1.0], alpha(c.faint, 0.16));
                p.text([b[0] + 14.0 * s, b[1] + 5.0 * s, b[2] - 28.0 * s, 21.0 * s], label, ROW_TEXT,
                    if hot { c.bright } else { c.text });
                let path_w = spaced(p, [b[0] + 14.0 * s, b[1] + 27.0 * s, b[2], 18.0 * s], path, size::MICRO,
                    alpha(c.cyan, 0.85), 1.2 * s);
                if !preview.is_empty() {
                    let x = b[0] + 14.0 * s + path_w + 14.0 * s;
                    p.text([x, b[1] + 27.0 * s, (b[0] + b[2] - x - 14.0 * s).max(0.0), 18.0 * s], preview,
                        size::SMALL, c.faint);
                }
            }
        }
    }

    draw_lock_spans(p, v, l);
    draw_scrollbar(p, v, l);
}

/// The padlock shared by consecutive slider rows: a bracket over their
/// visible part with the padlock at its middle.
fn draw_lock_spans(p: &mut Painter, v: &SettingsView, l: &Layout) {
    let s = p.scale;
    for (first, item) in v.items.iter().enumerate() {
        let ItemKind::Row { control: Control::Slider { lock: Some(locked), span: Some((0, rows)), .. }, enabled, .. }
            = &item.kind else { continue };
        let group = first..first + usize::from(*rows);
        let shown: Vec<(usize, Bounds)> = group.clone()
            .filter_map(|i| l.items.get(i).filter(|il| il.visible).and_then(|il| Some((i, *il.parts.get(2)?))))
            .collect();
        let (Some(&(top_row, top)), Some(&(bottom_row, bottom))) = (shown.first(), shown.last()) else { continue };
        let (top_y, bottom_y) = (top[1] + top[3] * 0.5, bottom[1] + bottom[3] * 0.5);
        let middle = (top_y + bottom_y) * 0.5;
        let hot = matches!(v.hover, Some(Hit::Lock(i)) if group.contains(&i));
        let x = top[0] + 2.0 * s;
        let color = if !*enabled { alpha(p.c.faint, 0.5) } else if *locked { alpha(p.c.cyan, 0.6) }
            else { alpha(p.c.dim, 0.6) };
        p.fill([x, top_y, 1.5 * s, bottom_y - top_y], color);
        if top_row == first {
            p.fill([x - 5.0 * s, top_y, 5.0 * s, 1.5 * s], color);
        }
        if bottom_row + 1 == group.end {
            p.fill([x - 5.0 * s, bottom_y - 1.5 * s, 6.5 * s, 1.5 * s], color);
        }
        padlock(p, [top[0] + 4.0 * s, middle - 12.0 * s, top[2] - 4.0 * s, 24.0 * s], *locked, *enabled, hot);
    }
}

pub fn scrollbar(v: &SettingsView, l: &Layout) -> Option<super::kit::Scrollbar> {
    let s = l.scale;
    let [x, y, w, h] = l.list;
    let track = [x + w + 14.0 * s, y, 3.0 * s, h];
    let thumb = (h * h / (h + l.max_scroll)).max(24.0 * s);
    super::kit::Scrollbar::new(track, thumb, v.scroll, l.max_scroll)
}

fn draw_scrollbar(p: &mut Painter, v: &SettingsView, l: &Layout) {
    if let Some(bar) = scrollbar(v, l) {
        p.fill(bar.track, alpha(p.c.faint, 0.18));
        p.fill(bar.thumb, alpha(p.c.cyan, 0.7));
    }
}

fn draw_control(p: &mut Painter, v: &SettingsView, il: &ItemLayout, i: usize, control: &Control, enabled: bool) {
    let c = p.c;
    let s = p.scale;
    let b = il.control;
    match control {
        Control::Switch(on) => {
            let Some(t) = il.parts.first().copied() else { return };
            let hot = enabled && v.hover == Some(Hit::Switch(i));
            let state = if *on { "ON" } else { "OFF" };
            spaced(p, [t[0] - 46.0 * s, b[1], 40.0 * s, b[3]], state, size::MICRO,
                if !enabled { alpha(c.faint, 0.6) } else if *on { c.cyan } else { c.faint }, 1.2 * s);
            if *on && enabled {
                p.capsule(inset(t, -3.0 * s, -3.0 * s), alpha(c.cyan, if hot { 0.20 } else { 0.12 }));
            }
            let rim = if !enabled { alpha(c.faint, 0.25) } else if *on { alpha(c.cyan, 0.9) }
                else if hot { alpha(c.cyan, 0.5) } else { alpha(c.faint, 0.55) };
            p.capsule(inset(t, -1.0, -1.0), rim);
            p.capsule(t, if *on && enabled { mix(c.field, c.cyan, 0.38) } else { c.field });
            let r = t[3] * 0.5 - 4.0 * s;
            let kx = if *on { t[0] + t[2] - t[3] * 0.5 } else { t[0] + t[3] * 0.5 };
            let ky = t[1] + t[3] * 0.5;
            if *on && enabled {
                p.dot([kx, ky], r + 3.0 * s, alpha(c.bright, 0.25));
                p.dot([kx, ky], r, c.bright);
            } else {
                p.dot([kx, ky], r, if enabled { c.dim } else { alpha(c.faint, 0.5) });
            }
        }
        Control::Segmented { options, selected } => {
            p.fill(b, c.field);
            p.outline(b, 1.0, alpha(c.faint, if enabled { 0.45 } else { 0.25 }));
            for (k, (part, option)) in il.parts.iter().zip(options).enumerate() {
                let sel = k == *selected;
                let hot = enabled && v.hover == Some(Hit::Segment(i, k));
                if sel {
                    p.fill(inset(*part, 2.0 * s, 2.0 * s), alpha(c.cyan, if enabled { 0.20 } else { 0.08 }));
                    p.fill([part[0] + 2.0 * s, part[1] + part[3] - 4.0 * s, part[2] - 4.0 * s, 2.0 * s],
                        if enabled { c.cyan } else { alpha(c.cyan, 0.4) });
                } else if hot {
                    p.fill(inset(*part, 2.0 * s, 2.0 * s), alpha(c.cyan, 0.08));
                }
                if k > 0 && !sel && *selected != k - 1 {
                    p.fill([part[0], part[1] + 8.0 * s, 1.0, part[3] - 16.0 * s], alpha(c.faint, 0.4));
                }
                let color = if !enabled { c.faint } else if sel { c.bright } else if hot { c.text } else { c.dim };
                p.text_center(inset(*part, 4.0 * s, 0.0), option, size::SMALL, color);
            }
        }
        Control::Dropdown { options, selected } => {
            let open = v.open == Some(i);
            let hot = enabled && (open || v.hover == Some(Hit::Dropdown(i)));
            p.fill(b, c.field);
            p.outline(b, 1.0, if hot { alpha(c.cyan, 0.6) } else { alpha(c.faint, 0.45) });
            let value = options.get(*selected).map_or("Custom", String::as_str);
            p.text([b[0] + 12.0 * s, b[1], b[2] - 44.0 * s, b[3]], value, ROW_TEXT - 0.5,
                if !enabled { c.faint } else if hot { c.bright } else { c.text });
            chevron(p, [b[0] + b[2] - 18.0 * s, b[1] + b[3] * 0.5], open, if hot { c.cyan } else { c.dim });
            if open {
                p.fill([b[0], b[1] + b[3] - 2.0 * s, b[2], 2.0 * s], c.cyan);
            }
        }
        Control::Slider { fraction, text, lock, span, stop } => {
            let (Some(track), Some(value)) = (il.parts.first().copied(), il.parts.get(1).copied()) else { return };
            if let (Some(locked), Some(rect), None) = (*lock, il.parts.get(2).copied(), *span) {
                padlock(p, rect, locked, enabled, v.hover == Some(Hit::Lock(i)));
            }
            // A locked slider looks idle but still answers: using it unlocks it.
            let usable = enabled;
            let enabled = enabled && *lock != Some(true);
            let active = usable && (v.drag == Some(i) || v.hover == Some(Hit::Slider(i)));
            let f = fraction.clamp(0.0, 1.0);
            p.fill(track, c.field);
            p.outline(inset(track, -1.0, -1.0), 1.0, alpha(c.faint, 0.35));
            if enabled {
                p.hgradient([track[0], track[1], track[2] * f, track[3]], alpha(c.cyan, 0.45), c.cyan);
            }
            if let Some(stop) = *stop {
                let x = track[0] + track[2] * stop;
                p.fill([x - 1.0 * s, track[1] - 4.0 * s, 2.0 * s, track[3] + 8.0 * s],
                    if enabled { alpha(c.cyan, 0.8) } else { alpha(c.faint, 0.5) });
            }
            let knob = [track[0] + track[2] * f, track[1] + track[3] * 0.5];
            if active {
                p.dot(knob, 12.0 * s, alpha(c.cyan, 0.18));
            }
            p.dot(knob, 7.5 * s, if enabled { c.bright } else { c.faint });
            p.dot(knob, 3.0 * s, if enabled { c.cyan } else { c.field });
            match v.number_edit.as_ref().filter(|(at, _)| *at == i) {
                Some((_, field)) => p.number_field(value, field, size::SMALL + 0.5),
                None => {
                    let typing = usable && v.hover == Some(Hit::Value(i));
                    p.fill(value, alpha(c.field, 0.7));
                    p.outline(value, 1.0, if typing { alpha(c.cyan, 0.6) } else { alpha(c.faint, 0.3) });
                    p.text_center(value, text, size::SMALL + 0.5, if active || typing { c.bright } else { c.text });
                }
            }
        }
        Control::Status { text, tone } => {
            p.text_right(b, text, size::SMALL + 0.5, c.tone(*tone));
        }
        Control::Text { field, hint, action } => {
            if let Some(fb) = il.parts.first().copied() {
                p.field(fb, field, hint, false);
            }
            if let (Some(label), Some(ab)) = (action, il.parts.get(1).copied()) {
                neon_button(p, ab, label, false, enabled, v.hover == Some(Hit::Button(i, 0)));
            }
        }
        Control::Color { rgb, lock, .. } => {
            if let (Some(locked), Some(rect)) = (*lock, il.parts.first().copied()) {
                padlock(p, rect, locked, enabled, v.hover == Some(Hit::Lock(i)));
            }
            let locked = *lock == Some(true);
            let enabled = enabled && !locked;
            let open = v.open == Some(i) && !locked;
            let hot = enabled && v.hover == Some(Hit::Dropdown(i));
            let text = if locked { "Map default".to_owned() } else { super::color_picker::hex(*rgb) };
            super::color_picker::draw_field(p, b, *rgb, &text, open, hot, enabled);
        }
        Control::Toggles { options, on } => {
            p.fill(b, c.field);
            p.outline(b, 1.0, alpha(c.faint, if enabled { 0.45 } else { 0.25 }));
            for (k, (part, option)) in il.parts.iter().zip(options).enumerate() {
                let lit = on.get(k).copied().unwrap_or(false);
                let hot = enabled && v.hover == Some(Hit::Segment(i, k));
                if lit {
                    p.fill(inset(*part, 2.0 * s, 2.0 * s), alpha(c.cyan, if enabled { 0.20 } else { 0.08 }));
                    p.fill([part[0] + 2.0 * s, part[1] + part[3] - 4.0 * s, part[2] - 4.0 * s, 2.0 * s],
                        if enabled { c.cyan } else { alpha(c.cyan, 0.4) });
                } else if hot {
                    p.fill(inset(*part, 2.0 * s, 2.0 * s), alpha(c.cyan, 0.08));
                }
                if k > 0 {
                    p.fill([part[0], part[1] + 8.0 * s, 1.0, part[3] - 16.0 * s], alpha(c.faint, 0.3));
                }
                let color = if !enabled { c.faint } else if lit { c.bright } else if hot { c.text } else { c.dim };
                p.text_center(inset(*part, 3.0 * s, 0.0), option, size::SMALL, color);
            }
        }
        Control::Action { label, primary, enabled: action_enabled } => {
            if let Some(ab) = il.parts.first().copied() {
                neon_button(p, ab, label, *primary, enabled && *action_enabled, v.hover == Some(Hit::Button(i, 0)));
            }
        }
        Control::Actions(buttons) => {
            for (k, (bb, button)) in il.parts.iter().zip(buttons).enumerate() {
                neon_button(p, *bb, &button.label, button.primary, enabled && button.enabled,
                    v.hover == Some(Hit::Button(i, k)));
            }
        }
    }
}

/// Word-wrapped byte ranges of `text` within `max` pixels; `\n` breaks.
fn wrap_ranges(p: &Painter, text: &str, size: f32, max: f32) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        let mut from = start;
        let mut last_space = None;
        for (offset, ch) in line.char_indices() {
            let at = start + offset;
            if ch == ' ' {
                last_space = Some(at);
            }
            let next = at + ch.len_utf8();
            if p.width(&text[from..next], size) > max {
                if let Some(space) = last_space.filter(|&space| space > from) {
                    out.push((from, space));
                    from = space + 1;
                } else if at > from {
                    out.push((from, at));
                    from = at;
                }
                last_space = None;
            }
        }
        out.push((from, end));
        start = end + 1;
    }
    out
}

fn draw_text_area(p: &mut Painter, b: Bounds, field: &FieldView, hint: &str, hot: bool) {
    let c = p.c;
    let s = p.scale;
    let focused = field.caret.is_some();
    p.fill(b, c.field);
    p.outline(b, 1.0, if focused { alpha(c.cyan, 0.45) } else if hot { alpha(c.cyan, 0.25) } else { alpha(c.faint, 0.40) });
    let inner = inset(b, 10.0 * s, 8.0 * s);
    let line_h = TEXT_LINE * s;
    let size = size::SMALL + 0.5;
    if field.text.is_empty() {
        p.text([inner[0], inner[1], inner[2], line_h], hint, size, c.faint);
        if focused {
            p.fill([inner[0], inner[1] + 3.0 * s, 2.0 * s, line_h - 6.0 * s], c.amber);
        }
        return;
    }
    let ranges = wrap_ranges(p, &field.text, size, inner[2]);
    let visible = ((inner[3] / line_h).floor() as usize).max(1);
    let caret = field.caret.unwrap_or(0).min(field.text.len());
    let caret_line = ranges.iter().rposition(|&(from, _)| from <= caret).unwrap_or(0);
    let first = if focused { (caret_line + 1).saturating_sub(visible) } else { 0 };
    if field.all_selected {
        p.fill(inner, alpha(c.cyan, 0.12));
    }
    for (row, &(from, to)) in ranges.iter().enumerate().skip(first).take(visible) {
        let y = inner[1] + (row - first) as f32 * line_h;
        p.text([inner[0], y, inner[2], line_h], &field.text[from..to], size, c.bright);
        if focused && !field.all_selected && row == caret_line {
            let x = inner[0] + p.width(&field.text[from..caret.clamp(from, to)], size);
            p.fill([x, y + 3.0 * s, 2.0 * s, line_h - 6.0 * s], c.amber);
        }
    }
    if focused {
        p.fill([b[0], b[1] + b[3] - 2.0 * s, b[2], 2.0 * s], c.cyan);
    }
}

enum HoveredValue<'a> {
    Label(&'a str),
    Toggle(&'a str, bool),
    Swatch([f32; 3]),
}

fn hovered_value(item: &Item, i: usize, hover: Hit) -> Option<HoveredValue<'_>> {
    let ItemKind::Row { control, .. } = &item.kind else { return None };
    if hover.item() != Some(i) {
        return None;
    }
    match (control, hover) {
        (Control::Segmented { options, .. }, Hit::Segment(_, k))
        | (Control::Dropdown { options, .. }, Hit::Option(_, k)) => {
            options.get(k).map(|label| HoveredValue::Label(label))
        }
        (Control::Toggles { options, on }, Hit::Segment(_, k)) => {
            options.get(k).zip(on.get(k)).map(|(label, &on)| HoveredValue::Toggle(label, on))
        }
        (Control::Color { presets, .. }, Hit::Option(_, k)) => {
            presets.get(k).copied().map(HoveredValue::Swatch)
        }
        (_, Hit::Switch(_) | Hit::Dropdown(_) | Hit::Slider(_) | Hit::Value(_) | Hit::Lock(_) | Hit::Text(_) | Hit::Picker(..))
            if !item.values.current.is_empty() => Some(HoveredValue::Label(&item.values.current)),
        _ => None,
    }
}

/// Identify an option's clause when the help explicitly introduces it by name.
fn option_help_range(help: &str, label: &str) -> Option<Range<usize>> {
    if label.is_empty() {
        return None;
    }
    // Numbered choices such as "1 Lowest" are introduced by number in the help.
    let label = label.split_once(' ')
        .filter(|(number, _)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .map_or(label, |(number, _)| number);
    let mut offset = 0;
    for clause in help.split_inclusive(". ").flat_map(|sentence| sentence.split_inclusive("; ")) {
        let text = clause.trim_start();
        let start = offset + clause.len() - text.len();
        offset += clause.len();
        if text.get(..label.len()).is_some_and(|prefix| prefix.eq_ignore_ascii_case(label))
            && text[label.len()..].chars().next().is_none_or(|c| c.is_whitespace() || matches!(c, ':' | ',' | '.'))
        {
            return Some(start..start + text.trim_end().len());
        }
    }
    None
}

/// Keep the paragraph wrapped while emphasizing just the matching clause.
fn draw_option_help(p: &mut Painter, b: Bounds, help: &str, highlight: Range<usize>) -> f32 {
    let c = p.c;
    let [x, mut y, width, height] = b;
    let bottom = y + height;
    let size = size::BODY + 0.5;
    let line_h = p.px(size) * 1.45;
    for (start, end) in wrap_ranges(p, help, size, width) {
        if y + line_h > bottom {
            break;
        }
        let from = highlight.start.clamp(start, end);
        let to = highlight.end.clamp(start, end);
        let mut left = x;
        for (text, color) in [(&help[start..from], c.dim), (&help[from..to], c.cyan), (&help[to..end], c.dim)] {
            p.text([left, y, x + width - left, line_h], text, size, color);
            left += p.width(text, size);
        }
        y += line_h;
    }
    y
}

fn cost_color(p: &Painter, cost: Cost) -> Rgba {
    match cost.level {
        CostLevel::Low => alpha(p.c.cyan, 0.75),
        CostLevel::Medium => p.c.text,
        CostLevel::High => p.c.magenta,
    }
}

/// "High GPU cost · needs map reload" after a row's name, as far as it fits:
/// the detail column always has both.
fn draw_cost_tag(p: &mut Painter, b: Bounds, label: &str, values: &ItemValues, enabled: bool) {
    let s = p.scale;
    let mut x = b[0] + p.width(label, ROW_TEXT) + 14.0 * s;
    let right = b[0] + b[2];
    let dim = if enabled { 0.9 } else { 0.45 };
    if let Some(cost) = values.cost {
        let text = format!("{} GPU cost", cost.name());
        let width = p.width(&text, size::MICRO);
        if x + width > right {
            return;
        }
        let color = cost_color(p, cost);
        p.text([x, b[1], width + 2.0 * s, b[3]], &text, size::MICRO, alpha(color, color[3] * dim));
        x += width + 12.0 * s;
    }
    let text = values.reload.label();
    let width = p.width(text, size::MICRO);
    if !text.is_empty() && x + width <= right {
        p.text([x, b[1], width + 2.0 * s, b[3]], text, size::MICRO, alpha(p.c.dim, dim));
    }
}

fn draw_detail(p: &mut Painter, v: &SettingsView, l: &Layout, d: Bounds) {
    let c = p.c;
    let s = p.scale;
    p.fill(d, [0.0, 0.0, 0.01, 0.22]);
    p.fill([d[0], d[1], 1.0, d[3]], alpha(c.cyan, 0.10));
    let x = d[0] + DETAIL_PAD * s;
    let max = d[2] - 2.0 * DETAIL_PAD * s;
    let bottom = d[1] + d[3] - 20.0 * s;
    let kicker = [x, d[1] + 30.0 * s, max, 16.0 * s];

    let focused = v.focus.and_then(|i| v.items.get(i).map(|item| (i, item)));
    let Some((i, item)) = focused.filter(|(_, item)| matches!(item.kind, ItemKind::Row { .. } | ItemKind::Result { .. })) else {
        // Overview: the page and its sections.
        spaced(p, kicker, "OVERVIEW", size::MICRO, alpha(c.cyan, 0.8), 2.0 * s);
        p.text([x, d[1] + DETAIL_LABEL_Y * s, max, 26.0 * s], &v.title, size::PANE + 2.0, c.bright);
        p.hgradient([x, d[1] + (DETAIL_LABEL_Y + 34.0) * s, 42.0 * s, 2.0 * s], c.magenta, alpha(c.magenta, 0.0));
        let mut y = lines(p, x, d[1] + (DETAIL_LABEL_Y + 50.0) * s, max, bottom, &v.summary,
            size::BODY + 0.5, c.dim, 1.45);
        y += 18.0 * s;
        let sections: Vec<&str> = v.items.iter().filter_map(|item| match &item.kind {
            ItemKind::Section(title) => Some(title.as_str()),
            _ => None,
        }).collect();
        if !sections.is_empty() && y + 24.0 * s < bottom {
            spaced(p, [x, y, max, 16.0 * s], "ON THIS PAGE", size::MICRO, alpha(c.faint, 0.9), 2.0 * s);
            y += 26.0 * s;
            for title in sections {
                if y + 24.0 * s > bottom {
                    break;
                }
                p.fill([x, y + 11.0 * s, 8.0 * s, 1.0], alpha(c.cyan, 0.6));
                p.text([x + 16.0 * s, y, max - 16.0 * s, 24.0 * s], title, size::BODY, c.text);
                y += 26.0 * s;
            }
        }
        return;
    };

    let label = match &item.kind {
        ItemKind::Row { label, .. } | ItemKind::Result { label, .. } => label.as_str(),
        _ => "",
    };
    let values = &item.values;
    let hovered = v.hover.and_then(|hit| hovered_value(item, i, hit));
    let (hovered_text, help_label, swatch) = match hovered {
        Some(HoveredValue::Label(label)) => (Some(Cow::Borrowed(label)), Some(label), None),
        Some(HoveredValue::Toggle(label, on)) => {
            let state = if on { "On" } else { "Off" };
            (Some(Cow::Owned(format!("{label} · {state}"))), Some(label), None)
        }
        Some(HoveredValue::Swatch(rgb)) => (Some(Cow::Owned(super::color_picker::hex(rgb))), None, Some(rgb)),
        None => (None, None, None),
    };
    let current_hot = hovered_text.as_deref() == Some(values.current.as_str());
    let default_hot = !current_hot && hovered_text.as_deref() == Some(values.default.as_str());
    if let Some(value) = hovered_text.as_deref().filter(|_| !current_hot && !default_hot) {
        spaced(p, kicker, "HOVERED", size::MICRO, c.cyan, 1.6 * s);
        let mut left = x + 76.0 * s;
        if let Some([r, g, b]) = swatch {
            let bounds = [left, kicker[1] + 2.0 * s, 12.0 * s, 12.0 * s];
            p.fill(bounds, [r, g, b, 1.0]);
            p.outline(bounds, 1.0, alpha(c.bright, 0.45));
            left += 20.0 * s;
        }
        p.text([left, kicker[1], x + max - left, kicker[3]], value, size::BODY, c.bright);
    } else {
        spaced(p, kicker, "SETTING", size::MICRO, alpha(c.cyan, 0.8), 2.0 * s);
    }
    p.text([x, d[1] + DETAIL_LABEL_Y * s, max, 26.0 * s], label, size::PANE + 2.0, c.bright);
    p.hgradient([x, d[1] + (DETAIL_LABEL_Y + 34.0) * s, 42.0 * s, 2.0 * s], c.magenta, alpha(c.magenta, 0.0));

    let mut y = d[1] + DETAIL_VALUES_Y * s;
    if !values.current.is_empty() {
        for (caption, value, color, hot) in [
            ("CURRENT", values.current.as_str(), if values.modified { c.amber } else { c.bright }, current_hot),
            ("DEFAULT", values.default.as_str(), c.dim, default_hot),
        ] {
            if value.is_empty() {
                continue;
            }
            let caption_color = if hot { c.cyan } else { alpha(c.faint, 0.95) };
            spaced(p, [x, y, 80.0 * s, 22.0 * s], caption, size::MICRO, caption_color, 1.6 * s);
            p.text([x + 84.0 * s, y, max - 84.0 * s, 22.0 * s], value, size::BODY, if hot { c.cyan } else { color });
            y += 24.0 * s;
        }
    }
    if let Some(r) = l.reset {
        neon_button(p, r, "Reset to default", false, true, v.hover == Some(Hit::Reset));
        y = r[1] + r[3];
    }
    let basis = values.cost.map(|cost| {
        (format!("{} ({})", cost.name(), if cost.measured { "measured" } else { "estimate" }), cost_color(p, cost))
    });
    let reload = values.reload.label();
    if basis.is_some() || !reload.is_empty() {
        y += 10.0 * s;
        let reload = (!reload.is_empty()).then(|| {
            let mut text = reload.to_owned();
            text[..1].make_ascii_uppercase();
            (text, c.text)
        });
        for (caption, value) in [("GPU COST", basis), ("APPLYING", reload)] {
            let Some((value, color)) = value else { continue };
            spaced(p, [x, y, 80.0 * s, 22.0 * s], caption, size::MICRO, alpha(c.faint, 0.95), 1.6 * s);
            p.text([x + 84.0 * s, y, max - 84.0 * s, 22.0 * s], &value, size::BODY, color);
            y += 24.0 * s;
        }
    }
    if let Some(target) = &values.preview {
        y += 14.0 * s;
        spaced(p, [x, y, max, 18.0 * s], "PRESET PREVIEW", size::MICRO, c.amber, 1.6 * s);
        y += 20.0 * s;
        let text = if target.is_empty() { "The hovered preset changes this setting.".to_owned() }
            else { format!("The hovered preset sets this to {target}.") };
        y = lines(p, x, y, max, bottom, &text, size::SMALL, alpha(c.amber, 0.8), 1.4);
    }
    if values.pending {
        y += 14.0 * s;
        spaced(p, [x, y, max, 18.0 * s], "PENDING APPLY", size::MICRO, c.amber, 1.6 * s);
        y += 20.0 * s;
        y = lines(p, x, y, max, bottom, &v.pending_note, size::SMALL, alpha(c.amber, 0.8), 1.4);
    }
    y += 20.0 * s;
    if let Some(highlight) = help_label.and_then(|label| option_help_range(&item.help, label)) {
        y = draw_option_help(p, [x, y, max, bottom - y], &item.help, highlight) + 14.0 * s;
    } else if !item.help.is_empty() {
        y = lines(p, x, y, max, bottom, &item.help, size::BODY + 0.5, c.dim, 1.45) + 14.0 * s;
    }
    // A row that writes several cvars names them all, one chip each.
    for cvar in item.cvar.split_whitespace() {
        if y + 30.0 * s >= bottom { break; }
        let tw = p.width(cvar, size::SMALL);
        let chip = [x, y, tw + 22.0 * s, 26.0 * s];
        p.fill(chip, c.field);
        p.outline(chip, 1.0, alpha(c.amber, 0.35));
        p.text_center(chip, cvar, size::SMALL, c.amber);
        y += 32.0 * s;
    }
}

fn draw_preset_bar(p: &mut Painter, v: &SettingsView, bar: &PresetBar, (b, segments): &(Bounds, Vec<Bounds>)) {
    let c = p.c;
    let s = p.scale;
    p.fill(*b, [0.55, 0.75, 1.0, 0.028]);
    p.outline(*b, 1.0, alpha(c.cyan, 0.085));
    p.hgradient([b[0], b[1], b[2], 1.0], alpha(c.magenta, 0.45), alpha(c.magenta, 0.03));
    spaced(p, [b[0] + 18.0 * s, b[1], PRESET_CAPTION_W * s - 24.0 * s, b[3]], "QUALITY PRESET",
        size::SMALL, mix(c.cyan, c.bright, 0.25), 2.0 * s);
    let hovered = match v.hover { Some(Hit::Preset(k)) => Some(k), _ => None };
    for (k, (sb, label)) in segments.iter().zip(&bar.options).enumerate() {
        // The meter fills up to the chosen level; a previewed level fills
        // warm instead, so the change is visible before anything applies.
        let (lit, tone) = match bar.preview {
            Some(target) => (k <= target, c.amber),
            None => (bar.selected.is_some_and(|sel| k <= sel), c.cyan),
        };
        if lit {
            p.vgradient(*sb, alpha(tone, 0.50), alpha(tone, 0.28));
        } else {
            p.fill(*sb, c.field);
        }
        let current = bar.selected == Some(k);
        if current || hovered == Some(k) {
            p.outline(*sb, 1.0, if hovered == Some(k) { c.bright } else { alpha(c.cyan, 0.9) });
        }
        p.text_center(*sb, label, size::SMALL, if lit { c.bright } else { c.dim });
    }
    // The lit levels already name the preset; only "Custom" (nothing lit)
    // needs words.
    if bar.preview.is_none() && bar.selected.is_none() {
        let readout_x = segments.last().map_or(b[0], |last| last[0] + last[2]) + 14.0 * s;
        p.text([readout_x, b[1], b[0] + b[2] - readout_x - 8.0 * s, b[3]], "Custom", ROW_TEXT, c.dim);
    }
}

fn draw_dialog(p: &mut Painter, v: &SettingsView, d: &DialogView, (b, buttons): &(Bounds, Vec<Bounds>)) {
    let c = p.c;
    let s = p.scale;
    p.fill([b[0] + 6.0 * s, b[1] + 8.0 * s, b[2], b[3]], [0.0, 0.0, 0.0, 0.45]);
    p.fill(*b, c.body_top);
    p.outline(*b, 1.0, alpha(c.cyan, 0.55));
    p.hgradient([b[0], b[1], b[2], 2.0 * s], c.magenta, alpha(c.cyan, 0.2));
    let x = b[0] + 26.0 * s;
    let w = b[2] - 52.0 * s;
    spaced(p, [x, b[1] + 18.0 * s, w, 22.0 * s], &d.title.to_uppercase(), size::SMALL, c.cyan, 2.0 * s);
    p.text([x, b[1] + 44.0 * s, w, 26.0 * s], &d.subtitle, size::PANE + 2.0, c.bright);
    let mut y = b[1] + 44.0 * s + 30.0 * s + 8.0 * s;
    for line in &d.lines {
        p.text([x, y, w, 22.0 * s], line, size::SMALL + 0.5, c.dim);
        y += 22.0 * s;
    }
    for (k, (bb, button)) in buttons.iter().zip(&d.buttons).enumerate() {
        neon_button(p, *bb, &button.label, button.primary, button.enabled, v.hover == Some(Hit::Dialog(k)));
    }
}

fn draw_popup(p: &mut Painter, v: &SettingsView, l: &Layout) {
    let Some((i, pb, rows)) = &l.popup else { return };
    let Some(ItemKind::Row { control, .. }) = v.items.get(*i).map(|it| &it.kind) else { return };
    let c = p.c;
    let s = p.scale;
    p.fill([pb[0] + 6.0 * s, pb[1] + 8.0 * s, pb[2], pb[3]], [0.0, 0.0, 0.0, 0.40]);
    p.fill(inset(*pb, -1.0, -1.0), alpha(c.cyan, 0.55));
    p.fill(*pb, c.card);
    if let Control::Color { rgb, hsv, presets, .. } = control {
        let active = match v.picking {
            Some(part) => Some(part),
            None => match v.hover { Some(Hit::Picker(at, part)) if at == *i => Some(part), _ => None },
        };
        if let Some(pl) = picker_layout(l, v, *i) {
            super::color_picker::draw(p, &pl, *hsv, active);
        }
        let current = super::color_picker::hex(*rgb);
        for (k, (sb, preset)) in rows.iter().skip(1).zip(presets).enumerate() {
            if super::color_picker::hex(*preset) == current {
                p.outline(inset(*sb, -3.0 * s, -3.0 * s), (2.0 * s).max(1.0), c.bright);
            } else if v.hover == Some(Hit::Option(*i, k)) {
                p.outline(inset(*sb, -3.0 * s, -3.0 * s), 1.0, alpha(c.cyan, 0.8));
            }
            p.fill(*sb, [preset[0], preset[1], preset[2], 1.0]);
            p.outline(*sb, 1.0, [0.0, 0.0, 0.0, 0.5]);
        }
        return;
    }
    let Control::Dropdown { options, selected } = control else { return };
    for (k, (rb, option)) in rows.iter().zip(options).enumerate() {
        let sel = k == *selected;
        let hot = v.hover == Some(Hit::Option(*i, k));
        if hot {
            p.fill(*rb, alpha(c.cyan, 0.13));
        }
        if sel {
            p.fill([rb[0], rb[1] + 8.0 * s, 3.0 * s, rb[3] - 16.0 * s], c.cyan);
        }
        p.text([rb[0] + 14.0 * s, rb[1], rb[2] - 20.0 * s, rb[3]], option, ROW_TEXT - 0.5,
            if sel || hot { c.bright } else { c.text });
    }
}

fn draw_footer(p: &mut Painter, v: &SettingsView, l: &Layout, f: &FooterView, fb: Bounds) {
    let c = p.c;
    p.vgradient(fb, alpha(c.body_top, 0.80), alpha(c.body_top, 0.95));
    p.hgradient([l.card[0], fb[1], l.card[2], 1.0], alpha(c.cyan, 0.25), alpha(c.cyan, 0.02));
    p.text([l.card[0], fb[1], l.card[2] * 0.6, fb[3]], &f.hint, size::SMALL,
        if f.warn { c.amber } else { c.faint });
    if let (Some((label, changes)), Some(ab)) = (&f.apply, l.apply) {
        neon_button(p, ab, label, true, true, v.hover == Some(Hit::Apply));
        if v.hover == Some(Hit::Apply) && !changes.is_empty() {
            let mut tips: Vec<(String, Tone)> = vec![(format!("{} pending video change{}", changes.len(),
                if changes.len() == 1 { "" } else { "s" }), Tone::Warning)];
            tips.extend(changes.iter().map(|line| (line.clone(), Tone::Dim)));
            p.tooltip(&tips);
        }
    }
    if let Some(db) = l.discard {
        neon_button(p, db, DISCARD_LABEL, false, true, v.hover == Some(Hit::Discard));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: ItemKind) -> Item {
        Item { kind, help: "Short summary. Longer detail.".into(), cvar: String::new(), values: ItemValues::default(), indent: 0 }
    }

    fn view() -> SettingsView {
        let row = |label: &str, control| item(ItemKind::Row { label: label.into(), control, enabled: true });
        SettingsView {
            tabs: vec!["GAME".into(), "VIDEO".into()],
            tab: 0,
            rail: vec!["Launch & updates".into(), "Gameplay".into()],
            rail_heads: Vec::new(),
            rail_selected: Some(0),
            preset_bar: None,
            dialog: None,
            title: "Launch & updates".into(),
            summary: String::new(),
            items: vec![
                item(ItemKind::Section("Startup".into())),
                row("Switch", Control::Switch(true)),
                row("Choice", Control::Segmented { options: vec!["Off".into(), "On".into()], selected: 0 }),
                row("Drop", Control::Dropdown { options: vec!["A".into(), "B".into(), "C".into()], selected: 1 }),
                row("Slide", Control::Slider { fraction: 0.5, text: "0.50".into(), lock: None, span: None, stop: None }),
                item(ItemKind::Buttons(vec![ButtonView { label: "Go".into(), primary: true, enabled: true }])),
            ],
            join: false,
            search: Some(FieldView::default()),
            scroll: 0.0,
            pointer: [0.0; 2],
            hover: None,
            focus: None,
            open: None,
            drag: None,
            selected: None,
            number_edit: None,
            picking: None,
            flash: None,
            reveal: 1.0,
            top: 80.0,
            bottom: 1000.0,
            header_sign: None,
            footer: None,
            pending_note: String::new(),
            packages: None,
            downloads: None,
        }
    }

    fn centre(b: Bounds) -> [f32; 2] {
        [b[0] + b[2] * 0.5, b[1] + b[3] * 0.5]
    }

    #[test]
    fn controls_hit_where_they_are_drawn() {
        let v = view();
        let l = layout(&v, 1920, 1080);
        assert_eq!(hit(&l, &v, centre(l.tabs[1])), Some(Hit::Tab(1)));
        assert_eq!(hit(&l, &v, centre(l.rail_items[1])), Some(Hit::Rail(1)));
        assert_eq!(hit(&l, &v, centre(l.search.unwrap())), Some(Hit::Search));
        assert_eq!(hit(&l, &v, centre(l.items[1].parts[0])), Some(Hit::Switch(1)));
        assert_eq!(hit(&l, &v, centre(l.items[2].parts[1])), Some(Hit::Segment(2, 1)));
        assert_eq!(hit(&l, &v, centre(l.items[3].control)), Some(Hit::Dropdown(3)));
        assert_eq!(hit(&l, &v, centre(l.items[4].parts[0])), Some(Hit::Slider(4)));
        assert_eq!(hit(&l, &v, centre(l.items[5].parts[0])), Some(Hit::Button(5, 0)));
        assert_eq!(hit(&l, &v, [5.0, 5.0]), None);
        // Controls share one right edge, and the section's rows sit in one group.
        let right = |b: Bounds| b[0] + b[2];
        let edge = right(l.items[3].control);
        assert!((right(l.items[1].parts[0]) - edge).abs() < 0.01);
        assert!((right(l.items[5].parts[0]) - edge).abs() < 0.01);
        assert_eq!(l.groups.len(), 1);
        assert!(l.groups[0][1] <= l.items[1].bounds[1]);
        // The card hugs short pages.
        assert!(l.card[1] + l.card[3] < 1000.0 - 18.0 * l.scale - 1.0);
    }

    #[test]
    fn reset_only_for_modified_resettable_focus() {
        let mut v = view();
        v.focus = Some(1);
        assert!(layout(&v, 1920, 1080).reset.is_none());
        v.items[1].values = ItemValues { current: "On".into(), default: "Off".into(), modified: true, resettable: true, ..Default::default() };
        let l = layout(&v, 1920, 1080);
        assert_eq!(hit(&l, &v, centre(l.reset.unwrap())), Some(Hit::Reset));
    }

    #[test]
    fn open_list_takes_priority_and_card_stays_inside_screen() {
        let mut v = view();
        v.open = Some(3);
        let l = layout(&v, 1280, 720);
        let (_, pb, rows) = l.popup.clone().unwrap();
        assert_eq!(hit(&l, &v, centre(rows[2])), Some(Hit::Option(3, 2)));
        assert!(inside(&l, centre(pb)));
        assert!(l.card[0] + l.card[2] <= 1280.0 && l.card[1] + l.card[3] <= 720.0);
    }
}
