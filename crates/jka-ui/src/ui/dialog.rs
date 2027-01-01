//! The one native WGPU dialog (quit, disconnect, missing demo map, display
//! countdown, Siege) and the small footer tooltip. Drawn after every page, so
//! no page can cover it; the app's input handler uses the same `layout`.
use super::flex::{self, Bounds, Container, Flex};
use super::kit::{alpha, mix, size, Painter};
use super::{UiSnapshot, UiVertex};
use taffy::prelude::AlignItems;

#[derive(Debug, Clone, PartialEq)]
pub enum DialogRow {
    Heading(String),
    /// A paragraph; wrapped by `layout`.
    Text(String),
    /// A clickable row. Hits report its ordinal among the choice rows.
    Choice { label: String, detail: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DialogButton {
    pub label: String,
    pub primary: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DialogView {
    pub title: String,
    pub rows: Vec<DialogRow>,
    pub buttons: Vec<DialogButton>,
    /// First visible body line.
    pub scroll: usize,
    /// Physical pixels.
    pub pointer: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct TooltipView {
    pub title: String,
    pub lines: Vec<String>,
    /// Left edge and bottom of the box, physical pixels.
    pub anchor: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogHit {
    Button(usize),
    Choice(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LineKind {
    Heading,
    Text,
    Choice(usize, String),
}

#[derive(Debug, Clone)]
pub struct DialogLayout {
    pub panel: Bounds,
    pub title: Bounds,
    pub body: Bounds,
    /// Visible body lines only.
    pub lines: Vec<(Bounds, LineKind, String)>,
    pub buttons: Vec<Bounds>,
    pub first: usize,
    pub total: usize,
    pub scale: f32,
}

impl DialogLayout {
    pub fn hit(&self, p: [f32; 2]) -> Option<DialogHit> {
        if let Some(i) = self.buttons.iter().position(|b| flex::contains(*b, p)) {
            return Some(DialogHit::Button(i));
        }
        self.lines.iter().find_map(|(b, kind, _)| match kind {
            LineKind::Choice(i, _) if flex::contains(*b, p) => Some(DialogHit::Choice(*i)),
            _ => None,
        })
    }

    pub fn max_scroll(&self) -> usize {
        self.total.saturating_sub(self.lines.len())
    }
}

/// Greedy word wrap by character count, so input and paint agree without font
/// metrics. The painter still cuts a line that turns out too wide.
fn wrap(text: &str, columns: usize, mut push: impl FnMut(String)) {
    // An empty row is a spacer.
    if text.is_empty() {
        push(String::new());
    }
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let used = line.chars().count();
            if used > 0 && used + 1 + word.chars().count() > columns {
                push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            // A single word longer than the line (a path) is split.
            while line.chars().count() > columns {
                let at = line.char_indices().nth(columns).map_or(line.len(), |(i, _)| i);
                let rest = line.split_off(at);
                push(std::mem::replace(&mut line, rest));
            }
        }
        push(line);
    }
}

pub fn layout(view: &DialogView, width: u32, height: u32) -> DialogLayout {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let s = (h / 900.0).min(w / 1250.0).clamp(0.78, 1.25);
    let margin = (24.0 * s).min(w * 0.04);
    let panel_w = (600.0 * s).min(w - 2.0 * margin).max(1.0);
    let pad = (22.0 * s).min(panel_w * 0.06);
    let inner = (panel_w - 2.0 * pad).max(1.0);
    let (title_h, row_h, button_h, gap) = (32.0 * s, 24.0 * s, 42.0 * s, 14.0 * s);
    // Average glyph advance of the UI font at body size.
    let columns = ((inner - 16.0 * s) / (size::BODY * s * 1.2 * 0.55)).max(8.0) as usize;

    let mut all = Vec::new();
    let mut choice = 0;
    for row in &view.rows {
        match row {
            DialogRow::Heading(text) => wrap(text, columns, |line| all.push((LineKind::Heading, line))),
            DialogRow::Text(text) => wrap(text, columns, |line| all.push((LineKind::Text, line))),
            DialogRow::Choice { label, detail } => {
                all.push((LineKind::Choice(choice, detail.clone()), label.clone()));
                choice += 1;
            }
        }
    }
    let room = h - 2.0 * margin - 2.0 * pad - title_h - button_h - 2.0 * gap;
    let visible = all.len().min((room / row_h).floor().max(1.0) as usize);
    let first = view.scroll.min(all.len() - visible);
    let body_h = visible as f32 * row_h;
    let panel_h = 2.0 * pad + title_h + body_h + button_h + 2.0 * gap;

    let count = view.buttons.len().max(1) as f32;
    let spacing = 12.0 * s;
    let button_w = ((inner - (count - 1.0) * spacing) / count).min(220.0 * s).max(1.0);

    let mut f = Flex::new();
    let title = f.leaf(inner, title_h);
    let body = f.leaf(inner, body_h);
    let buttons: Vec<_> = view.buttons.iter().map(|_| f.leaf(button_w, button_h)).collect();
    let button_row = f.node(Container::row().width(inner).height(button_h).gap(spacing), &buttons);
    let stack = f.node(
        Container::column().width(inner).gap(gap).align(AlignItems::STRETCH),
        &[title, body, button_row],
    );
    let panel = f.node(Container::column().width(panel_w).height(panel_h).pad(pad, pad), &[stack]);
    f.compute(panel, panel_w, panel_h);
    let (x, y) = (((w - panel_w) * 0.5).floor(), ((h - panel_h) * 0.5).max(0.0).floor());
    let shift = |mut b: Bounds| {
        b[0] += x;
        b[1] += y;
        b
    };
    let body = shift(f.bounds(body));
    DialogLayout {
        panel: shift(f.bounds(panel)),
        title: shift(f.bounds(title)),
        body,
        lines: all
            .iter()
            .skip(first)
            .take(visible)
            .enumerate()
            .map(|(i, (kind, text))| {
                ([body[0], body[1] + i as f32 * row_h, body[2], row_h], kind.clone(), text.clone())
            })
            .collect(),
        buttons: buttons.iter().map(|b| shift(f.bounds(*b))).collect(),
        first,
        total: all.len(),
        scale: s,
    }
}

pub(in crate::ui) fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, view: &DialogView, w: u32, h: u32) {
    let l = layout(view, w, h);
    let s = l.scale;
    let mut p = Painter::new(out, ui, s, view.pointer, w, h);
    let c = p.c;
    p.fill([0.0, 0.0, w as f32, h as f32], [0.0, 0.0, 0.0, 0.70]);
    // Opaque base: the page underneath must not show through the text.
    p.fill(l.panel, alpha(c.body_top, 1.0));
    p.panel(l.panel);
    p.title(l.title, &view.title);
    for (b, kind, text) in &l.lines {
        match kind {
            LineKind::Heading => p.text(*b, text, size::PANE, c.bright),
            LineKind::Text => p.text(*b, text, size::BODY, c.text),
            LineKind::Choice(_, detail) => {
                let hovered = p.hovered(*b);
                let row = [b[0], b[1] + 1.0 * s, b[2], b[3] - 2.0 * s];
                p.fill(row, if hovered { mix(c.chip, c.cyan, 0.16) } else { c.chip });
                p.outline(row, 1.0, alpha(c.cyan, if hovered { 0.80 } else { 0.25 }));
                let cell = [b[0] + 8.0 * s, b[1], b[2] - 16.0 * s, b[3]];
                p.text(cell, text, size::BODY, c.bright);
                p.text_right(cell, detail, size::SMALL, c.dim);
            }
        }
    }
    if l.total > l.lines.len() {
        let track = [l.body[0] + l.body[2] + 6.0 * s, l.body[1], 6.0 * s, l.body[3]];
        p.scrollbar(track, l.first, l.total, l.lines.len());
    }
    for (b, button) in l.buttons.iter().zip(&view.buttons) {
        p.button(*b, &button.label, button.primary, true, c.cyan);
    }
}

pub(in crate::ui) fn build_tooltip(out: &mut Vec<UiVertex>, ui: &UiSnapshot, tip: &TooltipView, w: u32, h: u32) {
    let s = (h as f32 / 900.0).min(w as f32 / 1250.0).clamp(0.78, 1.25);
    let (pad, line_h) = (10.0 * s, 20.0 * s);
    let width = (440.0 * s).min(w as f32 - 2.0 * pad).max(1.0);
    let height = 2.0 * pad + (tip.lines.len() + 1) as f32 * line_h;
    let x = tip.anchor[0].min(w as f32 - width - pad).max(0.0);
    let y = (tip.anchor[1] - height - 6.0 * s).max(0.0);
    let mut p = Painter::new(out, ui, s, [-1.0; 2], w, h);
    let c = p.c;
    p.fill([x, y, width, height], alpha(c.body_top, 1.0));
    p.outline([x, y, width, height], 1.0, alpha(c.cyan, 0.45));
    let mut row = [x + pad, y + pad, width - 2.0 * pad, line_h];
    p.text(row, &tip.title, size::BODY, c.amber);
    for line in &tip.lines {
        row[1] += line_h;
        p.text(row, line, size::SMALL, c.dim);
    }
}
