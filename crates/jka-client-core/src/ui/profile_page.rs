//! Native Profile page (Look, Force, Emotes): a positioned widget list in
//! the console kit's look, drawn over the renderer-owned character preview.
//!
//! `app::profile_page` lays the page out once per change and keeps the same
//! list for hit testing, so drawing and clicking can never disagree. Every
//! interactive widget carries `hit`, an index into the app's action table.
//! Model portraits sample the renderer's thumbnail atlas (`Thumb`). No egui.
use super::{
    flex::Bounds,
    kit::{alpha, inset, mix, size, FieldView, Painter, Rgba, Thumb, Tone},
    settings_page::{neon_button, spaced},
    UiSnapshot, UiVertex,
};

pub type HitId = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Widget {
    /// The control card on the left.
    Card { b: Bounds },
    /// A floating panel on the character stage.
    Plate { b: Bounds },
    /// Hairline frame around the stage.
    Frame { b: Bounds },
    Tab { b: Bounds, label: String, selected: bool, hit: HitId },
    /// Section caption with a magenta tick and right-aligned detail.
    Heading { b: Bounds, text: String, detail: String },
    Text { b: Bounds, text: String, size: f32, tone: Tone, align: Align },
    Paragraph { b: Bounds, text: String, size: f32, tone: Tone },
    Button { b: Bounds, label: String, primary: bool, enabled: bool, hit: HitId },
    Chip { b: Bounds, label: String, selected: bool, enabled: bool, hit: HitId },
    /// Switch capsule followed by its label.
    Check { b: Bounds, label: String, on: bool, hit: HitId },
    Field { b: Bounds, field: FieldView, hint: String, hit: HitId, clear: Option<HitId> },
    /// Labelled slider row; `track` is the draggable part, the value right
    /// of it takes a typed number (`editing` while it is typed into).
    Slider { b: Bounds, track: Bounds, label: String, fraction: f32, value: String, modified: bool, hit: HitId,
        editing: Option<FieldView> },
    /// Dropdown with step arrows: `[<] value [v] [>]`.
    Select { b: Bounds, value: String, open: bool, enabled: bool, hit: HitId, prev: HitId, next: HitId },
    Swatch { b: Bounds, rgb: [f32; 3], label: String, selected: bool, hit: HitId },
    /// The shared colour picker (`ui::color_picker`) laid out in `b`.
    ColorPicker { b: Bounds, hsv: [f32; 3], hit: HitId },
    /// Portrait tile; `fallback` labels a missing portrait.
    Tile { b: Bounds, thumb: Thumb, label: String, badge: Option<String>, selected: bool,
        fallback: (String, Rgba), hit: HitId },
    /// Text tile (emotes); `lines` are drawn under the title.
    Card2 { b: Bounds, title: String, lines: Vec<(String, Tone)>, selected: bool, hit: HitId },
    /// A hilt and its blade from `a` to `b`; `lit` is the blade's share.
    Saber { a: [f32; 2], b: [f32; 2], width: f32, color: Rgba, lit: f32 },
    /// Kyber crystal in `b` with its rank (1-3) inside, as TaystJK numbers them.
    Kyber { b: Bounds, color: Rgba, lit: bool, enabled: bool, rank: u8, hit: HitId },
    /// Light/Dark alignment card with its saber.
    Side { b: Bounds, title: String, order: String, color: Rgba, selected: bool, enabled: bool, hit: HitId },
    /// Favorite star toggle.
    Star { b: Bounds, on: bool, hit: HitId },
    Scroll { b: Bounds, first: usize, total: usize, visible: usize },
    Divider { b: Bounds },
    /// Opaque popup surface; everything after it belongs to the popup.
    Popup { b: Bounds },
    /// One popup list row.
    Item { b: Bounds, label: String, detail: String, selected: bool, hit: HitId },
    /// Hover-only area: a tooltip and/or a stage region (no drawing).
    Area { b: Bounds, hit: HitId },
    /// Line from a panel to a body point, with a dot on the point.
    Callout { from: [f32; 2], to: [f32; 2] },
}

impl Widget {
    pub fn bounds(&self) -> Bounds {
        match self {
            Widget::Saber { a, b, .. } | Widget::Callout { from: a, to: b } => {
                let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
                let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
                [x0, y0, x1 - x0, y1 - y0]
            }
            Widget::Card { b } | Widget::Plate { b } | Widget::Frame { b } | Widget::Tab { b, .. }
            | Widget::Heading { b, .. } | Widget::Text { b, .. } | Widget::Paragraph { b, .. }
            | Widget::Button { b, .. } | Widget::Chip { b, .. } | Widget::Check { b, .. }
            | Widget::Field { b, .. } | Widget::Slider { b, .. } | Widget::Select { b, .. }
            | Widget::Swatch { b, .. } | Widget::ColorPicker { b, .. } | Widget::Tile { b, .. } | Widget::Card2 { b, .. }
            | Widget::Kyber { b, .. } | Widget::Side { b, .. } | Widget::Star { b, .. }
            | Widget::Scroll { b, .. } | Widget::Divider { b } | Widget::Popup { b }
            | Widget::Item { b, .. } | Widget::Area { b, .. } => *b,
        }
    }

    /// The action under `p`, for widgets that take clicks.
    pub fn hit(&self, p: [f32; 2]) -> Option<HitId> {
        let on = |b: &Bounds| super::flex::contains(*b, p);
        match self {
            Widget::Select { b, enabled, hit, prev, next, .. } => {
                if !*enabled || !on(b) {
                    return None;
                }
                let (l, r) = select_arrows(*b);
                Some(if on(&l) { *prev } else if on(&r) { *next } else { *hit })
            }
            Widget::Field { b, field, hit, clear, .. } => {
                if !on(b) {
                    return None;
                }
                let s = b[3] / 32.0;
                match clear {
                    Some(clear) if !field.text.is_empty() && on(&Painter::field_clear_rect(*b, s)) => Some(*clear),
                    _ => Some(*hit),
                }
            }
            Widget::Slider { b, hit, .. } => on(b).then_some(*hit),
            // A little slop so the square's and strip's edges are easy to grab.
            Widget::ColorPicker { b, hit, .. } => on(&inset(*b, -4.0, -4.0)).then_some(*hit),
            Widget::Button { b, enabled, hit, .. } | Widget::Chip { b, enabled, hit, .. }
            | Widget::Kyber { b, enabled, hit, .. } | Widget::Side { b, enabled, hit, .. } => {
                (*enabled && on(b)).then_some(*hit)
            }
            Widget::Tab { b, hit, .. } | Widget::Check { b, hit, .. } | Widget::Swatch { b, hit, .. }
            | Widget::Tile { b, hit, .. } | Widget::Card2 { b, hit, .. } | Widget::Star { b, hit, .. }
            | Widget::Item { b, hit, .. } | Widget::Area { b, hit, .. } => on(b).then_some(*hit),
            _ => None,
        }
    }
}

/// A slider row's value box (right of its track): click to type a value.
pub fn slider_value_box(b: Bounds, track: Bounds, s: f32) -> Bounds {
    let x = track[0] + track[2] + 6.0 * s;
    [x, b[1] + 2.0 * s, (b[0] + b[2] - x).max(1.0), (b[3] - 4.0 * s).max(1.0)]
}

/// The step arrows at each end of a Select.
pub fn select_arrows(b: Bounds) -> (Bounds, Bounds) {
    let w = b[3].min(b[2] * 0.25);
    ([b[0], b[1], w, b[3]], [b[0] + b[2] - w, b[1], w, b[3]])
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileView {
    pub widgets: Vec<Widget>,
    pub scale: f32,
    pub pointer: [f32; 2],
    /// Index of the open popup's `Popup` widget.
    pub popup: Option<usize>,
    /// Tooltip regions: shown while the pointer is over one.
    pub tips: Vec<(Bounds, Vec<(String, Tone)>)>,
    /// Slider being dragged (its `hit`).
    pub drag: Option<HitId>,
    /// Slider the mouse wheel changes (its `hit`).
    pub selected: Option<HitId>,
}

pub fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(v) = ui.profile_page.as_ref() else { return };
    let in_popup = v.popup.and_then(|k| v.widgets.get(k)).is_some_and(|p| super::flex::contains(p.bounds(), v.pointer));
    for (k, widget) in v.widgets.iter().enumerate() {
        // Under an open popup nothing below it shows hover.
        let pointer = if in_popup && v.popup.is_some_and(|p| k < p) { [-1e6, -1e6] } else { v.pointer };
        let mut p = Painter::new(out, ui, v.scale, pointer, w, h);
        draw(&mut p, v, widget);
    }
    if !in_popup || v.popup.is_none() {
        // The most specific region under the pointer wins.
        if let Some((_, lines)) = v.tips.iter().filter(|(b, _)| super::flex::contains(*b, v.pointer))
            .min_by(|a, b| (a.0[2] * a.0[3]).total_cmp(&(b.0[2] * b.0[3]))) {
            let mut p = Painter::new(out, ui, v.scale, v.pointer, w, h);
            p.tooltip(lines);
        }
    }
}

fn draw(p: &mut Painter, v: &ProfileView, widget: &Widget) {
    let c = p.c;
    let s = p.scale;
    match widget {
        Widget::Card { b } => {
            p.panel(*b);
            let step = (3.0 * s).max(2.0);
            let mut y = b[1] + step;
            while y < b[1] + b[3] - 1.0 {
                p.fill([b[0] + 1.0, y, b[2] - 2.0, 1.0], [0.0, 0.0, 0.0, 0.14]);
                y += step;
            }
            p.vgradient([b[0], b[1], b[2], 150.0 * s], alpha(c.magenta, 0.07), alpha(c.magenta, 0.0));
        }
        Widget::Plate { b } => {
            p.fill(*b, alpha(c.body_bottom, 0.86));
            p.outline(*b, 1.0, alpha(c.cyan, 0.22));
            p.fill([b[0], b[1], b[2], 2.0 * s], alpha(c.cyan, 0.30));
        }
        Widget::Frame { b } => p.outline(*b, 1.0, alpha(c.cyan, 0.14)),
        Widget::Tab { b, label, selected, .. } => {
            let hot = p.hovered(*b);
            let color = if *selected { c.bright } else if hot { c.text } else { c.dim };
            let tw = super::settings_page::approx_width(label, size::PANE, s) + label.chars().count() as f32 * 2.2 * s;
            spaced(p, [b[0] + (b[2] - tw) * 0.5, b[1], tw + 4.0 * s, b[3]], label, size::PANE, color, 2.2 * s);
            if *selected {
                p.hgradient([b[0] + 6.0 * s, b[1] + b[3] - 3.0 * s, b[2] - 12.0 * s, 3.0 * s], c.cyan, c.magenta);
            } else if hot {
                p.fill([b[0] + 6.0 * s, b[1] + b[3] - 2.0 * s, b[2] - 12.0 * s, 1.0 * s], alpha(c.cyan, 0.45));
            }
        }
        Widget::Heading { b, text, detail } => {
            p.fill([b[0], b[1] + b[3] * 0.5 - 6.0 * s, 2.0 * s, 12.0 * s], c.magenta);
            let w = spaced(p, [b[0] + 9.0 * s, b[1], b[2] - 9.0 * s, b[3]], text, size::MICRO, alpha(c.cyan, 0.9), 1.6 * s);
            if !detail.is_empty() {
                let x = b[0] + 9.0 * s + w + 12.0 * s;
                p.text([x, b[1], (b[0] + b[2] - x).max(0.0), b[3]], detail, size::MICRO, c.faint);
            }
        }
        Widget::Text { b, text, size, tone, align } => {
            let color = c.tone(*tone);
            match align {
                Align::Left => p.text(*b, text, *size, color),
                Align::Center => p.text_center(*b, text, *size, color),
                Align::Right => p.text_right(*b, text, *size, color),
            }
        }
        Widget::Paragraph { b, text, size, tone } => p.paragraph(*b, text, *size, c.tone(*tone)),
        Widget::Button { b, label, primary, enabled, .. } => {
            let hot = *enabled && p.hovered(*b);
            neon_button(p, *b, label, *primary, *enabled, hot);
        }
        Widget::Chip { b, label, selected, enabled, .. } => {
            if *enabled {
                p.chip(*b, label, *selected);
            } else {
                p.fill(*b, c.chip);
                p.outline(*b, 1.0, alpha(c.faint, 0.25));
                p.text_center(*b, label, size::SMALL, alpha(c.faint, 0.7));
            }
        }
        Widget::Check { b, label, on, .. } => {
            let hot = p.hovered(*b);
            let th = 18.0 * s;
            let t = [b[0], b[1] + (b[3] - th) * 0.5, 34.0 * s, th];
            p.capsule(inset(t, -1.0, -1.0), if *on { alpha(c.cyan, 0.9) } else if hot { alpha(c.cyan, 0.5) } else { alpha(c.faint, 0.55) });
            p.capsule(t, if *on { mix(c.field, c.cyan, 0.38) } else { c.field });
            let r = th * 0.5 - 3.5 * s;
            let kx = if *on { t[0] + t[2] - th * 0.5 } else { t[0] + th * 0.5 };
            p.dot([kx, t[1] + th * 0.5], r, if *on { c.bright } else { c.dim });
            let x = t[0] + t[2] + 9.0 * s;
            p.text([x, b[1], b[0] + b[2] - x, b[3]], label, size::SMALL + 0.5, if *on || hot { c.bright } else { c.text });
        }
        Widget::Field { b, field, hint, .. } => p.field(*b, field, hint, false),
        Widget::Slider { b, track, label, fraction, value, modified, hit, editing } => {
            let active = v.drag == Some(*hit) || p.hovered(*b);
            let lw = track[0] - b[0] - 8.0 * s;
            let selected = v.selected == Some(*hit);
            if selected {
                p.hgradient(*b, alpha(c.cyan, 0.20), alpha(c.cyan, 0.05));
                p.outline(*b, 1.0, alpha(c.cyan, 0.75));
            }
            let active = active || selected;
            if *modified {
                p.dot([b[0] + 3.0 * s, b[1] + b[3] * 0.5], 2.5 * s, c.amber);
            }
            p.text([b[0] + 10.0 * s, b[1], lw - 10.0 * s, b[3]], label, size::SMALL + 0.5, if active { c.bright } else { c.text });
            let f = fraction.clamp(0.0, 1.0);
            let bar = [track[0], track[1] + track[3] * 0.5 - 2.0 * s, track[2], 4.0 * s];
            p.fill(bar, c.field);
            p.hgradient([bar[0], bar[1], bar[2] * f, bar[3]], alpha(c.cyan, 0.45), c.cyan);
            let knob = [bar[0] + bar[2] * f, bar[1] + bar[3] * 0.5];
            if active {
                p.dot(knob, 10.0 * s, alpha(c.cyan, 0.18));
            }
            p.dot(knob, 6.0 * s, c.bright);
            p.dot(knob, 2.5 * s, c.cyan);
            let vb = slider_value_box(*b, *track, s);
            match editing {
                Some(field) => p.number_field(vb, field, size::SMALL),
                None => {
                    let typing = p.hovered(vb);
                    if typing {
                        p.outline(vb, 1.0, alpha(c.cyan, 0.5));
                    }
                    p.text_right(inset(vb, 4.0 * s, 0.0), value, size::SMALL,
                        if typing { c.bright } else if *modified { c.amber } else { c.dim });
                }
            }
        }
        Widget::Select { b, value, open, enabled, .. } => {
            let (l, r) = select_arrows(*b);
            let hot = *enabled && (*open || p.hovered(*b));
            p.fill(*b, c.field);
            p.outline(*b, 1.0, if hot { alpha(c.cyan, 0.6) } else { alpha(c.faint, 0.45) });
            for (arrow, right) in [(l, false), (r, true)] {
                let ahot = *enabled && p.hovered(arrow);
                if ahot {
                    p.fill(inset(arrow, 1.0, 1.0), alpha(c.cyan, 0.14));
                }
                let (cx, cy, d) = (arrow[0] + arrow[2] * 0.5, arrow[1] + arrow[3] * 0.5, 4.0 * s);
                let color = if !*enabled { alpha(c.faint, 0.5) } else if ahot { c.bright } else { c.dim };
                if right {
                    p.triangle([cx - d * 0.6, cy - d], [cx + d * 0.8, cy], [cx - d * 0.6, cy + d], color);
                } else {
                    p.triangle([cx + d * 0.6, cy - d], [cx - d * 0.8, cy], [cx + d * 0.6, cy + d], color);
                }
            }
            p.fill([l[0] + l[2], b[1] + 5.0 * s, 1.0, b[3] - 10.0 * s], alpha(c.faint, 0.3));
            p.fill([r[0], b[1] + 5.0 * s, 1.0, b[3] - 10.0 * s], alpha(c.faint, 0.3));
            let mid = [l[0] + l[2] + 8.0 * s, b[1], r[0] - l[0] - l[2] - 16.0 * s, b[3]];
            p.text(mid, value, size::SMALL + 0.5, if !*enabled { c.faint } else if hot { c.bright } else { c.text });
            if *open {
                p.fill([b[0], b[1] + b[3] - 2.0 * s, b[2], 2.0 * s], c.cyan);
            }
        }
        Widget::Swatch { b, rgb, label, selected, .. } => {
            let hot = p.hovered(*b);
            let color = [rgb[0], rgb[1], rgb[2], 1.0];
            p.fill(*b, color);
            p.outline(*b, if *selected { 2.0 * s } else { 1.0 }, if *selected || hot { c.bright } else { alpha(c.faint, 0.6) });
            if !label.is_empty() {
                let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                p.text_center(*b, label, size::SMALL, if luma > 0.57 { [0.0, 0.0, 0.0, 1.0] } else { [1.0; 4] });
            }
        }
        Widget::ColorPicker { b, hsv, .. } => {
            let l = super::color_picker::layout(*b, s);
            let active = super::color_picker::part_at(&l, p.pointer, s);
            super::color_picker::draw(p, &l, *hsv, active);
        }
        Widget::Tile { b, thumb, label, badge, selected, fallback, .. } => {
            let hot = p.hovered(*b);
            p.fill(*b, if *selected { mix(c.card, c.cyan, 0.12) } else { c.card });
            let image = [b[0] + 4.0 * s, b[1] + 4.0 * s, b[2] - 8.0 * s, b[3] - 26.0 * s];
            match thumb {
                Thumb::Ready { .. } => p.thumb(image, *thumb, ""),
                Thumb::Pending => p.thumb(image, *thumb, ""),
                Thumb::Missing => p.text_center(image, &fallback.0, size::PANE, fallback.1),
            }
            p.outline(*b, if *selected { 2.0 * s } else { 1.0 }, if *selected { c.cyan } else if hot { alpha(c.cyan, 0.6) } else { alpha(c.faint, 0.4) });
            p.text_center([b[0] + 3.0 * s, b[1] + b[3] - 22.0 * s, b[2] - 6.0 * s, 20.0 * s], label, size::MICRO,
                if *selected || hot { c.bright } else { c.dim });
            if let Some(badge) = badge {
                p.tag([b[0] + b[2] - 4.0 * s, b[1] + 4.0 * s], true, badge, c.cyan);
            }
        }
        Widget::Card2 { b, title, lines, selected, .. } => {
            let hot = p.hovered(*b);
            p.fill(*b, if *selected { mix(c.card, c.cyan, 0.14) } else if hot { mix(c.card, c.cyan, 0.06) } else { c.card });
            p.outline(*b, 1.0, if *selected { c.cyan } else if hot { alpha(c.cyan, 0.55) } else { alpha(c.faint, 0.35) });
            let x = b[0] + 10.0 * s;
            let w = b[2] - 20.0 * s;
            p.paragraph([x, b[1] + 7.0 * s, w, 34.0 * s], title, size::BODY, if *selected || hot { c.bright } else { c.text });
            let mut y = b[1] + 42.0 * s;
            for (line, tone) in lines {
                p.text([x, y, w, 16.0 * s], line, size::MICRO, c.tone(*tone));
                y += 16.0 * s;
            }
        }
        Widget::Saber { a, b, width, color, lit } => saber(p, *a, *b, *width, *color, *lit),
        Widget::Kyber { b, color, lit, enabled, rank, .. } => {
            let hot = *enabled && p.hovered(*b);
            kyber(p, *b, *color, *lit, hot);
            let ink = if *lit { [0.02, 0.04, 0.08, 0.95] } else if hot { c.bright } else { alpha(c.faint, 0.9) };
            p.text_center([b[0], b[1] + 1.0 * s, b[2], b[3]], &rank.to_string(), size::BODY + 1.0, ink);
        }
        Widget::Side { b, title, order, color, selected, enabled, .. } => {
            let hot = *enabled && p.hovered(*b);
            p.fill(*b, if *selected { alpha(*color, 0.10) } else if hot { [1.0, 1.0, 1.0, 0.04] } else { alpha(c.field, 0.6) });
            p.outline(*b, if *selected { 2.0 * s } else { 1.0 }, if *selected { *color } else { alpha(c.faint, 0.45) });
            let y = b[1] + 24.0 * s;
            saber(p, [b[0] + 18.0 * s, y], [b[0] + b[2] - 18.0 * s, y], 3.0 * s, *color,
                if *selected { 1.0 } else if hot { 0.45 } else { 0.0 });
            let tc = if *selected { *color } else if *enabled { c.dim } else { alpha(c.faint, 0.6) };
            spaced(p, [b[0] + 18.0 * s, b[1] + b[3] - 30.0 * s, b[2] - 80.0 * s, 22.0 * s], title, size::PANE, tc, 2.4 * s);
            p.text_right([b[0], b[1] + b[3] - 30.0 * s, b[2] - 18.0 * s, 22.0 * s], order, size::SMALL,
                if *selected { c.bright } else { c.faint });
        }
        Widget::Star { b, on, .. } => {
            let hot = p.hovered(*b);
            star(p, *b, if *on { c.amber } else if hot { c.text } else { alpha(c.faint, 0.8) }, *on);
        }
        Widget::Scroll { b, first, total, visible } => p.scrollbar(*b, *first, *total, *visible),
        Widget::Divider { b } => p.fill(*b, alpha(c.faint, 0.18)),
        Widget::Popup { b } => {
            p.fill(inset(*b, -6.0 * s, -6.0 * s), [0.0, 0.0, 0.0, 0.35]);
            p.fill(*b, c.card);
            p.outline(*b, 1.0, alpha(c.cyan, 0.55));
        }
        Widget::Item { b, label, detail, selected, .. } => {
            let hot = p.hovered(*b);
            if *selected {
                p.fill(*b, alpha(c.cyan, 0.16));
                p.fill([b[0], b[1] + 3.0 * s, 2.0 * s, b[3] - 6.0 * s], c.cyan);
            } else if hot {
                p.fill(*b, alpha(c.cyan, 0.08));
            }
            let dw = if detail.is_empty() { 0.0 } else { p.width(detail, size::MICRO) + 12.0 * s };
            p.text([b[0] + 10.0 * s, b[1], b[2] - 20.0 * s - dw, b[3]], label, size::SMALL + 0.5,
                if *selected || hot { c.bright } else { c.text });
            if !detail.is_empty() {
                p.text_right([b[0], b[1], b[2] - 10.0 * s, b[3]], detail, size::MICRO, c.faint);
            }
        }
        Widget::Area { .. } => {}
        Widget::Callout { from, to } => {
            p.polyline(&[*from, *to], 1.2 * s, alpha(c.cyan, 0.75));
            p.dot(*to, 4.5 * s, alpha(c.cyan, 0.25));
            p.dot(*to, 2.6 * s, c.cyan);
        }
    }
}

/// A hilt with a glowing blade grown to `lit` of the way from `a` to `b`.
fn saber(p: &mut Painter, a: [f32; 2], b: [f32; 2], width: f32, color: Rgba, lit: f32) {
    let c = p.c;
    let s = p.scale;
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt().max(1.0);
    let d = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let hilt = (40.0 * s).min(len * 0.3);
    let at = |t: f32| [a[0] + d[0] * t, a[1] + d[1] * t];
    // Hilt: steel body with a dark grip band and an emitter ring.
    p.polyline(&[a, at(hilt)], width * 2.2, mix(c.dim, [0.75, 0.78, 0.82, 1.0], 0.5));
    for t in [hilt * 0.25, hilt * 0.45, hilt * 0.65] {
        p.polyline(&[at(t), at(t + 2.0 * s)], width * 2.4, alpha([0.10, 0.10, 0.12, 1.0], 0.9));
    }
    p.polyline(&[at(hilt - 3.0 * s), at(hilt)], width * 2.8, [0.85, 0.87, 0.9, 1.0]);
    let lit = lit.clamp(0.0, 1.0);
    if lit <= 0.0 {
        return;
    }
    let tip = at(hilt + (len - hilt) * lit);
    let base = at(hilt);
    for (w, a) in [(width * 5.0, 0.07), (width * 3.0, 0.18), (width * 1.8, 0.55)] {
        p.polyline(&[base, tip], w, alpha(color, a * lit.max(0.4)));
    }
    p.polyline(&[base, tip], width * 0.8, mix(color, [1.0; 4], 0.75));
}

/// Five-pointed star centred in `b`, filled or outlined.
fn star(p: &mut Painter, b: Bounds, color: Rgba, filled: bool) {
    let s = p.scale;
    let (cx, cy) = (b[0] + b[2] * 0.5, b[1] + b[3] * 0.5 + 1.0 * s);
    let (outer, inner) = (b[3].min(b[2]) * 0.40, b[3].min(b[2]) * 0.17);
    let point = |k: usize| {
        let r = if k % 2 == 0 { outer } else { inner };
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
        [cx + r * a.cos(), cy + r * a.sin()]
    };
    let pts: Vec<[f32; 2]> = (0..10).map(point).collect();
    if filled {
        for k in 0..10 {
            p.triangle([cx, cy], pts[k], pts[(k + 1) % 10], color);
        }
    } else {
        let mut ring = pts.clone();
        ring.push(pts[0]);
        p.polyline(&ring, 1.4 * s, color);
    }
}

/// A faceted crystal: a tall hexagon split into lit facets.
fn kyber(p: &mut Painter, b: Bounds, color: Rgba, lit: bool, hot: bool) {
    let c = p.c;
    let s = p.scale;
    let (cx, cy) = (b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
    let (hw, hh) = (9.0 * s, 14.0 * s);
    let top = [cx, cy - hh];
    let bottom = [cx, cy + hh];
    let tl = [cx - hw, cy - hh * 0.35];
    let tr = [cx + hw, cy - hh * 0.35];
    let bl = [cx - hw, cy + hh * 0.45];
    let br = [cx + hw, cy + hh * 0.45];
    let center = [cx, cy];
    if lit {
        p.dot(center, 12.0 * s, alpha(color, if hot { 0.22 } else { 0.12 }));
        let light = mix(color, [1.0; 4], 0.45);
        let dark = mix(color, [0.0, 0.0, 0.0, 1.0], 0.25);
        p.triangle(top, tl, center, light);
        p.triangle(top, tr, center, color);
        p.triangle(tl, bl, center, color);
        p.triangle(tr, br, center, dark);
        p.triangle(bl, bottom, center, dark);
        p.triangle(br, bottom, center, mix(dark, [0.0, 0.0, 0.0, 1.0], 0.2));
    } else {
        let fill = if hot { alpha(color, 0.22) } else { alpha(c.field, 0.9) };
        for (a, b2) in [(top, tl), (top, tr), (tl, bl), (tr, br), (bl, bottom), (br, bottom)] {
            p.triangle(a, b2, center, fill);
        }
    }
    let rim = if lit { mix(color, [1.0; 4], 0.3) } else if hot { color } else { alpha(c.faint, 0.75) };
    p.polyline(&[top, tr, br, bottom, bl, tl, top], 1.2 * s, rim);
}
