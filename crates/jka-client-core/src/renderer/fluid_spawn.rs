//! Single lazy worker for developer water, lava and slime sources. The render
//! owner only queues requests, polls completion and installs ready resources.
use super::{Renderer, EventLoopProxy, UserEvent};
use crate::{river_authoring::{Definition, Id}, river_runtime::{LiveRiver, SpawnCache, SpawnOptions},
    river_surface::RiverSurface, scene::{RiverMapInput, MapSource}, ui::{MapLoadingBar, MapLoadingPhase}};
use std::{collections::VecDeque, sync::{Arc, atomic::{AtomicBool, AtomicU8, Ordering}}, thread::{self, JoinHandle}, time::Instant};
use jka_assets::bsp::river::RiverCollision;

#[derive(Default)]
struct MapCache {
    // One map per renderer; do not retain every map visited this session.
    map: Option<RiverMapInput>,
    collision: RiverCollision,
    legacy_ready: bool,
    beds: SpawnCache,
}

impl MapCache {
    fn select(&mut self, map: &RiverMapInput) {
        let same = self.map.as_ref().is_some_and(|old| {
            old.root == map.root && old.game == map.game
                && old.allow_asset_overrides == map.allow_asset_overrides
                && matches!((&old.source, &map.source), (MapSource::Bsp(a), MapSource::Bsp(b)) if a == b)
        });
        if !same {
            *self = Self::default();
            self.map = Some(map.clone());
        }
    }

    fn prepare_collision(&mut self, map: &RiverMapInput, options: SpawnOptions, map_hash: u64) -> Result<(), String> {
        self.select(map);
        // Mode 1 does not consume the legacy surface list. The only exception
        // is the explicit detailed dense-spawn diagnostic, which queries it.
        let capture = options.capture_mode == 1 && self.collision.capture.is_none();
        let legacy = (options.capture_mode == 0 || (!options.sparse && options.debug >= 2)) && !self.legacy_ready;
        if !capture && !legacy {
            if options.debug > 0 { eprintln!("[RIVER DBG] shared map collision cache hit"); }
            return Ok(());
        }
        let started = Instant::now();
        let data = crate::scene::river_collision_triangles(&map.root, map.game.as_deref(), &map.source,
            map.allow_asset_overrides, capture, legacy, map_hash)?;
        if capture { self.collision.capture = data.capture; }
        if legacy { self.collision.surfaces = data.surfaces; self.legacy_ready = true; }
        if options.debug > 0 {
            eprintln!("[RIVER DBG] shared collision prepared capture={capture} legacy={legacy} cpu={:.2}ms", started.elapsed().as_secs_f64()*1000.0);
        }
        Ok(())
    }
}

struct Request {
    definition: Definition,
    map: RiverMapInput,
    options: SpawnOptions,
}
type Prepared = Result<(LiveRiver, Option<RiverSurface>), String>;
struct Completed {
    cache: MapCache,
    prepared: Prepared,
}
struct Active {
    definition: Definition,
    generation: u64,
    stage: Arc<AtomicU8>,
    cancelled: Arc<AtomicBool>,
    worker: JoinHandle<Completed>,
}

#[derive(Default)]
pub(super) struct FluidJobs {
    queue: VecDeque<Request>,
    active: Option<Active>,
    cache: MapCache,
    generation: u64,
    shown_stage: u8,
    pub(super) map_hash: u64,
}

impl FluidJobs {
    pub(super) fn enqueue(&mut self, definition: Definition, map: RiverMapInput) {
        self.queue.push_back(Request { definition, map, options: SpawnOptions::current() });
    }

    pub(super) fn material(&mut self, id: Id, settings: crate::river_settings::Settings) {
        for job in self.queue.iter_mut().filter(|job| job.definition.id == id) {
            job.definition.appearance = settings;
        }
        if let Some(job) = self.active.as_mut().filter(|job| job.definition.id == id) {
            job.definition.appearance = settings;
        }
    }

    pub(super) fn remove(&mut self, id: Id) {
        self.queue.retain(|job| job.definition.id != id);
        if let Some(job) = self.active.as_ref().filter(|job| job.definition.id == id) {
            job.cancelled.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn clear(&mut self, map_changed: bool) {
        self.queue.clear();
        if let Some(job) = &self.active { job.cancelled.store(true, Ordering::Relaxed); }
        if map_changed {
            self.generation = self.generation.wrapping_add(1);
            self.cache = MapCache::default();
            self.map_hash = 0;
        }
    }

    fn start(&mut self, renderer: &Renderer, proxy: &EventLoopProxy<UserEvent>) {
        let Some(request) = self.queue.pop_front() else { return; };
        let definition = request.definition;
        let stage = Arc::new(AtomicU8::new(1));
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_stage = Arc::clone(&stage);
        let worker_cancelled = Arc::clone(&cancelled);
        let mut cache = std::mem::take(&mut self.cache);
        let device = renderer.device.clone();
        let queue = renderer.queue.clone();
        // Cheap snapshot of immutable light-grid arrays; no map-sized clone.
        let grid = renderer.world.as_ref().and_then(|world| world.entity_light_grid.clone());
        let need_surface = renderer.river_surface.is_none();
        let base = renderer.base.clone();
        let game = renderer.detail_texture_game.clone();
        let picmip = renderer.picmip;
        let map_hash = self.map_hash;
        let worker = thread::Builder::new().name("fluid-spawn".into()).stack_size(16 * 1024 * 1024).spawn(move || {
            let progress = |stage| {
                if worker_cancelled.load(Ordering::Relaxed) { return Err("fluid spawn cancelled".to_owned()); }
                worker_stage.store(stage, Ordering::Relaxed);
                Ok(())
            };
            let started = Instant::now();
            let mut timings = [0.0; 4];
            let prepared = (|| -> Prepared {
                progress(1)?;
                cache.prepare_collision(&request.map, request.options, map_hash)?;
                timings[0] = started.elapsed().as_secs_f64() * 1000.0;
                progress(2)?;
                // wgpu scopes are per thread (as with studio scene init).
                // Keep the scope open for all worker allocations, including
                // first-use shared surface resources.
                let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
                let result = (|| -> Prepared {
                    let solver_started = Instant::now();
                    let light = |p| grid.as_ref().and_then(|g| g.sample_classic_entity_light(p));
                    let sun = grid.as_ref().and_then(|g| g.map_toward_sun());
                    let river = LiveRiver::spawn_cached(&device, &queue,
                        &cache.collision.surfaces, cache.collision.capture.as_ref(),
                        definition.source, light, sun, request.options, &mut cache.beds, &progress)?;
                    timings[1] = solver_started.elapsed().as_secs_f64() * 1000.0;
                    progress(4)?;
                    let surface_started = Instant::now();
                    let surface = if need_surface {
                        Some(Renderer::create_river_surface(&device, &queue, &base, game.as_deref(), picmip)?)
                    } else { None };
                    timings[2] = surface_started.elapsed().as_secs_f64() * 1000.0;
                    progress(5)?;
                    Ok((river, surface))
                })();
                let validation_started = Instant::now();
                let validation = super::block_on(validation.pop());
                let oom = super::block_on(oom.pop());
                timings[3] = validation_started.elapsed().as_secs_f64() * 1000.0;
                if let Some(error) = oom.or(validation) {
                    cache.beds.invalidate_pipelines();
                    return Err(format!("fluid GPU setup: {error}"));
                }
                result
            })();
            if prepared.is_ok() || request.options.debug > 0 {
                eprintln!("[RIVER] spawn {} total={:.2}ms collision={:.2} solver+bed={:.2} shared_surface={:.2} gpu_scope={:.2}",
                    definition.id, started.elapsed().as_secs_f64()*1000.0, timings[0], timings[1], timings[2], timings[3]);
            }
            Completed { cache, prepared }
        });
        match worker {
            Ok(worker) => self.active = Some(Active { definition, generation: self.generation, stage, cancelled, worker }),
            Err(error) => {
                let _ = proxy.send_event(UserEvent::RiverUpdated { id: definition.id, result: Err(format!("starting fluid worker: {error}")) });
            }
        }
    }

    pub(super) fn poll(&mut self, renderer: &mut Renderer, proxy: &EventLoopProxy<UserEvent>) {
        if self.active.as_ref().is_some_and(|job| job.worker.is_finished()) {
            let job = self.active.take().unwrap();
            let current_map = job.generation == self.generation;
            let install = current_map && !job.cancelled.load(Ordering::Relaxed);
            let result = match job.worker.join() {
                Ok(done) => {
                    if current_map { self.cache = done.cache; }
                    if install {
                        done.prepared.map(|(river, surface)| {
                            renderer.install_live_river(job.definition, river, surface);
                            job.definition.source
                        })
                    } else { Err("fluid spawn cancelled".to_owned()) }
                }
                Err(_) => Err("fluid spawn worker panicked".to_owned()),
            };
            if install {
                let _ = proxy.send_event(UserEvent::RiverUpdated { id: job.definition.id, result });
            }
        }
        if self.active.is_none() { self.start(renderer, proxy); }
        let stage = self.active.as_ref().map_or(0, |job| {
            if job.cancelled.load(Ordering::Relaxed) {
                if self.queue.is_empty() { 0 } else { 6 }
            } else { job.stage.load(Ordering::Relaxed) }
        });
        if self.shown_stage != stage {
            self.shown_stage = stage;
            renderer.ui_state.fluid_spawn_progress = if stage == 0 { None } else {
                Some(MapLoadingBar {
                    phase: if stage <= 2 || stage == 6 { MapLoadingPhase::Build } else { MapLoadingPhase::Gpu },
                    label: match stage {
                        1 => "Preparing shared map collision",
                        2 => "Classifying reachable bed / bins",
                        3 => "Building solver resources",
                        4 => "Shared fluid presentation",
                        5 => "Installing source",
                        _ => "Waiting for cancelled spawn",
                    },
                    completed: if stage == 6 { 0 } else { u32::from(stage - 1) },
                    total: if stage == 6 { 0 } else { 5 },
                    skipped: false, no_work: false,
                })
            };
            renderer.rebuild_retained_ui();
        }
    }
}

impl Drop for FluidJobs {
    fn drop(&mut self) { self.clear(true); }
}
