use std::{
    cell::RefCell,
    collections::BTreeMap,
    fmt::Debug,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheTimings {
    pub memory_hits: u32,
    pub vulkan_hits: u32,
    pub vulkan_misses: u32,
    pub spirv_hits: u32,
    pub spirv_misses: u32,
    pub unconfirmed: u32,
    pub saved: u32,
    pub save_failed: u32,
    pub no_data_to_save: u32,
    pub lookup: Duration,
    pub load: Duration,
    pub build: Duration,
    pub prepare: Duration,
    pub save: Duration,
    pub link: Duration,
    pub unconfirmed_time: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldPipelineOutcome {
    Reused,
    Built,
    Unconfirmed,
}

/// Each HUD segment keeps its own status and observed fallback evidence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudSegmentState {
    #[default]
    Pending,
    Active,
    Reused,
    Built,
    Unconfirmed,
    /// Superseded before it was built; not shown. Its slot stays, because
    /// passes that run side by side hold indices into the same list.
    Dropped,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HudSegment {
    pub state: HudSegmentState,
    pub naga_fallback: bool,
}

#[derive(Debug, Default)]
struct JobSegments {
    outer: HudSegment,
    nested: Vec<HudSegment>,
    /// Known logical work in later passes, not yet assigned concrete slots.
    reserved: usize,
}

/// Cumulative nested PSO work for a single manager's current compile burst.
/// A pass can discover more work; completed outcomes never reset between passes.
#[derive(Debug, Default)]
pub struct WorldPipelineStageSnapshot {
    pub total: u32,
    pub reused: u32,
    pub built: u32,
    pub unconfirmed: u32,
    jobs: BTreeMap<u64, JobSegments>,
}

impl WorldPipelineStageSnapshot {
    pub fn finished(&self) -> u32 {
        self.reused + self.built + self.unconfirmed
    }

    pub(super) fn queue_job(&mut self, id: u64) {
        self.jobs.insert(id, JobSegments::default());
    }

    pub(super) fn remove_job(&mut self, id: u64) {
        self.jobs.remove(&id);
    }

    pub(super) fn finish_job(&mut self, id: u64) {
        if let Some(job) = self.jobs.get_mut(&id) {
            job.outer.state = HudSegmentState::Unconfirmed;
        }
    }

    /// Transfer known work into real pass slots without counting it twice.
    /// A later, unplanned pass contributes only its newly discovered items.
    fn append_pass(&mut self, id: u64, total: usize) -> Option<usize> {
        let job = self.jobs.get_mut(&id)?;
        let first = job.nested.len();
        let covered = total.min(job.reserved);
        job.reserved -= covered;
        job.nested.resize(first + total, HudSegment::default());
        self.total += (total - covered) as u32;
        Some(first)
    }

    pub(super) fn segments(&self) -> Vec<HudSegment> {
        // Queue order, then discovery order within each job. Never sort by
        // hit/miss/fallback: those are properties of the same segment.
        self.jobs.values().flat_map(|job| {
            job.nested.iter().copied().filter(|segment| segment.state != HudSegmentState::Dropped)
                .chain(std::iter::repeat(HudSegment::default()).take(job.reserved))
                .chain(std::iter::once(job.outer))
        }).collect()
    }
}

pub(super) type BurstWorldProgress = Arc<Mutex<WorldPipelineStageSnapshot>>;

struct Active {
    pipeline: u32,
    total: u32,
    started: Instant,
    driver_reported: bool,
    built: bool,
    cache: CacheTimings,
}

struct JobProgress {
    burst: BurstWorldProgress,
    pending: u32,
    id: u64,
    current: Option<usize>,
}

thread_local! {
    // Workers own their diagnostics. A retiring renderer cannot overwrite the
    // current renderer's progress, and multiple workers can report independently.
    static LOCAL_STAGE: RefCell<Option<Active>> = const { RefCell::new(None) };
    static LOCAL_JOB: RefCell<Option<JobProgress>> = const { RefCell::new(None) };
}

/// Announce an exact prefix of already-known logical pass counts. No new
/// pipeline enumeration, allocation of PSO slots, or compiler work here.
/// Only call before the first pass of a tracked job; later pass registration
/// consumes the reservation in order.
pub fn reserve_world_pipeline_work(total: usize) {
    if total == 0 { return; }
    LOCAL_JOB.with(|local| {
        if let Some(job) = local.borrow().as_ref() {
            let mut burst = job.burst.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(segments) = burst.jobs.get_mut(&job.id) {
                debug_assert!(segments.nested.is_empty() && segments.reserved == 0);
                segments.reserved += total;
                burst.total += total as u32;
            }
        }
    });
}

/// Attach the worker to its manager's burst for the duration of one outer job.
/// On cancellation or panic remove only this job's unvisited nested work.
pub(super) struct WorldJobProgressGuard;

impl WorldJobProgressGuard {
    pub(super) fn begin(burst: BurstWorldProgress, id: u64) -> Self {
        if let Some(job) = burst.lock().unwrap_or_else(|e| e.into_inner()).jobs.get_mut(&id) {
            job.outer.state = HudSegmentState::Active;
        }
        LOCAL_JOB.with(|local| {
            debug_assert!(local.borrow().is_none());
            *local.borrow_mut() = Some(JobProgress { burst, pending: 0, id, current: None });
        });
        Self
    }
}

impl Drop for WorldJobProgressGuard {
    fn drop(&mut self) {
        LOCAL_STAGE.with(|local| { *local.borrow_mut() = None; });
        LOCAL_JOB.with(|local| {
            if let Some(job) = local.borrow_mut().take() {
                let mut burst = job.burst.lock().unwrap_or_else(|e| e.into_inner());
                burst.total -= job.pending;
                let reserved = if let Some(segments) = burst.jobs.get_mut(&job.id) {
                    segments.nested.truncate(segments.nested.len().saturating_sub(job.pending as usize));
                    std::mem::take(&mut segments.reserved)
                } else { 0 };
                burst.total -= reserved as u32;
            }
        });
    }
}

/// The outer job a thread works on, for threads that run its passes side by side.
pub struct WorldJob {
    burst: BurstWorldProgress,
    id: u64,
}

impl WorldJob {
    pub fn current() -> Option<Self> {
        LOCAL_JOB.with(|local| local.borrow().as_ref().map(|job| Self { burst: Arc::clone(&job.burst), id: job.id }))
    }

    /// Counts the passes the calling thread starts towards this job.
    pub fn join(&self) {
        LOCAL_JOB.with(|local| {
            local.replace(Some(JobProgress { burst: Arc::clone(&self.burst), pending: 0, id: self.id, current: None }));
        });
    }
}

/// Called before the driver pipeline request. An X is evidence of Naga
/// input in a job queued with Slang preferred, not a claim that a compile ran.
pub(super) fn record_shader_inputs(inputs: wgpu::hal::djk_shader_progress::Inputs) {
    // Slang ports fragments only; a Naga vertex beside a Slang fragment is
    // the intended route, not a fallback.
    if inputs.naga == 0 || inputs.slang > 0 { return; }
    record_naga_input();
}

/// Also used by known native-world Naga input paths before driver creation.
/// No observer/active job means no HUD side effect.
pub fn record_naga_input() {
    LOCAL_JOB.with(|local| {
        if let Some(job) = local.borrow().as_ref() {
            let mut burst = job.burst.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(segments) = burst.jobs.get_mut(&job.id) {
                let segment = match job.current {
                    Some(index) => &mut segments.nested[index],
                    None => &mut segments.outer,
                };
                segment.naga_fallback = true;
            }
        }
    });
}

fn update(f: impl FnOnce(&mut Active)) {
    LOCAL_STAGE.with(|local| {
        if let Some(active) = local.borrow_mut().as_mut() {
            f(active);
        }
    });
}

#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd"
))]
fn vulkan_event(event: wgpu::hal::vulkan::pipeline_cache_progress::Event) {
    use wgpu::hal::vulkan::pipeline_cache_progress::{Event, Operation};
    match event {
        Event::Active { .. } => {},
        Event::Finished {
            item: _,
            operation,
            elapsed,
        } => update(|active| {
            let cache = &mut active.cache;
            match operation {
                Operation::Lookup => cache.lookup += elapsed,
                Operation::MemoryHit => {
                    cache.memory_hits += 1;
                    cache.load += elapsed;
                }
                Operation::DiskHit => {
                    cache.vulkan_hits += 1;
                    cache.load += elapsed;
                    active.driver_reported = true;
                }
                Operation::DiskMiss => {
                    cache.vulkan_misses += 1;
                    cache.build += elapsed;
                    active.driver_reported = true;
                }
                Operation::Prepare => cache.prepare += elapsed,
                Operation::Build => {
                    cache.build += elapsed;
                    active.built = true;
                    active.driver_reported = true;
                }
                Operation::Unconfirmed => {
                    cache.unconfirmed += 1;
                    cache.unconfirmed_time += elapsed;
                    active.driver_reported = true;
                }
                Operation::Saved => {
                    cache.saved += 1;
                    cache.save += elapsed;
                }
                Operation::SaveFailed => {
                    cache.save_failed += 1;
                    cache.save += elapsed;
                }
                Operation::NoDataToSave => cache.no_data_to_save += 1,
                Operation::Link => {
                    cache.link += elapsed;
                    active.driver_reported = true;
                }
            }
        }),
    }
}

pub fn record_spirv_lookup(hit: bool, elapsed: Duration, enabled: bool) {
    update(|active| {
        let cache = &mut active.cache;
        if hit {
            cache.spirv_hits += 1;
            cache.load += elapsed;
        } else if enabled {
            cache.spirv_misses += 1;
            cache.lookup += elapsed;
        }
    });
}

pub fn record_spirv_build(elapsed: Duration) {
    update(|active| {
        active.cache.build += elapsed;
        active.built = true;
    });
}

pub fn record_spirv_save(saved: bool, elapsed: Duration) {
    update(|active| {
        let cache = &mut active.cache;
        cache.saved += u32::from(saved);
        cache.save_failed += u32::from(!saved);
        cache.save += elapsed;
    });
}

/// One world pipeline in the dedicated runtime worker's current pass.
pub struct WorldPipelineStageGuard;

/// Reserves progress slots in request order before work fans out to helpers.
pub struct ParallelWorldPipelinePass {
    burst: BurstWorldProgress,
    id: u64,
    first: usize,
    total: usize,
}

impl ParallelWorldPipelinePass {
    pub fn begin(total: usize) -> Option<Self> {
        LOCAL_JOB.with(|local| {
            let local = local.borrow();
            let job = local.as_ref()?;
            let mut burst = job.burst.lock().unwrap_or_else(|e| e.into_inner());
            let first = burst.append_pass(job.id, total)?;
            Some(Self { burst: Arc::clone(&job.burst), id: job.id, first, total })
        })
    }

    pub fn observe<T>(
        &self, index: usize, label: &str, job: &impl Debug, reused: bool, build: impl FnOnce() -> T,
    ) -> T {
        struct RestoreJob(Option<JobProgress>);
        impl Drop for RestoreJob {
            fn drop(&mut self) { LOCAL_JOB.with(|local| { local.replace(self.0.take()); }); }
        }

        let index_in_job = self.first + index;
        {
            let mut burst = self.burst.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(segments) = burst.jobs.get_mut(&self.id) {
                segments.nested[index_in_job].state = HudSegmentState::Active;
            }
        }
        let _restore = RestoreJob(LOCAL_JOB.with(|local| local.replace(Some(JobProgress {
            burst: Arc::clone(&self.burst), pending: 1, id: self.id, current: Some(index_in_job),
        }))));
        let stage = WorldPipelineStageGuard::start((index + 1) as u32, self.total as u32);
        let value = wgpu::hal::djk_shader_progress::observe(record_shader_inputs, || stage.build(build));
        stage.finish(label, job, reused);
        value
    }
}

impl Drop for ParallelWorldPipelinePass {
    fn drop(&mut self) {
        // The scoped workers have joined. Keep completed slots and discard
        // only this pass's unfinished slots after cancellation or panic.
        let mut burst = self.burst.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(job) = burst.jobs.get_mut(&self.id) {
            let mut dropped = 0;
            for segment in &mut job.nested[self.first..self.first + self.total] {
                if matches!(segment.state, HudSegmentState::Pending | HudSegmentState::Active) {
                    segment.state = HudSegmentState::Dropped;
                    dropped += 1;
                }
            }
            burst.total -= dropped;
        }
    }
}

impl WorldPipelineStageGuard {
    /// For helpers shared by the runtime workers and initial map loading.
    /// Only runtime jobs have a burst to contribute to.
    pub fn begin_if_tracked(pipeline: u32, total: u32) -> Option<Self> {
        LOCAL_JOB.with(|local| local.borrow().is_some())
            .then(|| Self::begin(pipeline, total))
    }

    pub fn begin(pipeline: u32, total: u32) -> Self {
        LOCAL_JOB.with(|local| {
            if let Some(job) = local.borrow_mut().as_mut() {
                let mut burst = job.burst.lock().unwrap_or_else(|e| e.into_inner());
                if pipeline == 1 {
                    debug_assert_eq!(job.pending, 0);
                    job.pending += total;
                    burst.append_pass(job.id, total as usize);
                }
                if let Some(segments) = burst.jobs.get_mut(&job.id) {
                    let index = segments.nested.len() - job.pending as usize;
                    segments.nested[index].state = HudSegmentState::Active;
                    job.current = Some(index);
                }
            }
        });
        Self::start(pipeline, total)
    }

    fn start(pipeline: u32, total: u32) -> Self {
        LOCAL_STAGE.with(|local| {
            debug_assert!(local.borrow().is_none());
            *local.borrow_mut() = Some(Active {
                pipeline,
                total,
                started: Instant::now(),
                driver_reported: false,
                built: false,
                cache: CacheTimings::default(),
            });
        });
        Self
    }

    pub fn build<T>(&self, create: impl FnOnce() -> T) -> T {
        #[cfg(any(
            windows,
            target_os = "linux",
            target_os = "android",
            target_os = "freebsd"
        ))]
        return wgpu::hal::vulkan::pipeline_cache_progress::observe(vulkan_event, create);
        #[cfg(not(any(
            windows,
            target_os = "linux",
            target_os = "android",
            target_os = "freebsd"
        )))]
        create()
    }

    pub fn finish(self, label: &str, job: &impl Debug, reused: bool) {
        let (pipeline, total, cache, wall) = {
            let Some(mut active) = LOCAL_STAGE.with(|local| local.borrow_mut().take()) else {
                return;
            };
            let wall = active.started.elapsed();
            let cache = &mut active.cache;
            if reused {
                cache.memory_hits += 1;
                cache.load += wall;
            } else if !active.driver_reported {
                cache.unconfirmed += 1;
                cache.unconfirmed_time +=
                    wall.saturating_sub(cache.lookup + cache.load + cache.build + cache.save);
            }
            let outcome = if active.built || cache.vulkan_misses > 0 || cache.spirv_misses > 0 {
                WorldPipelineOutcome::Built
            } else if reused || (cache.unconfirmed == 0 && (cache.memory_hits > 0 || cache.vulkan_hits > 0)) {
                WorldPipelineOutcome::Reused
            } else {
                // SPIR-V hits alone do not prove native driver-cache reuse.
                WorldPipelineOutcome::Unconfirmed
            };
            LOCAL_JOB.with(|local| {
                if let Some(job) = local.borrow_mut().as_mut() {
                    debug_assert!(job.pending > 0);
                    job.pending -= 1;
                    let mut burst = job.burst.lock().unwrap_or_else(|e| e.into_inner());
                    let state = match outcome {
                        WorldPipelineOutcome::Reused => { burst.reused += 1; HudSegmentState::Reused }
                        WorldPipelineOutcome::Built => { burst.built += 1; HudSegmentState::Built }
                        WorldPipelineOutcome::Unconfirmed => { burst.unconfirmed += 1; HudSegmentState::Unconfirmed }
                    };
                    if let (Some(index), Some(segments)) = (job.current.take(), burst.jobs.get_mut(&job.id)) {
                        segments.nested[index].state = state;
                    }
                }
            });
            (active.pipeline, active.total, active.cache, wall)
        };
        if !super::pipeline_trace_enabled() && !crate::logging::renderer_verbose_enabled(2) {
            return;
        }
        let ms = |time: Duration| time.as_secs_f64() * 1_000.0;
        println!(
            "[WORLD PIPELINE CACHE] {label} {}/{} {job:?} | memory hits={} | Vulkan disk hits={} misses={} | SPIR-V disk hits={} misses={} | lookup/read={:.3} ms load={:.3} ms build={:.3} ms prepare={:.3} ms link={:.3} ms | saved={} save_failed={} no_cache_data={} save={:.3} ms | unconfirmed={} ({:.3} ms) | total={:.3} ms",
            pipeline,
            total,
            cache.memory_hits,
            cache.vulkan_hits,
            cache.vulkan_misses,
            cache.spirv_hits,
            cache.spirv_misses,
            ms(cache.lookup),
            ms(cache.load),
            ms(cache.build),
            ms(cache.prepare),
            ms(cache.link),
            cache.saved,
            cache.save_failed,
            cache.no_data_to_save,
            ms(cache.save),
            cache.unconfirmed,
            ms(cache.unconfirmed_time),
            ms(wall),
        );
    }
}

impl Drop for WorldPipelineStageGuard {
    fn drop(&mut self) {
        LOCAL_STAGE.with(|local| { *local.borrow_mut() = None; });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_stays_on_the_actual_segment() {
        use wgpu::hal::djk_shader_progress::Inputs;
        let burst = BurstWorldProgress::default();
        burst.lock().unwrap().queue_job(1);
        burst.lock().unwrap().queue_job(2);
        {
            let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 1);
            let first = WorldPipelineStageGuard::begin(1, 2);
            record_shader_inputs(Inputs { naga: 1, slang: 1, unknown: 0 });
            let active = burst.lock().unwrap().segments();
            assert_eq!(active[0], HudSegment { state: HudSegmentState::Active, naga_fallback: false });
            record_shader_inputs(Inputs { naga: 2, slang: 0, unknown: 0 });
            let active = burst.lock().unwrap().segments();
            assert_eq!(active[0], HudSegment { state: HudSegmentState::Active, naga_fallback: true });
            first.finish("first", &1, false);
            let second = WorldPipelineStageGuard::begin(2, 2);
            record_shader_inputs(Inputs { naga: 0, slang: 1, unknown: 1 });
            second.finish("second", &2, true);
        }
        {
            let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 2);
            record_shader_inputs(Inputs { naga: 0, slang: 2, unknown: 0 });
        }
        let mut state = burst.lock().unwrap();
        state.finish_job(1);
        state.finish_job(2);
        let segments = state.segments();
        assert_eq!(segments.len(), 4);
        assert_eq!(segments[0], HudSegment { state: HudSegmentState::Unconfirmed, naga_fallback: true });
        assert_eq!(segments[1], HudSegment { state: HudSegmentState::Reused, naga_fallback: false });
        assert!(segments[2..].iter().all(|s| !s.naga_fallback));
    }

    #[test]
    fn generic_job_marks_only_its_own_segment() {
        let burst = BurstWorldProgress::default();
        burst.lock().unwrap().queue_job(1);
        burst.lock().unwrap().queue_job(2);
        {
            let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 2);
            record_naga_input();
        }
        let mut state = burst.lock().unwrap();
        state.finish_job(2);
        assert!(!state.segments()[0].naga_fallback);
        assert!(state.segments()[1].naga_fallback);
    }

    #[test]
    fn announced_work_is_counted_once_and_unused_reservations_are_removed() {
        let burst = BurstWorldProgress::default();
        burst.lock().unwrap().queue_job(1);
        {
            let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 1);
            reserve_world_pipeline_work(5);
            assert_eq!(burst.lock().unwrap().total, 5);
            assert_eq!(burst.lock().unwrap().segments().len(), 6);
            WorldPipelineStageGuard::begin(1, 2).finish("serial", &1, true);
            WorldPipelineStageGuard::begin(2, 2).finish("serial", &2, true);
            {
                let pass = ParallelWorldPipelinePass::begin(2).unwrap();
                assert_eq!(burst.lock().unwrap().total, 5);
                pass.observe(0, "parallel", &1, true, || ());
                // Cancel one in this pass and one in a not-yet-started pass.
            }
            assert_eq!(burst.lock().unwrap().total, 4);
        }
        let snapshot = burst.lock().unwrap();
        assert_eq!(snapshot.total, 3);
        assert_eq!(snapshot.finished(), 3);
        assert_eq!(snapshot.segments().len(), 4);
    }

    #[test]
    fn later_discovery_adds_only_new_work() {
        let burst = BurstWorldProgress::default();
        burst.lock().unwrap().queue_job(1);
        let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 1);
        reserve_world_pipeline_work(2);
        let pass = ParallelWorldPipelinePass::begin(2).unwrap();
        pass.observe(0, "known", &1, true, || ());
        pass.observe(1, "known", &2, true, || ());
        drop(pass);
        assert_eq!(burst.lock().unwrap().total, 2);
        let later = ParallelWorldPipelinePass::begin(1).unwrap();
        assert_eq!(burst.lock().unwrap().total, 3);
        later.observe(0, "discovered", &3, true, || ());
        assert_eq!(burst.lock().unwrap().finished(), 3);
    }

    #[test]
    fn burst_retains_completed_passes_and_drops_only_cancelled_work() {
        let burst = BurstWorldProgress::default();
        burst.lock().unwrap().queue_job(1);
        {
            let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 1);
            WorldPipelineStageGuard::begin(1, 2).finish("first", &1, true);
            WorldPipelineStageGuard::begin(2, 2).finish("first", &2, true);
            let stage = WorldPipelineStageGuard::begin(1, 3);
            record_spirv_build(Duration::ZERO);
            stage.finish("second", &1, false);
            let snapshot = burst.lock().unwrap();
            assert_eq!(snapshot.total, 5);
            assert_eq!(snapshot.finished(), 3);
            assert_eq!(snapshot.reused, 2);
            assert_eq!(snapshot.built, 1);
            // Cancel before the remaining two PSOs.
        }
        assert_eq!(burst.lock().unwrap().total, 3);
        burst.lock().unwrap().queue_job(2);
        {
            let _job = WorldJobProgressGuard::begin(Arc::clone(&burst), 2);
            WorldPipelineStageGuard::begin(1, 1).finish("third", &1, false);
        }
        let snapshot = burst.lock().unwrap();
        assert_eq!(snapshot.total, 4);
        assert_eq!(snapshot.finished(), 4);
        assert_eq!(snapshot.unconfirmed, 1);
        assert_eq!(snapshot.segments().len(), 6); // four visited PSOs + two outer jobs
    }
}
