//! Fishing uses the console kit and a single layout for paint and pointer input.
use super::{
    flex::{contains, Bounds, Container, Flex},
    kit::{alpha, mix, size, Painter},
    UiSnapshot, UiVertex,
};

#[derive(Clone, Debug)]
pub enum View {
    Hud(Hud),
    Inventory(Inventory),
}

#[derive(Clone, Debug)]
pub struct Hud {
    pub title: String,
    pub detail: String,
    pub line: f32,
    pub power: Option<f32>,
    pub warning: bool,
    pub pulse: f32,
    pub opacity: f32,
    /// Smaller lines below the detail.
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Fish {
    pub name: &'static str,
    pub kg: f32,
    pub cm: f32,
    pub rare: bool,
    pub feeds: &'static str,
}

#[derive(Clone, Debug)]
pub struct Inventory {
    pub catch: Option<Fish>,
    pub slots: [Option<Fish>; 4],
    pub forced: bool,
    pub best: bool,
    pub record: f32,
    pub rod: usize,
    pub lure: usize,
    /// What the chosen rod and lure are good and bad at.
    pub card: [String; 3],
    /// Keeping the catch means finishing it off on the ground.
    pub by_hand: bool,
    pub pointer: [f32; 2],
}

#[derive(Clone, Copy)]
pub enum Action {
    Rod(usize),
    Lure(usize),
    Keep,
    Release,
    Drop(usize),
    Close,
}

fn rows<const N: usize>(
    panel: Bounds,
    scale: f32,
    heights: [f32; N],
    pad: f32,
    gap: f32,
) -> [Bounds; N] {
    let mut flex = Flex::new();
    let nodes = heights.map(|h| flex.band(h * scale));
    let root = flex.node(
        Container::column()
            .width(panel[2])
            .height(panel[3])
            .pad(pad * scale, pad * scale)
            .gap(gap * scale),
        &nodes,
    );
    flex.compute(root, panel[2], panel[3]);
    nodes.map(|node| {
        let [x, y, w, h] = flex.bounds(node);
        [x + panel[0], y + panel[1], w, h]
    })
}

fn split([x, y, w, h]: Bounds, right: f32, gap: f32) -> (Bounds, Bounds) {
    ([x, y, w - right - gap, h], [x + w - right, y, right, h])
}

const RODS: [&str; 3] = ["Spinning", "Tenkara", "Fly"];

fn columns<const N: usize>([x, y, w, h]: Bounds, gap: f32) -> [Bounds; N] {
    let each = (w - gap * (N as f32 - 1.0)) / N as f32;
    std::array::from_fn(|i| [x + (each + gap) * i as f32, y, each, h])
}

struct Layout {
    rods: [Bounds; 3],
    lures: [Bounds; 2],
    card: Bounds,
    panel: Bounds,
    scale: f32,
    title: Bounds,
    close: Bounds,
    name: Bounds,
    stats: Bounds,
    keep: Bounds,
    release: Bounds,
    carried: Bounds,
    slots: [(Bounds, Bounds); 4],
    footer: Bounds,
}

impl Inventory {
    fn layout(&self, w: f32, h: f32) -> Layout {
        let portrait = self.catch.is_some();
        let s = (h / 925.0).clamp(0.78, 1.85).min(w / 440.0).min(h / 535.0);
        let width = 396.0 * s;
        let height = if portrait { 476.0 } else { 482.0 } * s;
        let x = if portrait {
            w - width - 22.0 * s
        } else {
            (w - width) * 0.5
        };
        let panel = [x, (h - height) * 0.5, width, height];
        let [head, name, stats, actions, rods, lures, card, carried, a, b, c, d, footer] = if portrait {
            let [head, name, stats, actions, carried, a, b, c, d, footer] = rows(
                panel,
                s,
                [28., 32., 25., 35., 22., 46., 46., 46., 46., 20.],
                20.,
                10.,
            );
            [head, name, stats, actions, [0.; 4], [0.; 4], [0.; 4], carried, a, b, c, d, footer]
        } else {
            let [head, rods, lures, card, carried, a, b, c, d, footer] =
                rows(panel, s, [28., 30., 30., 52., 22., 46., 46., 46., 46., 20.], 20., 10.);
            [head, [0.; 4], [0.; 4], [0.; 4], rods, lures, card, carried, a, b, c, d, footer]
        };
        let (title, close) = split(head, 66.0 * s, 8.0 * s);
        let (keep, release) = split(actions, (actions[2] - 10.0 * s) * 0.5, 10.0 * s);
        let slots = [a, b, c, d].map(|row| {
            let (info, [x, y, w, h]) = split(row, 70.0 * s, 6.0 * s);
            (info, [x, y + 6.0 * s, w, h - 12.0 * s])
        });
        Layout {
            rods: columns(rods, 8.0 * s),
            lures: columns(lures, 8.0 * s),
            card,
            panel,
            scale: s,
            title,
            close,
            name,
            stats,
            keep,
            release,
            carried,
            slots,
            footer,
        }
    }

    pub fn hit(&self, w: u32, h: u32) -> Option<Action> {
        let l = self.layout(w as f32, h as f32);
        let over = |b| contains(b, self.pointer);
        if over(l.close) {
            return Some(Action::Close);
        }
        if self.catch.is_some() {
            if over(l.keep) && self.slots.iter().any(Option::is_none) {
                return Some(Action::Keep);
            }
            if over(l.release) {
                return Some(Action::Release);
            }
        } else if let Some(i) = l.rods.iter().position(|b| over(*b)) {
            return Some(Action::Rod(i));
        } else if let Some(i) = l.lures.iter().position(|b| over(*b)) {
            return Some(Action::Lure(i));
        }
        l.slots.iter().enumerate().find_map(|(i, (_, drop))| {
            (self.slots[i].is_some() && over(*drop)).then_some(Action::Drop(i))
        })
    }
}

fn inventory(p: &mut Painter<'_>, l: Layout, data: &Inventory) {
    let c = p.c;
    let s = l.scale;
    p.panel(l.panel);
    let count = data.slots.iter().flatten().count();
    let title = match data.catch {
        Some(fish) if fish.rare => "RARE CATCH",
        Some(_) => "CATCH LANDED",
        None => "FISH INVENTORY",
    };
    p.text(
        l.title,
        title,
        size::PANE,
        if data.catch.is_some_and(|f| f.rare) {
            c.amber
        } else {
            c.cyan
        },
    );
    p.button(l.close, "Close", false, true, c.cyan);
    if let Some(fish) = data.catch {
        p.text(l.name, fish.name, 23.0, c.bright);
        let (stats, record) = split(l.stats, 143.0 * s, 5.0 * s);
        p.text(
            stats,
            &format!("{:.2} kg   /   {:.1} cm", fish.kg, fish.cm),
            size::PANE,
            c.text,
        );
        if data.forced {
            p.text_right(record, "DEBUG WEIGHT", size::SMALL, c.amber);
        } else if data.best {
            p.text_right(record, "PERSONAL BEST", size::SMALL, c.amber);
        } else {
            p.text_right(
                record,
                &format!("Best  {:.2} kg", data.record),
                size::SMALL,
                c.dim,
            );
        }
        p.button(
            l.keep,
            if count == 4 {
                "Sling full"
            } else if data.by_hand {
                "Unhook"
            } else {
                "Keep on back"
            },
            true,
            count < 4,
            c.cyan,
        );
        p.button(l.release, "Release", false, true, c.cyan);
    } else {
        for (i, b) in l.rods.into_iter().enumerate() {
            p.button(b, RODS[i], i == data.rod, true, c.cyan);
        }
        let lures = if data.rod == 0 { ["Bobber", "Sinking lure"] } else { ["Dry fly", "Wet fly"] };
        for (i, b) in l.lures.into_iter().enumerate() {
            p.button(b, lures[i], i == data.lure, true, c.cyan);
        }
        notes(p, l.card, &data.card);
    }
    p.text(l.carried, "ON BACK", size::SMALL, c.cyan);
    p.text_right(l.carried, &format!("{count} / 4"), size::BODY, c.text);
    for (i, (info, drop)) in l.slots.into_iter().enumerate() {
        let [x, y, w, h] = info;
        p.fill(info, alpha(c.field, 0.8));
        let label = [x + 10.0 * s, y, w - 15.0 * s, h];
        if let Some(fish) = data.slots[i] {
            p.text(
                [label[0], y, label[2], h * 0.55],
                fish.name,
                size::PANE,
                if fish.rare { c.amber } else { c.bright },
            );
            p.text(
                [label[0], y + h * 0.49, label[2], h * 0.45],
                &format!("~{:.2} kg   /   {:.1} cm   /   {}", fish.kg, fish.cm, fish.feeds),
                size::SMALL,
                c.dim,
            );
            p.button(drop, "Drop", false, true, c.danger);
        } else {
            p.text(label, "Empty slot", size::BODY, c.faint);
        }
    }
    p.text(
        l.footer,
        if data.catch.is_some() && count == 4 {
            "Drop a fish to make space"
        } else {
            "Session only"
        },
        size::SMALL,
        c.dim,
    );
    p.text_right(l.footer, "ESC   Close", size::SMALL, c.dim);
}

/// Lines of small text that share the height of `b`.
fn notes(p: &mut Painter<'_>, [x, y, w, h]: Bounds, lines: &[String]) {
    let each = h / lines.len().max(1) as f32;
    for (i, line) in lines.iter().enumerate() {
        p.text([x, y + each * i as f32, w, each], line, size::SMALL, p.c.dim);
    }
}

fn hud(p: &mut Painter<'_>, data: &Hud, w: f32, h: f32) {
    let s = p.scale;
    let c = p.c;
    let compact = data.detail.is_empty() && data.power.is_none();
    let width = if compact && data.title.len() <= 16 {
        236.0
    } else {
        330.0
    } * s;
    let height = if data.power.is_some() {
        88.0
    } else if compact {
        44.0
    } else {
        68.0
    } * s;
    let extra = data.notes.len() as f32 * 17.0 * s;
    let height = height + extra;
    let panel = [
        (w * 0.019).max(10.0 * s),
        h * 0.68 - height * 0.5,
        width,
        height,
    ];
    let start = p.out.len();
    p.panel(panel);
    let accent = if data.warning {
        mix(c.amber, c.danger, data.pulse)
    } else {
        c.cyan
    };
    let (header, detail) = if let Some(power) = data.power {
        let [head, rail, detail] = rows(panel, s, [22., 8., 18.], 12., 8.);
        p.fill(rail, c.field);
        p.fill([rail[0], rail[1], rail[2] * power, rail[3]], c.cyan);
        (head, detail)
    } else if data.detail.is_empty() {
        (rows(panel, s, [20.], 12., 0.)[0], [0.; 4])
    } else {
        let [head, detail] = rows(panel, s, [20., 18.], 12., 6.);
        (head, detail)
    };
    let (title, range) = if data.line > 0.0 {
        split(header, 75.0 * s, 5.0 * s)
    } else {
        (header, [0.; 4])
    };
    p.text(title, &data.title, size::PANE, accent);
    if data.line > 0.0 {
        p.text_right(range, &format!("{:.1} m", data.line), size::BODY, c.bright);
    }
    p.text(
        detail,
        &data.detail,
        size::BODY,
        if data.warning { c.amber } else { c.text },
    );
    if extra > 0.0 {
        let pad = 12.0 * s;
        notes(p, [panel[0] + pad, panel[1] + height - extra - pad * 0.6, width - pad * 2.0, extra], &data.notes);
    }
    if data.opacity < 1.0 {
        for v in &mut p.out[start..] {
            v.color[3] = (v.color[3] as f32 * data.opacity).round() as u8;
        }
    }
}

pub(super) fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    match &ui.fishing {
        Some(View::Inventory(data)) if ui.mode == super::OverlayMode::FishInventory => {
            let l = data.layout(w as f32, h as f32);
            let mut p = Painter::new(out, ui, l.scale, data.pointer, w, h);
            inventory(&mut p, l, data);
        }
        Some(View::Hud(data)) if ui.video.draw_2d && ui.mode == super::OverlayMode::None => {
            let s = (h as f32 / 925.0)
                .clamp(0.78, 2.0)
                .min(w as f32 / 386.0)
                .min(h as f32 / 360.0);
            let mut p = Painter::new(out, ui, s, [-1.; 2], w, h);
            hud(&mut p, data, w as f32, h as f32);
        }
        _ => {}
    }
}
