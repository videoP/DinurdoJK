//! Native Servers page (main menu and in game): server table, inspector,
//! column filters, master list and the row context menu. Taffy computes every
//! rectangle; drawing (`build`) and the app's winit hit testing (`hit`) use the
//! same `layout`, so the two cannot disagree. No egui.
use super::flex::{self, Bounds, Container, Flex};
use super::kit::{alpha, inset, mix, size, FieldView, Painter};
use super::settings_page::{sign_text, NeonLabel, HEADER_GAS};
use super::{UiSnapshot, UiVertex};
use taffy::prelude::AlignItems;

pub const COLUMNS: usize = 7;
pub const HEADERS: [&str; COLUMNS] = ["NAME", "MAP", "MOD", "MODE", "PLAYERS", "PING", "LAST VISITED"];
pub const PROTOCOLS: [&str; 3] = ["JKA", "JK2 1.02", "JK2 1.04"];
pub const SOURCES: [&str; 3] = ["INTERNET", "LAN", "FAVORITES"];

const HEADER_H: f32 = 36.0;
const ROW_H: f32 = 42.0;
const TITLE_GAS: [f32; 3] = [1.0, 0.24, 0.56];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PingTone {
    #[default]
    None,
    Good,
    Fair,
    Slow,
    Bad,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerRowView {
    /// Hostname with JKA colour codes.
    pub name: String,
    pub locked: bool,
    pub favorite: bool,
    pub map: String,
    pub mod_name: String,
    pub mode: String,
    pub players: String,
    pub full: bool,
    pub ping: String,
    pub ping_tone: PingTone,
    pub visited: String,
    pub selected: bool,
    pub autojoin: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetailView {
    pub hostname: String,
    pub address: String,
    pub lines: Vec<String>,
    /// The server password field, for servers that require one.
    pub password: Option<FieldView>,
    /// (label, primary).
    pub buttons: Vec<(String, bool)>,
    pub version: Option<String>,
    /// (ping, score, name) rows from the last getstatus.
    pub players: Vec<[String; 3]>,
    /// Shown instead of player rows.
    pub player_note: String,
    pub player_scroll: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PopupItem {
    Heading(String),
    Field { field: FieldView, hint: String },
    Check { label: String, on: bool },
    Choice { label: String, selected: bool },
    Button(String),
    /// A line of text; JKA colour codes are honoured.
    Note(String),
    /// A master slot: enable box, cvar name, address field and origin tag.
    Master { on: bool, label: String, field: FieldView, hint: String, tag: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PopupView {
    /// Top-left in physical pixels (kept on screen by the layout).
    pub anchor: [f32; 2],
    /// Nominal width (scaled like every other size).
    pub width: f32,
    pub items: Vec<PopupItem>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerBrowserView {
    /// Header bottom and footer top owned by the surrounding menu chrome.
    pub top: f32,
    pub bottom: f32,
    /// Main-menu page: neon header sign, no footer strip.
    pub frontend: bool,
    pub pointer: [f32; 2],
    pub protocol: usize,
    pub source: usize,
    pub masters: String,
    pub refreshing: bool,
    pub heading: String,
    pub status: String,
    pub sort: usize,
    pub ascending: bool,
    /// Columns with an active filter.
    pub filtered: [bool; COLUMNS],
    /// The visible window of rows, starting at `first`.
    pub rows: Vec<ServerRowView>,
    pub first: usize,
    pub total: usize,
    pub direct: FieldView,
    pub detail: Option<DetailView>,
    pub popup: Option<PopupView>,
    /// In-game footer hint.
    pub footer: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Main,
    /// A master slot's enable box.
    Check,
    /// A field's clear ("x") box.
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Protocol(usize),
    Source(usize),
    Masters,
    RestoreFilters,
    Refresh,
    Sort(usize),
    Filter(usize),
    /// Absolute index into the filtered list.
    Row(usize),
    Direct,
    DirectClear,
    DirectConnect,
    Password,
    PasswordClear,
    DetailButton(usize),
    Popup(usize, Part),
    /// Inside the popup but on no item.
    PopupBody,
    List,
    Detail,
    Page,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub scale: f32,
    pub frame: Bounds,
    pub title: Bounds,
    pub protocols: [Bounds; 3],
    pub list: Bounds,
    pub detail: Bounds,
    pub sources: [Bounds; 3],
    pub masters: Bounds,
    pub restore: Bounds,
    pub refresh: Bounds,
    pub heading: Bounds,
    pub header: Bounds,
    /// (x, width) of each column inside `header` and every row.
    pub columns: [(f32, f32); COLUMNS],
    pub rows: Bounds,
    pub visible: usize,
    pub direct_label: Bounds,
    pub direct: Bounds,
    pub connect: Bounds,
    pub footer: Option<Bounds>,
    pub inspector: Inspector,
    pub popup: Option<PopupLayout>,
}

#[derive(Clone, Debug, Default)]
pub struct Inspector {
    pub hostname: Bounds,
    pub address: Bounds,
    pub lines: Vec<Bounds>,
    pub password_label: Bounds,
    pub password: Option<Bounds>,
    pub buttons: Vec<Bounds>,
    pub players_title: Bounds,
    pub version: Option<Bounds>,
    pub players: Bounds,
    pub player_visible: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PopupLayout {
    pub frame: Bounds,
    pub items: Vec<Bounds>,
    /// Enable box of master rows.
    pub checks: Vec<Option<Bounds>>,
}

fn cell(row: Bounds, column: (f32, f32)) -> Bounds {
    [row[0] + column.0, row[1], column.1, row[3]]
}

/// Name grows; the data columns use compact responsive widths that shrink
/// before NAME is squeezed. The same columns serve the header and every row.
fn columns(width: f32, s: f32) -> [(f32, f32); COLUMNS] {
    let width = (width - 10.0 * s).max(1.0);
    let compact = width < 1000.0 * s;
    let nominal: [f32; 6] = if compact {
        [102.0, 90.0, 77.0, 84.0, 64.0, 113.0]
    } else {
        [130.0, 121.0, 96.0, 91.0, 72.0, 129.0]
    };
    let total: f32 = nominal.iter().sum::<f32>() * s;
    let squeeze = ((width - 160.0 * s).max(1.0) / total).min(1.0);
    let mut flex = Flex::new();
    let name = flex.spring();
    let mut cells = vec![name];
    cells.extend(nominal.iter().map(|w| flex.leaf(w * s * squeeze, HEADER_H * s)));
    let row = flex.node(Container::row().width(width).height(HEADER_H * s), &cells);
    flex.compute(row, width, HEADER_H * s);
    let mut out = [(0.0, 0.0); COLUMNS];
    for (i, node) in cells.iter().enumerate() {
        let b = flex.bounds(*node);
        out[i] = (b[0], b[2]);
    }
    out
}

/// Split a row into `n` equal buttons separated by `gap`.
fn split(b: Bounds, n: usize, gap: f32, max_w: f32) -> Vec<Bounds> {
    if n == 0 {
        return Vec::new();
    }
    let w = ((b[2] - gap * (n - 1) as f32) / n as f32).min(max_w).max(1.0);
    (0..n).map(|k| [b[0] + k as f32 * (w + gap), b[1], w, b[3]]).collect()
}

fn popup_item_height(item: &PopupItem) -> f32 {
    match item {
        PopupItem::Heading(_) => 24.0,
        PopupItem::Field { .. } | PopupItem::Master { .. } => 30.0,
        PopupItem::Check { .. } | PopupItem::Choice { .. } => 26.0,
        PopupItem::Button(_) => 28.0,
        PopupItem::Note(_) => 22.0,
    }
}

/// Physical-pixel layout of the whole page.
pub fn layout(v: &ServerBrowserView, width: u32, height: u32) -> Layout {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let s = (h / 1125.0).max(0.5);
    let g = 28.0 * s;
    let frame_w = (w - 2.0 * g).min(1780.0 * s);
    let top = v.top + 10.0 * s;
    let bottom = v.bottom - 10.0 * s;
    let frame = [(w - frame_w) * 0.5, top, frame_w, (bottom - top).max(240.0 * s)];
    let inner = inset(frame, 18.0 * s, 14.0 * s);
    let title = [inner[0], inner[1], inner[2], 44.0 * s];
    let chip_w = 110.0 * s;
    let chip_h = 30.0 * s;
    let protocols = std::array::from_fn(|k| {
        let x = inner[0] + inner[2] - (3 - k) as f32 * (chip_w + 6.0 * s) + 6.0 * s;
        [x, title[1] + (title[3] - chip_h) * 0.5, chip_w, chip_h]
    });

    // Workspace: a dominant table and a secondary inspector, stacked when narrow.
    let ws = [inner[0], inner[1] + 52.0 * s, inner[2], (inner[3] - 52.0 * s).max(120.0 * s)];
    let stacked = ws[2] < 950.0 * s;
    let mut flex = Flex::new();
    let list = flex.spring();
    let detail = if stacked {
        flex.leaf(ws[2], (ws[3] * 0.34).clamp(200.0 * s, 330.0 * s))
    } else {
        flex.leaf((ws[2] * 0.26).clamp(320.0 * s, 430.0 * s), ws[3])
    };
    let container = if stacked { Container::column() } else { Container::row() };
    let root = flex.node(container.width(ws[2]).height(ws[3]).gap(14.0 * s).align(AlignItems::STRETCH), &[list, detail]);
    flex.compute(root, ws[2], ws[3]);
    let at = |b: Bounds| [b[0] + ws[0], b[1] + ws[1], b[2], b[3]];
    let list = at(flex.bounds(list));
    let detail = at(flex.bounds(detail));

    let li = inset(list, 12.0 * s, 10.0 * s);
    let bar = [li[0], li[1], li[2], 30.0 * s];
    let sources = std::array::from_fn(|k| [bar[0] + k as f32 * 112.0 * s, bar[1], 106.0 * s, bar[3]]);
    let masters = [bar[0] + 3.0 * 112.0 * s + 10.0 * s, bar[1], 190.0 * s, bar[3]];
    let restore = [masters[0] + masters[2] + 8.0 * s, bar[1], 170.0 * s, bar[3]];
    let refresh = [bar[0] + bar[2] - 110.0 * s, bar[1], 110.0 * s, bar[3]];
    let heading = [li[0], bar[1] + bar[3] + 8.0 * s, li[2], 28.0 * s];
    let header = [li[0], heading[1] + heading[3] + 6.0 * s, li[2], HEADER_H * s];
    let direct_row = [li[0], li[1] + li[3] - 32.0 * s, li[2], 32.0 * s];
    let rows_top = header[1] + header[3] + 2.0 * s;
    let rows = [li[0], rows_top, li[2], (direct_row[1] - 10.0 * s - rows_top).max(ROW_H * s)];
    let visible = ((rows[3] / (ROW_H * s)).floor() as usize).max(1);
    let direct_label = [direct_row[0], direct_row[1], 140.0 * s, direct_row[3]];
    let connect = [direct_row[0] + direct_row[2] - 120.0 * s, direct_row[1], 120.0 * s, direct_row[3]];
    let direct_x = direct_label[0] + direct_label[2] + 8.0 * s;
    let direct = [direct_x, direct_row[1], (connect[0] - 10.0 * s - direct_x).clamp(60.0 * s, 460.0 * s), direct_row[3]];

    let footer = (!v.frontend).then(|| [0.0, v.bottom, w, (h - v.bottom).max(0.0)]);
    let inspector = v.detail.as_ref().map_or_else(Inspector::default, |d| inspector(inset(detail, 14.0 * s, 12.0 * s), d, s));
    let mut l = Layout {
        scale: s, frame, title, protocols, list, detail, sources, masters, restore, refresh, heading, header,
        columns: columns(header[2], s), rows, visible, direct_label, direct, connect, footer, inspector, popup: None,
    };
    l.popup = v.popup.as_ref().map(|p| popup_layout(p, s, w, h));
    l
}

fn inspector(b: Bounds, d: &DetailView, s: f32) -> Inspector {
    let mut y = b[1] + 34.0 * s;
    let hostname = [b[0], b[1], b[2], 30.0 * s];
    let address = [b[0], y, b[2], 20.0 * s];
    y += 28.0 * s;
    let lines = d.lines.iter().map(|_| {
        let line = [b[0], y, b[2], 22.0 * s];
        y += 22.0 * s;
        line
    }).collect();
    let mut password_label = [0.0; 4];
    let password = d.password.as_ref().map(|_| {
        y += 6.0 * s;
        password_label = [b[0], y, 96.0 * s, 30.0 * s];
        let field = [b[0] + 100.0 * s, y, (b[2] - 100.0 * s).min(260.0 * s), 30.0 * s];
        y += 30.0 * s;
        field
    });
    y += 10.0 * s;
    let buttons = split([b[0], y, b[2], 32.0 * s], d.buttons.len(), 8.0 * s, 170.0 * s);
    y += 46.0 * s;
    let players_title = [b[0], y, b[2], 28.0 * s];
    y += 32.0 * s;
    let version = d.version.as_ref().map(|_| {
        let v = [b[0], y, b[2], 20.0 * s];
        y += 22.0 * s;
        v
    });
    let players = [b[0], y, b[2], (b[1] + b[3] - y).max(0.0)];
    let player_visible = (players[3] / (24.0 * s)).floor().max(0.0) as usize;
    Inspector { hostname, address, lines, password_label, password, buttons, players_title, version, players, player_visible }
}

fn popup_layout(p: &PopupView, s: f32, w: f32, h: f32) -> PopupLayout {
    let pad = 10.0 * s;
    let gap = 4.0 * s;
    let width = (p.width * s).min(w - 8.0);
    let height = pad * 2.0 + p.items.iter().map(|i| popup_item_height(i) * s + gap).sum::<f32>() - gap;
    let x = p.anchor[0].min(w - width - 4.0).max(4.0);
    let y = if p.anchor[1] + height > h - 4.0 { (p.anchor[1] - height).max(4.0) } else { p.anchor[1] };
    let frame = [x, y, width, height];
    let mut cy = y + pad;
    let mut items = Vec::with_capacity(p.items.len());
    let mut checks = Vec::with_capacity(p.items.len());
    for item in &p.items {
        let ih = popup_item_height(item) * s;
        let b = [x + pad, cy, width - 2.0 * pad, ih];
        checks.push(matches!(item, PopupItem::Master { .. }).then(|| [b[0], b[1], 26.0 * s, ih]));
        items.push(b);
        cy += ih + gap;
    }
    PopupLayout { frame, items, checks }
}

/// Field rectangle of a master row (after the box and cvar label).
fn master_field(b: Bounds, s: f32) -> Bounds {
    let x = b[0] + 120.0 * s;
    [x, b[1], (b[0] + b[2] - 78.0 * s - x).max(40.0 * s), b[3]]
}

pub fn hit(l: &Layout, v: &ServerBrowserView, p: [f32; 2]) -> Option<Hit> {
    let on = |b: Bounds| flex::contains(b, p);
    let s = l.scale;
    if let (Some(pl), Some(popup)) = (&l.popup, &v.popup) {
        if !on(pl.frame) {
            return None;
        }
        for (k, (b, item)) in pl.items.iter().zip(&popup.items).enumerate() {
            if !on(*b) {
                continue;
            }
            return Some(match item {
                PopupItem::Master { field, .. } => {
                    let f = master_field(*b, s);
                    if pl.checks[k].is_some_and(on) {
                        Hit::Popup(k, Part::Check)
                    } else if !field.text.is_empty() && on(Painter::field_clear_rect(f, s)) {
                        Hit::Popup(k, Part::Clear)
                    } else {
                        Hit::Popup(k, Part::Main)
                    }
                }
                PopupItem::Field { field, .. } if !field.text.is_empty() && on(Painter::field_clear_rect(*b, s)) => {
                    Hit::Popup(k, Part::Clear)
                }
                _ => Hit::Popup(k, Part::Main),
            });
        }
        return Some(Hit::PopupBody);
    }
    if let Some(k) = l.protocols.iter().position(|b| on(*b)) {
        return Some(Hit::Protocol(k));
    }
    if on(l.list) {
        if let Some(k) = l.sources.iter().position(|b| on(*b)) {
            return Some(Hit::Source(k));
        }
        if on(l.masters) {
            return Some(Hit::Masters);
        }
        if on(l.restore) {
            return Some(Hit::RestoreFilters);
        }
        if on(l.refresh) {
            return Some(Hit::Refresh);
        }
        if on(l.header) {
            for (k, column) in l.columns.iter().enumerate() {
                let c = cell(l.header, *column);
                if on(c) {
                    let icon = [c[0] + c[2] - 24.0 * s, c[1], 24.0 * s, c[3]];
                    return Some(if on(icon) { Hit::Filter(k) } else { Hit::Sort(k) });
                }
            }
        }
        if on(l.rows) {
            let row = ((p[1] - l.rows[1]) / (ROW_H * s)).floor() as usize;
            if row < v.rows.len() && row < l.visible {
                return Some(Hit::Row(v.first + row));
            }
        }
        if on(l.direct) {
            return Some(if !v.direct.text.is_empty() && on(Painter::field_clear_rect(l.direct, s)) {
                Hit::DirectClear
            } else {
                Hit::Direct
            });
        }
        if on(l.connect) {
            return Some(Hit::DirectConnect);
        }
        return Some(Hit::List);
    }
    if on(l.detail) {
        let i = &l.inspector;
        if let (Some(b), Some(d)) = (i.password, v.detail.as_ref()) {
            if on(b) {
                let filled = d.password.as_ref().is_some_and(|f| !f.text.is_empty());
                return Some(if filled && on(Painter::field_clear_rect(b, s)) { Hit::PasswordClear } else { Hit::Password });
            }
        }
        if let Some(k) = i.buttons.iter().position(|b| on(*b)) {
            return Some(Hit::DetailButton(k));
        }
        return Some(Hit::Detail);
    }
    on(l.frame).then_some(Hit::Page)
}

/// Neon title, and on the main menu the header sign.
pub fn neon_labels(v: &ServerBrowserView, width: u32, height: u32) -> Vec<NeonLabel> {
    let l = layout(v, width, height);
    let (w, h, s) = (width.max(1) as f32, height.max(1) as f32, l.scale);
    let mut labels = Vec::with_capacity(2);
    let t = l.title;
    let title = sign_text("Server browser");
    let cap = 22.0 * s;
    labels.push(NeonLabel {
        text: title,
        x: (t[0] + 4.0 * s) / w,
        baseline: (t[1] + t[3] * 0.5 + cap * 0.5) / h,
        cap: cap / h,
        gas: TITLE_GAS,
        power: 0.95,
    });
    if v.frontend {
        let cap = (v.top * 0.32).max(8.0);
        labels.push(NeonLabel {
            text: sign_text("Servers"),
            x: l.frame[0] / w,
            baseline: (v.top * 0.5 + cap * 0.5) / h,
            cap: cap / h,
            gas: HEADER_GAS,
            power: 0.85,
        });
    }
    labels
}

pub(crate) fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(v) = ui.server_browser.as_ref() else { return };
    let l = layout(v, w, h);
    let s = l.scale;
    let mut p = Painter::new(out, ui, s, v.pointer, w, h);
    let c = p.c;
    p.panel(l.frame);
    p.header_band([l.frame[0], l.frame[1], l.frame[2], l.title[1] + l.title[3] + 4.0 * s - l.frame[1]]);
    for (k, b) in l.protocols.iter().enumerate() {
        p.chip(*b, PROTOCOLS[k], k == v.protocol);
    }

    // Table pane.
    p.pane(l.list);
    for (k, b) in l.sources.iter().enumerate() {
        p.chip(*b, SOURCES[k], k == v.source);
    }
    let neutral = c.cyan;
    p.button(l.masters, &v.masters, false, true, neutral);
    p.button(l.restore, "Restore filters", false, true, neutral);
    p.button(l.refresh, if v.refreshing { "Refreshing" } else { "Refresh" }, false, !v.refreshing, neutral);
    p.pane_title(l.heading, &v.heading, &v.status);
    p.fill(l.header, alpha(c.chip, 0.85));
    for (k, column) in l.columns.iter().enumerate() {
        let b = cell(l.header, *column);
        if k > 0 {
            p.fill([b[0], b[1] + 7.0 * s, 1.0, b[3] - 14.0 * s], alpha(c.faint, 0.45));
        }
        let icon = [b[0] + b[2] - 24.0 * s, b[1], 24.0 * s, b[3]];
        let label = [b[0] + 7.0 * s, b[1], (icon[0] - b[0] - 7.0 * s).max(0.0), b[3]];
        let sorted = k == v.sort;
        let text = if k == 6 && label[2] < 105.0 * s { "VISITED" } else { HEADERS[k] };
        let hot = p.hovered(label);
        p.text(label, text, size::SMALL, if sorted { c.cyan } else if hot { c.text } else { c.dim });
        if sorted {
            let tw = p.width(text, size::SMALL).min(label[2]);
            let (cx, cy) = (label[0] + tw + 7.0 * s, b[1] + b[3] * 0.5);
            let d = 3.5 * s;
            if v.ascending {
                p.triangle([cx - d, cy + d * 0.6], [cx + d, cy + d * 0.6], [cx, cy - d * 0.7], c.cyan);
            } else {
                p.triangle([cx - d, cy - d * 0.6], [cx + d, cy - d * 0.6], [cx, cy + d * 0.7], c.cyan);
            }
        }
        // Funnel: lit when the column filters the list.
        let (fx, fy) = (icon[0] + icon[2] * 0.5, icon[1] + icon[3] * 0.5);
        let color = if v.filtered[k] { c.amber } else if p.hovered(icon) { c.text } else { alpha(c.faint, 0.9) };
        let d = 5.0 * s;
        p.triangle([fx - d, fy - d * 0.8], [fx + d, fy - d * 0.8], [fx, fy + d * 0.2], color);
        p.fill([fx - 1.0 * s, fy, 2.0 * s, d * 0.9], color);
    }
    let row_h = ROW_H * s;
    for (k, row) in v.rows.iter().take(l.visible).enumerate() {
        let b = [l.rows[0], l.rows[1] + k as f32 * row_h, l.rows[2], row_h];
        if row.selected {
            p.fill(b, alpha(c.cyan, 0.16));
            p.fill([b[0], b[1], 3.0 * s, b[3]], c.cyan);
        } else if p.hovered(b) && v.popup.is_none() {
            p.fill(b, alpha(c.text, 0.06));
        }
        p.fill([b[0], b[1] + b[3] - 1.0, b[2], 1.0], alpha(c.faint, 0.25));
        let pad = 7.0 * s;
        let name_cell = cell(b, l.columns[0]);
        let mut name_box = [name_cell[0] + pad, b[1], name_cell[2] - 2.0 * pad, b[3]];
        if row.locked {
            let tag = [name_box[0], b[1] + 7.0 * s, 24.0 * s, b[3] - 14.0 * s];
            p.fill(tag, alpha(c.amber, 0.18));
            p.text_center(tag, "PW", size::MICRO, c.amber);
            name_box[0] += 30.0 * s;
            name_box[2] -= 30.0 * s;
        }
        if row.favorite {
            p.dot([name_box[0] + 3.0 * s, b[1] + b[3] * 0.5], 2.5 * s, c.magenta);
            name_box[0] += 10.0 * s;
            name_box[2] -= 10.0 * s;
        }
        p.text(name_box, &row.name, size::TITLE, c.text);
        let ping_color = match row.ping_tone {
            PingTone::None => c.faint,
            PingTone::Good => [0.51, 0.84, 0.54, 1.0],
            PingTone::Fair => c.text,
            PingTone::Slow => c.amber,
            PingTone::Bad => c.danger,
        };
        let players_color = if row.autojoin { c.cyan } else if row.full { c.amber } else { c.text };
        for (column, text, color, sz) in [
            (1, row.map.as_str(), c.text, size::BODY),
            (2, row.mod_name.as_str(), c.dim, size::SMALL),
            (3, row.mode.as_str(), c.dim, size::SMALL),
            (4, row.players.as_str(), players_color, size::BODY),
            (5, row.ping.as_str(), ping_color, size::BODY),
            (6, row.visited.as_str(), c.dim, size::SMALL),
        ] {
            let cb = cell(b, l.columns[column]);
            p.text([cb[0] + pad, b[1], cb[2] - 2.0 * pad, b[3]], text, sz, color);
        }
    }
    if v.rows.is_empty() {
        p.text_center([l.rows[0], l.rows[1], l.rows[2], 60.0 * s], "No servers match the current source and filters.",
            size::BODY, c.faint);
    }
    p.scrollbar(l.rows, v.first, v.total, l.visible);
    p.text(l.direct_label, "DIRECT CONNECT", size::SMALL, c.faint);
    p.field(l.direct, &v.direct, "hostname or address[:port]", false);
    p.button(l.connect, "Connect", true, !v.direct.text.trim().is_empty(), neutral);

    // Inspector pane.
    p.pane(l.detail);
    let di = inset(l.detail, 14.0 * s, 12.0 * s);
    match &v.detail {
        None => {
            p.pane_title([di[0], di[1], di[2], 28.0 * s], "SERVER DETAILS", "");
            p.text([di[0], di[1] + 36.0 * s, di[2], 24.0 * s], "Select a server to inspect it.", size::BODY, c.faint);
        }
        Some(d) => {
            let i = &l.inspector;
            p.text(i.hostname, &d.hostname, size::TITLE, c.bright);
            p.text(i.address, &d.address, size::SMALL, c.faint);
            for (b, line) in i.lines.iter().zip(&d.lines) {
                p.text(*b, line, size::BODY, c.dim);
            }
            if let (Some(b), Some(field)) = (i.password, d.password.as_ref()) {
                p.text(i.password_label, "PASSWORD", size::SMALL, c.faint);
                let masked = FieldView { text: "*".repeat(field.text.chars().count()),
                    caret: field.caret.map(|at| field.text[..at.min(field.text.len())].chars().count()),
                    all_selected: field.all_selected };
                p.field(b, &masked, "server password", false);
            }
            for (b, (label, primary)) in i.buttons.iter().zip(&d.buttons) {
                p.button(*b, label, *primary, true, neutral);
            }
            p.pane_title(i.players_title, "PLAYERS", "Live getstatus");
            if let (Some(b), Some(version)) = (i.version, d.version.as_ref()) {
                p.text(b, version, size::SMALL, c.faint);
            }
            if d.players.is_empty() {
                p.text([i.players[0], i.players[1], i.players[2], 22.0 * s], &d.player_note, size::SMALL, c.faint);
            } else {
                let first = d.player_scroll.min(d.players.len().saturating_sub(i.player_visible));
                for (k, [ping, score, name]) in d.players.iter().skip(first).take(i.player_visible).enumerate() {
                    let y = i.players[1] + k as f32 * 24.0 * s;
                    let b = [i.players[0], y, i.players[2] - 8.0 * s, 24.0 * s];
                    if k % 2 == 0 {
                        p.fill(b, alpha(c.chip, 0.45));
                    }
                    p.text_right([b[0], y, 62.0 * s, b[3]], ping, size::SMALL, c.dim);
                    p.text_right([b[0] + 66.0 * s, y, 44.0 * s, b[3]], score, size::SMALL, c.dim);
                    p.text([b[0] + 122.0 * s, y, b[2] - 126.0 * s, b[3]], name, size::BODY, c.text);
                }
                p.scrollbar(i.players, first, d.players.len(), i.player_visible);
            }
        }
    }

    if let Some(footer) = l.footer {
        p.fill(footer, alpha(c.bar, 0.92));
        p.fill([footer[0], footer[1], footer[2], 1.0], alpha(c.cyan, 0.14));
        p.text([footer[0] + l.frame[0] + 18.0 * s, footer[1], footer[2] * 0.7, footer[3]], &v.footer, size::SMALL, c.dim);
    }

    if let (Some(pl), Some(popup)) = (&l.popup, &v.popup) {
        p.fill(inset(pl.frame, -6.0 * s, -6.0 * s), [0.0, 0.0, 0.0, 0.25]);
        p.fill(pl.frame, c.card);
        p.outline(pl.frame, 1.0, alpha(c.cyan, 0.45));
        p.fill([pl.frame[0], pl.frame[1], 3.0 * s, pl.frame[3]], c.magenta);
        for (k, (b, item)) in pl.items.iter().zip(&popup.items).enumerate() {
            let b = *b;
            let hot = p.hovered(b);
            match item {
                PopupItem::Heading(text) => {
                    p.text(b, text, size::SMALL, c.dim);
                    p.fill([b[0], b[1] + b[3] - 1.0, b[2], 1.0], alpha(c.cyan, 0.18));
                }
                PopupItem::Field { field, hint } => p.field(b, field, hint, false),
                PopupItem::Check { label, on } | PopupItem::Choice { label, selected: on } => {
                    if hot {
                        p.fill(b, alpha(c.text, 0.06));
                    }
                    let radio = matches!(item, PopupItem::Choice { .. });
                    let bx = [b[0] + 4.0 * s, b[1] + (b[3] - 14.0 * s) * 0.5, 14.0 * s, 14.0 * s];
                    p.outline(bx, 1.0, alpha(c.cyan, 0.6));
                    if *on {
                        p.fill(inset(bx, 3.0 * s, 3.0 * s), if radio { c.magenta } else { c.cyan });
                    }
                    p.text([b[0] + 26.0 * s, b[1], b[2] - 26.0 * s, b[3]], label, size::BODY, if *on { c.bright } else { c.text });
                }
                PopupItem::Button(label) => p.button(b, label, false, true, neutral),
                PopupItem::Note(text) => p.text(b, text, size::SMALL, c.faint),
                PopupItem::Master { on, label, field, hint, tag } => {
                    if let Some(bx) = pl.checks[k] {
                        let bx = [bx[0] + 4.0 * s, bx[1] + (bx[3] - 14.0 * s) * 0.5, 14.0 * s, 14.0 * s];
                        p.outline(bx, 1.0, alpha(c.cyan, 0.6));
                        if *on {
                            p.fill(inset(bx, 3.0 * s, 3.0 * s), c.cyan);
                        }
                    }
                    p.text([b[0] + 26.0 * s, b[1], 92.0 * s, b[3]], label, size::SMALL, c.dim);
                    let f = master_field(b, s);
                    p.field(f, field, hint, false);
                    p.text([f[0] + f[2] + 8.0 * s, b[1], b[0] + b[2] - f[0] - f[2] - 8.0 * s, b[3]], tag, size::MICRO,
                        mix(c.faint, c.dim, 0.5));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ServerBrowserView {
        ServerBrowserView {
            top: 86.0, bottom: 1300.0, rows: vec![ServerRowView::default(); 3], total: 3,
            detail: Some(DetailView { lines: vec!["a".into(); 4], buttons: vec![("Connect".into(), true); 3],
                password: Some(FieldView::default()), ..Default::default() }),
            ..Default::default()
        }
    }

    #[test]
    fn columns_are_contiguous_and_fit_the_header() {
        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440)] {
            let l = layout(&view(), w, h);
            for k in 1..COLUMNS {
                assert!((l.columns[k - 1].0 + l.columns[k - 1].1 - l.columns[k].0).abs() < 0.5);
                assert!(l.columns[k].1 > 0.0);
            }
            assert!(l.columns[COLUMNS - 1].0 + l.columns[COLUMNS - 1].1 <= l.header[2] + 0.5);
        }
    }

    #[test]
    fn panes_do_not_overlap_and_rows_hit_where_drawn() {
        let v = view();
        let l = layout(&v, 2560, 1440);
        assert!(l.list[0] + l.list[2] <= l.detail[0] || l.list[1] + l.list[3] <= l.detail[1]);
        let row = [l.rows[0] + 40.0, l.rows[1] + ROW_H * l.scale * 1.5];
        assert_eq!(hit(&l, &v, row), Some(Hit::Row(1)));
        let b = l.inspector.buttons[2];
        assert_eq!(hit(&l, &v, [b[0] + 2.0, b[1] + 2.0]), Some(Hit::DetailButton(2)));
    }
}
