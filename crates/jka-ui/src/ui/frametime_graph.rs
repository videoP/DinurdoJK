//! Render-thread sections of the `cg_drawFPS` overlay: the frame-time graph
//! strip (4) and the renderer counters card (32), rebuilt at 30 Hz.
//!
//! CPU bars are attributed intervals of the worst frame per time column;
//! asynchronous GPU Frame query spans occupy their own lane indexed by
//! readback receipt time and are never stacked onto CPU bars. The plot has
//! no backdrop: the scene underneath stays visible and text carries a drop
//! shadow instead.
use super::flex::Bounds;
use super::kit::{alpha, size, Painter};
use super::perf_overlay::{
    self as po, card_fit, fmt_count, fmt_ms, shadow_text, subhead, GPU_COLOR, LINE,
    PHASES, SMALL_LINE, TITLE_H,
};
use super::{UiSnapshot, UiVertex};
use crate::performance::overlay as bits;

#[derive(Default, Clone, Copy)]
pub struct FrameGraphSummary {
    pub app: [f32; 5],
    pub scene_age_ms: f32,
    pub history: crate::performance::HudHistory,
    pub frozen: bool,
    pub cpu: Option<[f64; 5]>,
    pub shader: Option<crate::runtime::WorldShaderPrograms>,
    pub scene: Option<crate::performance::SceneCounts>,
    pub pipeline_counts: Option<(u32, u32)>,
    /// `r_cullDebug` counts.
    pub cull: Option<[u32; 5]>,
    /// Measured hardware VS invocations / clipped primitives / FS invocations.
    /// Scope is the primary BSP draws (NOT blended world stages).
    pub bsp: Option<(u8, [u64; 3])>,
    pub overdraw: Option<SceneOverdraw>,
    /// Measured VS / clipped primitives / FS for the OceanSurface interval, and
    /// the ocean occlusion query's samples passed (async, separate cadences).
    pub ocean: Option<([u64; 3], u64)>,
    /// All-map coarse BSP batch eligibility (not per-frame visible draw counts).
    /// total, eligible, global, sky, fusion, ocean stage, sprite2, RGB3,
    /// special tcGen, glass, other. Disabled for active modes 0/1.
    pub fallback_map: Option<(u8, [u32; 11])>,
}

/// Pixel shader runs of each scene part divided by the rendered pixels. `None`
/// = not drawn. Pixels rejected by early depth are not shaded, so not counted.
#[derive(Clone, Copy, Default)]
pub struct SceneOverdraw {
    pub world: Option<f32>,
    pub models: Option<f32>,
    pub blended: Option<f32>,
    pub ocean: Option<f32>,
    pub effects: Option<f32>,
}

/// Named GPU passes shown in the renderer card, in `gpu` array order.
pub const GPU_PASS_LABELS: [&str; 11] = [
    "WORLD", "DEPTH", "HIZ", "CULL", "CLUSTER", "POST", "UI", "FFT", "OCEAN", "CLOUDS", "BW CLOUDS",
];

/// Time columns for the graph strip at this viewport: two pixels each, so a
/// column is a readable bar and uploads stay bounded at high resolutions.
pub fn frame_graph_columns(width: u32, height: u32) -> usize {
    po::regions(width, height, po::ColumnInputs { flags: bits::GRAPH, ..Default::default() }).graph.map_or(0, |g| ((g[2] / 2.0) as usize).clamp(16, 2048))
}

#[allow(clippy::too_many_arguments)]
pub fn build_frame_time_graph_vertices(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    flags: u16,
    oldest_to_newest: impl Iterator<Item = Option<(f32, [f32; 6])>>,
    bucket_count: usize,
    gpu_buckets: &[f32],
    width: u32,
    height: u32,
    gpu: Option<[Option<f32>; 11]>,
    summary: FrameGraphSummary,
) {
    out.clear();
    if width == 0 || height == 0 {
        return;
    }
    // The renderer card keeps clear of the column, whose sections are in the
    // snapshot's full mask; `flags` holds only this thread's own sections.
    let regions = po::regions(width, height, po::ColumnInputs::from_snapshot(ui));
    let mut p = Painter::new(out, ui, regions.scale, [-1.0, -1.0], width, height);
    p.c.dim = super::perf_overlay::label_color(&p.c);
    if let Some(g) = regions.graph.filter(|_| flags & bits::GRAPH != 0) {
        graph_strip(&mut p, g, oldest_to_newest, bucket_count, gpu_buckets, flags & bits::RENDERER != 0, &summary);
    }
    if let Some(r) = regions.renderer.filter(|_| flags & bits::RENDERER != 0) {
        renderer_card(&mut p, r, gpu, &summary);
    }
}

const LABEL: f32 = 15.5;

/// Axis steps are 1/2/5, so half steps need at most a few digits.
fn trim_ms(ms: f32) -> String {
    let text = format!("{ms:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[allow(clippy::too_many_arguments)]
fn graph_strip(
    p: &mut Painter, g: Bounds,
    columns: impl Iterator<Item = Option<(f32, [f32; 6])>>,
    count: usize, gpu_buckets: &[f32], lane: bool, sm: &FrameGraphSummary,
) {
    let (s, c) = (p.scale, p.c);
    let history = sm.history;
    let d = history.distribution;
    let mut y = g[1];

    // Title on the left, phase legend on the right; no backdrop.
    let row_h = TITLE_H * s;
    let swatch = 11.0 * s;
    let title = if sm.frozen { "Frame time, frozen".to_owned() } else { format!("Frame time, last {} s", d.window_s) };
    shadow_text(p, [g[0], y, g[2] * 0.4, row_h], &title, LABEL, c.bright, false);
    let legend_w: f32 = PHASES.iter().map(|(name, _)| swatch + 6.0 * s + p.width(name, LABEL) + 18.0 * s).sum::<f32>() - 18.0 * s;
    let mut lx = g[0] + g[2] - legend_w;
    for (name, color) in po::STACK.map(|i| PHASES[i]) {
        let box_y = y + (row_h - swatch) * 0.5;
        p.fill([lx - 1.0, box_y - 1.0, swatch + 2.0, swatch + 2.0], [0.0, 0.0, 0.0, 0.8]);
        p.fill([lx, box_y, swatch, swatch], color);
        let tw = p.width(name, LABEL);
        shadow_text(p, [lx + swatch + 6.0 * s, y, tw + 2.0, row_h], name, LABEL, c.bright, false);
        lx += swatch + 6.0 * s + tw + 18.0 * s;
    }
    y += row_h + 4.0 * s;

    let bottom = g[1] + g[3];
    if bottom - y < 24.0 * s || count == 0 {
        return;
    }
    let plot_h = bottom - y;
    // The GPU lane is a developer reading: it shows with the renderer card.
    let show_gpu = lane && plot_h >= 110.0 * s && gpu_buckets.iter().any(|v| *v > 0.0);
    let cpu_bottom = if show_gpu { y + plot_h * 0.68 } else { bottom };
    let lane_h = (cpu_bottom - y).max(1.0);
    let axis = history.axis_ms.max(0.05);
    let px_per_ms = lane_h / axis;
    let col_w = g[2] / count as f32;
    let bar_w = if col_w >= 3.0 { col_w - 1.0 } else { col_w };
    let red = po::hitch_ms(&d);

    // Bars grow up from the baseline. Each column is one real frame with its
    // own phases, clipped at the axis; hitches get a red tip.
    for (i, sample) in columns.enumerate().take(count) {
        let Some((frame_ms, phases)) = sample else { continue };
        let x = g[0] + i as f32 * col_w;
        let visible = (frame_ms.max(0.0) * px_per_ms).clamp(1.0, lane_h);
        let ceiling = cpu_bottom - visible;
        let mut top = cpu_bottom;
        for j in po::STACK {
            let length = (phases[j].max(0.0) * px_per_ms).min(top - ceiling);
            if length <= 0.0 {
                continue;
            }
            top -= length;
            p.fill([x, top, bar_w, length], alpha(PHASES[j].1, 0.92));
        }
        if frame_ms > red {
            p.fill([x, ceiling, bar_w, (3.0 * s).max(1.0).min(visible)], c.danger);
        }
    }
    // Axis labels after the bars so spikes never hide them.
    for fraction in [0.5, 1.0] {
        let gy = cpu_bottom - lane_h * fraction;
        p.fill([g[0], gy, g[2], 1.0], alpha(c.bright, 0.12));
        shadow_text(p, [g[0] + 4.0 * s, gy + 1.0, g[2], SMALL_LINE * s * 1.2], &format!("{} ms", trim_ms(axis * fraction)),
            LABEL, c.bright, false);
    }

    if show_gpu {
        let label_y = cpu_bottom + 2.0 * s;
        let gpu_max = gpu_buckets.iter().copied().fold(0.0, f32::max);
        let gpu_axis = crate::performance::axis_target(gpu_max);
        let age = history.gpu.readback_age_ms.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
        shadow_text(p, [g[0], label_y, g[2], SMALL_LINE * s],
            &format!("GPU frame, by readback time. Scale {} ms, age {age} ms", fmt_ms(gpu_axis)),
            size::MICRO, GPU_COLOR, false);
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

}

fn renderer_card(p: &mut Painter, r: Bounds, gpu: Option<[Option<f32>; 11]>, sm: &FrameGraphSummary) {
    let s = p.scale;
    card_fit(p, r, |p, b| {
        let c = p.c;
        let (x, w) = (b[0], b[2]);
        let limit = b[1] + b[3];
        let mut y = b[1];
        p.pane_title([x, y, w, TITLE_H * s], "RENDERER", if sm.frozen { "FROZEN · ASYNC · 30 HZ" } else { "ASYNC · 30 HZ" });
        y += TITLE_H * s + 2.0 * s;

        subhead(p, [x, y, w, SMALL_LINE * s], "GPU PASSES MS · INCLUSIVE, NOT ADDITIVE", GPU_COLOR);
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

        subhead(p, [x, y, w, SMALL_LINE * s], "FRAME AND WORLD", c.dim);
        y += SMALL_LINE * s;
        let mut rows: Vec<(&str, String)> = Vec::with_capacity(12);
        let d = sm.history.distribution;
        rows.push(("FRAME", format!("P50 {} · P80 {} · P95 {} · P99 {} · N {}{}", fmt_ms(d.p50_ms), fmt_ms(d.p80_ms),
            fmt_ms(d.p95_ms), fmt_ms(d.p99_ms), d.count, if d.capacity_limited { " · CAP" } else { "" })));
        rows.push(("OVERDRAW", match sm.overdraw {
            Some(o) => {
                let parts = [("WORLD", o.world), ("MODELS", o.models), ("BLEND", o.blended), ("OCEAN", o.ocean), ("FX", o.effects)];
                let mut text = format!("{:.2}×", parts.iter().filter_map(|(_, v)| *v).sum::<f32>());
                for (name, value) in parts {
                    if let Some(value) = value { text.push_str(&format!(" · {name} {value:.2}")); }
                }
                text
            }
            None => "--".to_owned(),
        }));
        if let Some(raw) = sm.cpu {
            rows.push(("CPU RAW", format!("PREP {} · ACQ {} · ENC {} · SUB {} · PRES {}", fmt_ms(raw[0] as f32),
                fmt_ms(raw[1] as f32), fmt_ms(raw[2] as f32), fmt_ms(raw[3] as f32), fmt_ms(raw[4] as f32))));
        }
        let [tick, active, p95, p99, max] = sm.app;
        rows.push(("APP TICK", format!("{} · ACTIVE {} · P95 {} · P99 {} · MAX {} · SCENE AGE {}", fmt_ms(tick),
            fmt_ms(active), fmt_ms(p95), fmt_ms(p99), fmt_ms(max), fmt_ms(sm.scene_age_ms))));
        if let Some(shader) = sm.shader {
            let [general, special, minimal, generated, uber] = shader.binds;
            rows.push(("SHADER", format!("MODE {}/{} · BATCHES {} · PSOS GEN {} SPEC {}",
                shader.requested, shader.active, sm.scene.unwrap_or_default().world_draws,
                sm.pipeline_counts.map_or(0, |v| v.0), sm.pipeline_counts.map_or(0, |v| v.1))));
            rows.push(("BINDS", format!("GEN {general} · SPEC {special} · MIN {minimal} · GENERATED {generated} · UBER {uber}")));
        }
        if let Some(scene) = sm.scene {
            rows.push(("SCENE", format!("WORLD TRI {} · MODEL TRI {} · CULLED PVS {} · VIEW {}", fmt_count(scene.world_triangles),
                fmt_count(scene.model_triangles), scene.culled_pvs,
                scene.culled_view.map_or_else(|| "ON GPU".to_owned(), |n| n.to_string()))));
        }
        if let Some([visible, frustum, hiz, pvs, area]) = sm.cull {
            rows.push(("CULL DEBUG", format!("VIS {visible} · FRUSTUM {frustum} · HI-Z {hiz} · PVS {pvs} · AREA {area}")));
        }
        rows.push(("PRIMARY BSP", match sm.bsp {
            Some((mode, [vs, tris, fs])) => format!("MODE {mode} · VS {} · TRI {} · FS {}",
                fmt_count(vs), fmt_count(tris), fmt_count(fs)),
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
            p.text([x, y, w, SMALL_LINE * s], "OVERDRAW = SCENE PIXEL SHADER RUNS / RENDERED PIXELS, WITH HELPER LANES", size::MICRO, c.faint);
            y += SMALL_LINE * s;
        }
        y - b[1]
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(flags: u16, w: u32, h: u32) -> Vec<UiVertex> {
        let mut ui = UiSnapshot::default();
        ui.video.draw_fps = flags;
        let count = frame_graph_columns(w, h);
        let mut summary = FrameGraphSummary::default();
        summary.history.distribution.count = 2;
        summary.history.axis_ms = 5.0;
        let mut v = Vec::new();
        build_frame_time_graph_vertices(&mut v, &ui, flags,
            (0..count).map(|i| (i % 2 == 0).then_some((if i == 4 { 50.0 } else { 1.0 }, [0.2, 0.1, 0.2, 0.1, 0.1, 0.3]))),
            count, &vec![0.8; count], w, h, Some([Some(0.5); 11]), summary);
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
