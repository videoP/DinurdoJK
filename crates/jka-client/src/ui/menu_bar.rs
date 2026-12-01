//! Native in-game menu bar (JOIN, SERVERS, PROFILE, ...): the header above
//! every in-game menu page, in the Settings page's look. Geometry is shared
//! by drawing and `app::settings_page` hit testing; the DINURDOJK wordmark
//! is a GPU neon sign (`neon_labels`), like the frontend footer's. No egui.
use super::{
    flex::{self, Bounds},
    kit::{alpha, Painter},
    settings_page::{approx_width, sign_text, spaced_center, NeonLabel, HEADER_GAS},
    UiSnapshot, UiVertex,
};

#[derive(Clone, Debug, PartialEq)]
pub struct MenuBarView {
    pub items: Vec<String>,
    pub selected: usize,
    pub hover: Option<usize>,
    /// Bar height in physical pixels (the chrome's header band).
    pub height: f32,
}

const GUTTER: f32 = 40.0;
const ITEM_TEXT: f32 = 12.5;
const TRACKING: f32 = 1.8;

#[derive(Clone, Debug, Default)]
pub struct BarLayout {
    pub scale: f32,
    pub bar: Bounds,
    /// Wordmark left edge, baseline and cap height.
    pub brand: [f32; 3],
    pub items: Vec<Bounds>,
}

pub fn layout(v: &MenuBarView, width: u32, height: u32) -> BarLayout {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let s = h / 1125.0;
    let g = (GUTTER * s).min(w * 0.03);
    let bar = [0.0, 0.0, w, v.height.max(1.0)];
    let cap = (bar[3] * 0.28).max(8.0);
    let brand_w = crate::neon_menu::font::measure(crate::neon_menu::TITLE) * cap;
    let mut x = g + brand_w + 52.0 * s;
    let items = v.items.iter().map(|item| {
        let iw = approx_width(item, ITEM_TEXT, s) + item.chars().count() as f32 * TRACKING * s + 40.0 * s;
        let b = [x, 0.0, iw, bar[3]];
        x += iw;
        b
    }).collect();
    BarLayout { scale: s, bar, brand: [g, bar[3] * 0.5 + cap * 0.5, cap], items }
}

pub fn hit(l: &BarLayout, p: [f32; 2]) -> Option<usize> {
    l.items.iter().position(|b| flex::contains(*b, p))
}

pub fn contains(l: &BarLayout, p: [f32; 2]) -> bool {
    flex::contains(l.bar, p)
}

pub fn neon_labels(v: &MenuBarView, width: u32, height: u32) -> Vec<NeonLabel> {
    let l = layout(v, width, height);
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    vec![NeonLabel {
        text: sign_text(crate::neon_menu::TITLE),
        x: l.brand[0] / w,
        baseline: l.brand[1] / h,
        cap: l.brand[2] / h,
        gas: HEADER_GAS,
        power: 0.85,
    }]
}

pub(crate) fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(v) = ui.menu_bar.as_ref() else { return };
    let l = layout(v, w, h);
    let mut p = Painter::new(out, ui, l.scale, [0.0, 0.0], w, h);
    let c = p.c;
    let s = l.scale;
    let b = l.bar;
    p.vgradient(b, alpha(c.body_top, 0.97), alpha(c.body_top, 0.86));
    p.hgradient([b[0], b[3] - 1.0, b[2] * 0.5, 1.0], alpha(c.cyan, 0.05), alpha(c.cyan, 0.22));
    p.hgradient([b[2] * 0.5, b[3] - 1.0, b[2] * 0.5, 1.0], alpha(c.cyan, 0.22), alpha(c.magenta, 0.05));
    for (i, (ib, label)) in l.items.iter().zip(&v.items).enumerate() {
        let selected = i == v.selected;
        let hovered = v.hover == Some(i);
        let text_w = ib[2] - 40.0 * s;
        let tx = ib[0] + 20.0 * s;
        if selected {
            p.vgradient(*ib, alpha(c.cyan, 0.0), alpha(c.cyan, 0.12));
            let y = ib[3] - 3.0 * s;
            p.hgradient([tx - 4.0 * s, y - 4.0 * s, text_w + 8.0 * s, 4.0 * s], alpha(c.cyan, 0.20), alpha(c.magenta, 0.20));
            p.hgradient([tx - 4.0 * s, y, text_w + 8.0 * s, 3.0 * s], c.cyan, c.magenta);
        } else if hovered {
            p.vgradient(*ib, alpha(c.text, 0.0), alpha(c.text, 0.05));
            p.fill([tx, ib[3] - 3.0 * s, text_w, s.max(1.0)], alpha(c.dim, 0.8));
        }
        let color = if selected { c.bright } else if hovered { c.text } else { c.dim };
        spaced_center(&mut p, [ib[0], ib[1], ib[2], ib[3] - 2.0 * s], label, ITEM_TEXT, color, TRACKING * s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_hit_where_drawn_and_follow_the_wordmark() {
        let v = MenuBarView { items: vec!["JOIN".into(), "SERVERS".into()], selected: 0, hover: None, height: 86.0 };
        let l = layout(&v, 2560, 1440);
        let centre = |b: Bounds| [b[0] + b[2] * 0.5, b[1] + b[3] * 0.5];
        assert_eq!(hit(&l, centre(l.items[1])), Some(1));
        assert!(l.items[0][0] > l.brand[0]);
        assert_eq!(hit(&l, [l.brand[0] + 1.0, 40.0]), None);
    }
}
