//! Diagnostics.
use crate::ui::{rect, text, UiSnapshot, UiVertex};

pub(in crate::ui) fn build_reflection_debug_legend(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    w: u32,
    h: u32,
) {
    let x = 14.0;
    let y = 14.0;
    let width = 246.0;
    let height = 112.0;
    rect(out, x, y, width, height, [0.01, 0.015, 0.022, 0.88], w, h);
    text(
        out,
        &format!("REFLECTIONS: {}", ui.video.reflection_quality.label()),
        x + 10.0,
        y + 8.0,
        1.15,
        [0.92, 0.95, 1.0, 1.0],
        w,
        h,
    );
    let rows = [
        ("PLANAR", [1.0, 0.05, 0.85, 1.0]),
        ("SSR HIT", [0.05, 1.0, 0.18, 1.0]),
        ("PROBE / CUBEMAP", [0.06, 0.20, 1.0, 1.0]),
        ("SSR ELIGIBLE / NO HIT", [0.18, 0.18, 0.18, 1.0]),
        ("NO ENHANCED REFLECTION", [0.0, 0.0, 0.0, 1.0]),
    ];
    for (index, (label, color)) in rows.into_iter().enumerate() {
        let row_y = y + 29.0 + index as f32 * 15.0;
        rect(out, x + 10.0, row_y + 1.0, 10.0, 10.0, color, w, h);
        text(
            out,
            label,
            x + 27.0,
            row_y,
            0.92,
            [0.82, 0.88, 0.95, 1.0],
            w,
            h,
        );
    }
}

pub(in crate::ui) fn build_fps_simple(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let label = format!("{:.0} FPS", ui.perf.fps);
    let scale = 1.55;
    let glyph_w = 6.0 * scale;
    // Anchor the right edge, not the first digit, as the FPS count changes.
    let x = (w as f32 - 12.0 - label.chars().count() as f32 * glyph_w).max(12.0);
    // Keep the simple FPS counter readable like the chat text, but with a
    // tight screen-space shadow instead of a resolution-scaled offset.
    text(
        out,
        &label,
        x + 1.0,
        13.0,
        scale,
        [0.0, 0.0, 0.0, 0.72],
        w,
        h,
    );
    text(out, &label, x, 12.0, scale, [1.0; 4], w, h);
}

pub(in crate::ui) fn compact_thread_name(name: &str) -> String {
    let prefixes = [
        ("jka-model-pack-", "PACK"), ("jka-g2-skin-", "G2SKIN"),
        ("jka-fx-geom-", "FXGEO"), ("jka-event-", "EV"),
        ("jka-worker-", "MAP"), ("jka-asset-", "ASSET"),
        ("jka-snow-shell-", "SNOW"), ("jka-rayon-", "RAYON"),
        ("jka-static-ao-ray-", "AO RAY"), ("jka-static-ao-vertex-", "AO VTX"),
    ];
    for (prefix, label) in prefixes {
        if let Some(index) = name.strip_prefix(prefix) { return format!("{label}{index}"); }
    }
    match name {
        "jka-encoder-finish" => "FINISH",
        "jka-thread-monitor" => "CPU MONITOR",
        "jka-fx" => "FX SIM",
        "jka-cloth-physics" => "CLOTH",
        "jka-jiggle-physics" => "JIGGLE",
        "MAIN" => "MAIN",
        "RENDER" => "RENDER",
        "MAP LOADER" => "MAP",
        "WORKER 0" => "MAP0",
        "WORKER 1" => "MAP1",
        "WORKER 2" => "MAP2",
        "WORKER 3" => "MAP3",
        "WORKER 4" => "MAP4",
        "WORKER 5" => "MAP5",
        "WORKER 6" => "MAP6",
        "WORKER 7" => "MAP7",
        "EVENT 0" => "E0",
        "EVENT 1" => "E1",
        "EVENT 2" => "E2",
        "EVENT 3" => "E3",
        "EVENT 4" => "E4",
        "EVENT 5" => "E5",
        "EVENT 6" => "E6",
        "EVENT 7" => "E7",
        "ASSET 0" => "A0",
        "ASSET 1" => "A1",
        _ => name,
    }.to_owned()
}

#[cfg(test)]
mod thread_hud_tests {
    use super::*;

    #[test]
    fn simple_fps_and_timer_share_a_stable_right_edge() {
        let (w, h) = (1280, 720);
        let mut ui = UiSnapshot::default();
        ui.video.draw_fps = 1;
        let right_edge = |vertices: &[UiVertex]| {
            vertices.iter().map(|v| v.position[0]).fold(f32::NEG_INFINITY, f32::max)
        };
        let mut expected = None;
        for fps in [9.0, 99.0, 100.0, 1000.0, 10000.0] {
            ui.perf.fps = fps;
            let mut vertices = Vec::new();
            crate::ui::draw_placed(&mut vertices, &ui, crate::ui::HudElementId::Fps, w, h,
                |out| build_fps_simple(out, &ui, w, h));
            let edge = right_edge(&vertices);
            let reference = *expected.get_or_insert(edge);
            assert!((edge - reference).abs() < 0.00001);
        }
        for label in ["0:00", "12:34", "123:45"] {
            ui.game_timer = Some(label.to_owned());
            let mut vertices = Vec::new();
            crate::ui::draw_placed(&mut vertices, &ui, crate::ui::HudElementId::Fps, w, h,
                |out| crate::ui::build_game_timer(out, &ui, w, h));
            assert!((right_edge(&vertices) - expected.unwrap()).abs() < 0.00001);
        }
    }

    #[test]
    fn distinct_worker_pools_have_distinct_labels() {
        assert_eq!(compact_thread_name("jka-encoder-finish"), "FINISH");
        assert_eq!(compact_thread_name("jka-model-pack-1"), "PACK1");
        assert_eq!(compact_thread_name("jka-g2-skin-1"), "G2SKIN1");
        assert_eq!(compact_thread_name("jka-fx-geom-1"), "FXGEO1");
        assert_eq!(compact_thread_name("WORKER 1"), "MAP1");
    }
}
