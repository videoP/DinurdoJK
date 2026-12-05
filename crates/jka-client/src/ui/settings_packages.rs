//! Native Package Manager panes on the Setup card: Disabled and Enabled
//! package lists (filesystem precedence order) and an inspector for the
//! picked package's details and contents. Geometry is shared by drawing and
//! hit testing; `app::settings_page::packages` builds the view. No egui.
use super::{
    flex::{self, Bounds},
    kit::{alpha, mix, size, FieldView, Painter},
    settings_page::{button_width, neon_button, spaced, Hit, SettingsView},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackageRow {
    pub name: String,
    /// Size and source directory.
    pub caption: String,
    pub selected: bool,
    /// Staged differently from the applied package list.
    pub pending: bool,
    /// Stock JKA archive: cannot be disabled.
    pub locked: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackagePane {
    /// Every visible row; drawn from `first`.
    pub rows: Vec<PackageRow>,
    /// Packages in this pane before the filter.
    pub count: usize,
    pub first: usize,
    pub empty: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InspectorView {
    pub name: String,
    pub enabled: bool,
    pub pending: bool,
    pub stock: bool,
    /// Size, priority and source directory.
    pub info: String,
    pub path: String,
    pub total: usize,
    pub matched: usize,
    /// Matching entries from `first` on.
    pub entries: Vec<String>,
    pub first: usize,
    pub filter: FieldView,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackagesView {
    pub filter: FieldView,
    /// Disabled, then Enabled.
    pub panes: [PackagePane; 2],
    pub summary: String,
    pub status: Option<String>,
    pub note: Option<String>,
    pub changed: bool,
    pub apply_label: String,
    pub inspector: Option<InspectorView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackagesHit {
    Filter,
    FilterClear,
    EntryFilter,
    EntryFilterClear,
    /// Rescan, Revert, Apply.
    Tool(usize),
    /// Pane (0 disabled, 1 enabled) and row.
    Row(usize, usize),
    /// The row's enable/disable arrow.
    Move(usize, usize),
    /// Pointer over a pane's list or the entries (wheel target): 0, 1, 2.
    List(usize),
}

pub const TOOLS: [&str; 3] = ["Rescan list", "Revert pending", "Apply"];
const TOOLBAR_H: f32 = 34.0;
const PANE_HEAD_H: f32 = 36.0;
const ROW_H: f32 = 46.0;
const ENTRY_H: f32 = 20.0;
const MOVE_W: f32 = 30.0;

#[derive(Clone, Debug, Default)]
pub struct PackagesLayout {
    pub filter: Bounds,
    pub tools: Vec<Bounds>,
    pub summary: Bounds,
    pub note: Bounds,
    /// Disabled, Enabled, Inspector.
    pub panes: [Bounds; 3],
    /// Row areas of the two package panes.
    pub lists: [Bounds; 2],
    pub row_h: f32,
    /// Inspector text lines: name, state, info, path, contents caption.
    pub lines: [Bounds; 5],
    pub entry_filter: Bounds,
    pub entries: Bounds,
    pub entry_h: f32,
}

impl PackagesLayout {
    pub(crate) fn scrollbar(&self, view: &PackagesView, k: usize, scale: f32) -> Option<super::kit::Scrollbar> {
        let (list, first, total) = if let Some(pane) = view.panes.get(k) {
            (self.lists[k], pane.first, pane.rows.len())
        } else {
            let inspector = view.inspector.as_ref().filter(|i| i.error.is_none())?;
            (self.entries, inspector.first, inspector.matched)
        };
        let [x, y, w, h] = list;
        let track = [x + w + 2.0 * scale, y, 3.0 * scale, h];
        super::kit::Scrollbar::rows(track, 20.0 * scale, first, total, self.visible(k))
    }

    /// Rows that fit in list `k` (0, 1 package panes; 2 entries).
    pub fn visible(&self, k: usize) -> usize {
        let (b, h) = if k < 2 { (self.lists[k], self.row_h) } else { (self.entries, self.entry_h) };
        ((b[3] / h.max(1.0)).floor() as usize).max(1)
    }
}

pub fn layout(v: &PackagesView, content: Bounds, card: Bounds, s: f32) -> PackagesLayout {
    let _ = v;
    let x = content[0] + 36.0 * s;
    let w = (content[2] - 72.0 * s).max(1.0);
    let y = card[1] + 96.0 * s;
    let th = TOOLBAR_H * s;
    let filter = [x, y, (380.0 * s).min(w * 0.4), th];
    let mut tools = Vec::with_capacity(TOOLS.len());
    let rescan_w = button_width(TOOLS[0], s);
    tools.push([filter[0] + filter[2] + 10.0 * s, y, rescan_w, th]);
    let apply_w = button_width("Apply (fs_rebuild)", s);
    let revert_w = button_width(TOOLS[1], s);
    let apply = [x + w - apply_w, y, apply_w, th];
    tools.push([apply[0] - 10.0 * s - revert_w, y, revert_w, th]);
    tools.push(apply);
    let summary = [x, y + th + 8.0 * s, w, 22.0 * s];
    let note = [x, card[1] + card[3] - 40.0 * s, w, 22.0 * s];
    let top = summary[1] + summary[3] + 8.0 * s;
    let bottom = note[1] - 6.0 * s;
    let gap = 12.0 * s;
    let inner = (w - 2.0 * gap).max(1.0);
    let (dw, ew) = (inner * 0.29, inner * 0.33);
    let ph = (bottom - top).max(120.0 * s);
    let panes = [
        [x, top, dw, ph],
        [x + dw + gap, top, ew, ph],
        [x + dw + ew + 2.0 * gap, top, inner - dw - ew, ph],
    ];
    let list = |b: Bounds| [b[0] + 6.0 * s, b[1] + PANE_HEAD_H * s + 4.0 * s, b[2] - 12.0 * s,
        (b[3] - PANE_HEAD_H * s - 10.0 * s).max(1.0)];
    let i = panes[2];
    let ix = i[0] + 14.0 * s;
    let iw = i[2] - 28.0 * s;
    let mut ly = i[1] + PANE_HEAD_H * s + 6.0 * s;
    let mut lines = [[0.0; 4]; 5];
    for (k, h) in [26.0, 22.0, 22.0, 20.0, 24.0].into_iter().enumerate() {
        if k == 4 {
            ly += 10.0 * s;
        }
        lines[k] = [ix, ly, iw, h * s];
        ly += h * s;
    }
    let entry_filter = [ix, ly + 4.0 * s, iw, 32.0 * s];
    let entries_y = entry_filter[1] + entry_filter[3] + 8.0 * s;
    let entries = [ix, entries_y, iw, (i[1] + i[3] - 8.0 * s - entries_y).max(ENTRY_H * s)];
    PackagesLayout {
        filter, tools, summary, note, panes,
        lists: [list(panes[0]), list(panes[1])],
        row_h: ROW_H * s,
        lines, entry_filter, entries,
        entry_h: ENTRY_H * s,
    }
}

/// Row `r` (absolute) of pane `k`, and its move arrow, when on screen.
fn row_bounds(l: &PackagesLayout, pane: &PackagePane, k: usize, r: usize) -> Option<(Bounds, Bounds)> {
    let visible = l.visible(k);
    if r < pane.first || r >= pane.first + visible || r >= pane.rows.len() {
        return None;
    }
    let list = l.lists[k];
    let b = [list[0], list[1] + (r - pane.first) as f32 * l.row_h, list[2], l.row_h - 2.0];
    let mw = MOVE_W * l.row_h / ROW_H;
    let arrow = if k == 0 { [b[0] + b[2] - mw - 4.0, b[1] + 6.0, mw, b[3] - 12.0] }
        else { [b[0] + 4.0, b[1] + 6.0, mw, b[3] - 12.0] };
    Some((b, arrow))
}

pub fn hit(l: &PackagesLayout, v: &PackagesView, p: [f32; 2]) -> Option<PackagesHit> {
    let on = |b: Bounds| flex::contains(b, p);
    if on(l.filter) {
        let clear = Painter::field_clear_rect(l.filter, l.row_h / ROW_H);
        return Some(if !v.filter.text.is_empty() && on(clear) { PackagesHit::FilterClear } else { PackagesHit::Filter });
    }
    if let Some(k) = l.tools.iter().position(|b| on(*b)) {
        let enabled = k == 0 || v.changed;
        return enabled.then_some(PackagesHit::Tool(k));
    }
    for (k, pane) in v.panes.iter().enumerate() {
        if !on(l.lists[k]) {
            continue;
        }
        for r in pane.first..pane.rows.len() {
            let Some((b, arrow)) = row_bounds(l, pane, k, r) else { break };
            if on(b) {
                let movable = !(k == 1 && pane.rows[r].locked);
                return Some(if movable && on(arrow) { PackagesHit::Move(k, r) } else { PackagesHit::Row(k, r) });
            }
        }
        return Some(PackagesHit::List(k));
    }
    if v.inspector.is_some() {
        if on(l.entry_filter) {
            let clear = Painter::field_clear_rect(l.entry_filter, l.row_h / ROW_H);
            let empty = v.inspector.as_ref().map_or(true, |i| i.filter.text.is_empty());
            return Some(if !empty && on(clear) { PackagesHit::EntryFilterClear } else { PackagesHit::EntryFilter });
        }
        if on(l.entries) {
            return Some(PackagesHit::List(2));
        }
    }
    None
}

fn pane_frame(p: &mut Painter, b: Bounds, title: &str, detail: &str, tone: [f32; 4]) {
    let c = p.c;
    let s = p.scale;
    p.fill(b, [0.55, 0.75, 1.0, 0.028]);
    p.outline(b, 1.0, alpha(tone, 0.22));
    p.hgradient([b[0], b[1], b[2], 1.0], alpha(tone, 0.65), alpha(tone, 0.04));
    let head = [b[0] + 16.0 * s, b[1], b[2] - 32.0 * s, PANE_HEAD_H * s];
    let w = spaced(p, head, title, size::SMALL, tone, 2.0 * s);
    if !detail.is_empty() {
        p.text([head[0] + w + 12.0 * s, head[1], (head[2] - w - 12.0 * s).max(0.0), head[3]], detail, size::SMALL, c.dim);
    }
    p.fill([b[0] + 10.0 * s, b[1] + PANE_HEAD_H * s, b[2] - 20.0 * s, 1.0], alpha(c.faint, 0.18));
}

fn arrow(p: &mut Painter, b: Bounds, right: bool, hot: bool) {
    let c = p.c;
    let s = p.scale;
    p.fill(b, if hot { alpha(c.cyan, 0.16) } else { [1.0, 1.0, 1.0, 0.02] });
    p.outline(b, 1.0, if hot { alpha(c.cyan, 0.8) } else { alpha(c.faint, 0.45) });
    let (cx, cy, d) = (b[0] + b[2] * 0.5, b[1] + b[3] * 0.5, 5.0 * s);
    let color = if hot { c.bright } else { c.text };
    if right {
        p.triangle([cx - d * 0.6, cy - d], [cx + d * 0.8, cy], [cx - d * 0.6, cy + d], color);
    } else {
        p.triangle([cx + d * 0.6, cy - d], [cx - d * 0.8, cy], [cx + d * 0.6, cy + d], color);
    }
}

fn draw_scrollbar(p: &mut Painter, bar: Option<super::kit::Scrollbar>) {
    if let Some(bar) = bar {
        p.fill(bar.track, alpha(p.c.faint, 0.18));
        p.fill(bar.thumb, alpha(p.c.cyan, 0.7));
    }
}

pub(in crate::ui) fn draw(p: &mut Painter, v: &SettingsView, view: &PackagesView, l: &PackagesLayout) {
    let c = p.c;
    let s = p.scale;
    let hover = match v.hover { Some(Hit::Packages(hit)) => Some(hit), _ => None };

    p.field(l.filter, &view.filter, "Filter packages by filename or source...", false);
    for (k, (b, label)) in l.tools.iter().zip(TOOLS).enumerate() {
        let label = if k == 2 { view.apply_label.as_str() } else { label };
        let enabled = k == 0 || view.changed;
        let b = if k == 2 { [b[0] + b[2] - button_width(label, s), b[1], button_width(label, s), b[3]] } else { *b };
        neon_button(p, b, label, k == 2, enabled, hover == Some(PackagesHit::Tool(k)));
    }
    p.text(l.summary, &view.summary, size::BODY, if view.changed { c.amber } else { c.dim });
    if let Some(status) = &view.status {
        let w = p.width(&view.summary, size::BODY) + 24.0 * s;
        p.text([l.summary[0] + w, l.summary[1], (l.summary[2] - w).max(0.0), l.summary[3]], status, size::BODY, c.text);
    }
    if let Some(note) = &view.note {
        p.text(l.note, note, size::SMALL, c.dim);
    }

    let tones = [mix(c.danger, c.text, 0.25), c.cyan];
    for (k, (pane, title)) in view.panes.iter().zip(["DISABLED", "ENABLED"]).enumerate() {
        let detail = if pane.rows.len() == pane.count { pane.count.to_string() }
            else { format!("{} / {}", pane.rows.len(), pane.count) };
        pane_frame(p, l.panes[k], title, &detail, tones[k]);
        if pane.rows.is_empty() {
            let list = l.lists[k];
            p.text([list[0] + 10.0 * s, list[1] + 6.0 * s, list[2] - 20.0 * s, 24.0 * s], &pane.empty, size::BODY, c.faint);
            continue;
        }
        for r in pane.first..pane.rows.len() {
            let Some((b, arrow_b)) = row_bounds(l, pane, k, r) else { break };
            let row = &pane.rows[r];
            let hot = matches!(hover, Some(PackagesHit::Row(pk, pr) | PackagesHit::Move(pk, pr)) if pk == k && pr == r);
            if row.selected {
                p.hgradient(b, alpha(c.cyan, 0.18), alpha(c.cyan, 0.03));
                p.fill([b[0], b[1] + 6.0 * s, 3.0 * s, b[3] - 12.0 * s], c.cyan);
            } else if hot {
                p.hgradient(b, alpha(c.cyan, 0.08), alpha(c.cyan, 0.01));
            }
            if row.pending {
                p.fill([b[0] + b[2] - 3.0 * s, b[1] + 6.0 * s, 3.0 * s, b[3] - 12.0 * s], c.amber);
            }
            let text_x = if k == 1 { arrow_b[0] + arrow_b[2] + 10.0 * s } else { b[0] + 12.0 * s };
            let text_w = if k == 1 { b[0] + b[2] - text_x - 10.0 * s } else { arrow_b[0] - text_x - 8.0 * s };
            p.text([text_x, b[1] + 4.0 * s, text_w, 20.0 * s], &row.name, size::BODY + 0.5,
                if row.selected || hot { c.bright } else { c.text });
            let caption = if row.pending { format!("{}  \u{b7}  PENDING", row.caption) } else { row.caption.clone() };
            p.text([text_x, b[1] + 24.0 * s, text_w, 18.0 * s], &caption, size::SMALL,
                if row.pending { c.amber } else { c.dim });
            if k == 1 && row.locked {
                p.text_center(arrow_b, "LOCK", size::MICRO, c.faint);
            } else {
                arrow(p, arrow_b, k == 0, hover == Some(PackagesHit::Move(k, r)));
            }
            p.fill([b[0] + 10.0 * s, b[1] + b[3], b[2] - 20.0 * s, 1.0], alpha(c.faint, 0.10));
        }
        draw_scrollbar(p, l.scrollbar(view, k, s));
    }

    pane_frame(p, l.panes[2], "PACKAGE INSPECTOR", "", mix(c.magenta, c.text, 0.2));
    let Some(inspector) = &view.inspector else {
        p.paragraph([l.lines[0][0], l.lines[0][1], l.lines[0][2], 60.0 * s],
            "Click a package in either list to inspect its contents.", size::BODY, c.dim);
        return;
    };
    p.text(l.lines[0], &inspector.name, size::PANE + 1.0, c.bright);
    let (state, tone) = if inspector.enabled { ("ENABLED", c.cyan) } else { ("DISABLED", tones[0]) };
    let mut x = spaced(p, l.lines[1], state, size::MICRO, tone, 1.6 * s) + 14.0 * s;
    for (on, label, color) in [(inspector.pending, "PENDING APPLY", c.amber), (inspector.stock, "STOCK / LOCKED", c.faint)] {
        if on {
            let b = [l.lines[1][0] + x, l.lines[1][1], (l.lines[1][2] - x).max(0.0), l.lines[1][3]];
            x += spaced(p, b, label, size::MICRO, color, 1.6 * s) + 14.0 * s;
        }
    }
    p.text(l.lines[2], &inspector.info, size::SMALL, c.dim);
    p.text(l.lines[3], &inspector.path, size::SMALL - 0.5, c.faint);
    let caption = if inspector.matched == inspector.total { format!("CONTENTS  \u{b7}  {} ENTRIES", inspector.total) }
        else { format!("CONTENTS  \u{b7}  {} OF {} ENTRIES", inspector.matched, inspector.total) };
    spaced(p, l.lines[4], &caption, size::MICRO, alpha(c.cyan, 0.85), 1.6 * s);
    p.field(l.entry_filter, &inspector.filter, "Filter member paths...", false);
    let list = l.entries;
    if let Some(error) = &inspector.error {
        p.text([list[0], list[1], list[2], l.entry_h], error, size::SMALL, c.danger);
        return;
    }
    let visible = l.visible(2);
    for (row, entry) in inspector.entries.iter().take(visible).enumerate() {
        let y = list[1] + row as f32 * l.entry_h;
        p.text([list[0] + 4.0 * s, y, list[2] - 12.0 * s, l.entry_h], entry, size::SMALL, c.text);
    }
    if inspector.matched == 0 && inspector.total > 0 {
        p.text([list[0] + 4.0 * s, list[1], list[2], l.entry_h], "No matching entries.", size::SMALL, c.faint);
    }
    draw_scrollbar(p, l.scrollbar(view, 2, s));
}
