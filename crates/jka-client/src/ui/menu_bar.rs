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
    pub hover: Option<BarHit>,
    /// The EXIT dropdown is open.
    pub exit_open: bool,
    /// Bar height in physical pixels (the chrome's header band).
    pub height: f32,
}

/// What the pointer is over in the bar or its EXIT dropdown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BarHit {
    Item(usize),
    Exit,
    /// Index into `EXIT_OPTIONS`.
    ExitOption(usize),
}

pub const EXIT_LABEL: &str = "EXIT";
pub const EXIT_OPTIONS: [&str; 2] = ["Exit to main menu", "Exit to desktop"];

const GUTTER: f32 = 40.0;
const ITEM_TEXT: f32 = 12.5;
const TRACKING: f32 = 1.8;
const OPTION_TEXT: f32 = 12.0;
const OPTION_H: f32 = 40.0;
const MENU_W: f32 = 230.0;

#[derive(Clone, Debug, Default)]
pub struct BarLayout {
    pub scale: f32,
    pub bar: Bounds,
    /// Wordmark left edge, baseline and cap height.
    pub brand: [f32; 3],
    pub items: Vec<Bounds>,
    /// EXIT item at the bar's right end.
    pub exit: Bounds,
    /// Open dropdown panel and its option rows (empty when closed).
    pub menu: Option<Bounds>,
    pub options: Vec<Bounds>,
}

pub fn layout(v: &MenuBarView, width: u32, height: u32) -> BarLayout {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let s = h / 1125.0;
    let g = (GUTTER * s).min(w * 0.03);
    let bar = [0.0, 0.0, w, v.height.max(1.0)];
    let cap = (bar[3] * 0.28).max(8.0);
    let brand_w = crate::neon_menu::font::measure(crate::neon_menu::TITLE) * cap;
    let item_w = |item: &str| approx_width(item, ITEM_TEXT, s) + item.chars().count() as f32 * TRACKING * s + 40.0 * s;
    let mut x = g + brand_w + 52.0 * s;
    let items = v.items.iter().map(|item| {
        let iw = item_w(item);
        let b = [x, 0.0, iw, bar[3]];
        x += iw;
        b
    }).collect();
    let exit_w = item_w(EXIT_LABEL);
    let exit = [w - g - exit_w, 0.0, exit_w, bar[3]];
    let (menu, options) = if v.exit_open {
        let mw = (MENU_W * s).max(exit_w);
        let (pad, row) = (6.0 * s, OPTION_H * s);
        let menu = [w - g - mw, bar[3] + 4.0 * s, mw, pad * 2.0 + row * EXIT_OPTIONS.len() as f32];
        let options = (0..EXIT_OPTIONS.len())
            .map(|i| [menu[0] + pad, menu[1] + pad + row * i as f32, mw - pad * 2.0, row])
            .collect();
        (Some(menu), options)
    } else {
        (None, Vec::new())
    };
    BarLayout { scale: s, bar, brand: [g, bar[3] * 0.5 + cap * 0.5, cap], items, exit, menu, options }
}

pub fn hit(l: &BarLayout, p: [f32; 2]) -> Option<BarHit> {
    if let Some(i) = l.options.iter().position(|b| flex::contains(*b, p)) {
        return Some(BarHit::ExitOption(i));
    }
    if flex::contains(l.exit, p) {
        return Some(BarHit::Exit);
    }
    l.items.iter().position(|b| flex::contains(*b, p)).map(BarHit::Item)
}

/// The bar or its open dropdown covers `p`.
pub fn contains(l: &BarLayout, p: [f32; 2]) -> bool {
    flex::contains(l.bar, p) || l.menu.is_some_and(|m| flex::contains(m, p))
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
    let entries = l.items.iter().zip(v.items.iter().map(String::as_str)).enumerate()
        .map(|(i, (ib, label))| (ib, label, i == v.selected, v.hover == Some(BarHit::Item(i))))
        .chain(std::iter::once((&l.exit, EXIT_LABEL, v.exit_open, v.hover == Some(BarHit::Exit))));
    for (ib, label, selected, hovered) in entries {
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
    if let Some(menu) = l.menu {
        p.vgradient(menu, alpha(c.body_top, 0.98), alpha(c.body_top, 0.94));
        p.outline(menu, s.max(1.0), alpha(c.cyan, 0.35));
        for (i, (ob, label)) in l.options.iter().zip(EXIT_OPTIONS).enumerate() {
            let hovered = v.hover == Some(BarHit::ExitOption(i));
            if hovered {
                p.hgradient(*ob, alpha(c.cyan, 0.16), alpha(c.magenta, 0.10));
            }
            let color = if hovered { c.bright } else { c.text };
            p.text([ob[0] + 14.0 * s, ob[1], ob[2] - 28.0 * s, ob[3]], label, OPTION_TEXT, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_hit_where_drawn_and_follow_the_wordmark() {
        let mut v = MenuBarView {
            items: vec!["JOIN".into(), "SERVERS".into()], selected: 0, hover: None, exit_open: false, height: 86.0,
        };
        let l = layout(&v, 2560, 1440);
        let centre = |b: Bounds| [b[0] + b[2] * 0.5, b[1] + b[3] * 0.5];
        assert_eq!(hit(&l, centre(l.items[1])), Some(BarHit::Item(1)));
        assert!(l.items[0][0] > l.brand[0]);
        assert_eq!(hit(&l, [l.brand[0] + 1.0, 40.0]), None);
        assert_eq!(hit(&l, centre(l.exit)), Some(BarHit::Exit));
        v.exit_open = true;
        let l = layout(&v, 2560, 1440);
        assert_eq!(hit(&l, centre(l.options[1])), Some(BarHit::ExitOption(1)));
        assert!(contains(&l, centre(l.options[1])));
    }
}
