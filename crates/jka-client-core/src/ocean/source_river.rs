//! `r_rivers 1`: map rivers as Source water that runs along the flow their shader paints, without a simulation.
//! `scene/river_promotion/flow.rs` makes the sheets, blue-water-gpu's lake_river.slang moves them: per river this
//! only counts how far the water has run.
use super::{room_light::{self, RoomLight}, OceanSettings, SkyInput, WaterReflections, OCEAN_UNITS_PER_METER};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::scene::{ClassicEntityLightGrid, EntityLightGridStamp};
use blue_water_gpu::{
    lakes::{LakeBindings, LakePipeline, LakeUniforms},
    scene_copy::{SceneCopy, SceneCopyPipelines},
    surface_inputs::SurfaceBoundary,
    under_mirror,
};
use bytemuck::Zeroable;
use jka_render_core::source_water::SourceWater;
use jka_river::river_promotion::{FlowSheet, Plan};
use std::sync::Arc;

/// Radians per metre of the wave trains (lake_river.slang RIVER_WAVE).
const WAVES: [f64; 3] = [1.904, 1.122, 0.668_42];
/// Waves run a little ahead of the water that carries them.
const WAVE_SPEED: f64 = 1.15;
/// Painted speed (m/s) that gives ripples and waves their full size.
const FULL_SPEED: f32 = 1.5;
/// A sheet that falls less than this (map units) reflects as one plane.
const LEVEL: f32 = 4.0;

/// `r_rivers` and what the Source rivers look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverSettings {
    /// r_rivers: `scene::river_promotion` VANILLA, NINJA or SOURCE. On map reload.
    pub mode: u8,
    /// r_riverDetection: 0 conservative, 1 aggressive, 2 preview. On map reload.
    pub detection: u8,
    /// r_riverWaves: height in metres of the waves a Source river carries along. 0 is flat.
    pub waves: f32,
    /// r_riverFoam: how much foam a Source river carries along. 0 off.
    pub foam: f32,
    /// r_riverMovers: moving brush models stir a simulated river.
    pub movers: bool,
}
impl Default for RiverSettings {
    fn default() -> Self { Self { mode: 0, detection: 0, waves: 0.07, foam: 1.0, movers: true } }
}
impl RiverSettings {
    pub const MAX_WAVES: f32 = 0.5;

    pub fn sanitize(self) -> Self {
        let defaults = Self::default();
        let bounded = |v: f32, default: f32, high: f32| if v.is_finite() { v.clamp(0.0, high) } else { default };
        Self {
            mode: self.mode.min(2),
            detection: self.detection.min(2),
            waves: bounded(self.waves, defaults.waves, Self::MAX_WAVES),
            foam: bounded(self.foam, defaults.foam, 2.0),
            movers: self.movers,
        }
    }
}

struct Programs {
    config: (u32, wgpu::TextureFormat),
    water: LakePipeline,
    scene: SceneCopyPipelines,
    noise: wgpu::TextureView,
    /// Fills the foam's texture, until `update` submits it.
    foam: Option<wgpu::CommandBuffer>,
}

struct River {
    id: u64,
    sheet: Arc<FlowSheet>,
    water: Option<SourceWater>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bindings: Option<LakeBindings>,
    room: Option<RoomLight>,
    /// Metres the water has run, and the radians of each wave train.
    run: f64,
    phase: [f64; 3],
    /// It replaces the authored water this frame.
    active: bool,
    /// In view and its uniforms written.
    ready: bool,
}

/// What the bindings hold besides the scene copies and the room light.
#[derive(Clone, PartialEq)]
struct Bound {
    normal: wgpu::TextureView,
    source_normal: Option<wgpu::TextureView>,
    roof: wgpu::TextureView,
    sky_share: wgpu::TextureView,
}

/// The sky, its grade and the sea haze of the environment group.
#[derive(Clone, PartialEq)]
struct Sky {
    atlas: wgpu::TextureView,
    lut: wgpu::TextureView,
    haze: Option<wgpu::TextureView>,
}

/// What one frame gives the rivers.
pub struct Frame<'a> {
    pub camera: &'a crate::camera::Camera,
    /// Whether a box (map units) can be seen.
    pub in_view: &'a dyn Fn([f32; 3], [f32; 3]) -> bool,
    pub size: (u32, u32),
    pub jitter: [f32; 2],
    pub time: f32,
    pub delta: f32,
    pub index: u32,
    pub sky: SkyInput<'a>,
    pub settings: &'a OceanSettings,
    /// The map shader gives the water its colour and clarity (r_riverSourceHints).
    pub source_hints: bool,
    pub normal: &'a wgpu::TextureView,
    pub source_normal: Option<wgpu::TextureView>,
    /// `RainSystem::sky_admission`.
    pub roof: (wgpu::TextureView, [f32; 4]),
    /// `RainSystem::sky_share`.
    pub sky_share: wgpu::TextureView,
    /// As `OceanGpu::set_water_grade`.
    pub lut: &'a wgpu::TextureView,
    pub grade: Option<([[f32; 4]; 14], f32, f32)>,
    pub haze: Option<&'a (wgpu::TextureView, [f32; 108])>,
}

#[derive(Default)]
pub struct SourceRivers {
    rivers: Vec<River>,
    programs: Option<Programs>,
    scene: Option<SceneCopy>,
    bound: Option<Bound>,
    environment: Option<(Sky, wgpu::BindGroup)>,
    /// Lit by the map's baked light: its light grid and whether no sky shows.
    rooms: Option<(Option<EntityLightGridStamp>, bool)>,
    /// The map has no sun.
    sunless: bool,
    drawable: bool,
}

impl SourceRivers {
    pub fn is_empty(&self) -> bool { self.rivers.is_empty() }
    pub fn clear(&mut self) { *self = Self { programs: self.programs.take(), ..Self::default() }; }
    pub fn contains(&self, id: u64) -> bool { self.rivers.iter().any(|r| r.id == id) }
    pub fn retain(&mut self, mut keep: impl FnMut(u64) -> bool) { self.rivers.retain(|r| keep(r.id)); }
    /// Their pipelines are there: they can take the authored water's place.
    pub fn drawable(&self) -> bool { self.drawable }
    /// They are lit by their rooms: the map has no sun.
    pub fn lit_by_rooms(&self) -> bool { self.sunless && !self.rivers.is_empty() }
    pub fn set_active(&mut self, active: impl Fn(u64) -> bool) {
        for river in &mut self.rivers { river.active = active(river.id); }
    }
    /// The box of their water in map units, where the sun lights it.
    pub fn sun_bounds(&self) -> Option<[glam::Vec3; 2]> {
        if !self.drawable { return None; }
        self.rivers.iter().filter(|r| r.room.is_none())
            .map(|r| [glam::Vec3::from_array(r.sheet.minimum), glam::Vec3::from_array(r.sheet.maximum)])
            .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
    }
    /// What keeps the sun off them. Each frame, before `prepare`.
    pub fn set_sun_shadow(&mut self, queue: &wgpu::Queue, shadow: Option<&blue_water_gpu::lakes::SunShadow>) {
        if self.programs.as_mut().is_some_and(|programs| programs.water.set_sun_shadow(queue, shadow)) { self.bound = None; }
    }
    /// Something to draw this frame.
    pub fn visible(&self) -> bool { self.drawable && self.rivers.iter().any(|r| r.active && r.ready) }

    /// The map's water of the river `eye` is in, or is at most `over` above.
    pub fn water_at(&self, eye: glam::Vec3, over: f32) -> Option<SourceWater> {
        self.rivers.iter().find(|r| {
            let (low, high) = (r.sheet.minimum, r.sheet.maximum);
            r.active && eye.y <= high[1] + over && [0, 2].iter().all(|&k| (low[k]..=high[k]).contains(&eye[k]))
        })?.water
    }

    pub fn install(&mut self, device: &wgpu::Device, plan: &Plan, sheet: &Arc<FlowSheet>) {
        use wgpu::util::DeviceExt;
        let buffer = |label, contents: &[u8], usage| device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        self.rivers.push(River {
            id: plan.id,
            water: plan.source_water,
            vertices: buffer("source river sheet", bytemuck::cast_slice(&sheet.vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer("source river indices", bytemuck::cast_slice(&sheet.indices), wgpu::BufferUsages::INDEX),
            sheet: Arc::clone(sheet),
            bindings: None,
            room: None,
            run: 0.0,
            phase: [0.0; 3],
            active: false,
            ready: false,
        });
        // The new river has no room light yet.
        self.rooms = None;
    }

    /// Each frame, before the world picks what it draws. `wanted`: this frame can show them.
    pub fn update(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue,
        config: (u32, wgpu::TextureFormat), wanted: bool) {
        for river in &mut self.rivers { river.ready = false; }
        self.drawable = false;
        if self.rivers.is_empty() { return; }
        if self.programs.as_ref().is_none_or(|p| p.config != config) {
            let key = PipelineJobKey::new("source-river", 0, hash_config(&config));
            let Some(mut programs) = jobs.take_ready::<Programs>(key) else {
                let (device, queue) = (device.clone(), queue.clone());
                jobs.request(key, "rivers", move || Programs::build(&device, &queue, config));
                return;
            };
            queue.submit(programs.foam.take());
            self.programs = Some(programs);
            self.scene = None;
            self.environment = None;
        }
        self.drawable = wanted;
    }

    /// As `OceanGpu::set_room_light`, with the sky's mean colour where the grid has no light. `baked`: the rivers take
    /// the map's baked light, also under an open sky.
    pub fn set_room_light(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, sunless: bool, baked: bool, enclosed: bool,
        grid: Option<&ClassicEntityLightGrid>, fallback: [f32; 3]) {
        if self.rivers.is_empty() { return; }
        self.sunless = sunless;
        let rooms = baked.then(|| (grid.map(ClassicEntityLightGrid::ambient_stamp), enclosed));
        if self.rooms == rooms && self.rivers.iter().all(|r| r.room.is_some() == baked) { return; }
        for river in &mut self.rivers {
            river.bindings = None;
            river.room = baked.then(|| {
                let (low, high) = (river.sheet.minimum, river.sheet.maximum);
                let levels = levels(&river.sheet);
                room_light::bake(device, queue, grid, [low[0], low[2]], [high[0], high[2]], enclosed, fallback,
                    |at| levels.get(&cell(at)).copied())
            });
        }
        self.rooms = rooms;
    }

    /// Runs the water on and writes what the rivers in view need, after the frame's sky.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: Frame<'_>) {
        let delta = f64::from(if frame.delta.is_finite() { frame.delta.max(0.0) } else { 0.0 });
        for river in &mut self.rivers {
            let way = f64::from(river.sheet.speed) * delta;
            river.run += way;
            for (phase, wave) in river.phase.iter_mut().zip(WAVES) {
                *phase = (*phase + way * WAVE_SPEED * wave) % std::f64::consts::TAU;
            }
        }
        let Some(programs) = self.programs.as_mut().filter(|_| self.drawable) else { return };
        let (width, height) = frame.size;
        let look = frame.settings.river.sanitize();
        let reach = look.waves * 1.5 * OCEAN_UNITS_PER_METER;
        let eye = frame.camera.position.to_array();
        let distance = |s: &FlowSheet| (0..3).map(|k| (s.minimum[k] - eye[k]).max(eye[k] - s.maximum[k]).max(0.0).powi(2)).sum::<f32>();
        let mut shown: Vec<&mut River> = self.rivers.iter_mut().filter(|r| {
            let (mut low, mut high) = (r.sheet.minimum, r.sheet.maximum);
            low[1] -= reach;
            high[1] += reach;
            r.active && (frame.in_view)(low, high)
        }).collect();
        if shown.is_empty() { return; }
        shown.sort_by(|a, b| distance(&a.sheet).total_cmp(&distance(&b.sheet)));

        let reflections = frame.settings.reflections;
        let scene = match &mut self.scene {
            Some(scene) if (scene.key.0, scene.key.1) == frame.size => scene,
            slot => {
                self.bound = None;
                slot.insert(SceneCopy::with_pipelines(device, width, height, programs.scene.clone()))
            }
        };
        if scene.set_mirror_divisor(device, reflections.divisor()) { self.bound = None; }
        let bound = Bound { normal: frame.normal.clone(), source_normal: frame.source_normal, roof: frame.roof.0, sky_share: frame.sky_share };
        let rebind = self.bound.as_ref() != Some(&bound);

        let haze = frame.haze.filter(|_| !self.sunless);
        let sky = Sky { atlas: frame.sky.environment.view.clone(), lut: frame.lut.clone(), haze: haze.map(|(view, _)| view.clone()) };
        queue.write_buffer(&programs.water.haze_params, 0, bytemuck::cast_slice(haze.map_or(&[0.0; 108], |(_, params)| params)));
        let mut grade = [[0.0f32; 4]; 15];
        if let Some((columns, mode, exposure)) = frame.grade {
            grade[0] = [mode, exposure, 0.0, 0.0];
            grade[1..].copy_from_slice(&columns);
        }
        programs.water.grade.write(queue, &grade);
        if self.environment.as_ref().is_none_or(|(old, _)| *old != sky) {
            programs.water.grade.lut = sky.lut.clone();
            let environment = frame.sky.environment;
            let group = programs.water.environment(device, &environment.view, &environment.sampler, &environment.uniforms, sky.haze.as_ref());
            self.environment = Some((sky, group));
        }

        // Below full resolution the nearest river's reflections are traced once, off its plane.
        let mut mirror = None;
        for river in shown {
            let sheet = &river.sheet;
            if rebind || river.bindings.is_none() {
                river.bindings = Some(programs.water.bindings(device, &scene.color, &scene.depth, scene.mirror.as_ref(), None,
                    Some(&programs.noise), None, Some(&bound.normal), bound.source_normal.as_ref(), None, Some(&bound.roof), Some(&bound.sky_share), None,
                    river.room.as_ref().map(|room| &room.view), None, None));
            }
            let Some(bindings) = river.bindings.as_ref() else { continue };
            let camera = super::native_surface::surface_camera(frame.camera, sheet.plane, width, height, frame.jitter,
                frame.time, frame.delta, frame.index);
            queue.write_buffer(&bindings.camera, 0, bytemuck::bytes_of(&camera));

            let traced = reflections.half_res_ssr() && mirror.is_none() && eye[1] > sheet.plane
                && sheet.maximum[1] - sheet.minimum[1] < LEVEL;
            if traced { mirror = Some(camera); }
            let mut uniforms = LakeUniforms::new(false, &frame.sky.light);
            uniforms.underwater = [1.0, 0.0, 0.0, 1.0];
            uniforms.room = river.room.as_ref().map_or([0.0; 4], |room| room.rect);
            uniforms.appearance[1] = 1.0;
            uniforms.transmission = [0.0, 0.026, 0.0, 0.0];
            uniforms.tint[3] = reflections.strength;
            uniforms.reflection[1] = match reflections.mode {
                WaterReflections::OFF => -1.0,
                WaterReflections::SKY | WaterReflections::MAP => 0.0,
                // There is no planar capture or cubemap of a river.
                _ => if traced { 3.0 } else { 1.0 },
            };
            let (absorption, scattering) = super::tidewater::fresh_medium(frame.settings,
                super::tidewater::source_medium(frame.settings, river.water.filter(|_| frame.source_hints), false));
            uniforms.fresh_absorption[..3].copy_from_slice(&absorption);
            uniforms.fresh_backscatter[..3].copy_from_slice(&scattering);
            let pace = sheet.speed / FULL_SPEED;
            uniforms.river = [look.waves * pace.clamp(0.5, 1.5), look.foam, pace.clamp(0.7, 1.5), river.run as f32];
            for (to, from) in uniforms.river_phase.iter_mut().zip(river.phase) { *to = from as f32; }
            queue.write_buffer(&bindings.uniforms, 0, bytemuck::bytes_of(&uniforms));

            let mut boundary = SurfaceBoundary::zeroed();
            boundary.bounds = [sheet.minimum[0], sheet.minimum[2], sheet.maximum[0], sheet.maximum[2]];
            boundary.scale[0] = OCEAN_UNITS_PER_METER;
            // The mesh is the footprint (lake.slang `jka_water_contains`).
            boundary.counts[3] = 2;
            boundary.sky_plane[0] = sheet.plane;
            boundary.sky_uv = frame.roof.1;
            queue.write_buffer(&bindings.boundary, 0, bytemuck::bytes_of(&boundary));
            river.ready = true;
        }
        if let Some(target) = scene.mirror.as_mut() { target.prepare(device, queue, mirror.as_ref(), under_mirror::TOP_SIDE, None); }
        if rebind {
            // Rivers out of view take the new views when they come back.
            for river in self.rivers.iter_mut().filter(|r| !r.ready) { river.bindings = None; }
            self.bound = Some(bound);
        }
    }

    /// The scene the water refracts and reflects, between two passes.
    pub fn capture(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView, depth: &wgpu::TextureView) {
        let Some(scene) = &self.scene else { return };
        scene.capture(device, encoder, color, depth);
        if let Some(mirror) = &scene.mirror { mirror.encode(encoder); }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, wireframe: bool) {
        let (Some(programs), Some((_, environment))) = (&self.programs, &self.environment) else { return };
        let lines = programs.water.wireframe.as_ref().filter(|_| wireframe);
        for pipeline in std::iter::once(&programs.water.pipeline).chain(lines) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(2, environment, &[]);
            for river in self.rivers.iter().filter(|r| r.active && r.ready) {
                let Some(bindings) = &river.bindings else { continue };
                pass.set_bind_group(0, &bindings.camera_group, &[]);
                pass.set_bind_group(1, &bindings.material, &[]);
                pass.set_vertex_buffer(0, river.vertices.slice(..));
                pass.set_index_buffer(river.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..river.sheet.indices.len() as u32, 0, 0..1);
            }
        }
    }
}

impl Programs {
    fn build(device: &wgpu::Device, queue: &wgpu::Queue, config: (u32, wgpu::TextureFormat)) -> Self {
        let (samples, format) = config;
        let mut water = LakePipeline::river(device, format, samples);
        // The foam of the sea's whitecaps (lake_river.slang river_foam). Without it the texture is black: no foam.
        let foam = super::tidewater::foam_pattern(device)
            .map_err(|error| eprintln!("[RIVER] no foam on Source rivers: {error}")).ok()
            .map(|(view, commands)| { water.wind_foam = view; commands });
        Self {
            config,
            water,
            scene: SceneCopyPipelines::with_mirror(device, samples, format),
            noise: LakePipeline::noise(device, queue, &super::lake_noise::lake_noise(), 128),
            foam,
        }
    }
}

fn cell(at: [f32; 2]) -> [i32; 2] { at.map(|v| (v / 64.0).floor() as i32) }

/// The sheet's height (map units) by 64-unit cells.
fn levels(sheet: &FlowSheet) -> std::collections::HashMap<[i32; 2], f32> {
    let mut cells = std::collections::HashMap::<[i32; 2], f32>::new();
    for v in &sheet.vertices {
        let [x, y, z] = v.position.map(|c| c * OCEAN_UNITS_PER_METER);
        let level = cells.entry(cell([x, z])).or_insert(f32::NEG_INFINITY);
        *level = level.max(y + sheet.plane);
    }
    cells
}
