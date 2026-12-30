//! Native performance overlay (`cg_drawFPS` bitmask): shared screen regions,
//! console-neon card styling and the right-hand section column.
//!
//! Two builders share this module. The column (frame card, breakdown, input
//! latency, present mode, scene, threads, client) is transient UI rebuilt
//! with the 2 Hz telemetry. The frame graph strip and the renderer counters
//! card are render-thread geometry rebuilt at 30 Hz (`ui/frametime_graph.rs`).
//! Both draw plain `UiVertex` quads through `ui::kit`, so they share one look,
//! one font and one region layout. No egui pass is involved.
//!
//! Units: frame rates are FPS, costs are milliseconds.
use super::flex::Bounds;
use super::kit::{alpha, size, Painter, Rgba};
use super::{CullDebugMode, UiSnapshot, UiVertex};
use crate::performance::{overlay as bits, Limit, SPARK_BINS, TOP_GPU_PASSES};

const MARGIN: f32 = 14.0;
pub(in crate::ui) const GAP: f32 = 8.0;
pub(in crate::ui) const PAD: f32 = 12.0;
const RENDERER_W: f32 = 520.0;
pub(in crate::ui) const TITLE_H: f32 = 22.0;
pub(in crate::ui) const LINE: f32 = 18.0;
pub(in crate::ui) const SMALL_LINE: f32 = 15.0;

// Column metrics at 1080 lines. Text sizes are `Painter` nominal sizes.
const COLUMN_W: f32 = 320.0;
const PAD_X: f32 = 14.0;
const PAD_TOP: f32 = 14.0;
/// Space above a section heading that does not start its card.
const LEAD: f32 = 11.0;
const HEAD_H: f32 = 18.0;
const ROW: f32 = 21.0;
const CELL: f32 = 20.0;
const CELL_GAP: f32 = 24.0;
const METER: f32 = 30.0;
const PASS: f32 = 30.0;
const SEGMENTS: f32 = 24.0;
/// Label line above a segmented bar.
const BAR_LABEL: f32 = 22.0;
const HERO_H: f32 = 52.0;
const GRAPH_H: f32 = 76.0;
const TEXT: f32 = 15.5;
const TEXT_ROW: f32 = 14.4;
const TEXT_HEAD: f32 = 13.3;
const TEXT_TAG: f32 = 12.0;
const TEXT_HERO: f32 = 54.0;
const TEXT_LOW: f32 = 27.0;
const THREAD_ROWS: usize = 10;

// One colour per kind of thing: blue CPU work, gray waiting, green GPU,
// yellow map and scene, purple memory. The theme's red means a problem.
const CPU_COLOR: Rgba = [0.33, 0.62, 1.00, 1.0];
pub(in crate::ui) const GPU_COLOR: Rgba = [0.36, 0.85, 0.48, 1.0];
const SCENE_COLOR: Rgba = [0.96, 0.80, 0.32, 1.0];
const MEMORY_COLOR: Rgba = [0.72, 0.52, 1.00, 1.0];
const WAIT_COLOR: Rgba = [0.52, 0.55, 0.64, 1.0];

/// Prepare, Wait (swapchain acquire), Encode, Submit, Present, Other/pacing.
pub(in crate::ui) const PHASES: [(&str, Rgba); 6] = [
    ("Prepare", [0.20, 0.40, 0.92, 1.0]),
    ("Wait", [0.74, 0.76, 0.82, 1.0]),
    ("Encode", CPU_COLOR),
    ("Submit", [0.62, 0.84, 1.00, 1.0]),
    ("Present", WAIT_COLOR),
    ("Other", [0.35, 0.37, 0.45, 1.0]),
];
/// Drawing order of `PHASES`: work first, then waiting.
pub(in crate::ui) const STACK: [usize; 6] = [0, 2, 3, 1, 4, 5];

/// Main thread tick in order. Server is the solo game only; View is camera,
/// crosshair and visibility; Scene builds the snapshot the renderer draws.
const MAIN_STAGES: [(&str, Rgba); 6] = [
    ("Network", [0.20, 0.32, 0.78, 1.0]),
    ("Server", [0.20, 0.46, 0.98, 1.0]),
    ("Game", [0.30, 0.62, 1.00, 1.0]),
    ("View", [0.26, 0.76, 0.96, 1.0]),
    ("Scene", [0.56, 0.84, 1.00, 1.0]),
    ("UI", [0.80, 0.92, 1.00, 1.0]),
];

/// Overlay text and spacing scale; nominal sizes are points at 1080 lines.
pub(in crate::ui) fn overlay_scale(h: u32) -> f32 {
    (h as f32 / 1080.0).clamp(0.6, 2.5)
}

/// Screen regions around the section column: the graph strip along the bottom
/// and the renderer card on the left. Column and card end above the strip.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::ui) struct Regions {
    pub scale: f32,
    pub graph: Option<Bounds>,
    pub renderer: Option<Bounds>,
    /// Lowest edge available to the column.
    bottom: f32,
}

pub(in crate::ui) fn regions(w: u32, h: u32, inputs: ColumnInputs) -> Regions {
    let s = overlay_scale(h);
    let (fw, fh) = (w as f32, h as f32);
    let m = MARGIN * s;
    let inner_w = (fw - 2.0 * m).max(0.0);
    let graph = (inputs.flags & bits::GRAPH != 0).then(|| {
        let gh = (fh * 0.205).clamp(120.0 * s, 300.0 * s).min((fh - 2.0 * m).max(0.0));
        [m, fh - m - gh, inner_w, gh]
    });
    let bottom = graph.map_or(fh - m, |g| g[1] - GAP * s);
    let renderer = (inputs.flags & bits::RENDERER != 0).then(|| {
        // Keep clear of the column when there is room; never narrower than
        // a readable card (it may then overlap the column on tiny windows).
        let left = column_plan(w, h, inputs).map_or(fw - m, |plan| plan.total[0] - GAP * s);
        let rw = (RENDERER_W * s).min((left - m).max(300.0 * s)).min(inner_w);
        [m, m, rw, (bottom - m).max(0.0)]
    });
    Regions { scale: s, graph, renderer, bottom }
}

/// Everything the column's size depends on; the HUD editor rectangle is
/// built from the same values as the drawn sections.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColumnInputs {
    pub flags: u16,
    pub gpu: bool,
    pub cull: bool,
    pub threads: usize,
}

impl ColumnInputs {
    pub(in crate::ui) fn from_snapshot(ui: &UiSnapshot) -> Self {
        Self {
            flags: ui.video.draw_fps,
            gpu: ui.perf.gpu_ms.is_some(),
            cull: ui.video.cull_debug != CullDebugMode::Off,
            threads: super::ThreadPerfStats::listed_count(&ui.threads),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Section { Card, Breakdown, Latency, Display, Scene, Threads, Client, Cull }

impl Section {
    const ALL: [Self; 8] = [Self::Card, Self::Breakdown, Self::Latency, Self::Display,
        Self::Scene, Self::Threads, Self::Client, Self::Cull];

    fn shown(self, i: &ColumnInputs) -> bool {
        let bit = match self {
            Self::Card => bits::CARD,
            Self::Breakdown => bits::BREAKDOWN,
            Self::Latency => bits::LATENCY,
            Self::Display => bits::PRESENT | bits::RESOLUTION,
            Self::Scene => bits::SCENE,
            Self::Threads => bits::THREADS,
            Self::Client => bits::CLIENT,
            Self::Cull => return i.cull,
        };
        i.flags & bit != 0
    }

    /// Height without [`LEAD`]; each value mirrors its drawing function.
    fn height(self, i: &ColumnInputs) -> f32 {
        let rows = |n: usize| n as f32 * ROW;
        let cells = |n: usize| n.div_ceil(2) as f32 * CELL;
        match self {
            Self::Card => HERO_H + 8.0 + GRAPH_H + 10.0 + BAR_LABEL + SEGMENTS + 3.0 * METER + 3.0 * 7.0
                + if i.flags & bits::BREAKDOWN != 0 { BAR_LABEL + SEGMENTS + 2.0 * cells(6) + 7.0 } else { 0.0 },
            Self::Breakdown => HEAD_H
                + if i.gpu { TOP_GPU_PASSES as f32 * PASS } else { ROW },
            Self::Latency => HEAD_H + SEGMENTS + cells(4) + 6.0 + rows(3),
            Self::Display => HEAD_H + rows((i.flags & bits::PRESENT != 0) as usize
                + (i.flags & bits::RESOLUTION != 0) as usize),
            Self::Scene => HEAD_H + ROW + cells(SCENE_CELLS),
            Self::Threads => HEAD_H + SEGMENTS + cells(4) + 6.0 + rows(i.threads.clamp(1, THREAD_ROWS))
                + if i.threads > THREAD_ROWS { HEAD_H } else { 0.0 },
            Self::Client => 4.0 * HEAD_H + 3.0 * LEAD
                + cells(CLIENT_CELLS) + cells(GHOUL2_CELLS) + CELL + cells(EFFECT_CELLS) + cells(WORK_CELLS),
            Self::Cull => HEAD_H + cells(5) + 36.0,
        }
    }
}
const SCENE_CELLS: usize = 5;
const CLIENT_CELLS: usize = 8;
const GHOUL2_CELLS: usize = 8;
const EFFECT_CELLS: usize = 16;
const WORK_CELLS: usize = 12;

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct ColumnPlan {
    pub scale: f32,
    /// One card per column, rightmost first.
    pub cards: Vec<Bounds>,
    pub sections: Vec<(Section, Bounds)>,
    pub total: Bounds,
}

/// Sections flow down from the top-right corner and continue in a new card to
/// the left when the height runs out. A slightly too tall stack shrinks to
/// stay in one card, and small windows shrink until every card fits.
pub(in crate::ui) fn column_plan(w: u32, h: u32, i: ColumnInputs) -> Option<ColumnPlan> {
    if !bits::column(i.flags) { return None; }
    let base = overlay_scale(h);
    let m = MARGIN * base;
    let bottom = regions(w, h, ColumnInputs { flags: i.flags & bits::GRAPH, ..i }).bottom;
    let room = [(w as f32 - 2.0 * m).max(1.0), (bottom - m).max(1.0)];
    let list: Vec<(Section, f32)> = Section::ALL.into_iter().filter(|s| s.shown(&i))
        .map(|s| (s, s.height(&i))).collect();
    let chrome = PAD_TOP + PAD;
    let stacked = chrome + list.iter().map(|(_, h)| h).sum::<f32>() + LEAD * (list.len() - 1) as f32;
    let single = room[1] / (stacked * base);
    let mut s = if (0.85..1.0).contains(&single) { base * single } else { base };
    loop {
        let limit = room[1] / s + 0.01;
        let mut columns: Vec<(f32, Vec<(Section, f32, f32)>)> = Vec::new();
        for &(section, height) in &list {
            match columns.last_mut() {
                Some((used, items)) if *used + LEAD + height + PAD <= limit => {
                    items.push((section, *used + LEAD, height));
                    *used += LEAD + height;
                }
                _ => columns.push((PAD_TOP + height, vec![(section, PAD_TOP, height)])),
            }
        }
        let width = (columns.len() as f32 * (COLUMN_W + GAP) - GAP) * s;
        let tallest = columns.iter().map(|(used, _)| used + PAD).fold(0.0, f32::max);
        if (width > room[0] || tallest > limit) && s > base * 0.1 {
            s *= 0.94;
            continue;
        }
        let (right, top) = (w as f32 - m, m);
        let mut plan = ColumnPlan { scale: s, ..ColumnPlan::default() };
        for (n, (used, items)) in columns.iter().enumerate() {
            let x = right - (n as f32 * (COLUMN_W + GAP) + COLUMN_W) * s;
            plan.cards.push([x, top, COLUMN_W * s, (used + PAD) * s]);
            plan.sections.extend(items.iter().map(|&(section, y, height)|
                (section, [x + PAD_X * s, top + y * s, (COLUMN_W - 2.0 * PAD_X) * s, height * s])));
        }
        plan.total = [right - width, top, width, tallest * s];
        return Some(plan);
    }
}

/// `x, y, width, height` of the section column (HUD editor bounds).
pub(in crate::ui) fn perf_column_rect(w: u32, h: u32, inputs: ColumnInputs) -> [f32; 4] {
    column_plan(w, h, inputs).map_or([0.0; 4], |plan| plan.total)
}

pub(in crate::ui) fn thread_page(thread_count: usize, rows: usize, requested: u32) -> (usize, usize, std::ops::Range<usize>) {
    let capacity = rows.max(1);
    let pages = thread_count.div_ceil(capacity).max(1);
    let page = (requested as usize).min(pages - 1);
    let start = (page * capacity).min(thread_count);
    (page, pages, start..(start + capacity).min(thread_count))
}

// ---------------------------------------------------------------- styling --

/// The theme's dim tone is too dark for small text over a moving scene.
pub(in crate::ui) fn label_color(c: &super::kit::Palette) -> Rgba {
    std::array::from_fn(|i| c.dim[i] + (c.text[i] - c.dim[i]) * 0.55)
}

/// Dark console body with a neon top edge.
pub(in crate::ui) fn card(p: &mut Painter, b: Bounds) {
    let c = p.c;
    let s = p.scale;
    p.vgradient(b, alpha(c.body_top, 0.90), alpha(c.body_bottom, 0.90));
    p.fill([b[0], b[1], b[2], (2.0 * s).max(1.0)], c.cyan);
}

/// Draws `body` first, then slides a card surface sized to what was drawn
/// beneath it. `body` receives the padded content origin and returns the
/// content height.
pub(in crate::ui) fn card_fit(p: &mut Painter, b: Bounds, body: impl FnOnce(&mut Painter, Bounds) -> f32) {
    let pad = PAD * p.scale;
    let start = p.out.len();
    let used = body(p, [b[0] + pad, b[1] + pad, b[2] - 2.0 * pad, b[3] - 2.0 * pad]);
    let content = p.out.split_off(start);
    card(p, [b[0], b[1], b[2], (used + 2.0 * pad).min(b[3])]);
    p.out.extend_from_slice(&content);
}

/// Small dim caption with a hairline filling the rest of the row.
pub(in crate::ui) fn subhead(p: &mut Painter, b: Bounds, label: &str, color: Rgba) {
    let c = p.c;
    let tw = p.width(label, size::MICRO);
    p.text(b, label, size::MICRO, color);
    let x = b[0] + tw + 8.0 * p.scale;
    if x < b[0] + b[2] {
        p.fill([x, b[1] + b[3] * 0.5, b[0] + b[2] - x, 1.0], alpha(c.cyan, 0.10));
    }
}

/// One-pixel black drop shadow under text drawn straight over the scene.
pub(in crate::ui) fn shadow_text(p: &mut Painter, b: Bounds, text: &str, size: f32, color: Rgba, right: bool) {
    let o = p.scale.max(1.0);
    let shade = [0.0, 0.0, 0.0, 0.82 * color[3]];
    let shifted = [b[0] + o, b[1] + o, b[2], b[3]];
    if right {
        p.text_right(shifted, text, size, shade);
        p.text_right(b, text, size, color);
    } else {
        p.text(shifted, text, size, shade);
        p.text(b, text, size, color);
    }
}

pub(in crate::ui) fn fmt_ms(ms: f32) -> String {
    if !ms.is_finite() || ms < 0.0 {
        "--".to_owned()
    } else if ms < 1.0 {
        format!("{ms:.3}")
    } else if ms < 10.0 {
        format!("{ms:.2}")
    } else {
        format!("{ms:.1}")
    }
}

pub(in crate::ui) fn fmt_count(n: u64) -> String {
    match n {
        1_000_000_000.. => format!("{:.2}G", n as f64 / 1e9),
        1_000_000.. => format!("{:.2}M", n as f64 / 1e6),
        10_000.. => format!("{:.1}K", n as f64 / 1e3),
        _ => n.to_string(),
    }
}

// ----------------------------------------------------------------- column --

pub(in crate::ui) fn build_perf_column(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(plan) = column_plan(w, h, ColumnInputs::from_snapshot(ui)) else { return };
    let mut p = Painter::new(out, ui, plan.scale, [-1.0, -1.0], w, h);
    p.c.dim = label_color(&p.c);
    for b in &plan.cards {
        card(&mut p, *b);
    }
    for (section, b) in &plan.sections {
        let mut col = Column { s: p.scale, x: b[0], y: b[1], w: b[2], p: &mut p };
        match section {
            Section::Card => frame_card(&mut col, ui),
            Section::Breakdown => gpu_passes(&mut col, ui),
            Section::Latency => latency(&mut col, ui),
            Section::Display => display(&mut col, ui, w, h),
            Section::Scene => scene(&mut col, ui),
            Section::Threads => threads(&mut col, ui),
            Section::Client => client(&mut col, ui),
            Section::Cull => culling(&mut col, ui),
        }
    }
}

/// Cursor over one section; every call draws a line and moves down by the
/// height [`Section::height`] counts for it.
struct Column<'a, 'p> {
    p: &'a mut Painter<'p>,
    s: f32,
    x: f32,
    y: f32,
    w: f32,
}

impl Column<'_, '_> {
    fn line(&mut self, height: f32) -> Bounds {
        let b = [self.x, self.y, self.w, height * self.s];
        self.y += height * self.s;
        b
    }
    fn space(&mut self, height: f32) { self.y += height * self.s; }

    fn head(&mut self, title: &str, detail: &str, color: Rgba) {
        let c = self.p.c;
        let b = self.line(HEAD_H);
        self.p.text(b, title, TEXT_HEAD, color);
        self.p.text_right(b, detail, TEXT_HEAD, c.dim);
    }

    /// `label .... tag value unit`, right-aligned value with a dim unit.
    fn value(&mut self, b: Bounds, label: &str, value: &str, unit: &str, color: Rgba, size: f32, tag: &str) {
        let c = self.p.c;
        self.p.text(b, label, size, c.dim);
        let mut right = b[2];
        if !unit.is_empty() {
            self.p.text_right(b, unit, size, c.dim);
            right -= self.p.width(unit, size) + 4.0 * self.s;
        }
        self.p.text_right([b[0], b[1], right, b[3]], value, size, color);
        if !tag.is_empty() {
            right -= self.p.width(value, size) + 8.0 * self.s;
            self.p.text_right([b[0], b[1], right, b[3]], tag, TEXT_TAG, c.danger);
        }
    }
    fn row(&mut self, label: &str, value: &str, unit: &str) {
        let color = self.p.c.bright;
        self.row_color(label, value, unit, color);
    }
    fn row_color(&mut self, label: &str, value: &str, unit: &str, color: Rgba) {
        let b = self.line(ROW);
        self.value(b, label, value, unit, color, TEXT_ROW, "");
    }

    /// Value row with a bar of `fraction` underneath.
    fn meter(&mut self, label: &str, value: &str, unit: &str, tag: &str, fraction: f32, color: Rgba) {
        let c = self.p.c;
        let b = self.line(METER);
        self.value([b[0], b[1], b[2], 22.0 * self.s], label, value, unit, c.bright, TEXT, tag);
        self.track([b[0], b[1] + 25.0 * self.s, b[2], 5.0 * self.s], fraction, color);
    }
    fn track(&mut self, b: Bounds, fraction: f32, color: Rgba) {
        let c = self.p.c;
        self.p.fill(b, alpha(c.bar, 1.0));
        let fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
        self.p.fill([b[0], b[1], b[2] * fraction, b[3]], color);
    }

    /// One bar split into `parts`, filling `total`.
    fn segments(&mut self, parts: impl Iterator<Item = (f32, Rgba)>, total: f32) {
        let c = self.p.c;
        let b = self.line(SEGMENTS);
        let bar = [b[0], b[1] + 2.0 * self.s, b[2], 18.0 * self.s];
        self.p.fill(bar, alpha(c.bar, 1.0));
        let (mut x, end) = (bar[0], bar[0] + bar[2]);
        for (value, color) in parts {
            let width = if total > 0.0 { (value.max(0.0) / total * bar[2]).min(end - x) } else { 0.0 };
            self.p.fill([x, bar[1], width, bar[3]], color);
            x += width.max(0.0);
        }
    }

    /// Value row over a segmented bar, with an optional legend.
    fn split_bar(&mut self, label: &str, value: f32, tag: &str, parts: [(&str, f32, Rgba); 6], legend: bool) {
        let bright = self.p.c.bright;
        let b = self.line(BAR_LABEL);
        self.value(b, label, &ms(value), "ms", bright, TEXT, tag);
        self.segments(parts.iter().map(|&(_, v, color)| (v, color)), parts.iter().map(|part| part.1).sum());
        if legend {
            self.cells(&parts.map(|(name, v, color)| (Some(color), name, ms(v), "ms")));
        }
    }

    /// Two-column grid of `(swatch, label, value, unit)`.
    fn cells(&mut self, items: &[(Option<Rgba>, &str, String, &str)]) {
        let c = self.p.c;
        let s = self.s;
        let cw = (self.w - CELL_GAP * s) * 0.5;
        for pair in items.chunks(2) {
            let line = self.line(CELL);
            for (i, (swatch, label, value, unit)) in pair.iter().enumerate() {
                let mut b = [line[0] + i as f32 * (cw + CELL_GAP * s), line[1], cw, line[3]];
                if let Some(color) = swatch {
                    let side = 9.0 * s;
                    self.p.fill([b[0], b[1] + (b[3] - side) * 0.5, side, side], *color);
                    b[0] += side + 7.0 * s;
                    b[2] -= side + 7.0 * s;
                }
                self.value(b, label, value, unit, c.bright, TEXT_ROW, "");
            }
        }
    }
}

const MISSING: &str = "--";
fn ms(value: f32) -> String {
    if !value.is_finite() || value < 0.0 { MISSING.to_owned() }
    else if value < 10.0 { format!("{value:.2}") } else { format!("{value:.1}") }
}
fn short_ms(value: f32) -> String {
    if !value.is_finite() || value < 0.0 { MISSING.to_owned() }
    else if value < 1.0 { format!("{value:.2}") } else { format!("{value:.1}") }
}
fn opt_ms(value: Option<f32>) -> String { value.map_or_else(|| MISSING.to_owned(), short_ms) }
fn low(value: Option<f32>) -> String { value.map_or_else(|| MISSING.to_owned(), |v| format!("{v:.0}")) }

/// Stacked phase columns. `red` marks frames above it with a red tip.
fn phase_graph(p: &mut Painter, b: Bounds, bins: &[[f32; 6]; SPARK_BINS], axis: f32, red: f32) {
    let c = p.c;
    p.fill(b, alpha(c.bar, 0.55));
    let per_ms = b[3] / axis.max(0.05);
    let col = b[2] / bins.len() as f32;
    let bar = if col >= 3.0 { col - 1.0 } else { col };
    for (i, phases) in bins.iter().enumerate() {
        let total: f32 = phases.iter().sum();
        if total <= 0.0 {
            continue;
        }
        let x = b[0] + i as f32 * col;
        let ceiling = b[1] + b[3] - (total * per_ms).clamp(1.0, b[3]);
        let mut top = b[1] + b[3];
        for (value, color) in STACK.map(|i| (phases[i], PHASES[i].1)) {
            let length = (value.max(0.0) * per_ms).min(top - ceiling);
            if length > 0.0 {
                top -= length;
                p.fill([x, top, bar, length], color);
            }
        }
        if total > red {
            p.fill([x, ceiling, bar, (3.0 * p.scale).max(1.0)], c.danger);
        }
    }
}

/// Frames this far above the usual one are hitches worth a red tip.
pub(in crate::ui) fn hitch_ms(d: &crate::performance::Distribution) -> f32 {
    (d.p50_ms * 1.5).max(d.p99_ms)
}

fn frame_card(col: &mut Column, ui: &UiSnapshot) {
    let (s, c) = (col.s, col.p.c);
    let perf = &ui.perf;
    let d = perf.history.distribution;
    let frame = if perf.fps > 0.0 { (1000.0 / perf.fps) as f32 } else { 0.0 };

    let b = col.line(HERO_H);
    let fps = format!("{:.0}", perf.fps);
    col.p.text(b, &fps, TEXT_HERO, c.bright);
    let unit_x = b[0] + col.p.width(&fps, TEXT_HERO) + 6.0 * s;
    col.p.text([unit_x, b[1] + 22.0 * s, 40.0 * s, 24.0 * s], "fps", 16.6, c.cyan);
    // Current / 1% low / lowest of the last two seconds. Rates are FPS; ms is
    // for the parts of a frame.
    const LOW_W: f32 = 78.0;
    for (i, (label, value)) in [("1% low", d.low_1_fps), ("2 s lowest", perf.history.lowest_fps)].into_iter().enumerate() {
        let right = b[0] + b[2] - (1 - i) as f32 * LOW_W * s;
        let left = right - (LOW_W - 8.0) * s;
        let text = low(value);
        col.p.text_right([left, b[1] + 2.0 * s, right - left, 16.0 * s], label, TEXT_HEAD, c.dim);
        col.p.text_right([left, b[1] + 19.0 * s, right - left, 28.0 * s], &text, TEXT_LOW, c.bright);
        let slash = right - col.p.width(&text, TEXT_LOW) - 5.0 * s;
        col.p.text_right([left, b[1] + 19.0 * s, slash - left, 28.0 * s], "/", TEXT_LOW, c.dim);
    }
    col.space(8.0);
    let b = col.line(GRAPH_H);
    phase_graph(col.p, b, &perf.history.bins, perf.history.axis_ms, hitch_ms(&d));
    col.space(10.0);

    let split = ui.video.draw_fps & bits::BREAKDOWN != 0;

    // Render thread. The bar is the whole frame; the value is only work:
    // Wait and Present mostly wait for the GPU or the compositor.
    let phases = perf.history.phase_ms;
    let cpu = phases[0] + phases[2] + phases[3];
    let gpu = perf.history.gpu.mean_ms;
    let limit = crate::performance::limit(frame, cpu, gpu);
    let tag = |on: bool| if on { "limit" } else { "" };
    col.split_bar(if split { "CPU, render thread" } else { "CPU" }, cpu, tag(limit == Some(Limit::Cpu)),
        STACK.map(|i| (PHASES[i].0, phases[i], PHASES[i].1)), split);
    col.space(7.0);
    if split {
        let stages = perf.main_stages_ms;
        col.split_bar("CPU, main thread", stages.iter().sum(), "",
            std::array::from_fn(|i| (MAIN_STAGES[i].0, stages[i], MAIN_STAGES[i].1)), true);
        col.space(7.0);
    }
    col.meter("GPU", &gpu.map_or_else(|| MISSING.to_owned(), ms), "ms", tag(limit == Some(Limit::Gpu)),
        gpu.unwrap_or(0.0) / frame, GPU_COLOR);
    for (label, bytes) in [("VRAM", perf.vram), ("RAM", perf.ram)] {
        col.space(7.0);
        let gib = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
        let (text, fraction) = match bytes {
            None | Some([0, _]) => (MISSING.to_owned(), 0.0),
            Some([used, 0]) => (format!("{:.1}", gib(used)), 0.0),
            Some([used, total]) => (format!("{:.1} / {:.1}", gib(used), gib(total)), used as f32 / total as f32),
        };
        col.meter(label, &text, "GB", "", fraction, if fraction > 0.95 { c.danger } else { MEMORY_COLOR });
    }
}

fn gpu_passes(col: &mut Column, ui: &UiSnapshot) {
    col.head("Slowest GPU passes", "may overlap", GPU_COLOR);
    if ui.perf.gpu_ms.is_none() {
        col.row("GPU timing not available yet", "", "");
        return;
    }
    let gpu = ui.perf.history.gpu;
    let fresh = gpu.readback_age_ms.is_some_and(|age| age <= 1000.0);
    let ranked = &gpu.ranked[..if fresh { gpu.ranked_count } else { 0 }];
    let axis = gpu.frame_span_ms.unwrap_or(0.0).max(ranked.first().map_or(0.0, |pass| pass.ms)).max(0.000_001);
    let c = col.p.c;
    for pass in ranked {
        let b = col.line(PASS);
        col.value([b[0], b[1], b[2], ROW * col.s], &pass_name(pass.name), &ms(pass.ms), "ms", c.bright, TEXT_ROW, "");
        col.track([b[0], b[1] + 23.0 * col.s, b[2], 3.0 * col.s], pass.ms / axis, GPU_COLOR);
    }
}

/// Profiler labels are identifiers: `ocean_surface` reads "Ocean surface".
fn pass_name(label: &str) -> String {
    let mut name = label.replace('_', " ");
    let first = name.split(' ').next().map_or(0, str::len);
    let upper = if matches!(&name[..first], "ui" | "rc" | "rt" | "ssr" | "fx" | "ao") { first } else { 1 };
    if let Some(head) = name.get_mut(..upper) { head.make_ascii_uppercase(); }
    name
}

const LATENCY_PARTS: [(&str, Rgba); 4] = [
    ("Simulate", PHASES[0].1),
    ("Latch", PHASES[2].1),
    ("Render", PHASES[3].1),
    ("Display", WAIT_COLOR),
];

/// Mouse event to screen. The client times event to simulation to view latch
/// to the end of the Present call; PresentMon times the start of Present to
/// the first scanout. The Present call itself is in both, so it is taken out
/// of the render part. Means over the same half second, not one traced click.
pub(in crate::ui) fn latency_parts(event_to_sim: f32, sim_to_latch: f32, event_to_present: f32,
    present_call: f32, display: Option<f32>) -> ([f32; 4], f32) {
    let overlap = if display.is_some() { present_call.max(0.0) } else { 0.0 };
    let render = (event_to_present - event_to_sim - sim_to_latch - overlap).max(0.0);
    let parts = [event_to_sim, sim_to_latch, render, display.unwrap_or(0.0)];
    (parts, parts.iter().sum())
}

fn latency(col: &mut Column, ui: &UiSnapshot) {
    let c = col.p.c;
    let q = &ui.perf;
    let display = q.presentmon.display_ms.map(|v| v as f32);
    let fresh = q.input_latency_samples != 0;
    let measured = match (q.input_event_to_sim_ms, q.input_sim_to_render_ms, q.input_event_to_present_call_ms) {
        (Some(sim), Some(latch), Some(present)) => Some((latency_parts(sim as f32, latch as f32,
            present as f32, q.cpu_present_ms as f32, display), present as f32)),
        _ => None,
    };
    col.head("Input latency", if fresh { "mouse" } else if measured.is_some() { "last mouse move" } else { "move the mouse" }, CPU_COLOR);
    let (parts, total) = measured.map_or(([0.0; 4], 0.0), |(m, _)| m);
    col.segments(parts.into_iter().zip(LATENCY_PARTS).map(|(v, (_, color))| (v, color)), total);
    let cells: Vec<_> = LATENCY_PARTS.iter().enumerate().map(|(i, (name, color))| {
        let value = if i == 3 { opt_ms(display) }
            else if measured.is_some() { short_ms(parts[i]) } else { MISSING.to_owned() };
        (Some(*color), *name, value, "ms")
    }).collect();
    col.cells(&cells);
    col.space(6.0);
    match (display, measured) {
        (Some(_), Some(_)) => col.row("Input to screen", &short_ms(total), "ms"),
        (Some(_), None) => col.row("Input to screen", MISSING, "ms"),
        (None, _) if q.presentmon.mode_label().is_some() => col.row("Input to screen", MISSING, "ms"),
        (None, _) => col.row_color("Input to screen", &q.presentmon.unavailable(), "", c.dim),
    }
    col.row("Input to present", &opt_ms(measured.map(|(_, present)| present)), "ms");
    col.row("Worst to present", &opt_ms(q.input_event_to_present_call_max_ms.map(|v| v as f32)), "ms");
}

fn display(col: &mut Column, ui: &UiSnapshot, w: u32, h: u32) {
    let c = col.p.c;
    let flags = ui.video.draw_fps;
    col.head("Display", "", c.bright);
    if flags & bits::PRESENT != 0 {
        let pm = ui.perf.presentmon;
        match pm.mode_label() {
            Some(mode) => col.row("Present mode", mode, ""),
            None => col.row_color("Present mode", &pm.unavailable(), "", c.dim),
        }
    }
    if flags & bits::RESOLUTION != 0 {
        col.row("Resolution", &format!("{w} x {h}"), "");
    }
}

fn scene(col: &mut Column, ui: &UiSnapshot) {
    let q = ui.perf.scene;
    col.head("Scene", "", SCENE_COLOR);
    let map = ui.perf_map.trim_start_matches("maps/").trim_end_matches(".bsp");
    col.row("Map", if map.is_empty() { MISSING } else { map }, "");
    // The GPU culls after this count, so it is only an upper bound there.
    let bound = if q.culled_view.is_none() { "<" } else { "" };
    let cells: [_; SCENE_CELLS] = [
        (None, "World draws", fmt_count(u64::from(q.world_draws)), ""),
        (None, "World tris", format!("{bound}{}", fmt_count(q.world_triangles)), ""),
        (None, "PVS culled", fmt_count(u64::from(q.culled_pvs)), ""),
        (None, "View culled", q.culled_view.map_or_else(|| "on GPU".to_owned(), |n| fmt_count(u64::from(n))), ""),
        (None, "Model tris", fmt_count(q.model_triangles), ""),
    ];
    col.cells(&cells);
}

/// Main (game), Render, the engine's own worker pools, everything else
/// (driver, audio device, OS). Percent of one core each.
pub(in crate::ui) fn thread_groups(threads: &[super::ThreadPerfStats]) -> [f32; 4] {
    let mut groups = [0.0; 4];
    for thread in threads {
        let group = match &*thread.name {
            "MAIN" => 0,
            "RENDER" => 1,
            name if name.starts_with("jka-") || name.starts_with("pipeline-compile") || name.starts_with("WORKER ")
                || name.starts_with("EVENT ") || name.starts_with("ASSET ") || name.starts_with("BACKGROUND ")
                || name == "MAP LOADER" || name == "UI CATALOG" => 2,
            _ => 3,
        };
        groups[group] += thread.busy_percent;
    }
    groups
}

/// How much of the machine is used and by what, then the threads doing work.
fn threads(col: &mut Column, ui: &UiSnapshot) {
    let (s, c) = (col.s, col.p.c);
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from));
    let groups = thread_groups(&ui.threads);
    let busy = groups.iter().sum::<f32>() / 100.0;
    col.head("Threads", &format!("{busy:.1} of {cores} cores busy"), CPU_COLOR);
    let names = [("Game", PHASES[0].1), ("Render", PHASES[2].1), ("Workers", PHASES[3].1), ("Other", WAIT_COLOR)];
    col.segments(groups.into_iter().zip(names).map(|(v, (_, color))| (v, color)), cores as f32 * 100.0);
    let cells: Vec<_> = groups.iter().zip(names)
        .map(|(v, (name, color))| (Some(color), name, format!("{v:.0}"), "%")).collect();
    col.cells(&cells);
    col.space(6.0);
    // Stable pool order, so load changes do not shuffle the rows.
    let listed: Vec<_> = ui.threads.iter().filter(|t| t.listed()).collect();
    let (page, pages, range) = thread_page(listed.len(), THREAD_ROWS, ui.video.perf_thread_page);
    for thread in &listed[range] {
        let b = col.line(ROW);
        let name = super::diagnostics::compact_thread_name(&thread.name);
        let color = if thread.busy_percent >= 75.0 { c.danger } else if thread.idle_updates > 0 { c.dim } else { c.bright };
        col.p.text([b[0], b[1], 112.0 * s, b[3]], &name, TEXT_ROW, c.dim);
        col.p.text_right(b, &format!("{:.0}%", thread.busy_percent), TEXT_ROW, color);
        let bar = if thread.busy_percent >= 75.0 { c.danger } else { CPU_COLOR };
        col.track([b[0] + 120.0 * s, b[1] + 8.0 * s, b[2] - 164.0 * s, 5.0 * s], thread.busy_percent / 100.0, bar);
    }
    if pages > 1 {
        let b = col.line(HEAD_H);
        col.p.text(b, &format!("Page {} of {pages}, r_perfThreadPage", page + 1), TEXT_HEAD, c.dim);
    }
}

fn client(col: &mut Column, ui: &UiSnapshot) {
    let q = &ui.perf;
    let cell = |label: &'static str, value: String, unit: &'static str| (None, label, value, unit);
    let time = |label: &'static str, value: f64| (None, label, ms(value as f32), "ms");
    let count = |label: &'static str, value: u64| (None, label, fmt_count(value), "");
    col.head("Client", &format!("{} ms", ms(q.client_total_ms as f32)), CPU_COLOR);
    let cells: [_; CLIENT_CELLS] = [
        time("Snapshot", q.client_snapshot_ms), time("Events", q.client_events_ms),
        time("Entities", q.client_entity_present_ms), time("Players", q.client_player_present_ms),
        time("Followed", q.client_followed_player_ms), time("Audio", q.client_audio_ms),
        time("G2 pose", q.ghoul2_pose_ms), time("G2 skin", q.ghoul2_skin_ms),
    ];
    col.cells(&cells);
    col.space(LEAD);
    col.head("Ghoul2", "", SCENE_COLOR);
    let cells: [_; GHOUL2_CELLS] = [
        count("Poses", u64::from(q.ghoul2_pose_evals)), count("Surfaces", u64::from(q.ghoul2_surfaces)),
        count("Motion", u64::from(q.ghoul2_motion_pose_evals)), time("Motion", q.ghoul2_motion_pose_ms),
        count("Bolts", u64::from(q.ghoul2_bolt_queries)), time("Bolts", q.ghoul2_bolt_ms),
        count("Vertices", q.ghoul2_vertices),
        cell("Culled", format!("{}/{}", q.ghoul2_frustum_culled, q.ghoul2_frustum_tests), ""),
    ];
    col.cells(&cells);
    let b = col.line(CELL);
    let bright = col.p.c.bright;
    let lods = q.ghoul2_lod_counts;
    col.value(b, "Per LOD", &format!("{} / {} / {} / {}", lods[0], lods[1], lods[2], lods[3]), "", bright, TEXT_ROW, "");
    col.space(LEAD);
    col.head("Effects", "", SCENE_COLOR);
    let cells: [_; EFFECT_CELLS] = [
        time("Update", q.client_fx_ms), time("Tessellate", q.client_fx_tessellate_ms),
        cell("GPU", q.gpu_fx_sprites_ms.map_or_else(|| MISSING.to_owned(), |v| ms(v as f32)), "ms"),
        count("Draws", u64::from(q.client_fx_draws)),
        count("Sprites", u64::from(q.client_fx_sprites)), count("Oriented", u64::from(q.client_fx_oriented_quads)),
        count("Lines", u64::from(q.client_fx_lines)), count("Quads", u64::from(q.client_fx_quads)),
        count("Meshes", u64::from(q.client_fx_meshes)), count("Cylinders", u64::from(q.client_fx_cylinders)),
        count("Surfaces", u64::from(q.client_fx_render_surfaces)), count("CPU surfs", u64::from(q.client_fx_cpu_geom_surfaces)),
        count("CPU verts", q.client_fx_cpu_vertices), count("CPU idx", q.client_fx_cpu_indices),
        count("GPU batch", u64::from(q.client_fx_gpu_sprite_batches)), count("GPU inst", u64::from(q.client_fx_gpu_sprite_instances)),
    ];
    col.cells(&cells);
    col.space(LEAD);
    col.head("Dynamic models and workers", "", SCENE_COLOR);
    let mode = |parallel: bool| if parallel { "workers" } else { "inline" }.to_owned();
    let cells: [_; WORK_CELLS] = [
        time("Repack", q.dynamic_model_prepare_ms), count("Surfaces", u64::from(q.dynamic_model_surfaces)),
        count("Vertices", q.dynamic_model_vertices), count("Indices", q.dynamic_model_indices),
        time("Event prep", q.client_event_prepare_ms), cell("Runs", mode(q.client_event_worker_parallel), ""),
        count("Jobs", u64::from(q.client_event_worker_jobs)), count("Threads", u64::from(q.client_event_worker_threads)),
        time("Decode", q.client_event_sound_decode_ms), cell("Runs", mode(q.client_event_sound_decode_parallel), ""),
        count("Jobs", u64::from(q.client_event_sound_decode_jobs)),
        cell("Latch", if ui.video.input_latelatch { "late" } else { "frame" }.to_owned(), ""),
    ];
    col.cells(&cells);
}

fn culling(col: &mut Column, ui: &UiSnapshot) {
    let q = &ui.perf;
    let c = col.p.c;
    col.head("Culling", "r_cullDebug", SCENE_COLOR);
    let cells: Vec<_> = [
        ("Visible", q.cull_visible), ("Frustum", q.cull_frustum_rejected), ("Hi-Z", q.cull_hiz_rejected),
        ("PVS", q.cull_pvs_rejected), ("Area", q.cull_area_rejected),
    ].into_iter().map(|(label, value)| (None, label, value.to_string(), "")).collect();
    col.cells(&cells);
    let b = col.line(36.0);
    col.p.paragraph(b, match ui.video.cull_debug {
        CullDebugMode::Counters => "Counters only, no x-ray dots",
        CullDebugMode::HiZOnly => "Dots: Hi-Z magenta. All reasons are counted.",
        _ => "Dots: frustum red, Hi-Z magenta, PVS cyan, area yellow",
    }, TEXT_TAG, c.dim);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(u32, u32); 5] = [(640, 480), (1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];

    #[test]
    fn every_live_thread_is_reachable_once() {
        for rows in [1, 3, 11, 16] {
            for count in [0, 1, 22, 63, 128, 257] {
                let (_, pages, _) = thread_page(count, rows, 0);
                let visited: Vec<_> = (0..pages).flat_map(|p| thread_page(count, rows, p as u32).2).collect();
                assert_eq!(visited, (0..count).collect::<Vec<_>>());
                let (page, _, range) = thread_page(count, rows, u32::MAX);
                assert_eq!(page, pages - 1);
                assert!(range.end <= count);
            }
        }
    }

    #[test]
    fn regions_do_not_overlap_the_graph() {
        for (w, h) in SIZES {
            let i = ColumnInputs { flags: bits::ALL, gpu: true, cull: false, threads: 40 };
            let r = regions(w, h, i);
            let graph = r.graph.unwrap();
            for b in [column_plan(w, h, i).unwrap().total, r.renderer.unwrap()] {
                assert!(b[1] + b[3] <= graph[1] + 0.1, "{w}x{h}");
            }
            assert!(graph[1] + graph[3] <= h as f32);
        }
        assert!(column_plan(1920, 1080, ColumnInputs { flags: bits::COUNTER, ..Default::default() }).is_none());
    }

    #[test]
    fn full_level_is_one_unshrunk_card_at_1080p() {
        let plan = column_plan(1920, 1080, ColumnInputs { flags: bits::FULL, gpu: true, ..Default::default() }).unwrap();
        assert_eq!((plan.cards.len(), plan.scale), (1, 1.0));
    }

    /// The drawn geometry stays inside its planned cards, so section heights
    /// match what each section draws.
    #[test]
    fn sections_stay_inside_their_cards() {
        for (w, h) in SIZES {
            for flags in (0..11).map(|bit| 1u16 << bit).chain([bits::FULL, bits::DEVELOPER, bits::ALL]) {
                let mut ui = UiSnapshot::default();
                ui.video.draw_fps = flags;
                ui.video.cull_debug = CullDebugMode::RejectionReasons;
                ui.perf.fps = 237.0;
                ui.perf.gpu_ms = Some(3.9);
                ui.perf.history.phase_ms = [0.5, 1.9, 1.1, 0.5, 0.1, 0.1];
                ui.perf.history.bins = [[0.5, 1.9, 1.1, 0.5, 0.1, 0.1]; SPARK_BINS];
                ui.perf.history.axis_ms = 2.0;
                ui.perf.history.gpu.readback_age_ms = Some(5.0);
                ui.perf.history.gpu.ranked = [crate::performance::GpuPassCost { name: "World", ms: 1.6 }; TOP_GPU_PASSES];
                ui.perf.history.gpu.ranked_count = TOP_GPU_PASSES;
                ui.threads = (0..63).map(|id| crate::ui::ThreadPerfStats {
                    id, name: "jka-model-pack-0".into(), task: "MODEL PACK", active: true, busy_percent: 43.0, idle_updates: 0,
                }).collect();
                let Some(plan) = column_plan(w, h, ColumnInputs::from_snapshot(&ui)) else {
                    assert!(!bits::column(flags));
                    continue;
                };
                let t = plan.total;
                assert!(t[0] >= 0.0 && t[1] >= 0.0 && t[0] + t[2] <= w as f32 && t[1] + t[3] <= h as f32,
                    "{w}x{h} {flags}: {t:?}");
                let mut out = Vec::new();
                build_perf_column(&mut out, &ui, w, h);
                for v in &out {
                    let x = (v.position[0] + 1.0) * 0.5 * w as f32;
                    let y = (1.0 - v.position[1]) * 0.5 * h as f32;
                    assert!(plan.cards.iter().any(|b| x >= b[0] - 1.0 && x <= b[0] + b[2] + 1.0
                        && y >= b[1] - 1.0 && y <= b[1] + b[3] + 1.0), "{w}x{h} {flags}: {x} {y}");
                }
            }
        }
    }

    #[test]
    fn latency_counts_the_present_call_once() {
        let (parts, total) = latency_parts(1.0, 2.0, 6.0, 0.5, Some(4.0));
        assert_eq!(parts, [1.0, 2.0, 2.5, 4.0]);
        assert_eq!(total, 9.5);
        // Without a display time the parts add up to the present call.
        assert_eq!(latency_parts(1.0, 2.0, 6.0, 0.5, None).1, 6.0);
    }

    #[test]
    fn threads_are_grouped_by_owner() {
        let stat = |name: &str, busy_percent| crate::ui::ThreadPerfStats { name: name.into(), busy_percent, ..Default::default() };
        let groups = thread_groups(&[stat("MAIN", 40.0), stat("RENDER", 60.0), stat("jka-rayon-3", 10.0),
            stat("WORKER 0", 5.0), stat("nvwgf2umx", 7.0)]);
        assert_eq!(groups, [40.0, 60.0, 15.0, 7.0]);
    }

    #[test]
    fn idle_threads_leave_the_list_after_a_hold() {
        use crate::ui::ThreadPerfStats as Stats;
        let next = Stats::next_idle_updates;
        let listed = |idle_updates| Stats { idle_updates, ..Default::default() }.listed();
        assert!(!listed(next(0.2, None)), "never busy");
        assert!(listed(next(3.0, None)));
        let mut n = next(3.0, Some(200));
        for _ in 1..Stats::HOLD_UPDATES { n = next(0.0, Some(n)); assert!(listed(n)); }
        assert!(!listed(next(0.0, Some(n))));
        assert_eq!(next(0.0, Some(u8::MAX)), u8::MAX);
    }
}
