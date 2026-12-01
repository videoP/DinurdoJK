//! Native performance overlay (`cg_drawFPS` bitmask): shared screen regions,
//! console-neon card styling and the right-hand card column.
//!
//! Two builders share this module. The column (frame stats, client/input,
//! threads) is transient UI rebuilt with the 2 Hz telemetry. The frame-time
//! graph strip and the renderer counters card are render-thread geometry
//! rebuilt at 30 Hz (`ui/frametime_graph.rs`). Both draw plain `UiVertex`
//! quads through `ui::kit`, so they share one look, one font and one region
//! layout and never overlap. No egui pass is involved.
use super::flex::Bounds;
use super::kit::{alpha, size, Painter, Rgba};
use super::{CullDebugMode, UiSnapshot, UiVertex};
use crate::performance::overlay as bits;

const MARGIN: f32 = 14.0;
pub(in crate::ui) const GAP: f32 = 8.0;
pub(in crate::ui) const PAD: f32 = 12.0;
const COLUMN_W: f32 = 470.0;
const RENDERER_W: f32 = 520.0;
pub(in crate::ui) const TITLE_H: f32 = 22.0;
pub(in crate::ui) const LINE: f32 = 18.0;
pub(in crate::ui) const SMALL_LINE: f32 = 15.0;
const HEADLINE_H: f32 = 38.0;
const HEADLINE_SIZE: f32 = 26.0;
const SPARK_H: f32 = 42.0;
const CPU_BAR_H: f32 = 12.0;
const GPU_ROW_H: f32 = 26.0;
const METRIC_H: f32 = 34.0;
const THREAD_ROW_H: f32 = 30.0;
const MAX_THREAD_ROWS: usize = 16;
/// Detail lines in the client card (Ghoul2, effects, event workers + heads).
const CLIENT_DETAIL_LINES: f32 = 11.0;

/// Prepare, Acquire, Encode, Submit, Present, Other/pacing; card and graph.
pub(in crate::ui) const PHASES: [(&str, Rgba); 6] = [
    ("PREP", [0.35, 0.66, 1.00, 1.0]),
    ("ACQUIRE", [0.28, 0.86, 0.84, 1.0]),
    ("ENCODE", [0.67, 0.58, 1.00, 1.0]),
    ("SUBMIT", [0.44, 0.90, 0.56, 1.0]),
    ("PRESENT", [1.00, 0.72, 0.24, 1.0]),
    ("OTHER", [0.50, 0.56, 0.66, 1.0]),
];
pub(in crate::ui) const GPU_COLOR: Rgba = [0.67, 0.58, 1.0, 1.0];
const ACTIVE: Rgba = [0.44, 0.90, 0.56, 1.0];

/// Overlay text and spacing scale; nominal sizes are points at 1080 lines.
pub(in crate::ui) fn overlay_scale(h: u32) -> f32 {
    (h as f32 / 1080.0).clamp(0.6, 2.5)
}

/// Screen regions for the enabled sections: the card column on the right,
/// the graph strip along the bottom and the renderer card on the left. The
/// column and renderer card end above the graph strip.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::ui) struct Regions {
    pub scale: f32,
    pub column: Option<Bounds>,
    pub graph: Option<Bounds>,
    pub renderer: Option<Bounds>,
}

pub(in crate::ui) fn regions(w: u32, h: u32, flags: u8) -> Regions {
    let s = overlay_scale(h);
    let (fw, fh) = (w as f32, h as f32);
    let m = MARGIN * s;
    let inner_w = (fw - 2.0 * m).max(0.0);
    let graph = (flags & bits::GRAPH != 0).then(|| {
        let gh = (fh * 0.30).clamp(130.0 * s, 440.0 * s).min((fh - 2.0 * m).max(0.0));
        [m, fh - m - gh, inner_w, gh]
    });
    let bottom = graph.map_or(fh - m, |g| g[1] - GAP * s);
    let column = bits::column(flags).then(|| {
        let cw = (COLUMN_W * s).min(inner_w);
        [fw - m - cw, m, cw, (bottom - m).max(0.0)]
    });
    let renderer = (flags & bits::RENDERER != 0).then(|| {
        // Keep clear of the column when there is room; never narrower than
        // a readable card (it may then overlap the column on tiny windows).
        let room = column.map_or(inner_w, |c| c[0] - m - GAP * s);
        let rw = (RENDERER_W * s).min(room.max(300.0 * s)).min(inner_w);
        [m, m, rw, (bottom - m).max(0.0)]
    });
    Regions { scale: s, column, graph, renderer }
}

/// Everything the column's size depends on; the HUD editor rectangle is
/// built from the same values as the drawn cards.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ColumnInputs {
    pub flags: u8,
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
            threads: ui.threads.len(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::ui) struct ColumnPlan {
    pub scale: f32,
    pub stats: Option<Bounds>,
    pub presentmon: Option<Bounds>,
    pub client: Option<Bounds>,
    /// Card bounds and thread rows per column.
    pub threads: Option<(Bounds, usize)>,
    pub cull: Option<Bounds>,
    pub total: Bounds,
}

fn stats_h(i: &ColumnInputs) -> f32 {
    2.0 * PAD + HEADLINE_H + LINE + 2.0 + SPARK_H + 4.0 + SMALL_LINE
        + GAP + TITLE_H + 4.0 + CPU_BAR_H + 6.0 + 2.0 * LINE + SMALL_LINE
        + GAP + TITLE_H + if i.gpu { 3.0 * GPU_ROW_H + SMALL_LINE } else { LINE }
}

fn client_h() -> f32 {
    2.0 * PAD + TITLE_H + 2.0 * METRIC_H + CLIENT_DETAIL_LINES * SMALL_LINE
        + GAP + TITLE_H + METRIC_H + 2.0 * SMALL_LINE
}

const THREADS_FIXED_H: f32 = 2.0 * PAD + TITLE_H + SMALL_LINE + 4.0;
const CULL_H: f32 = 2.0 * PAD + TITLE_H + 2.0 * SMALL_LINE;
const PRESENTMON_H: f32 = 2.0 * PAD + TITLE_H + LINE + 4.0 * SMALL_LINE;

pub(in crate::ui) fn column_plan(w: u32, h: u32, i: ColumnInputs) -> Option<ColumnPlan> {
    let region = regions(w, h, i.flags).column?;
    let base = overlay_scale(h);
    let threads = i.flags & bits::THREADS != 0;
    let cards: [Option<f32>; 5] = [
        (i.flags & bits::STATS != 0).then(|| stats_h(&i)),
        (i.flags & bits::PRESENTMON != 0).then_some(PRESENTMON_H),
        (i.flags & bits::CLIENT != 0).then(client_h),
        threads.then_some(THREADS_FIXED_H),
        i.cull.then_some(CULL_H),
    ];
    let count = cards.iter().flatten().count() as f32;
    let fixed = cards.iter().flatten().sum::<f32>() + GAP * (count - 1.0).max(0.0)
        + if threads { THREAD_ROW_H } else { 0.0 };
    // Shrink the whole column uniformly when even one thread row cannot fit.
    let s = base * (region[3] / (fixed * base).max(1.0)).clamp(0.45, 1.0);
    let cw = COLUMN_W * s;
    let right = region[0] + region[2];
    let x = (right - cw).max(0.0);
    let rows = if threads {
        let spare = (region[3] - fixed * s).max(0.0);
        let fit = 1 + (spare / (THREAD_ROW_H * s)).floor() as usize;
        fit.min(MAX_THREAD_ROWS).min(i.threads.div_ceil(2).max(1))
    } else { 0 };
    let mut y = region[1];
    let mut place = |height: f32| {
        let bounds = [x, y, cw.min(right - x), height * s];
        y += (height + GAP) * s;
        bounds
    };
    let stats = cards[0].map(&mut place);
    let presentmon = cards[1].map(&mut place);
    let client = cards[2].map(&mut place);
    let threads = cards[3].map(|fixed| (place(fixed + rows as f32 * THREAD_ROW_H), rows));
    let cull = cards[4].map(&mut place);
    let total = [x, region[1], cw.min(right - x), (y - GAP * s - region[1]).max(0.0)];
    Some(ColumnPlan { scale: s, stats, presentmon, client, threads, cull, total })
}

/// `x, y, width, height` of the card column (HUD editor bounds).
pub(in crate::ui) fn perf_column_rect(w: u32, h: u32, inputs: ColumnInputs) -> [f32; 4] {
    column_plan(w, h, inputs).map_or([0.0; 4], |plan| plan.total)
}

pub(in crate::ui) fn thread_page(thread_count: usize, rows: usize, requested: u32) -> (usize, usize, std::ops::Range<usize>) {
    let capacity = rows.max(1) * 2;
    let pages = thread_count.div_ceil(capacity).max(1);
    let page = (requested as usize).min(pages - 1);
    let start = (page * capacity).min(thread_count);
    (page, pages, start..(start + capacity).min(thread_count))
}

// ---------------------------------------------------------------- styling --

/// Translucent console card: indigo body, faint cyan rim, neon top edge.
pub(in crate::ui) fn card(p: &mut Painter, b: Bounds) {
    let c = p.c;
    let s = p.scale;
    p.vgradient(b, alpha(c.body_top, 0.82), alpha(c.body_bottom, 0.78));
    p.outline(b, 1.0, alpha(c.cyan, 0.18));
    p.hgradient([b[0], b[1], b[2], (2.0 * s).max(1.0)], alpha(c.cyan, 0.85), alpha(c.magenta, 0.85));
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
pub(in crate::ui) fn subhead(p: &mut Painter, b: Bounds, label: &str) {
    let c = p.c;
    let tw = p.width(label, size::MICRO);
    p.text(b, label, size::MICRO, c.dim);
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

/// `LABEL value` runs left to right on one line; the run that would
/// overflow and everything after it are dropped, never squeezed.
pub(in crate::ui) fn pairs(p: &mut Painter, b: Bounds, items: &[(&str, String)], size: f32, shadow: bool) -> f32 {
    let c = p.c;
    let s = p.scale;
    let px = p.px(size);
    let baseline = p.font.baseline_in(b, px);
    let right = b[0] + b[2];
    let mut x = b[0];
    let o = s.max(1.0);
    for (label, value) in items {
        let lw = if label.is_empty() { 0.0 } else { p.font.width(label, px) + 4.0 * s };
        let vw = p.font.width(value, px);
        if x + lw + vw > right + 0.5 {
            break;
        }
        for (dx, shade) in [(o, true), (0.0, false)] {
            if shade && !shadow {
                continue;
            }
            let tint = |color: Rgba| if shade { [0.0, 0.0, 0.0, 0.82] } else { color };
            if !label.is_empty() {
                p.font.draw(p.out, label, x + dx, baseline + dx, px, tint(c.dim));
            }
            p.font.draw(p.out, value, x + lw + dx, baseline + dx, px, tint(c.text));
        }
        x += lw + vw + 12.0 * s;
    }
    x - b[0]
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

pub(in crate::ui) fn fmt_opt_ms(ms: Option<f64>) -> String {
    ms.map_or_else(|| "--".to_owned(), |ms| fmt_ms(ms as f32))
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
    if let Some(b) = plan.stats {
        stats_card(&mut p, b, ui);
    }
    if let Some(b) = plan.presentmon {
        presentmon_card(&mut p, b, ui);
    }
    if let Some(b) = plan.client {
        client_card(&mut p, b, ui);
    }
    if let Some((b, rows)) = plan.threads {
        threads_card(&mut p, b, rows, ui);
    }
    if let Some(b) = plan.cull {
        cull_card(&mut p, b, ui);
    }
}

fn sparkline(p: &mut Painter, b: Bounds, peaks: &[f32], axis: f32, p95: f32, p99: f32) {
    let c = p.c;
    p.fill(b, alpha(c.bar, 0.55));
    let axis = axis.max(0.05);
    let col = b[2] / peaks.len().max(1) as f32;
    let gap = if col >= 3.0 { 1.0 } else { 0.0 };
    for (i, ms) in peaks.iter().copied().enumerate() {
        if ms <= 0.0 {
            continue;
        }
        let height = (ms / axis * b[3]).clamp(1.0, b[3]);
        let color = if ms > axis { c.danger } else if ms > p95 { c.amber } else { alpha(c.cyan, 0.90) };
        p.fill([b[0] + i as f32 * col, b[1] + b[3] - height, (col - gap).max(1.0), height], color);
    }
    if p99 > 0.0 && p99 < axis {
        p.fill([b[0], b[1] + b[3] - p99 / axis * b[3], b[2], 1.0], alpha(c.amber, 0.45));
    }
    p.outline(b, 1.0, alpha(c.cyan, 0.14));
}

fn stats_card(p: &mut Painter, b: Bounds, ui: &UiSnapshot) {
    let (s, c) = (p.scale, p.c);
    card(p, b);
    let x = b[0] + PAD * s;
    let w = b[2] - 2.0 * PAD * s;
    let mut y = b[1] + PAD * s;
    let perf = &ui.perf;
    let history = perf.history;
    let d = history.distribution;
    let warm = d.count > 0;

    // Headline: the ordinary 500 ms counter (same as cg_drawFPS 1), with the
    // selected-window cadence average and the CPU render call on the right.
    let head = [x, y, w, HEADLINE_H * s];
    let big = p.px(HEADLINE_SIZE);
    let fps = format!("{:.0}", perf.fps);
    let baseline = p.font.baseline_in(head, big);
    p.font.draw(p.out, &fps, x, baseline, big, c.bright);
    let unit_x = x + p.font.width(&fps, big) + 6.0 * s;
    let unit_px = p.px(size::PANE);
    p.font.draw(p.out, "FPS", unit_x, baseline, unit_px, c.cyan);
    let rx = unit_x + p.font.width("FPS", unit_px) + 12.0 * s;
    let rw = (x + w - rx).max(0.0);
    let half = HEADLINE_H * s * 0.5;
    if warm {
        p.text_right([rx, y, rw, half], &format!("{:.0} AVG · {} MS", d.average_fps, fmt_ms(d.mean_ms)), size::BODY, c.text);
    } else {
        p.text_right([rx, y, rw, half], "HISTORY WARMING", size::BODY, c.amber);
    }
    p.text_right([rx, y + half, rw, half], &format!("CPU RENDER {} MS", fmt_ms(perf.frame_ms as f32)), size::SMALL, c.dim);
    y += HEADLINE_H * s;

    let low = |v: Option<f32>| v.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let value = |ms: f32| if warm { fmt_ms(ms) } else { "--".to_owned() };
    pairs(p, [x, y, w, LINE * s], &[
        ("1% LOW", low(d.low_1_fps)),
        ("0.1% LOW", low(d.low_01_fps)),
        ("P95", value(d.p95_ms)),
        ("P99", value(d.p99_ms)),
        ("MAX", format!("{} MS", value(d.worst_ms))),
    ], size::BODY, false);
    y += LINE * s + 2.0 * s;

    sparkline(p, [x, y, w, SPARK_H * s], &history.peak_ms, history.axis_ms, d.p95_ms, d.p99_ms);
    y += SPARK_H * s + 4.0 * s;
    let line = [x, y, w, SMALL_LINE * s];
    p.text(line, &format!("{:.2}/{} S · N {}{}", d.coverage_s, d.window_s, d.count,
        if d.capacity_limited { " · CAP" } else { "" }), size::MICRO, c.faint);
    p.text_right(line, &format!("P50 {} · LAST {} · SCALE {} MS", value(d.p50_ms), value(d.latest_ms),
        fmt_ms(history.axis_ms)), size::MICRO, c.faint);
    y += SMALL_LINE * s + GAP * s;

    // CPU: shared attribution (early submit nests acquire); raw values below.
    let raw = [perf.cpu_prepare_ms, perf.cpu_acquire_ms, perf.cpu_encode_ms, perf.cpu_submit_ms, perf.cpu_present_ms];
    let segments = crate::performance::cpu_segments(perf.frame_ms, raw, perf.early_submit);
    p.pane_title([x, y, w, TITLE_H * s], "CPU",
        if perf.early_submit { "ATTRIBUTED · ACQUIRE NESTED IN SUBMIT" } else { "ATTRIBUTED RENDER CALL" });
    y += TITLE_H * s + 4.0 * s;
    let bar = [x, y, w, CPU_BAR_H * s];
    p.fill(bar, alpha(c.bar, 0.70));
    let total = perf.frame_ms.max(0.000_001) as f32;
    let mut cursor = x;
    for (value, (_, color)) in segments.iter().zip(PHASES) {
        let width = (value / total * w).max(0.0).min(x + w - cursor);
        if width > 0.0 {
            p.fill([cursor, y, width, bar[3]], alpha(color, 0.95));
            cursor += width;
        }
    }
    p.outline(bar, 1.0, alpha(c.cyan, 0.20));
    y += CPU_BAR_H * s + 6.0 * s;
    let col_w = w / 3.0;
    for (i, ((name, color), value)) in PHASES.iter().zip(segments).enumerate() {
        let cell = [x + (i % 3) as f32 * col_w, y + (i / 3) as f32 * LINE * s, col_w - 10.0 * s, LINE * s];
        let sw = 8.0 * s;
        p.fill([cell[0], cell[1] + (cell[3] - sw) * 0.5, sw, sw], *color);
        p.text([cell[0] + sw + 5.0 * s, cell[1], cell[2] - sw - 5.0 * s, cell[3]], name, size::SMALL, c.dim);
        p.text_right(cell, &fmt_ms(value), size::SMALL, c.text);
    }
    y += 2.0 * LINE * s;
    pairs(p, [x, y, w, SMALL_LINE * s], &[
        ("RAW PREP", fmt_ms(raw[0] as f32)), ("ACQ", fmt_ms(raw[1] as f32)), ("ENC", fmt_ms(raw[2] as f32)),
        ("SUB", fmt_ms(raw[3] as f32)), ("PRES", fmt_ms(raw[4] as f32)),
    ], size::MICRO, false);
    y += SMALL_LINE * s + GAP * s;

    // GPU: real Frame query when present, independent inclusive pass bars.
    if let Some(gpu_frame) = perf.gpu_ms {
        let g = history.gpu;
        let fresh = g.readback_age_ms.is_some_and(|age| age <= 1000.0);
        let age = g.readback_age_ms.map_or_else(|| "--".to_owned(), |ms| format!("{ms:.0}"));
        let detail = if !fresh {
            "STALE / UNAVAILABLE".to_owned()
        } else if let Some(ms) = g.frame_span_ms {
            format!("FRAME {} MS · AGE {age} MS", fmt_ms(ms))
        } else {
            format!("FRAME ~{} MS ESTIMATE · AGE {age} MS", fmt_ms(gpu_frame as f32))
        };
        p.pane_title([x, y, w, TITLE_H * s], "GPU", &detail);
        y += TITLE_H * s;
        let rank = &g.ranked[..if fresh { g.ranked_count } else { 0 }];
        if rank.is_empty() {
            p.text([x, y, w, GPU_ROW_H * s], "PASS READBACK UNAVAILABLE OR STALE", size::SMALL, c.dim);
        } else {
            let axis = g.frame_span_ms.unwrap_or(0.0).max(rank[0].ms).max(0.000_001);
            let col_w = (w - 12.0 * s) * 0.5;
            for (i, pass) in rank.iter().enumerate() {
                let cx = x + (i / 3) as f32 * (col_w + 12.0 * s);
                let cy = y + (i % 3) as f32 * GPU_ROW_H * s;
                let line = [cx, cy, col_w, 16.0 * s];
                p.text(line, &pass.name.to_ascii_uppercase(), size::SMALL, c.text);
                p.text_right(line, &fmt_ms(pass.ms), size::SMALL, c.bright);
                let track = [cx, cy + 17.0 * s, col_w, 5.0 * s];
                p.fill(track, alpha(c.bar, 0.80));
                p.fill([track[0], track[1], track[2] * (pass.ms / axis).clamp(0.0, 1.0), track[3]], GPU_COLOR);
            }
        }
        y += 3.0 * GPU_ROW_H * s;
        p.text([x, y, w, SMALL_LINE * s], "INCLUSIVE QUERY SPANS · NESTED PASSES OVERLAP, NEVER SUM", size::MICRO, c.faint);
    } else {
        p.pane_title([x, y, w, TITLE_H * s], "GPU", "TIMESTAMPS OFF");
        y += TITLE_H * s;
        p.text([x, y, w, LINE * s], "r_gpuTimings 1 FOR GPU FRAME AND PASS TIMES", size::SMALL, c.dim);
    }
}

/// `cg_drawFPS` 64: Windows PresentMon. Present mode, vsync/immediate and
/// display timing of the newest tracked present, plus outcome counts.
fn presentmon_card(p: &mut Painter, b: Bounds, ui: &UiSnapshot) {
    use crate::presentmon::Status;
    let (s, c) = (p.scale, p.c);
    card(p, b);
    let x = b[0] + PAD * s;
    let w = b[2] - 2.0 * PAD * s;
    let mut y = b[1] + PAD * s;
    let pm = ui.perf.presentmon;
    let tracked = matches!(pm.status, Status::Live | Status::Stale);
    let detail = if tracked { format!("{} · WINDOWS ETW", pm.runtime_label()) } else { "WINDOWS ETW".to_owned() };
    p.pane_title([x, y, w, TITLE_H * s], "PRESENTMON", &detail);
    y += TITLE_H * s;
    let (mode, meaning) = pm.mode_label();
    if tracked {
        p.text([x, y, w, LINE * s], mode, size::BODY, c.cyan);
    } else {
        let tone = if matches!(pm.status, Status::Error(_)) { c.danger } else { c.amber };
        p.text([x, y, w, LINE * s], &pm.status_label(), size::BODY, tone);
    }
    y += LINE * s;
    let note = match pm.status {
        Status::Live => meaning.to_owned(),
        Status::Stale => format!("{meaning} · {}", pm.status_label()),
        Status::Waiting => "NO COMPLETED PRESENT YET · SEE LOST / FAILED BELOW".to_owned(),
        _ => String::new(),
    };
    p.text([x, y, w, SMALL_LINE * s], &note, size::MICRO, if pm.status == Status::Stale { c.amber } else { c.dim });
    y += SMALL_LINE * s;
    let ms = |v: Option<f64>| v.map_or_else(|| "--".to_owned(), |v| format!("{} MS", fmt_ms(v as f32)));
    let result = match pm.result { 1 => "PRESENTED", 2 => "DISCARDED", _ => "--" };
    pairs(p, [x, y, w, SMALL_LINE * s], &[
        ("SYNC", if tracked { pm.sync_label() } else { "--".to_owned() }),
        ("RESULT", result.to_owned()),
        ("AGE", if tracked { format!("{:.0} MS", pm.age_ms) } else { "--".to_owned() }),
    ], size::SMALL, false);
    y += SMALL_LINE * s;
    pairs(p, [x, y, w, SMALL_LINE * s], &[
        ("GPU BUSY", ms(pm.gpu_busy_ms)),
        ("PRESENT>DISPLAY", ms(pm.present_event_to_display_ms)),
    ], size::SMALL, false);
    y += SMALL_LINE * s;
    pairs(p, [x, y, w, SMALL_LINE * s], &[
        ("PRESENTED", pm.presented.to_string()), ("DISCARDED", pm.discarded.to_string()),
        ("LOST", pm.lost.to_string()), ("FAILED", pm.failed.to_string()),
        ("INVALID", pm.invalid.to_string()),
    ], size::MICRO, false);
}

fn metric(p: &mut Painter, b: Bounds, label: &str, value: &str, label_color: Rgba) {
    let c = p.c;
    let s = p.scale;
    p.text([b[0], b[1], b[2], 14.0 * s], label, size::MICRO, label_color);
    p.text([b[0], b[1] + 14.0 * s, b[2], b[3] - 14.0 * s], value, size::BODY, c.text);
}

fn client_card(p: &mut Painter, b: Bounds, ui: &UiSnapshot) {
    let (s, c) = (p.scale, p.c);
    card(p, b);
    let x = b[0] + PAD * s;
    let w = b[2] - 2.0 * PAD * s;
    let mut y = b[1] + PAD * s;
    let q = &ui.perf;
    let ms = |v: f64| format!("{} MS", fmt_ms(v as f32));

    p.pane_title([x, y, w, TITLE_H * s], "CLIENT / CGAME", &ms(q.client_total_ms));
    y += TITLE_H * s;
    let grid = [
        ("SNAPSHOT", q.client_snapshot_ms), ("EVENTS", q.client_events_ms),
        ("ENTITIES", q.client_entity_present_ms), ("PLAYERS", q.client_player_present_ms),
        ("FOLLOWED", q.client_followed_player_ms), ("G2 POSE", q.ghoul2_pose_ms),
        ("G2 SKIN", q.ghoul2_skin_ms), ("AUDIO", q.client_audio_ms),
    ];
    let col_w = w / 4.0;
    for (i, (label, value)) in grid.into_iter().enumerate() {
        let cell = [x + (i % 4) as f32 * col_w, y + (i / 4) as f32 * METRIC_H * s, col_w - 6.0 * s, METRIC_H * s];
        metric(p, cell, label, &ms(value), c.dim);
    }
    y += 2.0 * METRIC_H * s;

    let row = |y: f32| [x, y, w, SMALL_LINE * s];
    let workers = |parallel: bool| if parallel { "WORKERS" } else { "INLINE" }.to_owned();
    let lines: [(Option<&str>, Vec<(&str, String)>); 11] = [
        (Some("GHOUL2"), Vec::new()),
        (None, vec![
            ("POSES", q.ghoul2_pose_evals.to_string()),
            ("MOTION", format!("{} / {}", q.ghoul2_motion_pose_evals, fmt_ms(q.ghoul2_motion_pose_ms as f32))),
            ("BOLTS", format!("{} / {}", q.ghoul2_bolt_queries, fmt_ms(q.ghoul2_bolt_ms as f32))),
        ]),
        (None, vec![
            ("SURF", q.ghoul2_surfaces.to_string()),
            ("VERTS", fmt_count(q.ghoul2_vertices)),
            ("CULLED", format!("{}/{}", q.ghoul2_frustum_culled, q.ghoul2_frustum_tests)),
            ("LOD", format!("{}/{}/{}/{}", q.ghoul2_lod_counts[0], q.ghoul2_lod_counts[1],
                q.ghoul2_lod_counts[2], q.ghoul2_lod_counts[3])),
        ]),
        (Some("EFFECTS"), Vec::new()),
        (None, vec![
            ("FX", ms(q.client_fx_ms)), ("TESS", ms(q.client_fx_tessellate_ms)),
            ("DRAWS", q.client_fx_draws.to_string()), ("GPU FX", fmt_opt_ms(q.gpu_fx_sprites_ms)),
        ]),
        (None, vec![
            ("SPR", q.client_fx_sprites.to_string()), ("ORIENT", q.client_fx_oriented_quads.to_string()),
            ("LINE", q.client_fx_lines.to_string()), ("QUAD", q.client_fx_quads.to_string()),
            ("MESH", q.client_fx_meshes.to_string()), ("CYL", q.client_fx_cylinders.to_string()),
        ]),
        (None, vec![
            ("OUT SURF", q.client_fx_render_surfaces.to_string()),
            ("CPU", format!("{} S / {} V / {} I", q.client_fx_cpu_geom_surfaces,
                fmt_count(q.client_fx_cpu_vertices), fmt_count(q.client_fx_cpu_indices))),
            ("GPU", format!("{} B / {} INST", q.client_fx_gpu_sprite_batches, q.client_fx_gpu_sprite_instances)),
        ]),
        (None, vec![
            ("DYN REPACK", ms(q.dynamic_model_prepare_ms)), ("SURF", q.dynamic_model_surfaces.to_string()),
            ("VERTS", fmt_count(q.dynamic_model_vertices)), ("INDICES", fmt_count(q.dynamic_model_indices)),
        ]),
        (Some("EVENT WORKERS"), Vec::new()),
        (None, vec![
            ("PREP", ms(q.client_event_prepare_ms)), ("JOBS", q.client_event_worker_jobs.to_string()),
            ("THREADS", q.client_event_worker_threads.to_string()), ("", workers(q.client_event_worker_parallel)),
        ]),
        (None, vec![
            ("AUDIO DECODE", ms(q.client_event_sound_decode_ms)),
            ("JOBS", q.client_event_sound_decode_jobs.to_string()),
            ("", workers(q.client_event_sound_decode_parallel)),
        ]),
    ];
    for (head, items) in &lines {
        match head {
            Some(head) => subhead(p, row(y), head),
            None => { pairs(p, row(y), items, size::SMALL, false); }
        }
        y += SMALL_LINE * s;
    }
    y += GAP * s;

    let latch = ui.video.input_latelatch;
    p.pane_title([x, y, w, TITLE_H * s], "INPUT LATENCY",
        if latch { "MOUSE · SUBFRAME + LATE-LATCH" } else { "MOUSE · SUBFRAME EVENT-RATE" });
    y += TITLE_H * s;
    if let (Some(event_to_sim), Some(sim_to_render), Some(to_present), Some(worst)) = (
        q.input_event_to_sim_ms, q.input_sim_to_render_ms,
        q.input_event_to_present_call_ms, q.input_event_to_present_call_max_ms,
    ) {
        let col_w = w / 3.0;
        let cells = [
            ("EVENT>SIM", event_to_sim, [0.44, 0.84, 0.98, 1.0]),
            (if latch { "SIM>LATCH" } else { "SIM>RENDER" }, sim_to_render, [0.54, 0.90, 0.58, 1.0]),
            ("EVENT>PRESENT CALL", to_present, [0.66, 0.74, 0.90, 1.0]),
        ];
        for (i, (label, value, color)) in cells.into_iter().enumerate() {
            metric(p, [x + i as f32 * col_w, y, col_w - 6.0 * s, METRIC_H * s], label, &ms(value), color);
        }
        y += METRIC_H * s;
        p.text(row(y), &format!("{} SAMPLES / 500 MS · WORST PRESENT CALL {}", q.input_latency_samples, ms(worst)),
            size::MICRO, c.faint);
        y += SMALL_LINE * s;
        if latch {
            pairs(p, row(y), &[
                ("EVENT>LATCH", fmt_opt_ms(q.input_event_to_latch_ms)),
                ("LATCH>SUBMIT", fmt_opt_ms(q.input_latch_to_submit_ms)),
                ("LATCH>PRESENT", fmt_opt_ms(q.input_latch_to_present_call_ms)),
            ], size::MICRO, false);
        } else {
            p.text(row(y), "PRESENT CALL = CPU RETURN, NOT SCANOUT", size::MICRO, c.faint);
        }
    } else {
        p.text([x, y, w, METRIC_H * s], "MOVE THE MOUSE IN-GAME TO SAMPLE LATENCY", size::SMALL, c.dim);
    }
}

fn threads_card(p: &mut Painter, b: Bounds, rows: usize, ui: &UiSnapshot) {
    let (s, c) = (p.scale, p.c);
    card(p, b);
    let x = b[0] + PAD * s;
    let w = b[2] - 2.0 * PAD * s;
    let mut y = b[1] + PAD * s;
    let (page, pages, range) = thread_page(ui.threads.len(), rows, ui.video.perf_thread_page);
    p.pane_title([x, y, w, TITLE_H * s], "THREADS",
        &format!("PAGE {}/{} · {} LIVE", page + 1, pages, ui.threads.len()));
    y += TITLE_H * s;
    p.text([x, y, w, SMALL_LINE * s], &format!("{} · r_perfThreadPage 0..{} · {}",
        crate::thread_activity::CPU_SAMPLE_LABEL, pages - 1,
        if cfg!(windows) { "100% = ONE CORE, WAITS EXCLUDED" } else { "SCOPED WALL TIME, INCLUDES WAITS" }),
        size::MICRO, c.faint);
    y += SMALL_LINE * s + 4.0 * s;
    let col_w = (w - 14.0 * s) * 0.5;
    for (index, thread) in ui.threads[range].iter().enumerate() {
        let cx = x + (index / rows) as f32 * (col_w + 14.0 * s);
        let cy = y + (index % rows) as f32 * THREAD_ROW_H * s;
        let idle = matches!(thread.task, "IDLE" | "WAIT / IDLE");
        let (bar, tone) = if thread.active { (ACTIVE, ACTIVE) }
            else if idle { (c.faint, c.faint) } else { (c.cyan, c.text) };
        let top = [cx, cy, col_w, 15.0 * s];
        let name = super::diagnostics::compact_thread_name(&thread.name);
        p.text([cx, cy, col_w - 52.0 * s, 15.0 * s], &name, size::SMALL, c.text);
        p.text_right(top, &format!("{:.1}%", thread.busy_percent), size::SMALL,
            if thread.busy_percent >= 75.0 { c.amber } else { c.bright });
        let track_w = (col_w * 0.42).min(150.0 * s);
        let track = [cx, cy + 18.0 * s, track_w, 6.0 * s];
        p.fill(track, alpha(c.bar, 0.85));
        let fill = track_w * (thread.busy_percent / 100.0).clamp(0.0, 1.0);
        if fill > 0.0 {
            p.fill([track[0], track[1], fill, track[3]], bar);
        }
        p.text([cx + track_w + 8.0 * s, cy + 14.0 * s, col_w - track_w - 8.0 * s, 14.0 * s],
            &format!("{}  T{}", thread.task, thread.id), size::MICRO, tone);
    }
}

fn cull_card(p: &mut Painter, b: Bounds, ui: &UiSnapshot) {
    let (s, c) = (p.scale, p.c);
    card(p, b);
    let x = b[0] + PAD * s;
    let w = b[2] - 2.0 * PAD * s;
    let mut y = b[1] + PAD * s;
    let q = &ui.perf;
    p.pane_title([x, y, w, TITLE_H * s], "CULLING", "r_cullDebug");
    y += TITLE_H * s;
    pairs(p, [x, y, w, SMALL_LINE * s], &[
        ("VISIBLE", q.cull_visible.to_string()), ("FRUSTUM", q.cull_frustum_rejected.to_string()),
        ("HI-Z", q.cull_hiz_rejected.to_string()), ("PVS", q.cull_pvs_rejected.to_string()),
        ("AREA", q.cull_area_rejected.to_string()),
    ], size::SMALL, false);
    y += SMALL_LINE * s;
    p.text([x, y, w, SMALL_LINE * s], match ui.video.cull_debug {
        CullDebugMode::Counters => "COUNTERS ONLY · NO X-RAY OVERLAY",
        CullDebugMode::HiZOnly => "DOTS: HI-Z MAGENTA · ALL REASONS COUNTED",
        _ => "DOTS: FRUSTUM RED · HI-Z MAGENTA · PVS CYAN · AREA YELLOW",
    }, size::MICRO, c.faint);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for (w, h) in [(640, 480), (1280, 720), (1920, 1080), (3840, 2160)] {
            let r = regions(w, h, bits::ALL);
            let graph = r.graph.unwrap();
            for b in [r.column.unwrap(), r.renderer.unwrap()] {
                assert!(b[1] + b[3] <= graph[1] + 0.01, "{w}x{h}");
            }
            assert!(graph[1] + graph[3] <= h as f32);
        }
        assert!(regions(1920, 1080, bits::COUNTER).column.is_none());
    }

    #[test]
    fn column_fits_viewport_with_everything_enabled() {
        for (w, h) in [(640, 480), (1280, 720), (1920, 1080), (2560, 1440)] {
            for flags in [bits::STATS, bits::ALL, bits::ALL & !bits::GRAPH, bits::THREADS] {
                let inputs = ColumnInputs { flags, gpu: true, cull: true, threads: 63 };
                let total = perf_column_rect(w, h, inputs);
                assert!(total[0] >= 0.0 && total[1] >= 0.0, "{w}x{h} {flags}");
                assert!(total[0] + total[2] <= w as f32 + 0.01 && total[1] + total[3] <= h as f32 + 0.01,
                    "{w}x{h} {flags}: {total:?}");
                let mut ui = UiSnapshot::default();
                ui.video.draw_fps = flags;
                ui.video.cull_debug = CullDebugMode::RejectionReasons;
                ui.perf.gpu_ms = Some(1.0);
                ui.threads = (0..63).map(|id| crate::ui::ThreadPerfStats {
                    id, name: "jka-model-pack-0".into(), task: "MODEL PACK", active: true, busy_percent: 43.0,
                }).collect();
                let mut out = Vec::new();
                build_perf_column(&mut out, &ui, w, h);
                assert!(out.iter().all(|v| v.position.iter().all(|p| (-1.001..=1.001).contains(p))),
                    "{w}x{h} {flags}");
            }
        }
    }
}
