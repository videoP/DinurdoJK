//! r_fragmentShaderMode 8: the ubershader stands in for a stage until its own program
//! is compiled.
//!
//! A set in this state holds the ubershader in its general maps, where any stage without
//! a specialized program looks. The specialized ones are added as the compiler hands
//! them over, so each surface changes on its own and none waits for the others.
use super::pipelines::{WorldPipelineReuseCatalog, create_world_pipeline_variant_from_plan};
use super::types::{WorldPipelineCompilePlan, WorldPipelineVariant};
use crate::renderer::{MaterialFragmentKey, PipelineKey, WorldShaderVariantKey};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, Ordering}, mpsc};

type Stage = (PipelineKey, MaterialFragmentKey);

/// A compiled program and every stage it draws.
pub(in crate::renderer) struct ReadyStage {
    encoded: bool,
    jobs: Vec<Stage>,
    narrowed: MaterialFragmentKey,
    pipeline: wgpu::RenderPipeline,
}

/// Programs that are compiled while the rest of their set is not.
#[derive(Default)]
pub(in crate::renderer) struct ReadyStages(Mutex<Vec<ReadyStage>>);

impl ReadyStages {
    fn push(&self, stage: ReadyStage) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(stage);
    }

    pub(super) fn take(&self) -> Vec<ReadyStage> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// One pass of a set: `jobs[i]` is drawn by `unique[slots[i]]`. Hands over at once
    /// what `resident` still has from another set.
    pub(super) fn group<'a>(
        &'a self, encoded: bool, jobs: &[Stage], unique: &[Stage], slots: &[usize],
        resident: impl Fn(&Stage) -> Option<&'a wgpu::RenderPipeline>,
    ) -> ReadyGroup<'a> {
        let mut stages = unique.iter().map(|&stage| (stage, Vec::new())).collect::<Vec<_>>();
        for (&job, &slot) in jobs.iter().zip(slots) { stages[slot].1.push(job); }
        let group = ReadyGroup { ready: self, encoded, stages: stages.into_iter().collect() };
        for stage in unique {
            if let Some(pipeline) = resident(stage) { group.publish(stage, pipeline); }
        }
        group
    }
}

pub(super) struct ReadyGroup<'a> {
    ready: &'a ReadyStages,
    encoded: bool,
    stages: HashMap<Stage, Vec<Stage>>,
}

impl ReadyGroup<'_> {
    pub(super) fn publish(&self, stage: &Stage, pipeline: &wgpu::RenderPipeline) {
        let Some(jobs) = self.stages.get(stage) else { return };
        self.ready.push(ReadyStage {
            encoded: self.encoded, jobs: jobs.clone(), narrowed: stage.1, pipeline: pipeline.clone(),
        });
    }
}

/// The compile a map load leaves running once its ubershader set can draw the map.
struct Loading {
    ready: Arc<ReadyStages>,
    exact: Mutex<mpsc::Receiver<WorldPipelineVariant>>,
    cancel: Arc<AtomicBool>,
}

impl Drop for Loading {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Release); }
}

/// Marks a set the ubershader still fills in for.
#[derive(Default)]
pub(in crate::renderer) struct Fallback(Option<Loading>);

pub(in crate::renderer) enum LoadProgress {
    /// Not a map load's compile, or one that ended without a set.
    None,
    Compiling(Vec<ReadyStage>),
    Done(WorldPipelineVariant),
}

impl Fallback {
    pub(in crate::renderer) fn poll(&self) -> LoadProgress {
        let Some(loading) = &self.0 else { return LoadProgress::None };
        match loading.exact.lock().unwrap_or_else(PoisonError::into_inner).try_recv() {
            Ok(set) => LoadProgress::Done(set),
            Err(mpsc::TryRecvError::Empty) => LoadProgress::Compiling(loading.ready.take()),
            Err(mpsc::TryRecvError::Disconnected) => LoadProgress::None,
        }
    }
}

impl WorldPipelineVariant {
    /// Whether every stage has its own program and every pass is there.
    pub(in crate::renderer) fn complete(&self) -> bool {
        !self.reflected_views_pending && self.fallback.is_none()
    }

    fn adopt(&mut self, stages: Vec<ReadyStage>) {
        for ReadyStage { encoded, jobs, narrowed, pipeline } in stages {
            let map = if encoded { &mut self.encoded_specialized_pipelines } else { &mut self.specialized_pipelines };
            map.extend(jobs.into_iter().map(|job| (job, (narrowed, pipeline.clone()))));
        }
    }
}

/// A map load's set: whichever of the specialized programs and the ubershader is ready
/// first. The ubershader normally comes from the shader cache and wins on a map whose
/// own programs are new; it is compiled only once per game version and driver, and a
/// load does not wait for that.
pub(super) fn load_first_ready(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, samples: u32,
    variant: WorldShaderVariantKey, plan: WorldPipelineCompilePlan, catalog: &WorldPipelineReuseCatalog,
    reflected_views_pending: bool,
) -> WorldPipelineVariant {
    enum First { Exact, Ubershader(WorldPipelineVariant) }
    let plan = Arc::new(plan);
    let catalog = Arc::new(catalog.clone());
    let ready = Arc::new(ReadyStages::default());
    let cancel = Arc::new(AtomicBool::new(false));
    let (first_tx, first_rx) = mpsc::channel();
    let (exact_tx, exact) = mpsc::channel();
    let build = |name: &str, variant: WorldShaderVariantKey, ready: Option<Arc<ReadyStages>>, cancel: Arc<AtomicBool>,
        done: Box<dyn FnOnce(WorldPipelineVariant) + Send>| {
        let (device, layout) = (device.clone(), layout.clone());
        let (plan, catalog) = (Arc::clone(&plan), Arc::clone(&catalog));
        std::thread::Builder::new().name(name.into()).spawn(move || {
            if let Some(set) = create_world_pipeline_variant_from_plan(&device, &layout, format, samples,
                variant, &plan, &catalog, &cancel, true, ready.as_deref()) { done(set); }
        }).expect("spawn map world PSO builder");
    };
    let tx = first_tx.clone();
    build("map-world-pso-exact", variant, Some(Arc::clone(&ready)), Arc::clone(&cancel), Box::new(move |mut set| {
        set.reflected_views_pending = reflected_views_pending;
        // The set is there before anyone is told to look for it.
        let _ = exact_tx.send(set);
        let _ = tx.send(First::Exact);
    }));
    // Left to finish when it loses: the next load finds it in the cache.
    build("map-world-pso-ubershader", variant.as_ubershader(), None, Arc::new(AtomicBool::new(false)),
        Box::new(move |set| { let _ = first_tx.send(First::Ubershader(set)); }));
    match first_rx.recv().expect("a map world PSO builder must finish") {
        First::Exact => exact.recv().expect("the specialized set was sent first"),
        First::Ubershader(mut set) => {
            set.adopt(ready.take());
            rverbose!(1, "[UBERSHADER] ready before the specialized programs: {} stage(s) already have their own",
                set.specialized_pipelines.len());
            set.fallback = Some(Arc::new(Fallback(Some(Loading { ready, exact: Mutex::new(exact), cancel }))));
            set
        }
    }
}

impl crate::renderer::Renderer {
    /// Gives stages of the active set the programs that were compiled for them.
    pub(super) fn adopt_ready_stages(&mut self, key: WorldShaderVariantKey, stages: Vec<ReadyStage>) {
        if stages.is_empty() { return; }
        let Some(world) = self.world.as_mut() else { return };
        let Some(set) = world.pipeline_variants.get_mut(&key) else { return };
        set.adopt(stages);
        set.build_slot_pipelines(&world.pso_slot_keys);
    }

    /// The set that draws `key` with the ubershader, from a background job of its own.
    /// It takes a frame or two once the ubershader is in the shader cache.
    pub(super) fn poll_ubershader_set(
        &mut self, key: WorldShaderVariantKey, (format, samples): super::scene_target::SceneTarget,
    ) -> Option<WorldPipelineVariant> {
        use crate::renderer::{PipelineJobKey, pipeline_hash};
        // As in `poll_world_variant`: the plan walks the whole map.
        if let Some((pending, job)) = self.ubershader_pending {
            if pending == (key, format, samples)
                && (self.pipeline_jobs.is_compiling(job) || self.pipeline_jobs.is_failed(job)) {
                return None;
            }
        }
        let variant = key.as_ubershader();
        let plan = WorldPipelineCompilePlan::from_world(self.world.as_ref()?, variant,
            self.world_pipeline_catalog.encoded_specialization);
        let job = PipelineJobKey::new("world-ubershader", 0, pipeline_hash(&(variant, format, samples, &plan)));
        if let Some(set) = self.pipeline_jobs.take_ready::<Option<WorldPipelineVariant>>(job) {
            self.ubershader_pending = None;
            let mut set = set?;
            set.fallback = Some(Arc::new(Fallback::default()));
            return Some(set);
        }
        self.ubershader_pending = Some(((key, format, samples), job));
        if !self.pipeline_jobs.is_compiling(job) {
            let (device, layout) = (self.device.clone(), self.world_pipeline_layout_lean.clone());
            let mut catalog = self.world_pipeline_catalog.clone();
            if let Some(world) = self.world.as_ref() {
                catalog.extend_from_variants(&world.pipeline_variants, world.remap_scene_format, world.remap_msaa_samples);
            }
            self.pipeline_jobs.request_with_cancel(job, "BSP ubershader", move |cancel|
                create_world_pipeline_variant_from_plan(&device, &layout, format, samples, variant, &plan,
                    &catalog, cancel, false, None));
        }
        None
    }
}
