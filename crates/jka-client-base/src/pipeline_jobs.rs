//! Shared asynchronous GPU pipeline/shader compiler.
//!
//! Runtime-lazy GPU compilation must never call `Device::create_render_pipeline` on the
//! render thread.  Callers identify a logical pipeline slot (`family`, `slot`) and
//! a configuration fingerprint.  A request supersedes any older configuration for
//! the same slot, which makes scene rebuilds/vid_restart-style format changes safe:
//! stale worker completions are simply discarded.

use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    panic::{self, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PipelineJobKey {
    pub family: &'static str,
    pub slot: u32,
    pub config: u64,
}

impl PipelineJobKey {
    pub const fn new(family: &'static str, slot: u32, config: u64) -> Self {
        Self {
            family,
            slot,
            config,
        }
    }
}

pub fn hash_config<T: Hash>(value: &T) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Live diagnostic toggle; the fast path is one relaxed load per pipeline/job,
/// not per rendered frame. Kept independent of `r_verbose` to avoid flooding.
static PIPELINE_TRACE: AtomicBool = AtomicBool::new(false);

/// Pipeline-building jobs running right now (job workers plus load-time
/// parallel compiles), so a slow native compile can report its competition.
static ACTIVE_COMPILES: AtomicUsize = AtomicUsize::new(0);

pub struct ActiveCompileGuard;

impl ActiveCompileGuard {
    pub fn begin() -> Self {
        ACTIVE_COMPILES.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for ActiveCompileGuard {
    fn drop(&mut self) {
        ACTIVE_COMPILES.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Runtime (gameplay-lazy) compile concurrency: 16 while loading (same as the
/// load-time compiler), 8 in menus, a third of the logical cores from 4 to 8 in
/// game, never more than logical cores - 1. Shared by the general workers (one
/// permit per job) and the world worker's inner PSO fan-out (one permit per PSO).
const RUNTIME_COMPILE_LOADING: usize = 16;
const RUNTIME_COMPILE_MENU: usize = 8;
const RUNTIME_COMPILE_GAME: usize = 4;
static RUNTIME_COMPILE_LIMIT: AtomicUsize = AtomicUsize::new(RUNTIME_COMPILE_GAME);
/// Permits in use, and compiles queued for one.
static RUNTIME_COMPILES: Mutex<(usize, usize)> = Mutex::new((0, 0));
static RUNTIME_COMPILE_FREED: std::sync::Condvar = std::sync::Condvar::new();

fn runtime_compile_core_cap() -> usize {
    static CAP: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| thread::available_parallelism()
        .map_or(2, |count| count.get()).saturating_sub(1).max(1))
}

/// Whether frames are being shown while runtime compiles run. A loading screen
/// waits for its compiles instead, and a hidden window shows none.
static RUNTIME_COMPILE_YIELDS: AtomicBool = AtomicBool::new(false);

/// Renderers being created. The window shows no frame until they are done.
static RENDERERS_STARTING: AtomicUsize = AtomicUsize::new(0);

/// Held while the window's renderer is created: its compiles need not yield.
pub struct RendererStarting(());

impl RendererStarting {
    pub fn begin() -> Self {
        RENDERERS_STARTING.fetch_add(1, Ordering::Relaxed);
        Self(())
    }
}

impl Drop for RendererStarting {
    fn drop(&mut self) {
        RENDERERS_STARTING.fetch_sub(1, Ordering::Relaxed);
    }
}

/// See [`RUNTIME_COMPILE_YIELDS`].
pub fn compiles_yield() -> bool {
    RUNTIME_COMPILE_YIELDS.load(Ordering::Relaxed) && RENDERERS_STARTING.load(Ordering::Relaxed) == 0
}

pub fn set_runtime_compile_mode(loading: bool, in_menu: bool) {
    RUNTIME_COMPILE_YIELDS.store(!loading, Ordering::Relaxed);
    let want = if loading {
        RUNTIME_COMPILE_LOADING
    } else if in_menu {
        RUNTIME_COMPILE_MENU
    } else {
        ((runtime_compile_core_cap() + 1) / 3).clamp(RUNTIME_COMPILE_GAME, RUNTIME_COMPILE_MENU)
    };
    let limit = want.min(runtime_compile_core_cap());
    if RUNTIME_COMPILE_LIMIT.swap(limit, Ordering::Relaxed) != limit {
        RUNTIME_COMPILE_FREED.notify_all();
    }
}

/// Puts the calling compile thread below the game and render threads in game
/// and in menus, and at normal priority under a loading screen. Call it before
/// each compile: pool threads outlive a map change, and Windows threads do not
/// inherit the priority of the thread that spawned them.
pub fn apply_compile_thread_priority() {
    thread_local! {
        static YIELDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    let yields = RUNTIME_COMPILE_YIELDS.load(Ordering::Relaxed);
    if YIELDING.replace(yields) == yields {
        return;
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL,
        };
        let priority = if yields { THREAD_PRIORITY_BELOW_NORMAL } else { THREAD_PRIORITY_NORMAL };
        let _ = SetThreadPriority(GetCurrentThread(), priority);
    }
}

/// The most workers a batch may ever use, whatever the current mode.
pub fn runtime_compile_max() -> usize {
    RUNTIME_COMPILE_LOADING.min(runtime_compile_core_cap())
}

pub fn runtime_compile_limit() -> usize {
    RUNTIME_COMPILE_LIMIT.load(Ordering::Relaxed).max(1)
}

thread_local! {
    static HOLDS_PERMIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn runtime_compiles() -> std::sync::MutexGuard<'static, (usize, usize)> {
    RUNTIME_COMPILES.lock().unwrap_or_else(|e| e.into_inner())
}

/// One running compile, held by the thread that took it. Lowering the limit
/// never interrupts a running compile; it only delays the next one.
pub struct RuntimeCompilePermit(std::marker::PhantomData<*const ()>);

impl RuntimeCompilePermit {
    /// Blocks until a runtime compile slot is free.
    pub fn acquire() -> Self {
        let mut compiles = runtime_compiles();
        compiles.1 += 1;
        while compiles.0 >= runtime_compile_limit() {
            compiles = RUNTIME_COMPILE_FREED.wait(compiles).unwrap_or_else(|e| e.into_inner());
        }
        compiles.1 -= 1;
        Self::taken(compiles)
    }

    fn taken(mut compiles: std::sync::MutexGuard<'static, (usize, usize)>) -> Self {
        compiles.0 += 1;
        HOLDS_PERMIT.set(true);
        Self(std::marker::PhantomData)
    }

    fn give_back() {
        HOLDS_PERMIT.set(false);
        runtime_compiles().0 -= 1;
        RUNTIME_COMPILE_FREED.notify_all();
    }
}

impl Drop for RuntimeCompilePermit {
    fn drop(&mut self) {
        Self::give_back();
    }
}

/// Lends this thread's permit out while it only waits for another thread's
/// result. Taking it back never blocks: the thread waited for may need a permit
/// itself, so running briefly over the limit is what rules out a deadlock.
pub struct PermitPause(bool);

impl PermitPause {
    pub fn begin() -> Self {
        let held = HOLDS_PERMIT.get();
        if held { RuntimeCompilePermit::give_back(); }
        Self(held)
    }
}

impl Drop for PermitPause {
    fn drop(&mut self) {
        if self.0 { std::mem::forget(RuntimeCompilePermit::taken(runtime_compiles())); }
    }
}

/// An extra worker of a world batch. Each batch has one worker that queues for
/// permits like any other compile; these only take permits nobody queues for, so
/// a large batch never delays an effect or model shader. Half as many again as
/// may compile at once leaves enough to replace the ones in a [`PermitPause`].
pub struct SpareCompileWorker;

static SPARE_COMPILE_WORKERS: AtomicUsize = AtomicUsize::new(0);

impl SpareCompileWorker {
    pub fn begin() -> Option<Self> {
        let most = runtime_compile_limit() * 3 / 2;
        SPARE_COMPILE_WORKERS.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| (count < most).then_some(count + 1))
            .ok().map(|_| Self)
    }

    /// Waits a moment for a permit, so the caller can see its batch end.
    pub fn permit(&self) -> Option<RuntimeCompilePermit> {
        let taken = |compiles: &mut (usize, usize)| compiles.1 > 0 || compiles.0 >= runtime_compile_limit();
        let (compiles, _) = RUNTIME_COMPILE_FREED.wait_timeout_while(runtime_compiles(), Duration::from_millis(25), taken)
            .unwrap_or_else(|e| e.into_inner());
        (compiles.1 == 0 && compiles.0 < runtime_compile_limit()).then(|| RuntimeCompilePermit::taken(compiles))
    }
}

impl Drop for SpareCompileWorker {
    fn drop(&mut self) {
        SPARE_COMPILE_WORKERS.fetch_sub(1, Ordering::Relaxed);
    }
}

pub fn active_compiles() -> usize {
    ACTIVE_COMPILES.load(Ordering::Relaxed)
}

/// Worker jobs queued or running across every live manager, for app-thread
/// readers (Setup's shader cache builder). A completion counts once the
/// render thread polls it, so this can lag a finished job by one UI refresh.
static PENDING_JOBS: AtomicUsize = AtomicUsize::new(0);

pub fn pending_jobs() -> usize {
    PENDING_JOBS.load(Ordering::Relaxed)
}

pub fn pipeline_trace_enabled() -> bool {
    PIPELINE_TRACE.load(Ordering::Relaxed) || crate::slang_runtime::ShaderProfile::enabled()
}

pub fn trace_readiness(message: std::fmt::Arguments<'_>) {
    if pipeline_trace_enabled() {
        static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let ms = ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0;
        let line = format!("[WORLD READINESS] t_ms={ms:.3} {message}");
        eprintln!("{line}");
    }
}

pub fn set_pipeline_trace(enabled: bool) {
    PIPELINE_TRACE.store(enabled, Ordering::Relaxed);
    println!("Renderer pipeline trace: {} (new compilations only)", if enabled { "ON" } else { "OFF" });
}

mod world_progress;
pub use world_progress::{
    ParallelWorldPipelinePass, WorldJob, WorldPipelineStageGuard, HudSegment, HudSegmentState, record_naga_input, record_spirv_build,
    record_spirv_lookup, record_spirv_save, reserve_world_pipeline_work,
};
use world_progress::{BurstWorldProgress, WorldJobProgressGuard, record_shader_inputs};

type PipelineJobValue = Box<dyn std::any::Any + Send>;
type BuildPipeline = Box<dyn FnOnce() -> PipelineJobValue + Send + 'static>;

enum WorkMessage {
    Compile {
        id: u64,
        key: PipelineJobKey,
        label: &'static str,
        build: BuildPipeline,
        /// Set when a newer key supersedes this logical pipeline slot.
        cancelled: Arc<AtomicBool>,
        world_progress: BurstWorldProgress,
    },
    Shutdown,
}

struct CompletedJob {
    id: u64,
    key: PipelineJobKey,
    label: &'static str,
    elapsed: Duration,
    result: Result<PipelineJobValue, String>,
}

enum JobState {
    Compiling { id: u64, cancelled: Arc<AtomicBool> },
    Ready(PipelineJobValue),
    Failed,
}

/// Progress for the current burst of actual worker-submitted shader/PSO jobs.
/// `finished` counts successful, failed, and superseded completions so the bar
/// cannot stall forever when the user changes settings during a compile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipelineCompileProgress {
    pub finished: u32,
    pub total: u32,
}

/// One HUD snapshot for the entire runtime compile burst. Work items are
/// nested logical PSOs plus outer queue jobs (setup/finalization included).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipelineHudProgress {
    pub finished: u32,
    pub total: u32,
    pub segments: Vec<HudSegment>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PipelineJobStats {
    pub queued: u64,
    pub completed: u64,
    pub stale: u64,
    pub failed: u64,
    pub compiling: usize,
    pub ready: usize,
    pub slowest_ms: f64,
}

/// Driver compilers keep per-thread state: the NVIDIA Vulkan compiler holds
/// a 25-45 MB workspace for every thread that has created a pipeline and
/// frees it only when that thread exits (measured: one block per live
/// compile worker, none left by exited load-time threads). Workers therefore
/// start on demand and exit after this quiet period, so an idle game holds no
/// compiler workspaces instead of one per pool thread.
const IDLE_WORKER_EXIT: Duration = Duration::from_secs(20);
/// Jobs build whole renderers, whose descriptor-heavy frames overflow the
/// 2 MB thread default (the Ninja ocean surface needs more than that).
/// Windows only reserves this; pages are committed as they are touched.
const COMPILE_STACK_BYTES: usize = 16 * 1024 * 1024;

/// One queue of the elastic pool: the shared receiver, the live worker count
/// and the most recent activity, which idle workers compare against.
struct WorkerPool {
    rx: Arc<Mutex<mpsc::Receiver<WorkMessage>>>,
    live: Arc<AtomicUsize>,
    last_work: Arc<Mutex<Instant>>,
    target: usize,
    world: bool,
    spawned: usize,
}

impl WorkerPool {
    fn new(rx: mpsc::Receiver<WorkMessage>, target: usize, world: bool) -> Self {
        Self {
            rx: Arc::new(Mutex::new(rx)),
            live: Arc::new(AtomicUsize::new(0)),
            last_work: Arc::new(Mutex::new(Instant::now())),
            target: target.max(1),
            world,
            spawned: 0,
        }
    }

    /// Called after each send. A worker that decided to exit re-checks the
    /// queue after lowering `live`, so with this order no job is stranded.
    fn ensure_worker(&mut self, done_tx: &mpsc::Sender<CompletedJob>, stopping: &Arc<AtomicBool>) {
        if self.live.load(Ordering::SeqCst) >= self.target {
            return;
        }
        self.live.fetch_add(1, Ordering::SeqCst);
        self.spawned += 1;
        let name = if self.world {
            "pipeline-compile-world".to_owned()
        } else {
            format!("pipeline-compile-{}", self.spawned)
        };
        let (rx, live, last_work) = (Arc::clone(&self.rx), Arc::clone(&self.live), Arc::clone(&self.last_work));
        let (done_tx, stopping, world_worker) = (done_tx.clone(), Arc::clone(stopping), self.world);
        let spawned = thread::Builder::new().name(name).stack_size(COMPILE_STACK_BYTES).spawn(move || {
            compile_worker(rx, live, last_work, done_tx, stopping, world_worker);
        });
        if spawned.is_err() {
            self.live.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

fn compile_worker(
    rx: Arc<Mutex<mpsc::Receiver<WorkMessage>>>,
    live: Arc<AtomicUsize>,
    last_work: Arc<Mutex<Instant>>,
    done_tx: mpsc::Sender<CompletedJob>,
    stopping: Arc<AtomicBool>,
    world_worker: bool,
) {
    let idle_for = || last_work.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
    loop {
        let message = {
            let Ok(receiver) = rx.lock() else { break };
            // Once the pool is idle, remaining workers leave in quick turns.
            let wait = if idle_for() >= IDLE_WORKER_EXIT {
                Duration::from_millis(10)
            } else {
                Duration::from_secs(5)
            };
            match receiver.recv_timeout(wait) {
                Ok(message) => message,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if !stopping.load(Ordering::Acquire) && idle_for() < IDLE_WORKER_EXIT {
                        continue;
                    }
                    live.fetch_sub(1, Ordering::SeqCst);
                    match receiver.try_recv() {
                        Ok(message) => {
                            live.fetch_add(1, Ordering::SeqCst);
                            message
                        }
                        Err(_) => return,
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        };
        *last_work.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        match message {
            WorkMessage::Shutdown => break,
            WorkMessage::Compile {
                id,
                key,
                label,
                build,
                cancelled,
                world_progress,
            } => {
                // Check before invoking the native compiler: changing settings
                // supersedes old logical slots but previously those queued jobs
                // still compiled every expensive PSO before being discarded.
                // Do NOT attempt to cancel a native create_render_pipeline call
                // already executing on this worker.
                // The permit wait comes first so a job superseded while
                // waiting is still skipped. The world worker's outer job only
                // coordinates; its inner PSO fan-out takes one permit per PSO.
                let _permit = (!world_worker).then(RuntimeCompilePermit::acquire);
                apply_compile_thread_priority();
                if cancelled.load(Ordering::Acquire) {
                    if pipeline_trace_enabled() {
                        println!("[pipeline job SKIPPED] id={id} family={} slot={} superseded before start",
                            key.family, key.slot);
                    }
                    let _ = done_tx.send(CompletedJob {
                        id, key, label, elapsed: Duration::ZERO,
                        result: Err("superseded before compile".into()),
                    });
                    continue;
                }
                if stopping.load(Ordering::Acquire) {
                    continue;
                }
                let traced = pipeline_trace_enabled();
                if traced {
                    println!("[pipeline job BEGIN] id={id} family={} slot={} hash={:016x} label={label} thread={:?}",
                        key.family, key.slot, key.config, thread::current().name());
                }
                let started = Instant::now();
                let active = ActiveCompileGuard::begin();
                let world_job = WorldJobProgressGuard::begin(world_progress, id);
                let result = wgpu::hal::djk_shader_progress::observe(record_shader_inputs, || {
                    panic::catch_unwind(AssertUnwindSafe(build)).map_err(panic_message)
                });
                drop(world_job);
                drop(active);
                if traced || pipeline_trace_enabled() {
                    println!("[pipeline job END] id={id} family={} slot={} hash={:016x} label={label} elapsed={:.1}ms result={}",
                        key.family, key.slot, key.config, started.elapsed().as_secs_f64() * 1000.0,
                        if result.is_ok() { "ok" } else { "PANIC" });
                }
                let _ = done_tx.send(CompletedJob {
                    id,
                    key,
                    label,
                    elapsed: started.elapsed(),
                    result,
                });
            }
        }
        *last_work.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }
    live.fetch_sub(1, Ordering::SeqCst);
}

/// Bounded elastic worker pool for gameplay-lazy render pipelines.
///
/// The queue is intentionally non-blocking from the render thread. Workers
/// start as jobs arrive, up to the loading maximum (RuntimeCompilePermit caps
/// how many compile at once), and exit after `IDLE_WORKER_EXIT` of quiet.
pub struct PipelineJobManager {
    work_tx: mpsc::Sender<WorkMessage>,
    world_work_tx: mpsc::Sender<WorkMessage>,
    done_tx: mpsc::Sender<CompletedJob>,
    done_rx: mpsc::Receiver<CompletedJob>,
    general_pool: WorkerPool,
    // A long BSP lighting variant must not consume the workers that make
    // newly visible sabers, models and FX renderable.
    world_pool: WorkerPool,
    states: HashMap<PipelineJobKey, JobState>,
    /// See `record_requests`.
    recorded: Option<Vec<PipelineJobKey>>,
    next_id: u64,
    queued: u64,
    completed: u64,
    stale: u64,
    failed: u64,
    slowest_ms: f64,
    burst_total: u32,
    burst_finished: u32,
    burst_pending: u32,
    burst_finished_at: Option<Instant>,
    burst_started_at: Option<Instant>,
    burst_needs_save: bool,
    burst_world: BurstWorldProgress,
    stopping: Arc<AtomicBool>,
}

impl PipelineJobManager {
    pub fn new() -> Self {
        let (work_tx, work_rx) = mpsc::channel::<WorkMessage>();
        let (world_work_tx, world_work_rx) = mpsc::channel::<WorkMessage>();
        let (done_tx, done_rx) = mpsc::channel::<CompletedJob>();
        let worker_count = RUNTIME_COMPILE_LOADING.min(runtime_compile_core_cap());
        Self {
            work_tx,
            world_work_tx,
            done_tx,
            done_rx,
            general_pool: WorkerPool::new(work_rx, worker_count, false),
            world_pool: WorkerPool::new(world_work_rx, 1, true),
            states: HashMap::new(),
            recorded: None,
            next_id: 1,
            queued: 0,
            completed: 0,
            stale: 0,
            failed: 0,
            slowest_ms: 0.0,
            burst_total: 0,
            burst_finished: 0,
            burst_pending: 0,
            burst_finished_at: None,
            burst_started_at: None,
            burst_needs_save: false,
            burst_world: BurstWorldProgress::default(),
            stopping: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Queue a compile if this exact pipeline configuration is neither compiling
    /// nor ready.  Any older configuration for the same logical family+slot is
    /// invalidated immediately; a late completion from it cannot be installed.
    pub fn request<T: Send + 'static>(
        &mut self,
        key: PipelineJobKey,
        label: &'static str,
        build: impl FnOnce() -> T + Send + 'static,
    ) -> bool {
        self.request_with_cancel(key, label, move |_| build())
    }

    /// A compile burst can last tens of seconds. The worker checks this token
    /// BETWEEN native pipeline creations, never while the driver is inside one.
    /// Superseded shader variants can therefore stop after their current PSO.
    pub fn request_with_cancel<T: Send + 'static>(
        &mut self,
        key: PipelineJobKey,
        label: &'static str,
        build: impl FnOnce(&AtomicBool) -> T + Send + 'static,
    ) -> bool {
        self.poll();
        if let Some(keys) = &mut self.recorded { keys.push(key); }
        self.states.retain(|other, state| {
            let keep = other.family != key.family || other.slot != key.slot || *other == key;
            if !keep {
                if let JobState::Compiling { cancelled, .. } = state {
                    cancelled.store(true, Ordering::Release);
                }
            }
            keep
        });
        if self.states.contains_key(&key) {
            return false;
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let build_cancelled = Arc::clone(&cancelled);
        self.states.insert(key, JobState::Compiling { id, cancelled: Arc::clone(&cancelled) });
        let work_tx = if key.family == "world-variant" {
            &self.world_work_tx
        } else {
            &self.work_tx
        };
        if pipeline_trace_enabled() {
            println!("[pipeline job QUEUED] id={id} family={} slot={} hash={:016x} label={label}",
                key.family, key.slot, key.config);
        }
        let new_burst = self.burst_pending == 0;
        let world_progress = if new_burst {
            BurstWorldProgress::default()
        } else {
            Arc::clone(&self.burst_world)
        };
        world_progress.lock().unwrap_or_else(|e| e.into_inner()).queue_job(id);
        if work_tx
            .send(WorkMessage::Compile {
                id,
                key,
                label,
                build: Box::new(move || Box::new(build(build_cancelled.as_ref())) as PipelineJobValue),
                cancelled,
                world_progress: Arc::clone(&world_progress),
            })
            .is_ok()
        {
            // After the send: see WorkerPool::ensure_worker.
            if key.family == "world-variant" {
                self.world_pool.ensure_worker(&self.done_tx, &self.stopping);
            } else {
                self.general_pool.ensure_worker(&self.done_tx, &self.stopping);
            }
            self.queued = self.queued.saturating_add(1);
            if new_burst {
                self.burst_world = world_progress;
                self.burst_total = 0;
                self.burst_finished = 0;
                self.burst_finished_at = None;
                self.burst_started_at = Some(Instant::now());
            }
            self.burst_total = self.burst_total.saturating_add(1);
            self.burst_pending = self.burst_pending.saturating_add(1);
            PENDING_JOBS.fetch_add(1, Ordering::Relaxed);
            self.burst_needs_save = true;
            true
        } else {
            world_progress.lock().unwrap_or_else(|e| e.into_inner()).remove_job(id);
            self.states.insert(key, JobState::Failed);
            self.failed = self.failed.saturating_add(1);
            false
        }
    }

    /// Note the key of every job requested until `take_recorded_requests`, so a caller
    /// can wait for a group that several systems asked for.
    pub fn record_requests(&mut self) { self.recorded = Some(Vec::new()); }

    pub fn take_recorded_requests(&mut self) -> Vec<PipelineJobKey> {
        self.recorded.take().unwrap_or_default()
    }

    /// Returning to an already compiled variant must also cancel any obsolete
    /// worker job. Otherwise a 30-second compile continues despite a cache hit.
    pub fn cancel_slot(&mut self, family: &'static str, slot: u32) {
        self.poll();
        self.states.retain(|key, state| {
            let keep = key.family != family || key.slot != slot;
            if !keep {
                if let JobState::Compiling { cancelled, .. } = state {
                    cancelled.store(true, Ordering::Release);
                }
            }
            keep
        });
    }

    /// Cheap cold-path check before building any expensive capture for a job.
    /// `activate_world_pipeline_variant` polls an in-flight variant every frame,
    /// so it must not clone a map of GPU pipeline handles on every poll.
    pub fn is_compiling(&mut self, key: PipelineJobKey) -> bool {
        self.poll();
        matches!(self.states.get(&key), Some(JobState::Compiling { .. }))
    }

    /// A failed job is terminal for this configuration; a load barrier must
    /// not wait forever for a pipeline that the worker could not build.
    pub fn is_failed(&mut self, key: PipelineJobKey) -> bool {
        self.poll();
        matches!(self.states.get(&key), Some(JobState::Failed))
    }

    /// Returns a finished pipeline without ever waiting for a worker.
    pub fn take_ready<T: Send + 'static>(&mut self, key: PipelineJobKey) -> Option<T> {
        self.poll();
        if !matches!(self.states.get(&key), Some(JobState::Ready(_))) {
            return None;
        }
        match self.states.remove(&key) {
            Some(JobState::Ready(value)) => match value.downcast::<T>() {
                Ok(value) => Some(*value),
                Err(_) => {
                    self.failed = self.failed.saturating_add(1);
                    eprintln!(
                        "Renderer pipeline job type mismatch for {}:{}",
                        key.family, key.slot
                    );
                    None
                }
            },
            _ => None,
        }
    }

    pub fn stats(&mut self) -> PipelineJobStats {
        self.poll();
        let mut compiling = 0;
        let mut ready = 0;
        for state in self.states.values() {
            match state {
                JobState::Compiling { .. } => compiling += 1,
                JobState::Ready(_) => ready += 1,
                JobState::Failed => {}
            }
        }
        PipelineJobStats {
            queued: self.queued,
            completed: self.completed,
            stale: self.stale,
            failed: self.failed,
            compiling,
            ready,
            slowest_ms: self.slowest_ms,
        }
    }

    /// Non-blocking progress sample, intended for a throttled UI refresh.
    /// A just-finished burst stays at 100% briefly before disappearing.
    pub fn progress(&mut self) -> Option<PipelineCompileProgress> {
        self.poll();
        if self.burst_total == 0 {
            return None;
        }
        if self.burst_pending == 0
            && !self.burst_finished_at.is_some_and(|at| at.elapsed() < Duration::from_millis(450))
        {
            return None;
        }
        Some(PipelineCompileProgress {
            finished: self.burst_finished,
            total: self.burst_total,
        })
    }

    /// Poll the outer queue and its nested work as one HUD snapshot. The
    /// lock is held only for counter updates, never during a driver compile.
    pub fn hud_snapshot(&mut self) -> Option<PipelineHudProgress> {
        let raw = self.progress();
        let jobs = self.hud_progress(raw)?;
        let world = self.burst_world.lock().unwrap_or_else(|e| e.into_inner());
        Some(PipelineHudProgress {
            finished: jobs.finished + world.finished(),
            total: jobs.total + world.total,
            segments: world.segments(),
        })
    }

    /// The HUD is not a job notification: only show sustained, unfinished work.
    /// Call after progress(), which drains completed worker messages first.
    pub fn hud_progress(&self, raw: Option<PipelineCompileProgress>) -> Option<PipelineCompileProgress> {
        raw.filter(|progress| progress.finished < progress.total
            && self.burst_started_at.is_some_and(|at| at.elapsed() >= Duration::from_millis(300)))
    }

    /// Keep disk persistence independent of whether a compile ever showed a HUD.
    /// Call after polling completions on the render thread.
    pub fn take_cache_save_request(&mut self) -> bool {
        self.burst_pending == 0
            && self.burst_finished_at.is_some_and(|at| at.elapsed() >= Duration::from_millis(450))
            && std::mem::take(&mut self.burst_needs_save)
    }

    fn poll(&mut self) {
        while let Ok(done) = self.done_rx.try_recv() {
            // Count even superseded jobs: they still consumed real compiler work.
            if self.burst_pending != 0 {
                PENDING_JOBS.fetch_sub(1, Ordering::Relaxed);
            }
            self.burst_pending = self.burst_pending.saturating_sub(1);
            self.burst_finished = self.burst_finished.saturating_add(1);
            self.burst_world.lock().unwrap_or_else(|e| e.into_inner()).finish_job(done.id);
            if self.burst_pending == 0 {
                self.burst_finished_at = Some(Instant::now());
            }
            let current = matches!(
                self.states.get(&done.key),
                Some(JobState::Compiling { id, .. }) if *id == done.id
            );
            if !current {
                self.stale = self.stale.saturating_add(1);
                continue;
            }
            let elapsed_ms = done.elapsed.as_secs_f64() * 1000.0;
            self.slowest_ms = self.slowest_ms.max(elapsed_ms);
            self.completed = self.completed.saturating_add(1);
            match done.result {
                Ok(pipeline) => {
                    self.states.insert(done.key, JobState::Ready(pipeline));
                }
                Err(error) => {
                    self.states.insert(done.key, JobState::Failed);
                    self.failed = self.failed.saturating_add(1);
                    eprintln!(
                        "Renderer pipeline job failed: {} ({:.1} ms): {}",
                        done.label, elapsed_ms, error
                    );
                }
            }
        }
    }
}

impl Drop for PipelineJobManager {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        PENDING_JOBS.fetch_sub(self.burst_pending as usize, Ordering::Relaxed);
        // Cancel in-flight jobs too, not only queued ones. A world variant
        // checks this token between native PSOs; without it a vid_restart's
        // retiring renderer kept compiling the whole variant (tens of seconds
        // per hardware-RT PSO), past the 8 s abandon timeout, while the new
        // renderer compiled the same variant again beside it.
        for state in self.states.values() {
            if let JobState::Compiling { cancelled, .. } = state {
                cancelled.store(true, Ordering::Release);
            }
        }
        for _ in 0..self.general_pool.live.load(Ordering::SeqCst) {
            let _ = self.work_tx.send(WorkMessage::Shutdown);
        }
        for _ in 0..self.world_pool.live.load(Ordering::SeqCst) {
            let _ = self.world_work_tx.send(WorkMessage::Shutdown);
        }
        // Detach rather than join: a worker inside a native compile cannot be
        // interrupted, and waiting for it made renderer teardown exceed the
        // vid_restart abandon timeout. Each worker owns its device handles and
        // exits after its current pipeline; idle ones also leave on `stopping`.
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "pipeline compiler panicked".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_world_variants_do_not_starve_visible_fx() {
        let mut jobs = PipelineJobManager::new();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let release_rx = Arc::new(Mutex::new(release_rx));
        for slot in 0..2 {
            let started = started_tx.clone();
            let release = Arc::clone(&release_rx);
            jobs.request(
                PipelineJobKey::new("world-variant", slot, 1),
                "blocked world",
                move || {
                    let _ = started.send(());
                    let _ = release.lock().unwrap().recv_timeout(Duration::from_secs(5));
                    1u32
                },
            );
        }
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let fx = PipelineJobKey::new("fx-sprite", 0, 1);
        jobs.request(fx, "visible FX", || 42u32);
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut result = None;
        while Instant::now() < deadline {
            result = jobs.take_ready::<u32>(fx);
            if result.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        let _ = release_tx.send(());
        let _ = release_tx.send(());
        assert_eq!(
            result,
            Some(42),
            "visible FX must compile while world variants are blocked"
        );
    }

    #[test]
    fn hud_only_shows_sustained_unfinished_bursts() {
        let mut jobs = PipelineJobManager::new();
        let unfinished = Some(PipelineCompileProgress { finished: 0, total: 1 });
        let finished = Some(PipelineCompileProgress { finished: 1, total: 1 });
        jobs.burst_started_at = Some(Instant::now());
        assert_eq!(jobs.hud_progress(unfinished), None);
        jobs.burst_started_at = Some(Instant::now() - Duration::from_secs(1));
        assert_eq!(jobs.hud_progress(unfinished), unfinished);
        assert_eq!(jobs.hud_progress(finished), None);
        assert_eq!(jobs.hud_progress(None), None);
    }

    #[test]
    fn hidden_bursts_still_request_a_cache_save_once() {
        let mut jobs = PipelineJobManager::new();
        jobs.burst_needs_save = true;
        jobs.burst_finished_at = Some(Instant::now() - Duration::from_secs(1));
        jobs.burst_pending = 1;
        assert!(!jobs.take_cache_save_request());
        jobs.burst_pending = 0;
        assert!(jobs.take_cache_save_request());
        assert!(!jobs.take_cache_save_request());
    }

    #[test]
    fn progress_counts_real_jobs_and_clears_after_completion() {
        let mut jobs = PipelineJobManager::new();
        assert_eq!(jobs.progress(), None);
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let key = PipelineJobKey::new("progress-test", 1, 1);
        assert!(jobs.request(key, "blocked test", move || {
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            7u32
        }));
        assert_eq!(jobs.progress(), Some(PipelineCompileProgress { finished: 0, total: 1 }));
        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while jobs.progress().is_some_and(|progress| progress.finished != 1)
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(jobs.progress(), Some(PipelineCompileProgress { finished: 1, total: 1 }));
        assert_eq!(jobs.take_ready::<u32>(key), Some(7));
        thread::sleep(Duration::from_millis(475));
        assert_eq!(jobs.progress(), None);
    }

}

#[cfg(test)]
mod queued_cancel_tests {
    use super::*;

    #[test]
    fn cancelling_active_world_slot_is_observed_between_pipelines() {
        let mut jobs = PipelineJobManager::new();
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let observed = Arc::new(AtomicBool::new(false));
        let observed_worker = Arc::clone(&observed);
        let key = PipelineJobKey::new("world-variant", 0, 666);
        jobs.request_with_cancel(key, "cancellable world", move |cancel| {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            observed_worker.store(cancel.load(Ordering::Acquire), Ordering::Release);
            1u32
        });
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        jobs.cancel_slot("world-variant", 0);
        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while !observed.load(Ordering::Acquire) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(1));
        }
        assert!(observed.load(Ordering::Acquire));
        assert_eq!(jobs.take_ready::<u32>(key), None,
            "cancelled shader variant must never be installed");
    }

    #[test]
    fn superseded_queued_world_job_does_not_compile() {
        let mut jobs = PipelineJobManager::new();
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        // Occupy the dedicated world worker, then queue two generations for
        // the same slot. The stale generation must never execute its closure.
        let blocker = PipelineJobKey::new("world-variant", 9, 1);
        jobs.request(blocker, "blocking world", move || {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            1u32
        });
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let ran_stale = Arc::new(AtomicBool::new(false));
        let stale_marker = Arc::clone(&ran_stale);
        let stale = PipelineJobKey::new("world-variant", 0, 100);
        let fresh = PipelineJobKey::new("world-variant", 0, 101);
        assert!(jobs.request(stale, "stale world", move || {
            stale_marker.store(true, Ordering::Release);
            2u32
        }));
        assert!(jobs.request(fresh, "fresh world", || 3u32));
        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut result = None;
        while Instant::now() < deadline {
            result = jobs.take_ready::<u32>(fresh);
            if result.is_some() { break; }
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(result, Some(3));
        assert!(!ran_stale.load(Ordering::Acquire), "superseded PSO compilation should be skipped");
    }
}
