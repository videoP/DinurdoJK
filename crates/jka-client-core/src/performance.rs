//! Shared, allocation-free HUD snapshot and frame-statistics math. Native
//! timestamps and ETW are independent sources, not inferred from each other.
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

// One sample per application interval, independent of the number of renders.
// Never block the input thread on graph drawing. Only pending points cross
// the lock. The render thread owns the window and sorts outside the lock.
use std::{collections::VecDeque, sync::Mutex, time::Instant};
pub type AppTick = (Instant, f32, f32);
static APP_TICKS: Mutex<VecDeque<AppTick>> = Mutex::new(VecDeque::new());

pub fn record_app_tick(at: Instant, interval: f32, active: f32) {
    if let Ok(mut ticks) = APP_TICKS.try_lock() {
        if ticks.len() == 2048 { ticks.pop_front(); }
        ticks.push_back((at, interval, active));
    }
}

pub fn drain_app_ticks(history: &mut VecDeque<AppTick>) {
    if let Ok(mut ticks) = APP_TICKS.try_lock() {
        history.extend(ticks.drain(..));
    }
}

/// Latest successful render, sampled at the next application boundary.
/// Diagnostics must never make either thread wait for the other.
#[derive(Clone, Copy, Debug)]
pub struct SceneSample {
    pub generation: u64,
    pub scene_at: Instant,
    pub render_at: Instant,
    pub published: [f32; 2],
    pub rendered: [f32; 2],
    pub cluster: Option<usize>,
}
pub static HITCH_SCENE: Mutex<Option<SceneSample>> = Mutex::new(None);

pub const SPARK_BINS: usize = 72;
pub const TOP_GPU_PASSES: usize = 5;
pub const LOWEST_SECONDS: f32 = 2.0;
/// Ten seconds, so the 0.1% low has its 1000 frames from 100 FPS up.
pub const DEFAULT_WINDOW_SECONDS: u8 = 10;
static WINDOW_SECONDS: AtomicU8 = AtomicU8::new(DEFAULT_WINDOW_SECONDS);
static FREEZE_GRAPH: AtomicBool = AtomicBool::new(false);
pub fn window_seconds() -> u8 { WINDOW_SECONDS.load(Ordering::Relaxed) }
pub fn set_window_seconds(n: u8) { WINDOW_SECONDS.store(n.clamp(1, 10), Ordering::Relaxed); }
pub fn freeze_graph() -> bool { FREEZE_GRAPH.load(Ordering::Relaxed) }
pub fn set_freeze_graph(value: bool) { FREEZE_GRAPH.store(value, Ordering::Relaxed); }

/// `cg_drawFPS` bitmask. Each bit is one independent section of the single
/// performance overlay; `1` alone keeps the TaystJK corner counter. The menu
/// levels are only named combinations of these bits.
pub mod overlay {
    pub const COUNTER: u16 = 1;
    /// FPS, 1% low, 2 s lowest, phase graph, CPU / GPU / VRAM / RAM bars.
    pub const CARD: u16 = 2;
    pub const GRAPH: u16 = 4;
    pub const CLIENT: u16 = 8;
    pub const THREADS: u16 = 16;
    pub const RENDERER: u16 = 32;
    /// Present mode from Windows PresentMon (ETW).
    pub const PRESENT: u16 = 64;
    pub const BREAKDOWN: u16 = 128;
    /// Map, draws, triangles and culling.
    pub const SCENE: u16 = 256;
    /// In no level: static information, for screenshots only.
    pub const RESOLUTION: u16 = 512;
    pub const LATENCY: u16 = 1024;
    pub const ALL: u16 = 2047;
    /// Sections stacked in the right-hand column (2 Hz telemetry, transient UI).
    pub const COLUMN: u16 = CARD | BREAKDOWN | LATENCY | PRESENT | RESOLUTION | SCENE | THREADS | CLIENT;
    /// Sections the render thread builds into its own 30 Hz vertex buffer.
    pub const RENDER_THREAD: u16 = GRAPH | RENDERER;

    pub const SECTIONS: [(u16, &str, &str); 11] = [
        (COUNTER, "FPS counter", "Corner number. Hidden while any other right-hand section is shown."),
        (CARD, "Frame card", "FPS, 1% low, lowest FPS of the last 2 seconds, frame graph, render thread time split by phase, GPU, VRAM and RAM. Turns GPU timing on while shown, which costs a little frame time."),
        (BREAKDOWN, "Breakdown", "Adds phase times and the main thread by stage to the frame card, and lists the slowest GPU passes. Turns GPU timing on while shown."),
        (LATENCY, "Input latency", "Mouse input to screen, split into simulation, view latch, present and display. The display part comes from a Windows trace (PresentMon) and may need admin or Performance Log Users."),
        (PRESENT, "Present mode", "Legacy flip, independent flip, composed and so on, from a Windows trace (PresentMon). May need admin or Performance Log Users."),
        (SCENE, "Scene", "Map, world draws, triangles and how many draws were culled."),
        (GRAPH, "Large frame graph", "Frame times along the bottom of the screen, each column split by phase."),
        (THREADS, "Threads", "CPU cores in use by thread group, then every live thread. Paged with r_perfThreadPage. Samples threads only while shown."),
        (CLIENT, "Client and effects", "Client frame, Ghoul2, effects and event worker timings."),
        (RENDERER, "Renderer counters", "GPU passes, percentiles, shader binds, culling and pipeline statistics. Turns GPU timing and queries on while shown."),
        (RESOLUTION, "Resolution", "Render size. Not part of any level."),
    ];
    pub const FULL: u16 = CARD | BREAKDOWN | LATENCY | PRESENT | SCENE;
    pub const DEVELOPER: u16 = FULL | GRAPH | THREADS | CLIENT | RENDERER;
    pub const PRESETS: [(u16, &str); 5] = [
        (0, "Off"), (COUNTER, "FPS"), (CARD, "Basic"), (FULL, "Full"), (DEVELOPER, "Developer"),
    ];

    pub fn sanitize(value: u16) -> u16 { value & ALL }
    pub fn column(flags: u16) -> bool { flags & COLUMN != 0 }
    pub fn counter(flags: u16) -> bool { flags & COUNTER != 0 && !column(flags) }
    /// What occupies the top-right corner, in the old `cg_drawFPS` terms other
    /// HUD elements stack against: 0 nothing, 1 counter row, 2 section column.
    pub fn corner(flags: u16) -> u8 {
        if column(flags) { 2 } else if counter(flags) { 1 } else { 0 }
    }
    /// Shared cadence history feeds the card, breakdown, graph and percentiles.
    pub fn history(flags: u16) -> bool { flags & (CARD | BREAKDOWN | GRAPH | RENDERER) != 0 }
    /// Sections that show GPU times; timestamps run only while one is up
    /// (or `r_gpuTimings 1`).
    pub fn gpu_timing(flags: u16) -> bool { flags & (CARD | BREAKDOWN | RENDERER) != 0 }
    /// Sections fed by the PresentMon ETW session.
    pub fn presentmon(flags: u16) -> bool { flags & (PRESENT | LATENCY) != 0 }
    pub fn preset_label(flags: u16) -> Option<&'static str> {
        PRESETS.iter().find(|(v, _)| *v == flags).map(|(_, label)| *label)
    }
    /// Next/previous preset for menu cycling; a custom mask steps to the
    /// nearest preset in that direction.
    pub fn step_preset(flags: u16, direction: i32) -> u16 {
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

/// Main camera BSP submission, plus every dynamic model.
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneCounts {
    pub world_draws: u32,
    pub world_triangles: u64,
    pub model_triangles: u64,
    pub culled_pvs: u32,
    /// Outside the view, facing away or hidden by water. `None` when the GPU
    /// culls: `world_triangles` is then the count before that culling.
    pub culled_view: Option<u32>,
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
    /// Mean of the Frame queries read back in the last second.
    pub mean_ms: Option<f32>,
    pub readback_age_ms: Option<f32>,
    pub ranked: [GpuPassCost; TOP_GPU_PASSES],
    pub ranked_count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct HudHistory {
    pub distribution: Distribution,
    /// Oldest to newest: phases of the worst frame in each time bucket. They
    /// sum to that frame's time; all zero denotes an empty bucket.
    pub bins: [[f32; 6]; SPARK_BINS],
    /// Mean phases over the last second; they sum to the mean frame time.
    pub phase_ms: [f32; 6],
    /// Slowest frame of the last `LOWEST_SECONDS`, as FPS.
    pub lowest_fps: Option<f32>,
    pub axis_ms: f32,
    pub gpu: GpuSummary,
}
impl Default for HudHistory {
    fn default() -> Self {
        Self { distribution: Distribution::default(), bins: [[0.0; 6]; SPARK_BINS],
            phase_ms: [0.0; 6], lowest_fps: None, axis_ms: 1.0, gpu: GpuSummary::default() }
    }
}

pub fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() { return 0.0; }
    let pos = p.clamp(0.0, 1.0) * (sorted.len() - 1) as f32;
    let i = pos.floor() as usize;
    sorted[i] + (sorted[(i + 1).min(sorted.len()-1)] - sorted[i]) * pos.fract()
}

/// Order `values` just enough for [`distribution`]: P50 and its neighbour in
/// place and everything from P80 up sorted. A full sort of a ten-second window
/// at thousands of FPS would itself be a visible hitch on the render thread.
pub fn sort_for_distribution(values: &mut [f32]) {
    let n = values.len();
    if n < 64 {
        values.sort_unstable_by(f32::total_cmp);
        return;
    }
    let tail = ((n - 1) as f32 * 0.80) as usize;
    let mid = ((n - 1) as f32 * 0.50) as usize;
    values.select_nth_unstable_by(tail, f32::total_cmp);
    values[tail..].sort_unstable_by(f32::total_cmp);
    values[..tail].select_nth_unstable_by(mid, f32::total_cmp);
    values[mid + 1..tail].select_nth_unstable_by(0, f32::total_cmp);
}

/// What holds the frame rate back, for the "limit" tag. `cpu_ms` is render
/// thread work without the acquire and Present calls, which mostly wait.
/// `None` when neither side fills the frame (FPS cap, vsync, compositor).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit { Cpu, Gpu }
pub fn limit(frame_ms: f32, cpu_ms: f32, gpu_ms: Option<f32>) -> Option<Limit> {
    let full = frame_ms * 0.85;
    if !(full > 0.0) { return None; }
    if gpu_ms.is_some_and(|gpu| gpu >= full && gpu >= cpu_ms) { return Some(Limit::Gpu); }
    // Present always costs some CPU too, so work alone never reaches 85%.
    (cpu_ms >= frame_ms * 0.65).then_some(Limit::Cpu)
}

/// `sorted` holds finite positive frame durations ordered by
/// [`sort_for_distribution`] (or fully sorted ascending).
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
        assert_eq!((FULL, DEVELOPER), (1474, 1534));
        assert_eq!(corner(PRESENT), 2);
        assert_eq!(step_preset(DEVELOPER, 1), 0);
        assert_eq!(step_preset(0, -1), DEVELOPER);
        assert_eq!(step_preset(THREADS, 1), FULL);
        assert_eq!(step_preset(THREADS, -1), CARD);
        assert_eq!(SECTIONS.iter().fold(0, |all, (bit, _, _)| all | bit), ALL);
        assert!(PRESETS.iter().all(|(flags, _)| flags & RESOLUTION == 0));
    }
    #[test]
    fn partial_sort_matches_full_sort() {
        for n in [1usize, 2, 63, 64, 65, 1000, 4097] {
            let values: Vec<f32> = (0..n).map(|i| ((i * 7919) % 4099) as f32 * 0.01 + 1.0).collect();
            let (mut full, mut part) = (values.clone(), values);
            full.sort_unstable_by(f32::total_cmp);
            sort_for_distribution(&mut part);
            let (a, b) = (distribution(&full, 1.0), distribution(&part, 1.0));
            assert_eq!([a.p50_ms, a.p80_ms, a.p95_ms, a.p99_ms, a.worst_ms],
                [b.p50_ms, b.p80_ms, b.p95_ms, b.p99_ms, b.worst_ms], "{n}");
            assert_eq!((a.low_1_fps, a.low_01_fps), (b.low_1_fps, b.low_01_fps), "{n}");
        }
    }
    #[test]
    fn limit_needs_a_full_frame() {
        assert_eq!(limit(4.2, 2.1, Some(3.9)), Some(Limit::Gpu));
        assert_eq!(limit(4.2, 4.0, Some(3.9)), Some(Limit::Cpu));
        assert_eq!(limit(16.6, 2.1, Some(3.9)), None);
        assert_eq!(limit(4.2, 4.0, None), Some(Limit::Cpu));
        assert_eq!(limit(0.0, 0.0, None), None);
    }
    #[test]
    fn early_submit_not_double_counted() {
        assert_eq!(cpu_segments(10.0, [1.0, 2.0, 1.0, 4.0, 1.0], true), [1.0, 2.0, 1.0, 2.0, 1.0, 3.0]);
    }
}
