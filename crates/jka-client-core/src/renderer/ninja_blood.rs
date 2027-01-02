//! Hybrid Overgrowth surface presentation on Ninja fluid fields.
#[path = "ninja_blood_ink.rs"]
pub mod ink;
#[path = "submerged_ink.rs"]
pub(super) mod submerged_ink;
use crate::renderer::slang_source::{slang_file, SlangSource};
use super::{Camera, Renderer, textures::GpuImage};
use crate::ninja_blood::{
    blood_pigment, BloodPool, BloodScene, BloodVertex, ENABLED_BIT, FIRST_TICK_SECONDS,
};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use jka_ninja::{BLOOD_SIM_IMAGES, BloodDesc, BloodField};
use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, TryRecvError}}};

// Two spare fields of each resolution cover the common first impacts without
// allocating the entire (up to 40 simultaneous pools) gameplay budget.
const WARM_FIELDS_PER_QUALITY: usize = 2;
const WARM_MESH_BYTES: u64 = 64 * 1024;
// Both destinations can be used without a settings change (post/direct).
type Targets = (wgpu::TextureFormat, wgpu::TextureFormat, u32, wgpu::TextureFormat);
struct BloodJob<T> {
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<T, String>>,
}
impl<T> Drop for BloodJob<T> {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}

struct BloodAhead {
    targets: Targets,
    game: Option<std::path::PathBuf>,
    job: BloodJob<BloodGpu>,
}

type Target = (wgpu::TextureFormat, u32, wgpu::TextureFormat);
const SEED_TICKS: u16 = 7;
#[derive(Default)]
pub(in crate::renderer) struct NinjaBloodState {
    scene: Option<BloodScene>,
    control: u64,
    failed: Option<String>,
    requested: Option<Targets>,
    warm: Option<BloodJob<BloodGpu>>,
    /// Started for the next world upload, which moves it to `warm`.
    ahead: Option<BloodAhead>,
    jk2: bool,
    gpu: Option<BloodGpu>,
}
struct BloodGpu {
    pipelines: Vec<(Target, wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    active_pipeline: Option<usize>,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    images: [GpuImage; BLOOD_SIM_IMAGES],
    atlas: Option<ink::InkMasks>,
    /// Full-size ink raster, kept all-zero between pools (see `ink::take`).
    scratch: Vec<u8>,
    /// Tightly packed dirty rectangle handed to the Ninja ink upload.
    upload: Vec<u8>,
    desc: BloodDesc,
    slots: Vec<BloodDraw>,
    grow: Option<BloodJob<Vec<BloodDraw>>>,
    grow_failed: bool,
}
struct BloodDraw {
    id: Option<u64>,
    field: BloodField,
    uniform: wgpu::Buffer,
    /// One for each of the solver's two grids; `grid` is the one of the latest step.
    groups: [Option<wgpu::BindGroup>; 2],
    grid: usize,
    /// In view with blood left to see, as of this frame's encode.
    visible: bool,
    /// Clouds generate their proxy box in the vertex shader.
    mesh: Option<(wgpu::Buffer, u32)>,
    spare_mesh: Option<wgpu::Buffer>,
    last_ms: Option<i32>,
    motion_ms: Option<i32>,
    coast_ticks: u16,
    seeded: bool,
    trail_count: usize,
    stamp_count: usize,
    smear_count: usize,
    /// Rect last written to this field's ink image; the next upload covers
    /// it too so stale ink is zeroed (slot reuse keeps the same texture).
    ink_rect: Option<ink::InkRect>,
    distance2: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BloodUniform {
    view_proj: [[f32; 4]; 4],
    tangent: [f32; 4],
    bitangent: [f32; 4],
    eye: [f32; 4],
    ambient: [f32; 4],
    directed: [f32; 4],
    direction: [f32; 4],
    pigment: [f32; 4],
    liquid: [f32; 4],
    cloud_centre: [f32; 4],
    cloud_shape: [f32; 4],
    // Relit runtime sun share, as the model path's classic_sun_directed/direction.
    sun_directed: [f32; 4],
    sun_direction: [f32; 4],
}
impl NinjaBloodState {
    fn set_scene(&mut self, scene: Option<BloodScene>) {
        let control = crate::ninja_blood::token();
        if self.control != control {
            // Off/on retries a failed initialization, but retains valid media.
            self.failed = None;
            if let Some(gpu) = self.gpu.as_mut() { gpu.grow_failed = false; }
        }
        if self.control != control || (self.scene.is_some() && scene.is_none()) {
            // Discard map/scene contents, not reusable GPU media. Restart
            // clears the solver on the next assignment of a slot.
            if let Some(gpu) = self.gpu.as_mut() {
                for slot in &mut gpu.slots { slot.id = None; }
            }
        }
        self.control = control;
        self.scene = scene.filter(|s| s.control == control && control & ENABLED_BIT != 0);
    }
    pub(in crate::renderer) fn wants_frame(&self) -> bool {
        self.failed.is_none()
            && self.gpu.is_some() && self.warm.is_none()
            && self.control & ENABLED_BIT != 0
            && self.control == crate::ninja_blood::token()
            && self.scene.as_ref().is_some_and(|s| !s.pools.is_empty())
    }
    pub(in crate::renderer) fn has_clouds(&self) -> bool {
        self.wants_frame() && self.gpu.as_ref().is_some_and(|gpu| {
            gpu.active_pipeline.is_some() && gpu.slots.iter().any(|slot| slot.id.is_some() && slot.visible && slot.mesh.is_none())
        })
    }

    pub(in crate::renderer) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, clouds: bool) -> bool {
        if !self.wants_frame() {
            return false;
        }
        let Some(gpu) = self.gpu.as_ref() else {
            return false;
        };
        let Some((_, surface, cloud)) = gpu.active_pipeline.and_then(|i| gpu.pipelines.get(i)) else { return false; };
        let pipeline = if clouds { cloud } else { surface };
        let mut drawn = false;
        for slot in gpu.slots.iter().filter(|s| s.id.is_some() && s.visible && s.mesh.is_none() == clouds) {
            let Some(group) = slot.groups[slot.grid].as_ref() else {
                continue;
            };
            if !drawn {
                pass.set_pipeline(pipeline);
                drawn = true;
            }
            pass.set_bind_group(0, group, &[]);
            if let Some((buffer, count)) = &slot.mesh {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            } else {
                pass.draw(0..36, 0..1);
            }
        }
        drawn
    }
}
impl Renderer {
    pub(in crate::renderer) fn set_ninja_blood_scene(&mut self, scene: Option<BloodScene>) {
        self.ninja_blood.set_scene(scene);
    }
    /// Map/mod boundaries release media and cancel any obsolete worker. Empty
    /// scene snapshots alone must never evict compiled pipelines or fields.
    pub(in crate::renderer) fn reset_ninja_blood_media(&mut self) {
        self.ninja_blood = Default::default();
    }

    /// `reset_ninja_blood_media` for a world upload: a preparation started for
    /// it by `prepare_ninja_blood_ahead` continues as this map's own.
    pub(in crate::renderer) fn reset_ninja_blood_for_upload(&mut self) {
        let ahead = self.ninja_blood.ahead.take();
        self.reset_ninja_blood_media();
        if let Some(ahead) = ahead.filter(|ahead| ahead.game == self.detail_texture_game) {
            self.ninja_blood.requested = Some(ahead.targets);
            self.ninja_blood.warm = Some(ahead.job);
        }
    }

    /// Start the preparation while the next map still loads. Nothing of it
    /// belongs to a world; other render targets or another game start it again.
    pub(in crate::renderer) fn prepare_ninja_blood_ahead(&mut self) {
        if !crate::ninja_blood::enabled() || jka_assets::pk3::active_jk2().is_some() { return; }
        let targets = self.ninja_blood_targets();
        if self.ninja_blood.ahead.as_ref()
            .is_some_and(|ahead| ahead.targets == targets && ahead.game == self.detail_texture_game) { return; }
        // On failure the ordinary poll reports the error.
        self.ninja_blood.ahead = self.spawn_ninja_blood_job(targets).ok()
            .map(|job| BloodAhead { targets, game: self.detail_texture_game.clone(), job });
    }

    fn ninja_blood_targets(&self) -> Targets {
        (self.scene_format(), self.config.format, self.msaa_samples, super::depth_format())
    }

    fn spawn_ninja_blood_job(&self, targets: Targets) -> Result<BloodJob<BloodGpu>, String> {
        let base = self.base.clone();
        let game = self.detail_texture_game.clone();
        let device = self.device.clone();
        let queue = self.queue.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("ninja-blood-media".into()).spawn(move || {
            let result = BloodGpu::new(&device, &queue, &base, game.as_deref(), targets, &worker_cancel);
            if !worker_cancel.load(Ordering::Relaxed) { let _ = tx.send(result); }
        }).map_err(|error| error.to_string())?;
        Ok(BloodJob { cancel, rx })
    }

    /// Same nonblocking path for the loading-screen barrier and first enable
    /// in game. WGPU's owned Device/Queue handles allow the worker to prepare
    /// pipelines, textures and private solver fields without borrowing Renderer.
    pub(in crate::renderer) fn poll_ninja_blood_media(&mut self) -> Result<bool, String> {
        if !crate::ninja_blood::enabled() || self.ninja_blood.jk2 { return Ok(true); }
        let targets = self.ninja_blood_targets();
        let state = &mut self.ninja_blood;
        if state.requested == Some(targets) && state.warm.is_none() && state.failed.is_none() && state.gpu.as_ref().is_some_and(|gpu| gpu.pipelines.iter().any(|(t, _, _)| *t == (targets.0, targets.2, targets.3)) && gpu.pipelines.iter().any(|(t, _, _)| *t == (targets.1, targets.2, targets.3))) {
            return Ok(true);
        }
        if state.requested != Some(targets) {
            state.requested = Some(targets);
            state.warm = None;
            state.failed = None;
            // Retain the old fields until the replacement pipelines are ready.
        }
        if let Some(error) = &state.failed { return Err(error.clone()); }
        if let Some(job) = state.warm.as_ref() {
            match job.rx.try_recv() {
                Ok(Ok(mut gpu)) => {
                    state.warm = None;
                    if let Some(previous) = state.gpu.take() {
                        // Graphics target changes need new PSOs, not a new
                        // simulation. Preserve existing active fields and their
                        // matching idle slots instead of restarting blood pools.
                        if previous.slots.iter().any(|slot| slot.id.is_some()) {
                            gpu.slots = previous.slots;
                            for slot in &mut gpu.slots { slot.groups = [None, None]; }
                        }
                    }
                    state.gpu = Some(gpu);
                    log::info!("[NINJA BLOOD] gameplay media ready (surface/cloud pipelines, reusable fields)");
                    return Ok(true);
                }
                Ok(Err(error)) => {
                    state.warm = None;
                    state.gpu = None;
                    log::warn!("[NINJA BLOOD] preparation failed: {error}");
                    state.failed = Some(error.clone());
                    return Err(error);
                }
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => {
                    state.warm = None;
                    state.gpu = None;
                    let error = "blood preparation worker disconnected".to_string();
                    log::warn!("[NINJA BLOOD] {error}");
                    state.failed = Some(error.clone());
                    return Err(error);
                }
            }
        }
        if state.gpu.as_ref().is_some_and(|gpu| gpu.pipelines.iter().any(|(t, _, _)| *t == (targets.0, targets.2, targets.3))
            && gpu.pipelines.iter().any(|(t, _, _)| *t == (targets.1, targets.2, targets.3))) {
            return Ok(true);
        }
        if jka_assets::pk3::active_jk2().is_some() {
            state.jk2 = true;
            return Ok(true);
        }
        match self.spawn_ninja_blood_job(targets) {
            Ok(job) => self.ninja_blood.warm = Some(job),
            Err(error) => {
                log::warn!("[NINJA BLOOD] cannot start preparation: {error}");
                self.ninja_blood.failed = Some(error.clone());
                return Err(error);
            }
        }
        log::info!("[NINJA BLOOD] preparing gameplay media");
        Ok(false)
    }
    pub(in crate::renderer) fn encode_ninja_blood(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        camera: &Camera,
        view_proj: Mat4,
        format: wgpu::TextureFormat,
    ) {
        if !self.ninja_blood.wants_frame() {
            return;
        }
        let Some(scene) = self.ninja_blood.scene.clone() else {
            return;
        };
        let target = (format, self.msaa_samples, super::depth_format());
        // Same sun swap the model path applies when no relit grid is cached.
        let relight = self.entity_sun_relight();
        let result = (|| -> Result<(), String> {
            let gpu = self.ninja_blood.gpu.as_mut().expect("blood GPU initialized");
            gpu.active_pipeline = gpu.pipelines.iter().position(|(t, _, _)| *t == target);
            if gpu.active_pipeline.is_none() { return Ok(()); }
            let light_grid = self
                .world
                .as_ref()
                .and_then(|w| w.entity_light_grid.as_ref());
            // Retire replaced pools before taking reusable slots.
            for slot in &mut gpu.slots {
                if slot
                    .id
                    .is_some_and(|id| !scene.pools.iter().any(|pool| pool.id == id))
                {
                    slot.id = None;
                }
            }
            gpu.poll_grow();
            let mut missing = [0usize; 2];
            // Shared by every field that steps this frame, and not opened when none does.
            let mut pass: Option<wgpu::ComputePass<'static>> = None;
            let mut open = || encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Ninja blood fields"), timestamp_writes: None,
            }).forget_lifetime();
            for pool in scene.pools.iter() {
                let slot = if let Some(i) = gpu.slots.iter().position(|s| s.id == Some(pool.id)) {
                    &mut gpu.slots[i]
                } else if let Some(i) = gpu.slots.iter().position(|s| s.id.is_none() && s.field.high_quality() == pool.seed.high_quality) {
                    let slot = &mut gpu.slots[i];
                    slot.field.restart(pass.get_or_insert_with(&mut open), pool.seed)?;
                    slot.assign(&self.device, &self.queue, pool);
                    slot
                } else {
                    // A burst larger than the warm reserve must not compile
                    // another solver or allocate its textures on the render
                    // thread. The immutable scene retains this pool until a
                    // matching field arrives from the worker.
                    missing[usize::from(pool.seed.high_quality)] += 1;
                    continue;
                };
                slot.visible = false;
                let previous = slot.last_ms.replace(scene.time_ms);
                let motion = pool.motion.as_ref()
                    .filter(|(time, _)| previous.is_some() && slot.motion_ms != Some(*time));
                let new_trails = pool.trail.len() > slot.trail_count;
                let new_seed = !slot.seeded;
                let atlas_seed = new_seed && pool.seeded_impact && pool.liquid.is_none() && gpu.atlas.is_some();
                let new_stamps = pool.stamps.len() > slot.stamp_count
                    || pool.smears.len() > slot.smear_count;
                let need_ink = atlas_seed || new_trails || new_stamps;
                // Solved until nothing of it shows, a field waits for new ink. Clouds and films end by their age.
                if pool.liquid.is_none() && !need_ink && slot.field.faded() { continue; }
                // Do not treat a fixed number of solver ticks as physical
                // drying. Older stains may still be moved by new foot contact;
                // the simulation coasts only when disturbed, then idles.
                if (new_seed || pool.fade_started_ms.is_none())
                    && (new_seed || slot.coast_ticks > 0 || motion.is_some() || new_trails || new_stamps
                        || (pool.liquid.is_some() && scene.time_ms.saturating_sub(pool.last_ink_ms) < 650))
                {
                    let delta = previous.map_or(FIRST_TICK_SECONDS, |last| {
                        f64::from(scene.time_ms.saturating_sub(last).clamp(0, 33)) / 1000.0
                    });
                    // Upload only the new ink's rect plus the rect inked last
                    // time (now zero), instead of clearing/uploading 512².
                    let mut drawn = None;
                    let upload = if need_ink && slot.field.step_due(delta) {
                        let atlas = gpu.atlas.as_ref().filter(|_| pool.liquid.is_none());
                        drawn = ink::fill(&mut gpu.scratch, pool, atlas, atlas_seed,
                            slot.trail_count, slot.stamp_count, slot.smear_count);
                        let rect = ink::union(drawn, slot.ink_rect);
                        if let Some(rect) = rect { ink::take(&mut gpu.scratch, rect, &mut gpu.upload); }
                        rect
                    } else { None };
                    let ink_input = upload.map(|[x0, y0, x1, y1]| jka_ninja::BloodInk {
                        bytes: &gpu.upload, origin: [x0, y0], size: [x1 - x0, y1 - y0],
                    });
                    if slot.field.encode(
                        &self.queue, { let (pass, open) = (&mut pass, &mut open); move || pass.get_or_insert_with(open) }, delta,
                        motion.map_or(&[][..], |(_, motions)| motions.as_slice()),
                        ink_input,
                        atlas_seed || !pool.seeded_impact,
                    )? {
                        if upload.is_some() { slot.ink_rect = drawn; }
                        slot.seeded = true;
                        slot.trail_count = pool.trail.len();
                        slot.stamp_count = pool.stamps.len();
                        slot.smear_count = pool.smears.len();
                        if let Some((time, _)) = motion.filter(|_| !new_seed) {
                            slot.motion_ms = Some(*time);
                            slot.coast_ticks = gpu.desc.coast_ticks;
                        }
                        if new_trails || new_stamps { slot.coast_ticks = slot.coast_ticks.max(SEED_TICKS); }
                        slot.coast_ticks = slot.coast_ticks.saturating_sub(1);
                    }
                }
                let outputs = slot.field.outputs();
                let Some((grid, density)) = outputs.velocity_density else {
                    continue;
                };
                let render_vector =
                    |v: [f32; 3]| Vec3::from_array(crate::scene::render_position(v));
                let centre = render_vector(pool.origin);
                let wetness = 1.0 - (scene.time_ms.saturating_sub(pool.last_ink_ms).max(0) as f32
                    / 10_000.0).clamp(0.0, 1.0);
                let liquid = pool.liquid.map_or([0.0; 4], |liquid| [
                    (scene.time_ms.saturating_sub(pool.birth_ms).max(0) as f32 / liquid.lifetime_ms()).min(1.0),
                    liquid.spread(), 0.0, 0.0,
                ]);
                let cloud_radius = (7.0 + 16.0 * liquid[0].sqrt()) * (0.75 + pool.seed.point_size_cm / 85.0);
                let cloud_height = 0.7 * cloud_radius;
                // Surface meshes reach half the field to each side and up to 6 units (and the 0.15 lift) off its plane.
                let half = if slot.mesh.is_none() { Vec3::new(cloud_radius, cloud_height, cloud_radius) } else {
                    let [w, h, _] = gpu.desc.extent_cm.map(|cm| 0.5 * cm / crate::ninja_fire_debug::CM_PER_MAP_UNIT);
                    render_vector(pool.tangent.to_array()).abs() * w + render_vector(pool.bitangent.to_array()).abs() * h
                        + Vec3::splat(7.0)
                };
                slot.distance2 = camera.position.distance_squared(centre);
                if !super::lighting::local_shadows::aabb_intersects_clip_frustum(
                    (centre - half).to_array(), (centre + half).to_array(), view_proj) { continue; }
                slot.visible = true;
                slot.grid = grid;
                if slot.groups[grid].is_none() {
                    let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
                    let memory = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                    let group = liquid_group(&self.device, &gpu.layout, &slot.uniform, density, &gpu.sampler);
                    resolve_scopes(memory, validation)?;
                    slot.groups[grid] = Some(group);
                }
                let lighting = light_grid
                    .and_then(|g| super::sample_entity_classic_light(g, pool.origin, relight))
                    .unwrap_or_default();
                let u = BloodUniform {
                    view_proj: view_proj.to_cols_array_2d(),
                    tangent: render_vector(pool.tangent.to_array())
                        // Overgrowth world decals dry linearly for ten seconds.
                        .extend(wetness)
                        .to_array(),
                    bitangent: render_vector(pool.bitangent.to_array())
                        .extend(0.0)
                        .to_array(),
                    eye: camera.position.extend(0.0).to_array(),
                    ambient: (Vec3::from_array(lighting.ambient) / 255.0)
                        .extend(0.0)
                        .to_array(),
                    directed: (Vec3::from_array(lighting.directed) / 255.0)
                        .extend(0.0)
                        .to_array(),
                    direction: Vec3::from_array(lighting.direction).extend(0.0).to_array(),
                    pigment: Vec3::from_array(blood_pigment(wetness)).extend(pool.opacity(scene.time_ms)).to_array(),
                    liquid,
                    cloud_centre: centre.extend(pool.cloud_top.unwrap_or(centre.y + cloud_height + 2.0)).to_array(),
                    cloud_shape: [cloud_radius, cloud_height,
                        crate::ninja_fire_debug::CM_PER_MAP_UNIT / gpu.desc.extent_cm[0],
                        crate::ninja_fire_debug::CM_PER_MAP_UNIT / gpu.desc.extent_cm[1]],
                    sun_directed: (Vec3::from_array(lighting.sun_directed) / 255.0).extend(0.0).to_array(),
                    sun_direction: Vec3::from_array(lighting.sun_direction).extend(0.0).to_array(),
                };
                self.queue
                    .write_buffer(&slot.uniform, 0, bytemuck::bytes_of(&u));
            }
            gpu.request_grow(&self.device, missing);
            gpu.slots
                .sort_unstable_by(|a, b| b.distance2.total_cmp(&a.distance2));
            Ok(())
        })();
        if let Err(error) = result {
            log::warn!("[NINJA BLOOD] disabled until reset ({error})");
            self.ninja_blood.gpu = None;
            self.ninja_blood.failed = Some(error);
        }
    }
}

fn resolve_scopes(
    memory: wgpu::ErrorScopeGuard,
    validation: wgpu::ErrorScopeGuard,
) -> Result<(), String> {
    let m = jka_river::river_ninja::checked_scope(memory);
    let v = jka_river::river_ninja::checked_scope(validation);
    v.and(m)
}
impl BloodGpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, base: &Path, game: Option<&Path>,
        targets: Targets, cancel: &AtomicBool) -> Result<Self, String> {
        let check_cancel = || if cancel.load(Ordering::Relaxed) { Err("blood preparation cancelled".to_string()) } else { Ok(()) };
        check_cancel()?;
        let desc = jka_ninja::blood_desc().ok_or("private blood solver not included")?;
        // No material fallback. Check before loading textures/allocating.
        let material =
            jka_ninja::blood_material_slang().ok_or("UE blood material helpers are not included")?;
        let specs = jka_ninja::blood_input_images().ok_or("private blood images not included")?;
        let mut search = super::AssetSearchPath::open_game(
            base,
            game,
        )
        .map_err(|e| e.to_string())?;
        let mut decoded = Vec::with_capacity(BLOOD_SIM_IMAGES);
        for spec in specs {
            check_cancel()?;
            decoded.push(super::textures::decode_ninja_fluid_image(&mut search, spec)?);
        }
        let atlas = ink::InkMasks::load(&mut search);
        check_cancel()?;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let images = std::array::from_fn(|i| {
            super::textures::upload_texture(device, queue, &decoded[i])
        });
        let (sampler, layout, pipeline_layout) = liquid_layout(device);
        let shader = SlangSource::new(&format!("{}\n{material}", slang_file!("effects/blood_surface")));
        let mut pipelines = Vec::with_capacity(2);
        for format in [targets.0, targets.1] {
            let target = (format, targets.2, targets.3);
            if pipelines.iter().any(|(t, _, _)| *t == target) { continue; }
            pipelines.push((target,
                blood_pipeline(device, &pipeline_layout, &shader, target, false),
                blood_pipeline(device, &pipeline_layout, &shader, target, true)));
        }
        resolve_scopes(memory, validation)?;
        let mut slots = Vec::with_capacity(crate::ninja_blood::MAX_GPU_POOLS);
        for high_quality in [false, true] {
            for i in 0..WARM_FIELDS_PER_QUALITY {
                check_cancel()?;
                let seed = jka_ninja::BloodSeed { point_size_cm: 48.0, variation: i as u64 + 1,
                    direction_uv: [0.0; 2], high_quality };
                slots.push(BloodDraw::idle(device, &images, seed)?);
            }
        }
        let ink_bytes = (jka_ninja::BLOOD_INK_RES as usize).pow(2);
        Ok(Self {
            pipelines, active_pipeline: None, layout, sampler, images, atlas,
            scratch: vec![0; ink_bytes], upload: Vec::with_capacity(ink_bytes), desc, slots,
            grow: None, grow_failed: false,
        })
    }

    fn poll_grow(&mut self) {
        let Some(job) = self.grow.as_ref() else { return; };
        match job.rx.try_recv() {
            Ok(Ok(mut slots)) => {
                self.grow = None;
                self.slots.append(&mut slots);
                debug_assert!(self.slots.len() <= crate::ninja_blood::MAX_GPU_POOLS);
            }
            Ok(Err(error)) => {
                self.grow = None;
                self.grow_failed = true;
                log::warn!("[NINJA BLOOD] additional field preparation failed: {error}");
            }
            Err(TryRecvError::Disconnected) => {
                self.grow = None;
                self.grow_failed = true;
                log::warn!("[NINJA BLOOD] field preparation worker disconnected");
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn request_grow(&mut self, device: &wgpu::Device, missing: [usize; 2]) {
        let count = missing[0] + missing[1];
        if count == 0 || self.grow.is_some() || self.grow_failed { return; }
        // A missing pool has already consumed every idle matching slot.
        // At the existing scene cap only idle fields of the other quality
        // may be evicted; never retire an active pool to grow the reserve.
        let cap = crate::ninja_blood::MAX_GPU_POOLS;
        while self.slots.len() + count > cap {
            let Some(i) = self.slots.iter().position(|s| s.id.is_none()) else { break; };
            self.slots.swap_remove(i);
        }
        let available = cap.saturating_sub(self.slots.len());
        let missing = [missing[0].min(available), missing[1].min(available.saturating_sub(missing[0]))];
        if missing == [0, 0] { return; }
        let images = self.images.clone();
        let device = device.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new().name("ninja-blood-fields".into()).spawn(move || {
            let result = (|| -> Result<Vec<BloodDraw>, String> {
                let mut slots = Vec::with_capacity(missing[0] + missing[1]);
                for (quality, count) in missing.into_iter().enumerate() {
                    for i in 0..count {
                        if worker_cancel.load(Ordering::Relaxed) { return Err("field preparation cancelled".into()); }
                        let seed = jka_ninja::BloodSeed { point_size_cm: 48.0, variation: i as u64 + 1,
                            direction_uv: [0.0; 2], high_quality: quality != 0 };
                        slots.push(BloodDraw::idle(&device, &images, seed)?);
                    }
                }
                Ok(slots)
            })();
            if !worker_cancel.load(Ordering::Relaxed) { let _ = tx.send(result); }
        });
        match spawned {
            Ok(_) => self.grow = Some(BloodJob { cancel, rx }),
            Err(error) => {
                self.grow_failed = true;
                log::warn!("[NINJA BLOOD] cannot start field preparation: {error}");
            }
        }
    }

}

fn liquid_layout(device: &wgpu::Device) -> (wgpu::Sampler, wgpu::BindGroupLayout, wgpu::PipelineLayout) {
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Submerged cloud clamp"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let sample = || wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Blood and underwater clouds"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<BloodUniform>() as u64,
                    ),
                },
                count: None,
            },
            entry(1, sample()),
            entry(
                2,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Blood and underwater clouds"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    (sampler, layout, pipeline_layout)
}

fn liquid_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniform: &wgpu::Buffer,
    density: &wgpu::TextureView, sampler: &wgpu::Sampler) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Liquid density"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(density),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn blood_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout,
    shader: &SlangSource, target: Target, cloud: bool) -> wgpu::RenderPipeline {
    let surface_layout = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<BloodVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
    })];
    let (vertex, fragment) = if cloud { ("blood_cloud_vertex", "blood_cloud_fragment") } else { ("blood_vertex", "blood_fragment") };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if cloud { "Submerged cloud" } else { "Ninja Blood1 translucent surface" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader.vertex(device, vertex),
            entry_point: Some(vertex),
            buffers: if cloud { &[] } else { &surface_layout },
            compilation_options: Default::default(),
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: cloud.then_some(wgpu::Face::Front),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: target.2,
            depth_write_enabled: Some(false),
            depth_compare: Some(super::camera_depth_compare()),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: target.1,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader.fragment(device, fragment),
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target.0,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
impl BloodDraw {
    fn idle(device: &wgpu::Device, images: &[GpuImage; BLOOD_SIM_IMAGES], seed: jka_ninja::BloodSeed) -> Result<Self, String> {
        let field = BloodField::new(device, images.each_ref().map(|image| &image.view), seed)?;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja blood placement and light"),
            size: std::mem::size_of::<BloodUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spare_mesh = Some(Self::mesh_buffer(device, WARM_MESH_BYTES));
        resolve_scopes(memory, validation)?;
        Ok(Self { id: None, field, uniform, groups: [None, None], grid: 0, visible: false, mesh: None, spare_mesh,
            last_ms: None, motion_ms: None, coast_ticks: SEED_TICKS, seeded: false,
            trail_count: 0, stamp_count: 0, smear_count: 0, ink_rect: None, distance2: 0.0 })
    }

    fn mesh_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Reusable projected blood surface"), size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn assign(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pool: &BloodPool) {
        if let Some((buffer, _)) = self.mesh.take() { self.spare_mesh = Some(buffer); }
        if !pool.vertices.is_empty() {
            let bytes: &[u8] = bytemuck::cast_slice(&pool.vertices);
            let size = bytes.len() as u64;
            let buffer = self.spare_mesh.take().filter(|b| b.size() >= size)
                .unwrap_or_else(|| Self::mesh_buffer(device, size.next_power_of_two().max(WARM_MESH_BYTES)));
            queue.write_buffer(&buffer, 0, bytes);
            self.mesh = Some((buffer, pool.vertices.len() as u32));
        }
        self.id = Some(pool.id);
        self.last_ms = None;
        self.motion_ms = None;
        self.coast_ticks = SEED_TICKS;
        self.seeded = false;
        self.trail_count = 0;
        self.stamp_count = 0;
        self.smear_count = 0;
        // Keep ink_rect: the next ink upload zeros the previous rectangle. The groups too: same buffer and grids.
        self.visible = false;
    }
}
