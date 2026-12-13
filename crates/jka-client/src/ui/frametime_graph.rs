//! Render-thread sections of the `cg_drawFPS` overlay: the frame-time graph
//! strip (4) and the renderer counters card (32), rebuilt at 30 Hz.
//!
//! CPU bars are attributed intervals of the worst frame per time column;
//! asynchronous GPU Frame query spans occupy their own lane indexed by
//! readback receipt time and are never stacked onto CPU bars. The plot has
//! no backdrop: the scene underneath stays visible and text carries a drop
//! shadow instead.
use super::flex::Bounds;
use super::kit::{alpha, size, Painter, Rgba};
use super::perf_overlay::{
    self as po, card_fit, fmt_count, fmt_ms, pairs, shadow_text, subhead, GPU_COLOR, LINE,
    PHASES, SMALL_LINE, TITLE_H,
};
use super::{UiSnapshot, UiVertex};
use crate::performance::overlay as bits;

#[derive(Default, Clone, Copy)]
pub(crate) struct FrameGraphSummary {
    pub app: [f32; 5],
    pub scene_age_ms: f32,
    pub history: crate::performance::HudHistory,
    pub frozen: bool,
    pub cpu: Option<[f64; 5]>,
    pub shader: Option<crate::runtime::WorldShaderPrograms>,
    pub world_draws: Option<u32>,
    pub pipeline_counts: Option<(u32, u32)>,
    pub cull: Option<[u32; 5]>,
    /// Measured hardware VS invocations / clipped primitives / FS invocations.
    /// Scope is the first primary BSP render pass (NOT all world passes).
    pub bsp: Option<(u8, [u64; 3])>,
    /// Measured VS / clipped primitives / FS for the OceanSurface interval, and
    /// the ocean occlusion query's samples passed (async, separate cadences).
    pub ocean: Option<([u64; 3], u64)>,
    /// All-map coarse BSP batch eligibility (not per-frame visible draw counts).
    /// total, eligible, global, sky, fusion, ocean stage, sprite2, RGB3,
    /// special tcGen, glass, other. Disabled for active modes 0/1.
    pub fallback_map: Option<(u8, [u32; 11])>,
}

/// Named GPU passes shown in the renderer card, in `gpu` array order.
pub(crate) const GPU_PASS_LABELS: [&str; 11] = [
    "WORLD", "DEPTH", "HIZ", "CULL", "CLUSTER", "POST", "UI", "FFT", "OCEAN", "CLOUDS", "BW CLOUDS",
];

/// Time columns for the graph strip at this viewport: two pixels each, so a
/// column is a readable bar and uploads stay bounded at high resolutions.
pub(crate) fn frame_graph_columns(width: u32, height: u32) -> usize {
    po::regions(width, height, bits::GRAPH).graph.map_or(0, |g| ((g[2] / 2.0) as usize).clamp(16, 2048))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_frame_time_graph_vertices(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    flags: u8,
    oldest_to_newest: impl Iterator<Item = Option<(f32, [f32; 6])>>,
    bucket_count: usize,
    gpu_buckets: &[f32],
    width: u32,
    height: u32,
    cutoffs: [f32; 3],
    gpu: Option<[Option<f32>; 11]>,
    summary: FrameGraphSummary,
) {
    out.clear();
    if width == 0 || height == 0 {
        return;
    }
    let regions = po::regions(width, height, flags);
    let mut p = Painter::new(out, ui, regions.scale, [-1.0, -1.0], width, height);
    if let Some(g) = regions.graph {
        graph_strip(&mut p, g, oldest_to_newest, bucket_count, gpu_buckets, cutoffs, &summary);
    }
    if let Some(r) = regions.renderer {
        renderer_card(&mut p, r, width, height, gpu, &summary);
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    if (b - a).abs() < 0.000_001 {
        return if x > b { 1.0 } else { 0.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Column tip colour: cyan below P80, amber toward P95, red toward P99.
fn severity(p: &Painter, ms: f32, [p80, p95, p99]: [f32; 3]) -> Rgba {
    let c = p.c;
    lerp(lerp(c.cyan, c.amber, smoothstep(p80, p95, ms)), c.danger, smoothstep(p95, p99, ms))
}

#[allow(clippy::too_many_arguments)]
fn graph_strip(
    p: &mut Painter, g: Bounds,
    columns: impl Iterator<Item = Option<(f32, [f32; 6])>>,
    count: usize, gpu_buckets: &[f32], cutoffs: [f32; 3], sm: &FrameGraphSummary,
) {
    let (s, c) = (p.scale, p.c);
    let history = sm.history;
    let d = history.distribution;
    let warm = d.count > 0;
    let mut y = g[1];

    // Row 1: title, window statistics, phase legend on the right.
    let row_h = TITLE_H * s;
    let swatch = 9.0 * s;
    let legend_w: f32 = PHASES.iter().map(|(name, _)| swatch + 4.0 * s + p.width(name, size::MICRO) + 12.0 * s).sum();
    let mut lx = g[0] + g[2] - legend_w;
    for (name, color) in PHASES {
        p.fill([lx + 1.0, y + (row_h - swatch) * 0.5 + 1.0, swatch, swatch], [0.0, 0.0, 0.0, 0.7]);
        p.fill([lx, y + (row_h - swatch) * 0.5, swatch, swatch], color);
        let tw = p.width(name, size::MICRO);
        shadow_text(p, [lx + swatch + 4.0 * s, y, tw + 2.0, row_h], name, size::MICRO, c.text, false);
        lx += swatch + 4.0 * s + tw + 12.0 * s;
    }
    p.fill([g[0], y + row_h * 0.5 - 7.0 * s, 3.0 * s, 14.0 * s], c.magenta);
    let title = "FRAME TIME";
    let title_w = p.width(title, size::PANE);
    shadow_text(p, [g[0] + 10.0 * s, y, title_w + 4.0, row_h], title, size::PANE, c.bright, false);
    let stats_x = g[0] + 10.0 * s + title_w + 16.0 * s;
    let stats_w = (g[0] + g[2] - legend_w - 16.0 * s - stats_x).max(0.0);
    let low = |v: Option<f32>| v.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let ms = |v: f32| if warm { fmt_ms(v) } else { "--".to_owned() };
    let mut items = vec![
        ("AVG", if warm { format!("{:.0} FPS", d.average_fps) } else { "--".to_owned() }),
        ("MEAN", format!("{} MS", ms(d.mean_ms))),
        ("1%", low(d.low_1_fps)),
        ("0.1%", low(d.low_01_fps)),
        ("P50", ms(d.p50_ms)),
        ("P95", ms(d.p95_ms)),
        ("P99", ms(d.p99_ms)),
        ("MAX", format!("{} MS", ms(d.worst_ms))),
    ];
    if sm.frozen {
        items.insert(0, ("", "FROZEN".to_owned()));
    }
    pairs(p, [stats_x, y, stats_w, row_h], &items, size::SMALL, true);
    y += row_h;

    // Row 2: raw CPU timings of the latest frame, history coverage.
    let row = [g[0], y, g[2], SMALL_LINE * s];
    let coverage = format!("N {} · {:.2}/{} S{} · WORST FRAME PER COLUMN", d.count, d.coverage_s, d.window_s,
        if d.capacity_limited { " · CAP" } else { "" });
    let coverage_w = p.width(&coverage, size::MICRO);
    shadow_text(p, row, &coverage, size::MICRO, c.dim, true);
    if let Some(raw) = sm.cpu {
        pairs(p, [g[0], y, (g[2] - coverage_w - 16.0 * s).max(0.0), row[3]], &[
            ("CPU RAW PREP", fmt_ms(raw[0] as f32)), ("ACQ", fmt_ms(raw[1] as f32)),
            ("ENC", fmt_ms(raw[2] as f32)), ("SUB", fmt_ms(raw[3] as f32)), ("PRES", fmt_ms(raw[4] as f32)),
        ], size::MICRO, true);
    }
    y += row[3];
    let [tick, active, p95, p99, max] = sm.app;
    pairs(p, [g[0], y, g[2], row[3]], &[
        ("APP MS", fmt_ms(tick)), ("ACTIVE", fmt_ms(active)),
        ("SCENE AGE", fmt_ms(sm.scene_age_ms)), ("APP P95", fmt_ms(p95)),
        ("P99", fmt_ms(p99)), ("MAX", fmt_ms(max)),
    ], size::MICRO, true);
    y += row[3] + 4.0 * s;

    let bottom = g[1] + g[3] - SMALL_LINE * s;
    if bottom - y < 24.0 * s || count == 0 {
        return;
    }
    let plot_h = bottom - y;
    let show_gpu = plot_h >= 110.0 * s && gpu_buckets.iter().any(|v| *v > 0.0);
    let cpu_bottom = if show_gpu { y + plot_h * 0.68 } else { bottom };
    let lane_h = (cpu_bottom - y).max(1.0);
    let axis = history.axis_ms.max(0.05);
    let px_per_ms = lane_h / axis;
    let col_w = g[2] / count as f32;
    let bar_w = if col_w >= 3.0 { col_w - 1.0 } else { col_w };

    for i in 0..=4 {
        let gy = cpu_bottom - lane_h * i as f32 / 4.0;
        let a = if i == 0 { 0.35 } else { 0.12 };
        p.fill([g[0], gy.min(cpu_bottom - 1.0), g[2], 1.0], alpha(c.cyan, a));
    }
    // Bars grow up from the baseline. Each column is one real frame with its
    // own phases; segments are clipped at the axis and the tip turns red.
    for (i, sample) in columns.enumerate().take(count) {
        let Some((frame_ms, phases)) = sample else { continue };
        let x = g[0] + i as f32 * col_w;
        let visible = (frame_ms.max(0.0) * px_per_ms).clamp(1.0, lane_h);
        let ceiling = cpu_bottom - visible;
        let mut top = cpu_bottom;
        for (j, phase) in phases.iter().enumerate() {
            let length = (phase.max(0.0) * px_per_ms).min(top - ceiling);
            if length <= 0.0 {
                continue;
            }
            top -= length;
            p.fill([x, top, bar_w, length], alpha(PHASES[j].1, 0.88));
        }
        let clipped = frame_ms > axis;
        let tip_h = (if clipped { 4.0 } else { 2.0 } * s).max(1.0).min(visible);
        let tip = if clipped { c.danger } else { severity(p, frame_ms, cutoffs) };
        p.fill([x, ceiling, bar_w, tip_h], tip);
    }
    if warm && d.p99_ms > 0.0 && d.p99_ms < axis {
        let py = cpu_bottom - d.p99_ms * px_per_ms;
        p.fill([g[0], py, g[2], 1.0], alpha(c.amber, 0.55));
        shadow_text(p, [g[0], py - SMALL_LINE * s, g[2] - 4.0 * s, SMALL_LINE * s], "P99", size::MICRO, c.amber, true);
    }
    // Axis labels after the bars so spikes never hide them: ms on the left,
    // the equivalent frame rate on the right.
    for i in 1..=4 {
        if lane_h / 4.0 < 14.0 * s && i % 2 == 1 {
            continue;
        }
        let value = axis * i as f32 / 4.0;
        let gy = cpu_bottom - lane_h * i as f32 / 4.0;
        let label = [g[0] + 4.0 * s, gy + 1.0, g[2] - 8.0 * s, SMALL_LINE * s];
        shadow_text(p, label, &format!("{} MS", fmt_ms(value)), size::MICRO, c.text, false);
        shadow_text(p, label, &format!("{:.0} FPS", 1000.0 / value), size::MICRO, c.dim, true);
    }

    if show_gpu {
        let label_y = cpu_bottom + 2.0 * s;
        let gpu_max = gpu_buckets.iter().copied().fold(0.0, f32::max);
        let gpu_axis = crate::performance::axis_target(gpu_max);
        let age = history.gpu.readback_age_ms.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
        shadow_text(p, [g[0], label_y, g[2], SMALL_LINE * s],
            &format!("GPU FRAME QUERY · BY READBACK TIME, NOT CPU FRAME · SCALE {} MS · AGE {age} MS", fmt_ms(gpu_axis)),
            size::MICRO, c.dim, false);
        let gpu_top = label_y + SMALL_LINE * s;
        let gpu_h = (bottom - gpu_top).max(1.0);
        p.fill([g[0], bottom - 1.0, g[2], 1.0], alpha(GPU_COLOR, 0.35));
        for (i, gpu_ms) in gpu_buckets.iter().copied().enumerate().take(count) {
            if gpu_ms <= 0.0 {
                continue;
            }
            let h = (gpu_ms / gpu_axis * gpu_h).clamp(1.0, gpu_h);
            p.fill([g[0] + i as f32 * col_w, bottom - h, bar_w, h], alpha(GPU_COLOR, 0.85));
        }
    }

    for i in 0..=4 {
        let label = if i == 4 { "NOW".to_owned() } else { format!("-{:.1} S", d.window_s as f32 * (4 - i) as f32 / 4.0) };
        let lw = p.width(&label, size::MICRO);
        let x = (g[0] + g[2] * i as f32 / 4.0 - lw * i as f32 / 4.0).max(g[0]);
        shadow_text(p, [x, bottom + 1.0, lw + 4.0, SMALL_LINE * s], &label, size::MICRO, c.dim, false);
    }
}

fn renderer_card(p: &mut Painter, r: Bounds, width: u32, height: u32, gpu: Option<[Option<f32>; 11]>, sm: &FrameGraphSummary) {
    let s = p.scale;
    card_fit(p, r, |p, b| {
        let c = p.c;
        let (x, w) = (b[0], b[2]);
        let limit = b[1] + b[3];
        let mut y = b[1];
        p.pane_title([x, y, w, TITLE_H * s], "RENDERER", if sm.frozen { "FROZEN · ASYNC · 30 HZ" } else { "ASYNC · 30 HZ" });
        y += TITLE_H * s + 2.0 * s;

        subhead(p, [x, y, w, SMALL_LINE * s], "GPU PASSES MS · INCLUSIVE, NOT ADDITIVE");
        y += SMALL_LINE * s;
        if let Some(passes) = gpu {
            let col_w = w / 4.0;
            for (i, (label, value)) in GPU_PASS_LABELS.iter().zip(passes).enumerate() {
                let cell = [x + (i % 4) as f32 * col_w, y + (i / 4) as f32 * LINE * s, col_w - 10.0 * s, LINE * s];
                p.text(cell, label, size::SMALL, c.dim);
                let value = value.map_or_else(|| "--".to_owned(), fmt_ms);
                p.text_right(cell, &value, size::SMALL, c.text);
            }
            y += 3.0 * LINE * s;
        } else {
            p.text([x, y, w, LINE * s], "TIMESTAMPS OFF, WAITING OR STALE · r_gpuTimings 1", size::SMALL, c.dim);
            y += LINE * s;
        }
        y += 4.0 * s;

        subhead(p, [x, y, w, SMALL_LINE * s], "WORLD");
        y += SMALL_LINE * s;
        let mut rows: Vec<(&str, String)> = Vec::with_capacity(8);
        if let Some(shader) = sm.shader {
            let [general, special, minimal, shared, generated] = shader.binds;
            rows.push(("SHADER", format!("MODE {}/{} · BATCHES {} · PSOS GEN {} SPEC {}",
                shader.requested, shader.active, sm.world_draws.unwrap_or_default(),
                sm.pipeline_counts.map_or(0, |v| v.0), sm.pipeline_counts.map_or(0, |v| v.1))));
            rows.push(("BINDS", format!("GEN {general} · SPEC {special} · MIN {minimal} · SHARED {shared} · GENERATED {generated}")));
        }
        if let Some([visible, frustum, hiz, pvs, area]) = sm.cull {
            rows.push(("CULL", format!("VIS {visible} · FRUSTUM {frustum} · HI-Z {hiz} · PVS {pvs} · AREA {area}")));
        }
        rows.push(("PRIMARY BSP", match sm.bsp {
            Some((mode, [vs, tris, fs])) => {
                let screen = (f64::from(width) * f64::from(height)).max(1.0);
                format!("MODE {mode} · VS {} · TRI {} · FS {} · {:.2}× SCREEN",
                    fmt_count(vs), fmt_count(tris), fmt_count(fs), fs as f64 / screen)
            }
            None => "PIPELINE STATS -- · UNSUPPORTED OR WAITING".to_owned(),
        }));
        if let Some(([vs, tris, fs], passed)) = sm.ocean {
            let ratio = if passed > 0 { format!("{:.2}×", fs as f64 / passed as f64) } else { "--".to_owned() };
            rows.push(("OCEAN", format!("VS {} · TRI {} · FS {} · PASSED {} · {ratio} SHADE",
                fmt_count(vs), fmt_count(tris), fmt_count(fs), fmt_count(passed))));
        }
        if let Some((mode, [total, eligible, global, sky, fusion, ocean, sprite2, rgb3, tcgen, glass, other])) = sm.fallback_map {
            rows.push(("MAP BSP", format!("MODE {mode} · ELIGIBLE {eligible}/{total} (ALL-MAP, NOT VISIBLE)")));
            rows.push(("MAP REJECTS", format!("GLOBAL {global} · SKY {sky} · FUSED {fusion} · OCEAN {ocean} · SPRITE2 {sprite2} · RGB3 {rgb3} · TCGEN {tcgen} · GLASS {glass} · OTHER {other}")));
        }
        let key_w = 92.0 * s;
        for (key, value) in &rows {
            if y + LINE * s > limit {
                return y - b[1];
            }
            p.text([x, y, key_w, LINE * s], key, size::MICRO, c.dim);
            p.text([x + key_w, y, w - key_w, LINE * s], value, size::SMALL, c.text);
            y += LINE * s;
        }
        if y + SMALL_LINE * s <= limit {
            p.text([x, y, w, SMALL_LINE * s], "FS INCLUDES OVERDRAW + HELPER LANES · NOT TEXEL OR RAM TRAFFIC", size::MICRO, c.faint);
            y += SMALL_LINE * s;
        }
        y - b[1]
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(flags: u8, w: u32, h: u32) -> Vec<UiVertex> {
        let mut ui = UiSnapshot::default();
        ui.video.draw_fps = flags;
        let count = frame_graph_columns(w, h);
        let mut summary = FrameGraphSummary::default();
        summary.history.distribution.count = 2;
        summary.history.axis_ms = 5.0;
        let mut v = Vec::new();
        build_frame_time_graph_vertices(&mut v, &ui, flags,
            (0..count).map(|i| (i % 2 == 0).then_some((if i == 4 { 50.0 } else { 1.0 }, [0.2, 0.1, 0.2, 0.1, 0.1, 0.3]))),
            count, &vec![0.8; count], w, h, [0.8, 0.9, 1.0], Some([Some(0.5); 11]), summary);
        v
    }

    #[test]
    fn graph_and_card_stay_on_screen() {
        for (w, h) in [(320, 240), (1280, 720), (1920, 1080), (3840, 2160)] {
            for flags in [bits::GRAPH, bits::RENDERER, bits::GRAPH | bits::RENDERER] {
                let v = build(flags, w, h);
                assert!(!v.is_empty(), "{w}x{h} {flags}");
                assert!(v.iter().all(|p| p.position.iter().all(|c| (-1.001..=1.001).contains(c))), "{w}x{h} {flags}");
            }
        }
    }

    #[test]
    fn graph_strip_has_no_full_width_backdrop() {
        let v = build(bits::GRAPH, 1920, 1080);
        // No single triangle spans most of the width AND a significant height.
        for triangle in v.chunks_exact(3) {
            let xs = triangle.iter().map(|v| v.position[0]);
            let ys = triangle.iter().map(|v| v.position[1]);
            let (min_x, max_x) = xs.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
            let (min_y, max_y) = ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
            assert!(!(max_x - min_x > 1.5 && max_y - min_y > 0.03));
        }
    }
}
