use super::{
    draw_control, draw_scrollbar, item_height, subtitle, ButtonView, Control, Hit, Item, ItemKind,
    Layout, SettingsView,
};
use crate::ui::{
    flex::{Bounds, Container, Flex},
    kit::{alpha, inset, mix, size, Painter},
};

pub(super) fn row_height(item: &Item) -> f32 {
    match &item.kind {
        ItemKind::Buttons(_) => 42.0,
        ItemKind::Section(_) => 28.0,
        _ => item_height(item),
    }
}

pub(super) fn rows(view: &SettingsView, scale: f32) -> (Vec<(f32, bool)>, f32) {
    let mut flex = Flex::new();
    let bands: Vec<_> = view
        .items
        .iter()
        .map(|item| flex.band(row_height(item) * scale))
        .collect();
    let root = flex.node(Container::column().width(1.0).gap(5.0 * scale), &bands);
    flex.compute(root, 1.0, 1.0);
    (
        bands
            .iter()
            .map(|&band| (flex.bounds(band)[1], false))
            .collect(),
        flex.bounds(root)[3],
    )
}

pub(super) fn frame(
    view: &SettingsView,
    width: f32,
    gutter: f32,
    content: f32,
    scale: f32,
) -> (Bounds, Bounds, Bounds) {
    let w = (width - 2.0 * gutter).min(700.0 * scale).max(1.0);
    let x = (width - w) * 0.5;
    let y = view.top + 24.0 * scale;
    let padding = (24.0 * scale).min(w * 0.08);
    let header_h = 64.0 * scale;
    let room = (view.bottom - y - 18.0 * scale).max(1.0);
    let h = (header_h + content + 2.0 * padding).min(room);
    let mut flex = Flex::new();
    let header = flex.band(header_h);
    let list = flex.spring();
    let root = flex.node(
        Container::column().width(w).height(h).pad(padding, padding),
        &[header, list],
    );
    flex.compute(root, w, h);
    let offset = |[left, top, width, height]: Bounds| [x + left, y + top, width, height];
    (
        [x, y, w, h],
        offset(flex.bounds(header)),
        offset(flex.bounds(list)),
    )
}

pub(super) fn action_bounds(bounds: Bounds, count: usize, scale: f32) -> Vec<Bounds> {
    let [x, y, w, h] = bounds;
    let mut flex = Flex::new();
    let buttons: Vec<_> = (0..count).map(|_| flex.spring()).collect();
    let row = flex.node(
        Container::row()
            .width(w)
            .height(h)
            .gap(8.0 * scale)
            .align(taffy::prelude::AlignItems::STRETCH),
        &buttons,
    );
    flex.compute(row, w, h);
    buttons
        .into_iter()
        .map(|button| {
            let [left, top, width, height] = flex.bounds(button);
            [x + left, y + top, width, height]
        })
        .collect()
}

fn action(p: &mut Painter, bounds: Bounds, label: &str, primary: bool, enabled: bool, hot: bool) {
    let c = p.c;
    let fill = match (enabled, primary, hot) {
        (false, _, _) => alpha(c.chip, 0.4),
        (true, true, true) => mix(c.chip, c.cyan, 0.45),
        (true, true, false) => mix(c.chip, c.cyan, 0.28),
        (true, false, true) => mix(c.chip, c.text, 0.18),
        (true, false, false) => c.chip,
    };
    p.fill(bounds, fill);
    p.outline(
        bounds,
        1.0,
        if enabled && (hot || primary) {
            c.cyan
        } else {
            alpha(c.dim, 0.42)
        },
    );
    p.text_center(
        inset(bounds, 5.0 * p.scale, 0.0),
        label,
        14.0,
        if enabled { c.bright } else { c.faint },
    );
}

fn actions(
    p: &mut Painter,
    view: &SettingsView,
    row: usize,
    parts: &[Bounds],
    buttons: &[ButtonView],
) {
    for (index, (&bounds, button)) in parts.iter().zip(buttons).enumerate() {
        action(
            p,
            bounds,
            &button.label,
            button.primary,
            button.enabled,
            view.hover == Some(Hit::Button(row, index)),
        );
    }
}

pub(super) fn draw(p: &mut Painter, view: &SettingsView, layout: &Layout) {
    let c = p.c;
    let s = p.scale;
    p.fill(layout.card, alpha(c.body_bottom, 0.97));
    p.outline(layout.card, 1.0, alpha(c.dim, 0.55));

    let [x, y, w, h] = layout.title;
    p.text([x, y, w, 31.0 * s], &view.title, 24.0, c.bright);
    p.text([x, y + 32.0 * s, w, 19.0 * s], &view.summary, 13.0, c.dim);
    p.fill([x, y + h - 1.0, w, 1.0], alpha(c.dim, 0.4));

    for (row, (item, rect)) in view.items.iter().zip(&layout.items).enumerate() {
        if !rect.visible {
            continue;
        }
        let b = rect.bounds;
        match &item.kind {
            ItemKind::Section(label) => {
                p.text(
                    [b[0], b[1] + 5.0 * s, b[2], b[3] - 5.0 * s],
                    label,
                    14.0,
                    c.bright,
                );
            }
            ItemKind::Buttons(buttons) => actions(p, view, row, &rect.parts, buttons),
            ItemKind::Note { text, tone } => p.text(b, text, size::SMALL, c.tone(*tone)),
            ItemKind::Row {
                label,
                control,
                enabled,
            } => {
                let [_, y, label_width, height] = rect.label;
                let help = subtitle(&item.help);
                let color = if *enabled { c.text } else { c.faint };
                let w = (label_width + 18.0 * s).min((rect.control[0] - b[0] - 8.0 * s).max(1.0));
                if help.is_empty() {
                    p.text([b[0], y, w, height], label, 13.5, color);
                } else {
                    p.text([b[0], y + 3.0 * s, w, 19.0 * s], label, 13.5, color);
                    p.text([b[0], y + 22.0 * s, w, 18.0 * s], help, size::SMALL, c.dim);
                }
                match control {
                    Control::Action {
                        label,
                        primary,
                        enabled: active,
                    } => {
                        if let Some(&bounds) = rect.parts.first() {
                            action(
                                p,
                                bounds,
                                label,
                                *primary,
                                *enabled && *active,
                                view.hover == Some(Hit::Button(row, 0)),
                            );
                        }
                    }
                    Control::Actions(buttons) => actions(p, view, row, &rect.parts, buttons),
                    _ => draw_control(p, view, rect, row, control, *enabled),
                }
            }
            _ => {}
        }
    }
    draw_scrollbar(p, view, layout);

    if let (Some(footer), Some(bounds)) = (&view.footer, layout.footer) {
        p.text_center(bounds, &footer.hint, size::SMALL, c.text);
    }
}
