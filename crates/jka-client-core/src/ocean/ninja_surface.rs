//! The Fluid Ninja ocean (`ninja_ocean::Surface`) on the map's promoted pools: one material over the
//! whole sea, on a camera-centred clipmap pruned to each pool's footprint and the camera's PVS.
use super::{ninja_ocean, ninja_vortex, OceanGpu, OceanMasks, OceanPvsTileMask, OceanSlotMask, OCEAN_MAX_SURFACES,
    OCEAN_UNITS_PER_METER};
use super::native_surface::{surface_camera, water_copy_top_row};
use blue_water_gpu::{
    clipmap::{PruneSegmentCache, PruneSource, SurfaceClipmap},
    geometry::{Clipmap, OceanVertex},
    ninja_surface::{SurfaceBindings, SurfaceLayouts, SurfaceParams},
    reflection_tiles::ReflectionTiles,
    scene_copy::SceneCopy,
    surface_inputs::SurfaceBoundary,
};
use bytemuck::Zeroable;

const SURFACE_JOB: &str = "ninja-ocean-surface";
const VORTEX_JOB: &str = "ninja-vortex";
/// Coast draws its WPO (a 100 m window of 19.5 cm cells) on the clipmap: 128 x 9 gives 0.25 m cells
/// within 16 m, 0.5 m to 32 m and 1 m to 64 m. Ocean2's broad waves need no more than 64 x 6.
const COAST_MESH: (u32, usize) = (128, 9);
const OCEAN2_MESH: (u32, usize) = (64, 6);
/// Coast swash runs past the authored water brushes (often a staircase under the sand): cells within
/// this many map units of the footprint stay in the mesh, and `ninja_coast_contains`
/// (ninja_coast_surface.wgsl) admits fragments there by the captured bed's run-up band.
const COAST_ADMISSION_MARGIN: f32 = 400.0;
const REFLECTION_STEPS: u32 = 16;
const REFLECTION_REACH_M: f32 = 400.0;
/// Bound (m) on how far the sim moves the sea off its plane.
const SIM_LIFT_M: f32 = 8.1;
/// Pruning reads frames snapped to this (m) and pads every test by it, so one prune stays valid over a
/// ~16 m move instead of being rebuilt each time the finest lattice snaps.
const PRUNE_QUANTUM_M: f32 = 16.0;
/// Clipmap ring stride where nothing displaces the sea.
const FLAT_RING_STEP: u8 = 16;
/// The same where the ring meets the far plane. The vertex stage draws a vertex past it along its line of
/// sight just inside it, so its triangle no longer lies on the plane: the smaller the triangle, the less
/// its pattern and depth shift.
const FAR_RING_STEP: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Config {
    target: (u32, u32, u32, wgpu::TextureFormat),
    /// `r_ninjaOceanPreset`: Coast (`Water_Dense_Sea`), else Ocean2 (`Water_Sparse_Sea_Ship`).
    coast: bool,
    ssr: bool,
}

impl Config {
    fn new(target: (u32, u32, u32, wgpu::TextureFormat), settings: &super::OceanSettings) -> Self {
        Self { target, coast: settings.ninja_preset != 0, ssr: settings.ninja_ssr() }
    }

    fn admission_margin(self) -> f32 { if self.coast { COAST_ADMISSION_MARGIN } else { 0.0 } }

    fn job(self) -> crate::pipeline_jobs::PipelineJobKey {
        crate::pipeline_jobs::PipelineJobKey::new(SURFACE_JOB, 0, crate::pipeline_jobs::hash_config(&self))
    }
}

/// Changes only when the snapped lattice, the levels drawn or the visible-water tiles change.
#[derive(Clone, PartialEq, Eq)]
struct PruneKey {
    centres: [[u32; 2]; 10],
    first: usize,
    outer: usize,
    steps: [u8; 10],
    horizon: bool,
    sky_extension: bool,
    /// `SkyExtension::open`: no cell is dry.
    open: bool,
    pvs: Option<OceanPvsTileMask>,
    /// The `OceanMasks` allocation the footprint came from.
    masks: usize,
    /// Nothing displaces the pool and all of it is nearer than the far plane: `SurfaceClipmap::flat_mesh`.
    flat: bool,
}

/// Everything one pool's prune reads, owned so it can run off the render thread.
struct PruneJob {
    source: PruneSource,
    surface: super::OceanSurface,
    masks: std::sync::Arc<OceanMasks>,
    index: usize,
    extension: Option<super::sky_extend::SkyExtension>,
    frames: [[f32; 4]; 10],
    margin: f32,
    context: u64,
    key: PruneKey,
}

struct PruneResult {
    indices: Vec<u32>,
    cache: PruneSegmentCache,
    key: PruneKey,
}

impl PruneJob {
    fn run(self, mut cache: PruneSegmentCache) -> PruneResult {
        let Self { source, surface, masks, index, extension, frames, margin, context, key } = self;
        let (indices, _) = source.prune(&mut cache, context, key.first, key.outer, &key.steps, key.horizon,
            &frames, PRUNE_QUANTUM_M, |lo, hi| super::promoted_ocean_cell_may_contain(
                surface, &masks, Some(index), key.pvs.as_ref(), extension.as_ref(),
                lo.map(|v| v * OCEAN_UNITS_PER_METER - margin), hi.map(|v| v * OCEAN_UNITS_PER_METER + margin)));
        PruneResult { indices, cache, key }
    }
}

/// A pool's drawn indices, over the clipmap's vertices or (flat pools) its own.
struct Mesh {
    indices: wgpu::Buffer,
    index_capacity: usize,
    count: u32,
    vertices: Option<wgpu::Buffer>,
    key: Option<PruneKey>,
    /// Per-level prune memo; `None` while a worker owns it.
    cache: Option<PruneSegmentCache>,
    /// Background prune. The current indices keep drawing until it lands.
    job: Option<std::sync::mpsc::Receiver<PruneResult>>,
}

impl Mesh {
    fn index_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja ocean pruned pool indices"),
            size: (capacity * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn new(device: &wgpu::Device, capacity: usize) -> Self {
        Self { indices: Self::index_buffer(device, capacity), index_capacity: capacity, count: 0, vertices: None,
            key: None, cache: Some(PruneSegmentCache::default()), job: None }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, indices: &[u32], key: PruneKey) {
        if indices.len() > self.index_capacity {
            self.index_capacity = indices.len().next_power_of_two();
            self.indices = Self::index_buffer(device, self.index_capacity);
        }
        if !indices.is_empty() { queue.write_buffer(&self.indices, 0, bytemuck::cast_slice(indices)); }
        self.count = indices.len() as u32;
        self.key = Some(key);
    }

    fn apply(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, result: PruneResult) {
        self.write(device, queue, &result.indices, result.key);
        self.vertices = None;
        self.cache = Some(result.cache);
    }

    fn apply_flat(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, vertices: &[OceanVertex], indices: &[u32],
        key: PruneKey) {
        self.write(device, queue, indices, key);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja ocean flat pool vertices"),
            size: (vertices.len().max(1) * std::mem::size_of::<OceanVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !vertices.is_empty() { queue.write_buffer(&buffer, 0, bytemuck::cast_slice(vertices)); }
        self.vertices = Some(buffer);
    }

    /// Bring the mesh to `key`; `prune` builds the job for it. The first prune runs here, as there is
    /// nothing to keep drawing; later ones run on a worker while the padded old indices draw.
    fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: &PruneKey,
        flat: impl FnOnce() -> (Vec<OceanVertex>, Vec<u32>), prune: impl FnOnce() -> PruneJob) {
        use std::sync::mpsc::TryRecvError;
        match self.job.as_ref().map(|job| job.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Ok(result)) => {
                self.job = None;
                if key.flat { self.cache = Some(result.cache); } else { self.apply(device, queue, result); }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.job = None;
                self.cache = Some(PruneSegmentCache::default());
            }
        }
        if self.key.as_ref() == Some(key) { return; }
        if key.flat {
            let (vertices, indices) = flat();
            self.apply_flat(device, queue, &vertices, &indices, key.clone());
            return;
        }
        if self.job.is_some() { return; }
        let (job, cache) = (prune(), self.cache.take().unwrap_or_default());
        match crate::asset_jobs::pool().filter(|_| self.key.is_some()) {
            // A full queue drops the job; its closed channel retries next frame with a fresh cache.
            Some(pool) => {
                let (sender, receiver) = std::sync::mpsc::channel();
                pool.submit_task(crate::asset_jobs::AssetPriority::High, move || {
                    let _ = sender.send(job.run(cache));
                });
                self.job = Some(receiver);
            }
            None => self.apply(device, queue, job.run(cache)),
        }
    }
}

struct Slot {
    bindings: SurfaceBindings,
    mesh: Mesh,
    ready: bool,
    /// Drawn to the horizon, also where the pool's own footprint is out of view.
    horizon: bool,
    /// The eye is deeper below the sea than the underwater cull distance: the water hides the whole
    /// surface, so its colour passes skip it. The sim still runs.
    absorbed: bool,
}

impl Slot {
    fn drawn(&self, admitted: OceanSlotMask, index: usize) -> bool {
        self.ready && !self.absorbed && self.mesh.count > 0 && (admitted >> index & 1 != 0 || self.horizon)
    }
}

/// One frame's inputs to `NinjaSurface::prepare`.
pub(super) struct Frame<'a> {
    pub camera: &'a crate::camera::Camera,
    pub jitter: [f32; 2],
    pub dt: f32,
    pub index: u32,
    pub wireframe: bool,
    pub pvs: &'a [Option<OceanPvsTileMask>; OCEAN_MAX_SURFACES],
    pub sky_pvs: OceanSlotMask,
    pub camera_water_surface: f32,
    pub sky: super::SkyInput<'a>,
    pub volumes: &'a super::optics::Uniform,
    pub fog: Option<([f32; 4], [f32; 4])>,
    pub actors: &'a [jka_river::river_ninja::ActorSample],
    pub vortices: &'a [jka_movement::SailingVortex],
}

pub(super) struct NinjaSurface {
    config: Config,
    layouts: SurfaceLayouts,
    clipmap: SurfaceClipmap,
    pub(super) scene: SceneCopy,
    /// First screen row the scene copy must cover (0: all), `water_copy_top_row`.
    copy_top: u32,
    /// Where `scene` holds anything a reflected ray can hit; only with traced reflections.
    tiles: Option<ReflectionTiles>,
    /// The sky atlas the slots bind; `None`: the flat ambient.
    sky_view: Option<wgpu::TextureView>,
    ninja: ninja_ocean::Surface,
    /// Whirlpool funnels (`r_ninjaVortex`): compiled once the map has a vortex over this sea.
    vortex_pipeline: Option<Result<ninja_vortex::Pipeline, String>>,
    vortex: ninja_vortex::State,
    vortex_wanted: bool,
    slots: [Option<Slot>; OCEAN_MAX_SURFACES],
}

impl NinjaSurface {
    fn build(device: &wgpu::Device, queue: &wgpu::Queue, config: Config) -> Result<Self, String> {
        let (width, height, samples, format) = config.target;
        let layouts = SurfaceLayouts::new(device);
        let ninja = ninja_ocean::Surface::new(config.coast, device, queue, &layouts, format, samples,
            REFLECTION_STEPS, config.ssr)?;
        let (segments, levels) = if config.coast { COAST_MESH } else { OCEAN2_MESH };
        let scene = SceneCopy::new(device, width, height, samples);
        let tiles = config.ssr.then(|| ReflectionTiles::new(device, &scene.depth, (width, height)));
        Ok(Self {
            config, layouts, clipmap: SurfaceClipmap::new(device, segments, levels), scene, copy_top: 0, tiles,
            sky_view: None, ninja, vortex_pipeline: None, vortex: Default::default(), vortex_wanted: false,
            slots: std::array::from_fn(|_| None),
        })
    }

    fn ensure_vortex(&mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager, device: &wgpu::Device) {
        if !self.vortex_wanted || self.vortex_pipeline.is_some() { return; }
        let (host, coast) = match &self.ninja {
            ninja_ocean::Surface::Ocean2(r) => (r.draw_layout.clone(), false),
            ninja_ocean::Surface::Coast(r) => (r.draw_layout.clone(), true),
        };
        let key = crate::pipeline_jobs::PipelineJobKey::new(VORTEX_JOB, 0, crate::pipeline_jobs::hash_config(&host));
        if let Some(result) = jobs.take_ready::<Result<ninja_vortex::Pipeline, String>>(key) {
            if let Err(error) = &result { eprintln!("[OCEAN NINJA] whirlpool funnel unavailable: {error}"); }
            self.vortex_pipeline = Some(result);
        } else if !jobs.is_compiling(key) && !jobs.is_failed(key) {
            let [camera, surface, environment] = self.layouts.groups().map(Clone::clone);
            let (_, _, samples, format) = self.config.target;
            let (device, ssr) = (device.clone(), self.config.ssr);
            jobs.request(key, "Ninja whirlpool funnel", move || ninja_vortex::Pipeline::new(&device,
                &[camera, surface, environment, host], coast, (format, samples, REFLECTION_STEPS, ssr)));
        }
    }

    pub(super) fn set_terrain_source(&mut self, source: Option<&std::sync::Arc<super::coast_bed::Source>>,
        settings: &super::OceanSettings) {
        self.ninja.set_terrain_source(source, settings.ninja_coast_debug, settings.ninja_coast_dump,
            settings.ninja_optimized);
    }

    /// Identity of the field pool `index` draws, once it does.
    pub(super) fn eye_source(&self, index: usize) -> Option<&wgpu::Buffer> {
        self.slots.get(index)?.as_ref().filter(|slot| slot.ready)?;
        self.ninja.eye_source(index)
    }

    /// Solve the drawn surface's height over `eye` (render space) into `result` (`EyeWaveProbe`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_eye(&self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        index: usize, eye: [f32; 3], time: f32, result: &wgpu::Buffer, params: Option<&wgpu::Buffer>) -> bool {
        self.ninja.encode_eye(device, queue, encoder, index, eye.map(|v| v / OCEAN_UNITS_PER_METER), time, result, params)
    }

    fn prepare(&mut self, ocean: &OceanGpu, device: &wgpu::Device, queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder, frame: Frame<'_>,
        load: impl FnOnce(bool) -> Result<ninja_ocean::Assets, String>,
        vortex_load: impl FnOnce() -> Result<ninja_vortex::Assets, String>) {
        let Frame { camera, vortices, sky, .. } = frame;
        let (width, height, ..) = self.config.target;
        let eye = camera.position;
        self.ninja.begin(device, ocean.elapsed, frame.actors, frame.wireframe, load);
        let grade_changed = self.layouts.grade != ocean.water_grade;
        if grade_changed { self.layouts.grade = ocean.water_grade.clone(); }
        let sky_view = sky.shown.then(|| sky.environment.view.clone());
        let sky_changed = self.sky_view != sky_view;
        self.sky_view = sky_view;
        // Coast without traced reflections samples the scene copy only through its own water pixels
        // (and their small refraction offsets): from above every pool, nothing above the horizon.
        let highest = ocean.promoted_surfaces.iter().map(|s| s.descriptor.surface.plane_height)
            .fold(f32::NEG_INFINITY, f32::max);
        self.copy_top = if self.config.coast && !self.config.ssr && eye.y - highest > 3.0 * OCEAN_UNITS_PER_METER {
            water_copy_top_row(camera, width, height)
        } else { 0 };
        for slot in self.slots.iter_mut().flatten() { slot.ready = false; }

        // Each whirlpool belongs to one pool: that pool's sea is cut around it, its funnel drawn after it.
        self.vortex_wanted = ocean.settings.ninja_vortex && !vortices.is_empty();
        self.vortex.clear_pools();
        let vortex_live = self.vortex_wanted && matches!(self.vortex_pipeline, Some(Ok(_)))
            && self.vortex.ready(device, queue, vortex_load);
        let vortex_owners = if vortex_live {
            let pools: Vec<ninja_vortex::PoolFootprint> = ocean.promoted_surfaces.iter()
                .filter(|promoted| promoted.descriptor.index < OCEAN_MAX_SURFACES)
                .map(|promoted| {
                    let surface = promoted.descriptor.surface;
                    (promoted.descriptor.index, surface.plane_height, surface.minimum, surface.maximum)
                }).collect();
            ninja_vortex::owners(vortices, &pools, &ocean.masks)
        } else { Vec::new() };
        let mut vortex_drawn = false;

        // Past this the water has absorbed everything: the culling distance, as world geometry uses.
        let absorbed = match ocean.settings.underwater_cull_distance() {
            distance if distance > 0.0 => distance,
            _ => ocean.settings.optics.absorption_distance() * 2.0 * super::optics::MIN_CULL_MULTIPLE,
        };
        // The reflection tiles' floor: the first drawn pool's camera and plane, and the lowest sea.
        let mut tile_floor: Option<([[f32; 4]; 4], f32, f32)> = None;
        let map = self.clipmap.clipmap();
        for promoted in &ocean.promoted_surfaces {
            let index = promoted.descriptor.index;
            if index >= OCEAN_MAX_SURFACES { continue; }
            let source = promoted.descriptor.surface;
            // Continued under the sky only where the camera's BSP cluster sees that sky.
            let extension = ocean.sky_extend.region(index, frame.sky_pvs);
            if !OceanGpu::native_pool_visible(frame.pvs[index], extension.is_some()) { continue; }
            let point = [eye.x, eye.z];
            let centre_units = if extension.is_some() { point } else {
                ocean.masks.closest_point(index, point).unwrap_or([
                    point[0].clamp(source.minimum[0], source.maximum[0]),
                    point[1].clamp(source.minimum[1], source.maximum[1]),
                ])
            };
            let centre = centre_units.map(|v| f64::from(v / OCEAN_UNITS_PER_METER));
            let standoff = if extension.is_some() { (eye.y - source.plane_height).abs() } else {
                super::promoted_footprint_distance(eye.to_array(), source, &ocean.masks, index)
            } / OCEAN_UNITS_PER_METER;
            let radius = if extension.is_some() {
                // The coverage radius is measured from the pool's own snapped centre.
                let snapped = ocean.promoted_centres[index].unwrap_or(centre_units);
                ocean.promoted_far_radii[index].unwrap_or(camera.far_distance())
                    + (snapped[0] - centre_units[0]).hypot(snapped[1] - centre_units[1])
            } else {
                (0..2).flat_map(|axis| [source.minimum[axis] - centre_units[axis], source.maximum[axis] - centre_units[axis]])
                    .map(f32::abs).fold(0.0, f32::max)
            } / OCEAN_UNITS_PER_METER;
            let new_slot = self.slots[index].is_none();
            let slot = self.slots[index].get_or_insert_with(|| Slot {
                bindings: SurfaceBindings::new(device, &self.layouts),
                mesh: Mesh::new(device, self.clipmap.prune_source().capacity()),
                ready: false, horizon: false, absorbed: false,
            });
            if sky_changed || new_slot || grade_changed {
                if sky.shown {
                    slot.bindings.set_sky_environment(device, &self.layouts, &sky.environment.view,
                        &sky.environment.sampler, &sky.environment.uniforms);
                } else {
                    slot.bindings.use_ambient_atlas(device, &self.layouts);
                }
            }
            slot.bindings.set_inputs(device, &self.layouts, &self.scene.color, &self.scene.depth,
                self.tiles.as_ref().map(ReflectionTiles::table), ocean.sky_admission.as_ref().map(|(view, _)| view));
            if !sky.shown {
                slot.bindings.write_sun(queue, sky.light.direction.to_array(), sky.light.color.to_array(), sky.light.intensity);
            }
            let ambient = ocean.environment.sky_ambient;
            slot.bindings.write_ambient(queue, [ambient[0], ambient[1], ambient[2]]);

            let vortex_items = if vortex_live {
                ninja_vortex::pool_items(vortices, &vortex_owners, index,
                    [eye.x / OCEAN_UNITS_PER_METER, eye.z / OCEAN_UNITS_PER_METER])
            } else { [[0.0; 4]; ninja_vortex::MAX_PER_POOL] };
            let mut boundary = SurfaceBoundary::zeroed();
            boundary.bounds = [source.minimum[0], source.minimum[1], source.maximum[0], source.maximum[1]];
            boundary.sky_plane[0] = source.plane_height;
            if let Some((_, uv)) = &ocean.sky_admission { boundary.sky_uv = *uv; }
            boundary.scale = [OCEAN_UNITS_PER_METER, 0.75, 0.0, 1.0];
            boundary.depth = [(frame.volumes.surface_bottom(source) - source.plane_height) / OCEAN_UNITS_PER_METER, 1.0, 0.0, 0.0];
            let first = ocean.masks.ranges[index][0] as usize * 2;
            let count = ocean.masks.ranges[index][1] as usize;
            assert!(count <= 256 && first + count * 2 <= ocean.masks.triangles.len());
            boundary.counts = [count as u32, 0, 0, 3];
            boundary.tiles = ocean.masks.tiles[index];
            boundary.triangles[..count * 2].copy_from_slice(&ocean.masks.triangles[first..first + count * 2]);
            boundary.prepare_candidates();
            if let Some(sky) = extension {
                boundary.counts[1] = sky.count as u32;
                boundary.sky = sky.segments;
                boundary.shelf = sky.shelf;
                // lake.slang `jka_water_contains`: 2 is water everywhere.
                if sky.open { boundary.counts[3] = 2; }
            } else if let Some(visible) = frame.pvs[index] {
                boundary.counts[2] = 1;
                for (target, values) in boundary.pvs.iter_mut().zip(visible.chunks_exact(4)) {
                    target.copy_from_slice(values);
                }
            }
            boundary.vortex = ninja_vortex::holes(&vortex_items);
            slot.bindings.write_boundary(queue, &boundary);

            let view = surface_camera(camera, source.plane_height, width, height, frame.jitter, ocean.elapsed, frame.dt, frame.index);
            slot.bindings.write_camera(queue, &view);
            let mut params = SurfaceParams::new(&self.clipmap, centre, f64::from(standoff));
            if let Some((color_depth, fog)) = frame.fog {
                params.fog_color = color_depth;
                params.fog_color[3] /= OCEAN_UNITS_PER_METER;
                params.fog = [fog[0], fog[1], 0.0, 0.0];
            }
            params.reflections = [
                if ocean.settings.reflections.off() { -1.0 } else if self.config.ssr { 1.0 } else { 0.0 },
                REFLECTION_REACH_M, 0.0, 0.0,
            ];
            slot.bindings.write_params(queue, &params);

            let trough = source.plane_height - SIM_LIFT_M * OCEAN_UNITS_PER_METER;
            tile_floor = Some(match tile_floor {
                None => (view.inverse_view_projection, source.plane_height, trough),
                Some((matrix, plane, lowest)) => (matrix, plane, lowest.min(trough)),
            });
            slot.horizon = extension.is_some() && ocean.sky_extend.infinite;
            slot.absorbed = frame.camera_water_surface > crate::renderer::NO_WATER_SURFACE && trough - eye.y > absorbed;

            // The mesh. Outside the sim's window nothing moves the Coast sea, so its rings coarsen there.
            let first = map.detail(f64::from(standoff)).first;
            let frames: [[f32; 4]; 10] = params.frames.map(|frame| {
                if frame[2] * 2.0 >= PRUNE_QUANTUM_M { return frame; }
                let snap = |v: f32| (v / PRUNE_QUANTUM_M).round() * PRUNE_QUANTUM_M;
                [snap(frame[0]), snap(frame[1]), frame[2], frame[3]]
            });
            let still = !self.ninja.sim_displaces(index);
            let reach = if still { Some(0.0) } else { self.config.coast.then_some(f64::from(super::ninja_coast::EXTENT_M)) };
            let far = camera.far_distance();
            let corner = |axis: usize, at: f32| (source.minimum[axis] - at).abs().max((source.maximum[axis] - at).abs());
            let farthest = glam::Vec3::new(corner(0, eye.x), eye.y - source.plane_height, corner(1, eye.z)).length()
                + PRUNE_QUANTUM_M * OCEAN_UNITS_PER_METER * 2.0;
            let key = PruneKey {
                centres: frames.map(|frame| [frame[0].to_bits(), frame[1].to_bits()]),
                first,
                // Snapping displaces the outer frame by up to one cell.
                outer: self.clipmap.outer_level_for_radius(f64::from(radius) * 1.05 + 1.0).max(first),
                steps: ring_steps(map, reach, f64::from(far / OCEAN_UNITS_PER_METER)),
                horizon: slot.horizon,
                sky_extension: extension.is_some(),
                open: extension.is_some_and(|sky| sky.open),
                pvs: if extension.is_none() { frame.pvs[index] } else { None },
                masks: std::sync::Arc::as_ptr(&ocean.masks) as usize,
                flat: still && extension.is_none() && farthest < far * 0.99,
            };
            let margin = self.config.admission_margin();
            slot.mesh.update(device, queue, &key,
                || {
                    let bounds = [source.minimum[0], source.minimum[1], source.maximum[0], source.maximum[1]]
                        .map(|v| v / OCEAN_UNITS_PER_METER);
                    self.clipmap.flat_mesh(&frames, bounds, PRUNE_QUANTUM_M + margin / OCEAN_UNITS_PER_METER)
                },
                || {
                    // Only levels whose snapped frame moved are pruned again; the cell test is keyed by
                    // everything else it reads.
                    use std::hash::{Hash, Hasher};
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    (index, key.pvs, key.sky_extension, key.masks).hash(&mut hasher);
                    format!("{source:?}{extension:?}").hash(&mut hasher);
                    PruneJob { source: self.clipmap.prune_source().clone(), surface: source, masks: ocean.masks.clone(),
                        index, extension, frames, margin, context: hasher.finish(), key: key.clone() }
                });

            let [x, y, z, _] = view.position_time;
            self.ninja.prepare(device, queue, encoder, index, centre.map(|v| v as f32), source.plane_height, [x, y, z],
                ocean.elapsed, &ocean.masks);
            if let (true, Some(Ok(pipeline))) = (vortex_items[0][2] > 0.0, self.vortex_pipeline.as_ref()) {
                self.vortex.prepare_pool(device, queue, pipeline, index, &vortex_items, map.cell(first) as f32);
                vortex_drawn = true;
            }
            slot.ready = self.ninja.group(index).is_some();
        }
        // The twister sim runs only while a funnel is drawn.
        if !vortex_drawn {
            self.vortex.idle();
        } else if !self.vortex.step(queue, encoder, ocean.elapsed) {
            self.vortex.clear_pools();
        }
        if let Some(tiles) = self.tiles.as_ref() {
            // Only while the eye is above the floor (see `reflection_tiles`); otherwise every surface is marked.
            tiles.set_floor(queue, tile_floor.filter(|&(_, _, lowest)| eye.y >= lowest)
                .map(|(matrix, plane, lowest)| (matrix, (lowest - plane) / OCEAN_UNITS_PER_METER)));
        }
    }

    /// Pools whose field exists, drawn this frame or not. A pool joining restarts a capture sweep.
    pub(super) fn field_mask(&self) -> OceanSlotMask {
        (0..self.slots.len()).filter(|&index| self.ninja.group(index).is_some()).fold(0, |mask, index| mask | 1 << index)
    }

    /// Pools that draw in place of their authored water.
    pub(super) fn owners(&self) -> OceanSlotMask {
        self.slots.iter().enumerate()
            .filter(|(_, slot)| slot.as_ref().is_some_and(|slot| slot.ready && slot.mesh.count != 0))
            .fold(0, |mask, (index, _)| mask | 1 << index)
    }

    pub(super) fn triangles(&self, index: usize) -> Option<u64> {
        let slot = self.slots.get(index)?.as_ref().filter(|slot| slot.ready)?;
        Some(u64::from(slot.mesh.count) / 3)
    }

    pub(super) fn capture_scene(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView) {
        self.scene.capture_rows(device, encoder, color, depth, self.copy_top);
        if let Some(tiles) = self.tiles.as_ref() { tiles.encode(encoder); }
    }

    fn wet_slots(&self) -> impl Iterator<Item = (&Slot, &wgpu::BindGroup)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            let slot = slot.as_ref().filter(|slot| slot.ready && self.ninja.wet_visible(index))?;
            Some((slot, self.ninja.group(index)?))
        })
    }

    /// `draw_wet_receivers` has something to draw.
    pub(super) fn wet_receivers_active(&self) -> bool {
        self.ninja.wet().is_some() && self.wet_slots().next().is_some()
    }

    /// The scene's landscape MF_WetMapFunction: sand darkens and turns glossy where the sim's wet map has been.
    pub(super) fn draw_wet_receivers(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView) {
        let Some(wet) = self.ninja.wet().filter(|_| self.wet_receivers_active()) else { return; };
        self.scene.capture(device, encoder, color, depth);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Ninja coast wet-map receiver"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        crate::renderer::tile_probe_scissor_surface(&mut pass);
        pass.set_pipeline(wet);
        for (slot, group) in self.wet_slots() {
            Self::bind(&mut pass, slot, group);
            pass.draw(0..3, 0..1);
        }
    }

    fn bind<'a>(pass: &mut wgpu::RenderPass<'a>, slot: &'a Slot, group: &'a wgpu::BindGroup) {
        pass.set_bind_group(0, &slot.bindings.camera_group, &[]);
        pass.set_bind_group(1, &slot.bindings.surface_group, &[]);
        pass.set_bind_group(2, &slot.bindings.environment_group, &[]);
        pass.set_bind_group(3, group, &[]);
    }

    fn draw_mesh<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, slot: &'a Slot) {
        pass.set_vertex_buffer(0, slot.mesh.vertices.as_ref().unwrap_or(self.clipmap.vertices()).slice(..));
        pass.set_index_buffer(slot.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..slot.mesh.count, 0, 0..1);
    }

    fn drawn_slots(&self, admitted: OceanSlotMask) -> impl Iterator<Item = (usize, &Slot, &wgpu::BindGroup)> {
        self.slots.iter().enumerate().filter_map(move |(index, slot)| {
            Some((index, slot.as_ref().filter(|slot| slot.drawn(admitted, index))?, self.ninja.group(index)?))
        })
    }

    pub(super) fn draw_wireframe<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: OceanSlotMask) {
        let Some(pipeline) = self.ninja.wire() else { return; };
        pass.set_pipeline(pipeline);
        for (_, slot, group) in self.drawn_slots(admitted) {
            Self::bind(pass, slot, group);
            self.draw_mesh(pass, slot);
        }
    }

    /// Returns the pools drawn, those drawn only for their horizon, and the latter's triangles.
    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: OceanSlotMask) -> (u32, u32, u64) {
        let (mut drawn, mut horizon_only, mut horizon_triangles) = (0, 0, 0);
        for (index, slot, group) in self.drawn_slots(admitted) {
            if admitted >> index & 1 == 0 {
                horizon_only += 1;
                horizon_triangles += u64::from(slot.mesh.count) / 3;
            }
            pass.set_pipeline(self.ninja.pipeline());
            Self::bind(pass, slot, group);
            self.draw_mesh(pass, slot);
            // Whirlpool funnels in this pool's cut.
            if let Some(Ok(pipeline)) = self.vortex_pipeline.as_ref() {
                self.vortex.draw(pass, pipeline, group, index);
            }
            // Coast whitewater sprites over this pool's surface.
            if let Some((pipeline, group, args)) = self.ninja.whitewater(index) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(3, group, &[]);
                pass.draw_indirect(args, super::ninja_coast_whitewater::DRAW_ARGS);
            }
            drawn += 1;
        }
        (drawn, horizon_only, horizon_triangles)
    }
}

/// Clipmap ring strides: full, but `FLAT_RING_STEP` for rings that begin past `reach` metres from the
/// centre, where nothing displaces them, and at most `FAR_RING_STEP` where a ring meets the far plane
/// `far` metres off. Seams keep every vertex, so the coarser rings stay watertight.
fn ring_steps(map: Clipmap, reach: Option<f64>, far: f64) -> [u8; 10] {
    std::array::from_fn(|level| {
        let flat = reach.is_some_and(|reach| level < map.levels && map.half(level) * 0.5 >= reach);
        // The ring's corners reach half x sqrt 2.
        if !flat { 1 } else if map.half(level) * 1.5 > far { FAR_RING_STEP } else { FLAT_RING_STEP }
    })
}

impl OceanGpu {
    fn ninja_config(&self, target: (u32, u32, u32, wgpu::TextureFormat)) -> Config {
        Config::new(target, &self.settings)
    }

    pub(super) fn ninja_ready(&self, target: (u32, u32, u32, wgpu::TextureFormat)) -> bool {
        self.ninja.as_ref().is_some_and(|ninja| ninja.config == self.ninja_config(target))
    }

    /// The Ninja ocean is selected but could not be built (as without its private provider).
    pub(super) fn ninja_unavailable(&self) -> bool {
        self.settings.backend == 2 && self.ninja.is_none() && self.ninja_failed.is_some()
    }

    /// Compile the Ninja ocean on a pipeline worker. Until it is live, and if it fails, the authored
    /// water stays.
    pub(super) fn ensure_ninja(&mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager, device: &wgpu::Device,
        queue: &wgpu::Queue, target: (u32, u32, u32, wgpu::TextureFormat)) -> bool {
        let config = self.ninja_config(target);
        if let Some(ninja) = self.ninja.as_mut().filter(|ninja| ninja.config == config) {
            ninja.ensure_vortex(jobs, device);
            return true;
        }
        if self.ninja.take().is_some() { jobs.cancel_slot(VORTEX_JOB, 0); }
        if self.ninja_failed == Some(config) { return false; }
        match jobs.take_ready::<Result<NinjaSurface, String>>(config.job()) {
            Some(Ok(surface)) => {
                self.ninja = Some(surface);
                self.ninja_failed = None;
                rverbose!(1, "[ENVIRONMENT READY] Ninja ocean activated {config:?}");
                return true;
            }
            Some(Err(error)) => {
                eprintln!("[OCEAN NINJA] unavailable, keeping authored water: {error}");
                self.ninja_failed = Some(config);
            }
            None if jobs.is_failed(config.job()) => self.ninja_failed = Some(config),
            None => self.request_ninja(jobs, device, queue, target),
        }
        false
    }

    pub(super) fn request_ninja(&self, jobs: &mut crate::pipeline_jobs::PipelineJobManager, device: &wgpu::Device,
        queue: &wgpu::Queue, target: (u32, u32, u32, wgpu::TextureFormat)) {
        let config = self.ninja_config(target);
        if self.ninja_ready(target) || self.ninja_failed == Some(config) || jobs.is_compiling(config.job()) { return; }
        let (device, queue) = (device.clone(), queue.clone());
        jobs.request(config.job(), "Ninja ocean", move || NinjaSurface::build(&device, &queue, config));
    }

    pub(super) fn cancel_ninja(&mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager) {
        jobs.cancel_slot(SURFACE_JOB, 0);
        jobs.cancel_slot(VORTEX_JOB, 0);
        self.ninja = None;
        self.ninja_failed = None;
    }

    pub(super) fn prepare_ninja(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        frame: Frame<'_>, load: impl FnOnce(bool) -> Result<ninja_ocean::Assets, String>,
        vortex_load: impl FnOnce() -> Result<ninja_vortex::Assets, String>) {
        if self.promoted_surfaces.is_empty() { return; }
        let Some(mut ninja) = self.ninja.take() else { return; };
        ninja.prepare(self, device, queue, encoder, frame, load, vortex_load);
        self.ninja = Some(ninja);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_coarsen_only_past_the_sim_window() {
        let map = Clipmap::new(COAST_MESH.0, COAST_MESH.1);
        let steps = ring_steps(map, Some(100.0), 866.0);
        for level in 0..map.levels {
            assert_eq!(steps[level] == 1, map.half(level) * 0.5 < 100.0);
            assert_eq!(steps[level] == FAR_RING_STEP, map.half(level) * 1.5 > 866.0);
        }
        assert_eq!(ring_steps(map, None, 866.0), [1; 10]);
    }
}
