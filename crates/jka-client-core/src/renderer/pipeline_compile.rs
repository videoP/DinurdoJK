use std::{thread, time::Instant, sync::{OnceLock, atomic::Ordering}};

/// Worker count for parallel pipeline compilation. `JKA_PIPELINE_COMPILE_THREADS`
/// overrides it (1 = serial) for A/B timing; otherwise use most logical cores while
/// leaving one for the game thread.
pub fn pipeline_compile_workers(jobs: usize) -> usize {
    static CONFIGURED: OnceLock<usize> = OnceLock::new();
    let configured = *CONFIGURED.get_or_init(|| {
        std::env::var("JKA_PIPELINE_COMPILE_THREADS")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|&count| count > 0)
            .unwrap_or_else(|| {
                thread::available_parallelism()
                    .map_or(4, |count| count.get())
                    .saturating_sub(1)
                    .clamp(1, 16)
            })
    });
    configured.min(jobs).max(1)
}

/// Runs `create` for every job, in parallel across scoped worker threads, and returns
/// the results in job order. wgpu pipeline creation is thread-safe, so the driver
/// compiles overlap instead of stalling the render thread one after another.
/// Logs the pipeline count and wall/summed/slowest compile times.
pub fn compile_pipeline_jobs<K, T>(
    label: &str,
    jobs: Vec<K>,
    create: impl Fn(&K) -> T + Sync,
) -> Vec<T>
where
    K: Sync + std::fmt::Debug,
    T: Send,
{
    compile_pipeline_jobs_until(label, jobs, &[], None, create).expect("uncancellable pipeline batch")
}

/// `compile_pipeline_jobs` for a fixed set of unrelated pipelines, in order.
pub fn build_pipelines<const N: usize>(
    label: &str, builds: [&(dyn Fn() -> wgpu::RenderPipeline + Sync); N],
) -> [wgpu::RenderPipeline; N] {
    compile_pipeline_jobs(label, (0..N).collect(), |&index| builds[index]())
        .try_into().unwrap_or_else(|_| unreachable!("one pipeline per build"))
}

pub fn compile_pipeline_jobs_until<K, T>(
    label: &str,
    jobs: Vec<K>,
    dispatch: &[usize],
    cancelled: Option<&std::sync::atomic::AtomicBool>,
    create: impl Fn(&K) -> T + Sync,
) -> Option<Vec<T>>
where
    K: Sync + std::fmt::Debug,
    T: Send,
{
    if jobs.is_empty() {
        return Some(Vec::new());
    }
    let started = Instant::now();
    // Runtime-lazy jobs already execute inside the bounded persistent pipeline
    // pool. A general worker already holds a runtime permit, so it stays serial.
    // The world worker fans its PSOs out under the runtime limit, taking one shared
    // permit per native compile so the total stays bounded.
    // Loading/rebuild-time callers retain the wide parallel compiler.
    let current_thread = thread::current();
    let thread_name = current_thread.name();
    let on_runtime_pipeline_worker = thread_name
        .is_some_and(|name| name.starts_with("pipeline-compile-") || name == "pipeline-world-scoped");
    let on_world_worker = thread_name == Some("pipeline-compile-world");
    let workers = if on_world_worker {
        // The limit can rise or fall mid-batch (joining, menus, Alt+Tab): spawn
        // for the widest mode and let the spare workers idle below.
        crate::pipeline_jobs::runtime_compile_max().min(jobs.len()).max(1)
    } else if on_runtime_pipeline_worker {
        1
    } else {
        pipeline_compile_workers(jobs.len())
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let is_cancelled = || cancelled.is_some_and(|flag| flag.load(Ordering::Acquire));
    let run_worker = |ordinal: usize| {
        let mut done = Vec::new();
        let mut spare = None;
        while !is_cancelled() {
            let _permit = if on_world_worker && ordinal > 0 {
                if next.load(Ordering::Relaxed) >= jobs.len() { break; }
                if spare.is_none() { spare = crate::pipeline_jobs::SpareCompileWorker::begin(); }
                let Some(worker) = &spare else {
                    thread::sleep(std::time::Duration::from_millis(25));
                    continue;
                };
                let Some(permit) = worker.permit() else { continue };
                Some(permit)
            } else {
                None
            };
            let position = next.fetch_add(1, Ordering::Relaxed);
            let index = dispatch.get(position).copied().unwrap_or(position);
            let Some(job) = jobs.get(index) else {
                break;
            };
            let _permit = (on_world_worker && ordinal == 0)
                .then(crate::pipeline_jobs::RuntimeCompilePermit::acquire);
            // A map load's compile can outlive its loading screen (see `world/fallback.rs`).
            if on_world_worker || thread_name.is_some_and(|name| name.starts_with("map-world-pso")) {
                crate::pipeline_jobs::apply_compile_thread_priority();
            }
            if is_cancelled() {
                break;
            }
            let _active = (!on_runtime_pipeline_worker)
                .then(crate::pipeline_jobs::ActiveCompileGuard::begin);
            let job_started = Instant::now();
            // The single world worker compiles a whole set of native PSOs as
            // one outer job. Publish the inner index while
            // the driver is inside create_render_pipeline. This is diagnostics
            // only: it never changes the shader, ordering or pipeline key.
            let detail = format!("{job:?}");
            let concise = detail.split("class: ").nth(1)
                .and_then(|rest| rest.split(", cull:").next())
                .unwrap_or("world pipeline");
            // The cancellable world pass owns progress for its original indices.
            let stage = if cancelled.is_none() {
                crate::pipeline_jobs::WorldPipelineStageGuard::begin_if_tracked(
                    (index + 1) as u32, jobs.len() as u32,
                )
            } else {
                None
            };
            let value = if let Some(stage) = &stage {
                stage.build(|| create(job))
            } else {
                create(job)
            };
            let elapsed = job_started.elapsed();
            if let Some(stage) = stage {
                stage.finish(label, job, false);
            }
            if on_runtime_pipeline_worker && elapsed.as_secs_f32() >= 1.0 {
                eprintln!("[SLOW WORLD PIPELINE] {label} {}/{} {} {:.1} ms",
                    index + 1, jobs.len(), concise, elapsed.as_secs_f64() * 1000.0);
            }
            done.push((index, value, elapsed));
        }
        done
    };
    let mut finished = if workers <= 1 {
        run_worker(0)
    } else {
        thread::scope(|scope| {
            let handles = (0..workers)
                .map(|ordinal| {
                    let run_worker = &run_worker;
                    std::thread::Builder::new().name("pipeline-world-scoped".into())
                        .spawn_scoped(scope, move || run_worker(ordinal)).expect("spawn named worker")
                })
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().expect("pipeline compile worker panicked"))
                .collect::<Vec<_>>()
        })
    };
    if is_cancelled() {
        return None;
    }
    finished.sort_unstable_by_key(|&(index, ..)| index);
    let summed = finished
        .iter()
        .map(|(_, _, elapsed)| elapsed.as_secs_f64() * 1000.0)
        .sum::<f64>();
    let slowest = finished
        .iter()
        .map(|(_, _, elapsed)| elapsed.as_secs_f64() * 1000.0)
        .fold(0.0_f64, f64::max);
    rverbose!(
        1,
        "Renderer pipeline compile [{}]: {} pipeline(s) on {} worker(s) in {:.1} ms wall ({:.1} ms summed, {:.1} ms slowest, {:.1} ms avg)",
        label,
        finished.len(),
        workers,
        started.elapsed().as_secs_f64() * 1000.0,
        summed,
        slowest,
        summed / finished.len() as f64,
    );
    Some(finished.into_iter().map(|(_, value, _)| value).collect())
}
