//! Shared, allocation-free HUD snapshot and frame-statistics math. Native
//! timestamps and ETW are independent sources, not inferred from each other.
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

// One sample per application interval, independent of the number of renders.
// Never block the input thread on graph drawing. Only pending points cross
// the lock. The render thread owns the window and sorts outside the lock.
use std::{collections::VecDeque, sync::Mutex, time::Instant};
pub(crate) type AppTick = (Instant, f32, f32);
static APP_TICKS: Mutex<VecDeque<AppTick>> = Mutex::new(VecDeque::new());

pub(crate) fn record_app_tick(at: Instant, interval: f32, active: f32) {
    if let Ok(mut ticks) = APP_TICKS.try_lock() {
        if ticks.len() == 2048 { ticks.pop_front(); }
        ticks.push_back((at, interval, active));
    }
}

pub(crate) fn drain_app_ticks(history: &mut VecDeque<AppTick>) {
    if let Ok(mut ticks) = APP_TICKS.try_lock() {
        history.extend(ticks.drain(..));
    }
}

/// Latest successful render, sampled at the next application boundary.
/// Diagnostics must never make either thread wait for the other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SceneSample {
    pub generation: u64,
    pub scene_at: Instant,
    pub render_at: Instant,
    pub published: [f32; 2],
    pub rendered: [f32; 2],
    pub cluster: Option<usize>,
}
pub(crate) static HITCH_SCENE: Mutex<Option<SceneSample>> = Mutex::new(None);

pub const SPARK_BINS: usize = 96;
pub const TOP_GPU_PASSES: usize = 6;
static WINDOW_SECONDS: AtomicU8 = AtomicU8::new(2);
static FREEZE_GRAPH: AtomicBool = AtomicBool::new(false);
pub fn window_seconds() -> u8 { WINDOW_SECONDS.load(Ordering::Relaxed) }
pub fn set_window_seconds(n: u8) { WINDOW_SECONDS.store(n.clamp(1, 10), Ordering::Relaxed); }
pub fn freeze_graph() -> bool { FREEZE_GRAPH.load(Ordering::Relaxed) }
pub fn set_freeze_graph(value: bool) { FREEZE_GRAPH.store(value, Ordering::Relaxed); }

/// `cg_drawFPS` bitmask. Each bit is one independent section of the single
/// performance overlay; `1` alone keeps the TaystJK corner counter.
pub mod overlay {
    pub const COUNTER: u8 = 1;
    pub const STATS: u8 = 2;
    pub const GRAPH: u8 = 4;
    pub const CLIENT: u8 = 8;
    pub const THREADS: u8 = 16;
    pub const RENDERER: u8 = 32;
    /// Windows PresentMon card; the ETW capture runs only while this is set.
    pub const PRESENTMON: u8 = 64;
    pub const ALL: u8 = 127;
    /// Cards stacked in the right-hand column (2 Hz telemetry, transient UI).
    pub const COLUMN: u8 = STATS | CLIENT | THREADS | PRESENTMON;
    /// Sections the render thread builds into its own 30 Hz vertex buffer.
    pub const RENDER_THREAD: u8 = GRAPH | RENDERER;

    pub const SECTIONS: [(u8, &str, &str); 7] = [
        (COUNTER, "FPS counter", "Compact corner counter. Hidden while a right-hand card is shown."),
        (STATS, "Frame stats", "Average, 1% / 0.1% lows, percentiles, peak sparkline, CPU phases and top GPU passes."),
        (GRAPH, "Frame-time graph", "Bottom strip: worst frame per column with CPU phase split, plus the GPU frame lane."),
        (CLIENT, "Client / input", "Client and cgame timings, Ghoul2, effects and mouse input latency."),
        (THREADS, "Threads", "CPU per live thread, paged with r_perfThreadPage. Samples threads only while shown."),
        (RENDERER, "Renderer counters", "Named GPU passes, shader binds, culling and pipeline statistics (queries only while shown)."),
        (PRESENTMON, "PresentMon (Windows)", "Present mode (flip/composed/copy), displayed or discarded, GPU busy and present-to-display from Windows ETW. Captures only while shown; may need admin or Performance Log Users."),
    ];
    /// "Full" leaves PresentMon out: it starts a Windows ETW session.
    pub const PRESETS: [(u8, &str); 6] = [
        (0, "Off"), (COUNTER, "FPS"), (STATS, "Stats"), (COUNTER | GRAPH, "FPS + graph"),
        (STATS | GRAPH, "Stats + graph"), (STATS | GRAPH | CLIENT | THREADS | RENDERER, "Full"),
    ];

    pub fn sanitize(value: u8) -> u8 { value & ALL }
    pub fn column(flags: u8) -> bool { flags & COLUMN != 0 }
    pub fn counter(flags: u8) -> bool { flags & COUNTER != 0 && !column(flags) }
    /// What occupies the top-right corner, in the old `cg_drawFPS` terms other
    /// HUD elements stack against: 0 nothing, 1 counter row, 2 card column.
    pub fn corner(flags: u8) -> u8 {
        if column(flags) { 2 } else if counter(flags) { 1 } else { 0 }
    }
    /// Shared cadence history feeds the stats card and the graph.
    pub fn history(flags: u8) -> bool { flags & (STATS | GRAPH) != 0 }
    pub fn preset_label(flags: u8) -> Option<&'static str> {
        PRESETS.iter().find(|(v, _)| *v == flags).map(|(_, label)| *label)
    }
    /// Next/previous preset for menu cycling; a custom mask steps to the
    /// nearest preset in that direction.
    pub fn step_preset(flags: u8, direction: i32) -> u8 {
        let n = PRESETS.len() as i32;
        let index = match PRESETS.iter().position(|(v, _)| *v == flags) {
            Some(i) => (i as i32 + direction).rem_euclid(n),
            None if direction >= 0 => PRESETS.iter().position(|(v, _)| *v > flags).map_or(0, |i| i as i32),
            None => PRESETS.iter().rposition(|(v, _)| *v < flags).map_or(n - 1, |i| i as i32),
        };
        PRESETS[index as usize].0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Distribution {
    pub count: usize,
    pub coverage_s: f32,
    pub window_s: u8,
    pub capacity_limited: bool,
    pub average_fps: f32,
    pub latest_ms: f32,
    pub mean_ms: f32,
    pub p50_ms: f32,
    pub p80_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub worst_ms: f32,
    // Reciprocal of mean frametime of ceil(N*fraction) slowest frames.
    // Withhold when < 1/fraction samples: avoids pretending that one frame
    // is a useful 0.1% statistic.
    pub low_1_fps: Option<f32>,
    pub low_01_fps: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GpuPassCost {
    pub name: &'static str,
    pub ms: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GpuSummary {
    // Only a real Frame query, not the fallback sum of selected passes.
    pub frame_span_ms: Option<f32>,
    pub readback_age_ms: Option<f32>,
    pub ranked: [GpuPassCost; TOP_GPU_PASSES],
    pub ranked_count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct HudHistory {
    pub distribution: Distribution,
    // Oldest to newest; zero denotes an empty time bucket, never a zero-ms frame.
    pub peak_ms: [f32; SPARK_BINS],
    pub axis_ms: f32,
    pub gpu: GpuSummary,
}
impl Default for HudHistory {
    fn default() -> Self {
        Self { distribution: Distribution::default(), peak_ms: [0.0; SPARK_BINS],
            axis_ms: 1.0, gpu: GpuSummary::default() }
    }
}

pub fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() { return 0.0; }
    let pos = p.clamp(0.0, 1.0) * (sorted.len() - 1) as f32;
    let i = pos.floor() as usize;
    sorted[i] + (sorted[(i + 1).min(sorted.len()-1)] - sorted[i]) * pos.fract()
}

/// `sorted` contains only finite positive frame durations, sorted ascending.
pub fn distribution(sorted: &[f32], latest_ms: f32) -> Distribution {
    if sorted.is_empty() { return Distribution::default(); }
    let mean_ms = (sorted.iter().map(|&ms| f64::from(ms)).sum::<f64>() / sorted.len() as f64) as f32;
    let slow_tail = |divisor: usize| -> Option<f32> {
        if sorted.len() < divisor { return None; }
        let n = sorted.len().div_ceil(divisor);
        let sum = sorted[sorted.len()-n..].iter().map(|&ms| f64::from(ms)).sum::<f64>();
        Some((1000.0 * n as f64 / sum) as f32)
    };
    Distribution { count: sorted.len(), average_fps: 1000.0 / mean_ms, latest_ms, mean_ms,
        p50_ms: percentile(sorted, 0.50), p80_ms: percentile(sorted, 0.80),
        p95_ms: percentile(sorted, 0.95), p99_ms: percentile(sorted, 0.99),
        worst_ms: *sorted.last().unwrap(), low_1_fps: slow_tail(100), low_01_fps: slow_tail(1000),
        ..Distribution::default() }
}

/// Time buckets are right-aligned to `now`; do not stretch sparse history to
/// fill a plot. Boundary at the oldest end belongs to the oldest bucket.
pub fn bucket(age_s: f32, window_s: f32, bins: usize) -> Option<usize> {
    if bins == 0 || !age_s.is_finite() || age_s < 0.0 || age_s > window_s || window_s <= 0.0 { return None; }
    Some(bins - 1 - ((age_s / window_s * bins as f32) as usize).min(bins - 1))
}

/// Robust 1/2/5/10 axis steps. P99 determines the range; individual spikes
/// above it remain visible as clipped peaks, with their true maximum labeled.
pub fn axis_target(p99_ms: f32) -> f32 {
    let target = (p99_ms * 1.25).clamp(0.05, 10_000.0);
    let base = 10.0_f32.powf(target.log10().floor());
    for step in [1.0, 2.0, 5.0, 10.0] {
        if target <= step * base { return step * base; }
    }
    10.0 * base
}

/// Shared CPU interval attribution. Early submit includes acquire inside
/// submit. Keep raw measurements elsewhere; the plot is a normalized estimate,
/// not a timestamp timeline or a CPU utilization measurement.
pub fn cpu_segments(total: f64, raw: [f64; 5], early_submit: bool) -> [f32; 6] {
    let safe = |v: f64| if v.is_finite() && v > 0.0 { v as f32 } else { 0.0 };
    let total = safe(total);
    let [prep, acquire, encode, submit, present] = raw.map(safe);
    let mut parts = [prep, acquire, encode, (submit - if early_submit { acquire } else { 0.0 }).max(0.0), present, 0.0];
    let sum: f32 = parts[..5].iter().sum();
    if sum > total && sum > 0.0 {
        for part in &mut parts[..5] { *part *= total / sum; }
    } else { parts[5] = (total - sum).max(0.0); }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tails_are_not_inverse_percentiles() {
        let mut samples = vec![1.0; 1000];
        samples[990..].fill(2.0);
        samples[999] = 20.0;
        let d = distribution(&samples, 20.0);
        assert!((d.low_1_fps.unwrap() - 1000.0 / 3.8).abs() < 0.001);
        assert_eq!(d.low_01_fps, Some(50.0));
        assert_eq!(distribution(&samples[..99], 1.0).low_1_fps, None);
    }
    #[test]
    fn bucket_edges_and_axis() {
        assert_eq!(bucket(0.0, 2.0, 100), Some(99));
        assert_eq!(bucket(2.0, 2.0, 100), Some(0));
        assert_eq!(bucket(2.1, 2.0, 100), None);
        assert_eq!(axis_target(0.4), 0.5);
    }
    #[test]
    fn overlay_corner_and_presets() {
        use overlay::*;
        assert_eq!(corner(0), 0);
        assert_eq!(corner(COUNTER), 1);
        assert_eq!(corner(COUNTER | GRAPH), 1);
        assert_eq!(corner(GRAPH | RENDERER), 0);
        assert_eq!(corner(COUNTER | THREADS), 2);
        assert_eq!(step_preset(0, 1), COUNTER);
        let full = STATS | GRAPH | CLIENT | THREADS | RENDERER;
        assert_eq!(full, 62);
        assert_eq!(corner(PRESENTMON), 2);
        assert_eq!(step_preset(full, 1), 0);
        assert_eq!(step_preset(0, -1), full);
        assert_eq!(step_preset(THREADS, 1), full);
        assert_eq!(step_preset(THREADS, -1), STATS | GRAPH);
    }
    #[test]
    fn early_submit_not_double_counted() {
        assert_eq!(cpu_segments(10.0, [1.0, 2.0, 1.0, 4.0, 1.0], true), [1.0, 2.0, 1.0, 2.0, 1.0, 3.0]);
    }
}
