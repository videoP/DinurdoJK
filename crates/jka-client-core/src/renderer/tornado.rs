//! Draws the tornado (`crate::tornado`) and the storm cloud it hangs from: marched in full on every frame at half
//! the screen's size each way (tornado_march.slang), then laid over the scene (tornado.slang). Lit by the sky and
//! sun the water has, and graded with them. The fast path marches through bakes of the storm and its light
//! (tornado_bake.slang), made over and over a few slices a frame, that turn and rise with it and take over from one
//! another; they hold nothing of the view. On land Fluid Ninja's vortex smoke (`jka_ninja::TornadoSmoke`) whirls over
//! the ground into its foot, marched with the storm, and pieces it carries (tornado_debris.slang) fly round it as solid
//! boxes. Nothing exists on the GPU without a tornado.
use super::Renderer;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use crate::thunderstorm::FLASH_SOURCES;
use crate::tornado::{noise_plane, noise_volume, TornadoFrame, TornadoGround, GROUND_SIDE, NOISE_SIZE, PLANE_SIZE, RISE, SPIN};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::Arc;

const JOB: &str = "tornado";
/// Pixels of the scene in one of the picture, each way.
const SCALE: u32 = 2;
/// Metres the axis leans at the cloud base.
const LEAN: f32 = 100.0;
/// Metres the top drifts and the column winds to each side as designed.
const WANDER: f32 = 240.0;
const BEND: f32 = 120.0;
/// Texels of a bake: around, outward and up, and the sides of the deck's.
const STORM: [u32; 3] = [256, 96, 224];
const DECK: u32 = 768;
const BAKES: usize = 3;
const PICTURE: [wgpu::TextureFormat; 3] = [wgpu::TextureFormat::Rgba16Float, wgpu::TextureFormat::Rgba16Float,
    wgpu::TextureFormat::Rg16Float];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MarchParams {
    inverse_view_projection: [[f32; 4]; 4],
    eye_world: [f32; 4],
    eye: [f32; 4],
    target: [f32; 4],
    lean: [f32; 4],
    bend: [f32; 4],
    wander: [f32; 4],
    look: [f32; 4],
    look2: [f32; 4],
    pose: [f32; 4],
    to_sun: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    tint: [f32; 4],
    noise_at: [f32; 4],
    atlas: [f32; 4],
    ground: [f32; 4],
    land: [f32; 4],
    bake: [f32; 4],
    shots: [[f32; 4]; 2],
    smoke: [f32; 4],
    debris: [f32; 4],
    view_projection: [[f32; 4]; 4],
    flash_at: [[f32; 4]; FLASH_SOURCES],
    flash_color: [[f32; 4]; FLASH_SOURCES],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    inverse_view_projection: [[f32; 4]; 4],
    eye_world: [f32; 4],
    target: [f32; 4],
    picture: [f32; 4],
}

/// `tornado_sea.slang`: points on the water around a waterspout's foot.
const SEA_POINTS: usize = 16;

/// Density of the smoke where the field and its material have all of theirs, and how fast the field's clock goes against
/// the storm's: at its own it would turn three times as fast as the funnel.
const SMOKE_DENSITY: f32 = 1.66;
const SMOKE_PACE: f64 = 0.35;
/// Pieces at `r_tornadoDebris 1`.
const DEBRIS: f32 = 2600.0;

/// Color format and samples of the scene.
type Key = (wgpu::TextureFormat, u32);
/// The fast path, and the smoke.
type Paths = (bool, bool);

/// The light it stands in, as the water has it.
pub(in crate::renderer) struct Light {
    pub(in crate::renderer) to_sun: Vec3,
    /// Illuminance.
    pub(in crate::renderer) sun: Vec3,
    /// Radiance from above, where there is no atlas.
    pub(in crate::renderer) sky: Vec3,
    /// The relit sky's CubeUV atlas with its texel size and largest level.
    pub(in crate::renderer) atlas: Option<(wgpu::TextureView, [f32; 3])>,
    /// `DjkWaterGrade`, all zero for none.
    pub(in crate::renderer) grade: [[f32; 4]; 15],
}

/// The view the tornado is drawn in.
pub(in crate::renderer) struct TornadoView<'a> {
    pub size: [u32; 2],
    pub view_projection: Mat4,
    pub eye: Vec3,
    pub lightning: Option<&'a crate::thunderstorm::StormFrame>,
}

#[derive(Default)]
pub(in crate::renderer) struct Tornado {
    scene: Option<TornadoFrame>,
    light: Option<Light>,
    gpu: Option<Gpu>,
    failed: Option<(Key, Paths)>,
    /// Where the smoke's textures are read from.
    assets: Option<(PathBuf, Option<PathBuf>)>,
    compiling: bool,
    /// The storm's own time and the game's when it was last advanced.
    time: f64,
    clock: Option<f64>,
}

struct Gpu {
    key: Key,
    paths: Paths,
    fast: Option<Fast>,
    /// With the foot when it was last stepped.
    smoke: Option<(jka_ninja::TornadoSmoke, Option<Vec3>)>,
    debris: Debris,
    ground: wgpu::Texture,
    /// What `ground` holds.
    surveyed: Option<Arc<TornadoGround>>,
    noise: [wgpu::TextureView; 2],
    march: Pass,
    composite: Pass,
    /// Keeps the color of the sea about a waterspout's foot in `sea_color`, one texel.
    sea: Pass,
    sea_color: wgpu::TextureView,
    grade: wgpu::Buffer,
    grade_lut: wgpu::TextureView,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    picture: Option<Picture>,
}

/// The fast path's bakes: one is shown fading into the next, the third is being made.
struct Fast {
    storms: [wgpu::TextureView; BAKES],
    decks: wgpu::TextureView,
    pipelines: [wgpu::ComputePipeline; 2],
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    turning: wgpu::Sampler,
    cycle: Option<Cycle>,
}

struct Cycle {
    /// Of which storm.
    seed: u32,
    direction: f32,
    newer: usize,
    older: usize,
    /// The storm's time each bake shows it at: when the bake counts most.
    shown: [f64; BAKES],
    /// Progress in game time, independent of how fast the funnel spins.
    phase: f64,
    hz: u8,
    /// Slices and rows of the next one made so far.
    done: [u32; 2],
}

/// Slices and rows to make now, of which bake and for what time.
struct Work { bake: usize, at: f64, slices: std::ops::Range<u32>, rows: std::ops::Range<u32> }

impl Fast {
    /// The part of the next bake that is due, and how far the newer one has taken over.
    fn advance(&mut self, scene: &TornadoFrame, time: f64, passed: f64) -> (Work, f32) {
        let rate = scene.quality.bake_hz();
        let cycle = match &mut self.cycle {
            Some(cycle) if cycle.seed == scene.seed && cycle.direction == scene.direction => cycle,
            other => {
                // An old baked pipeline can still be drawing while realtime compiles.
                let hz = rate.unwrap_or(4);
                let period = scene.speed() / f64::from(hz);
                *other = Some(Cycle { seed: scene.seed, direction: scene.direction, newer: 0, older: 0,
                    shown: [time, time + 2.0 * period, 0.0], phase: 0.0, hz, done: [0; 2] });
                return (Work { bake: 0, at: time, slices: 0..STORM[2], rows: 0..DECK }, 1.0);
            }
        };
        let next = (cycle.newer + 1) % BAKES;
        cycle.phase += passed * f64::from(cycle.hz);
        let share = cycle.phase.min(1.0);
        let due = [STORM[2], DECK].map(|all| (f64::from(all) * share).ceil() as u32);
        let work = Work { bake: next, at: cycle.shown[next], slices: cycle.done[0]..due[0].max(cycle.done[0]), rows: cycle.done[1]..due[1].max(cycle.done[1]) };
        cycle.done = [work.slices.end, work.rows.end];
        if share < 1.0 { return (work, share as f32); }
        (cycle.older, cycle.newer, cycle.done) = (cycle.newer, next, [0; 2]);
        // Finish the in-flight bake at its original rate. Carry sub-frame overshoot
        // into the next one so frame rounding doesn't slow the requested cadence.
        let hz = rate.unwrap_or(cycle.hz);
        cycle.phase = if hz == cycle.hz { cycle.phase.fract() } else { 0.0 };
        cycle.hz = hz;
        cycle.shown[(next + 1) % BAKES] = time + (2.0 - cycle.phase) * scene.speed() / f64::from(hz);
        (work, cycle.phase as f32)
    }
}

/// The pieces it carries, with what they were bound to.
struct Debris { pipeline: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout }

struct Pass { pipeline: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout, params: wgpu::Buffer }

struct Picture {
    size: [u32; 2],
    views: [wgpu::TextureView; 3],
    /// What the groups were made for.
    depth: wgpu::TextureView,
    color: wgpu::TextureView,
    atlas: Option<wgpu::TextureView>,
    /// One, or with bakes one for each that can be the newer.
    march: Vec<wgpu::BindGroup>,
    bake: Vec<wgpu::BindGroup>,
    composite: wgpu::BindGroup,
    sea: wgpu::BindGroup,
    debris: wgpu::BindGroup,
}

impl Renderer {
    pub(in crate::renderer) fn set_tornado_scene(&mut self, scene: Option<TornadoFrame>) {
        self.tornado.scene = scene;
    }

    /// Ahead of the scene's passes: builds the pipelines and reads the light the tornado stands in.
    pub(in crate::renderer) fn prepare_tornado(&mut self, key: Key) {
        let light = self.tornado.scene.as_ref().map(|scene| self.tornado_light(scene.origin + Vec3::Y * scene.height * 0.1));
        self.tornado.light = light;
        if self.tornado.scene.is_some() && self.tornado.assets.is_none() {
            self.tornado.assets = Some((self.base.clone(), self.detail_texture_game.clone()));
        }
        self.tornado.prepare(&self.device, &self.queue, &mut self.pipeline_jobs, key, &self.ponlai_grade_lut_view);
    }

    /// The outdoor light at a place: the scene's sky with its key and display grade, or the map's own light.
    pub(in crate::renderer) fn tornado_light(&self, at: Vec3) -> Light {
        let near = self.water_light(at);
        let sky = self.scene_sky.sky(&self.ponlai_relight).filter(|sky| sky.shown && (sky.light.intensity > 0.0 || sky.light.night));
        let atlas = sky.map(|sky| {
            let map = sky.environment;
            (map.view.clone(), [1.0 / map.layout.width as f32, 1.0 / map.layout.height as f32, map.layout.max_mip as f32])
        });
        let mut grade = [[0.0; 4]; 15];
        if let Some((columns, mode)) = self.ponlai_cached_sky.as_ref().filter(|_| sky.is_some() && self.ponlai_lights_scene())
            .and_then(|sky| sky.water_grade()) {
            grade[0] = [mode, 1.0, 0.0, 0.0];
            grade[1..].copy_from_slice(&columns);
        }
        let (to_sun, sun) = sky.map_or((near.to_sun, near.sun), |sky| (sky.light.direction, sky.light.radiance()));
        Light { to_sun, sun, sky: near.sky, atlas, grade }
    }
}

/// 0..1 from a storm's seed.
fn hash(seed: u32, index: u32) -> f32 {
    let mut h = seed.wrapping_add(index.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 13)) >> 8) as f32 / 16_777_216.0
}

impl Tornado {
    /// The wind about its foot for what lies loose on the ground, as fast as the pieces it carries.
    pub(in crate::renderer) fn whirl(&self) -> Option<super::weather::DebrisWhirl> {
        let scene = self.scene.as_ref()?;
        let strength = scene.look.debris * (1.0 - scene.over_water) * scene.intensity;
        if strength <= 0.0 { return None; }
        let units = scene.units();
        let core = 70.0 * scene.look.width * scene.girth();
        Some(super::weather::DebrisWhirl {
            foot: scene.origin,
            core: core * units,
            reach: scene.smoke_size()[0] * 1.3 * units,
            speed: core * 0.5 * units * scene.speed() as f32 * strength.min(1.5) * scene.direction,
        })
    }
    pub(in crate::renderer) fn shown(&self) -> bool { self.scene.is_some() }

    /// Builds what it draws with while there is one, on a worker; without one all is freed.
    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, jobs: &mut PipelineJobManager, key: Key, lut: &wgpu::TextureView) {
        let Some(paths) = self.scene.as_ref().map(|scene| (scene.quality.bake_hz().is_some(), scene.look.smoke > 0.0 && jka_ninja::INCLUDED)) else {
            if self.compiling { jobs.cancel_slot(JOB, 0); }
            *self = Default::default();
            return;
        };
        if self.gpu.as_ref().is_some_and(|gpu| gpu.key == key && gpu.paths == paths) || self.failed == Some((key, paths)) { return; }
        let job = PipelineJobKey::new(JOB, 0, hash_config(&(key, paths)));
        let built = jobs.take_ready::<Result<Gpu, String>>(job);
        self.compiling = built.is_none();
        match built {
            Some(Ok(gpu)) => self.gpu = Some(gpu),
            Some(Err(error)) => {
                eprintln!("Tornado unavailable: {error}");
                self.failed = Some((key, paths));
            }
            None if jobs.is_failed(job) => self.failed = Some((key, paths)),
            None => {
                if !jobs.is_compiling(job) {
                    let (device, queue, lut) = (device.clone(), queue.clone(), lut.clone());
                    let noise = self.gpu.as_ref().map(|gpu| gpu.noise.clone());
                    let assets = self.assets.clone();
                    jobs.request(job, "tornado", move || Gpu::new(&device, &queue, key, paths, noise, lut, assets));
                }
            }
        }
    }

    pub(in crate::renderer) fn ready(&self, key: Key) -> bool {
        self.scene.is_some() && self.light.is_some() && self.gpu.as_ref().is_some_and(|gpu| gpu.key == key)
    }

    /// In passes of its own.
    pub(in crate::renderer) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView, view: TornadoView) {
        let (Some(scene), Some(light), Some(gpu)) = (self.scene.as_ref(), self.light.as_ref(), self.gpu.as_mut()) else { return };
        // A pause holds the storm, a seek goes on from where it stands.
        let passed = self.clock.map_or(0.0, |clock| scene.time - clock);
        self.clock = Some(scene.time);
        let passed = if (0.0..1.0).contains(&passed) { passed } else { 0.0 };
        self.time += passed * scene.speed();
        let time = self.time;

        let units = scene.units();
        let size = view.size.map(|side| side.div_ceil(SCALE).max(1));
        let inverse = view.view_projection.inverse().to_cols_array_2d();
        // Pixels in a radian, from the projection's vertical scale.
        let pixels = size[1] as f32 * 0.5 * view.view_projection.row(1).truncate().length();
        let lean = Vec2::from_angle(hash(scene.seed, 0) * TAU) * LEAN;
        let atlas = light.atlas.as_ref();
        let look = &scene.look;
        let pose = |time: f64| {
            let turned = |rate: f64| (time * rate % std::f64::consts::TAU) as f32;
            let angle = |rate, seed| turned(rate) + hash(scene.seed, seed) * TAU;
            ([lean.x, lean.y, turned(0.72), turned(0.55)], [look.bend * BEND, angle(0.15, 4), angle(0.12, 5), angle(0.20, 6)],
                [look.wander * WANDER, angle(0.08, 7), angle(0.063, 8), 1.0 / look.bend_length.max(0.1)], [scene.girth(),
                // The deck winds by shares of it: it wraps after both the funnel's turns and those come round.
                (time * SPIN % (std::f64::consts::TAU * 2000.0)) as f32,
                // All periods of the noise fit into this height.
                (time * RISE % 7740.0) as f32, scene.direction])
        };
        let (lean_now, bend_now, wander_now, pose_now) = pose(time);
        let (ground, land) = gpu.survey(queue, scene, units);
        let on_land = (1.0 - scene.over_water) * ((scene.intensity - 0.55) / 0.45).clamp(0.0, 1.0);
        let [smoke_reach, smoke_height] = scene.smoke_size();
        let mut smoke = [smoke_reach, smoke_height, 0.0, 0.0];
        if let Some((field, foot)) = gpu.smoke.as_mut().filter(|_| on_land > 0.0) {
            // As far as the storm has moved, in its square, whose V runs against z.
            let moved = foot.replace(scene.origin).map_or(Vec3::ZERO, |foot| scene.origin - foot) / (2.0 * smoke_reach * units);
            if let Err(error) = field.encode(queue, encoder, passed * scene.speed() * SMOKE_PACE, [moved.x, -moved.z * scene.direction]) {
                eprintln!("Tornado smoke stopped: {error}");
                gpu.smoke = None;
            } else {
                (smoke[2], smoke[3]) = (look.smoke.powf(1.5) * SMOKE_DENSITY * on_land, field.lead());
            }
        }
        let mut march = MarchParams {
            inverse_view_projection: inverse,
            eye_world: view.eye.extend(units).to_array(),
            eye: ((view.eye - scene.origin) / units).extend(1.0 / pixels.max(1.0)).to_array(),
            target: [2.0 * SCALE as f32 / view.size[0].max(1) as f32, 2.0 * SCALE as f32 / view.size[1].max(1) as f32,
                gpu.key.1 as f32, SCALE as f32],
            lean: lean_now,
            bend: bend_now,
            wander: wander_now,
            look: [look.width, (1.0 - look.taper).max(0.04), look.flare, look.bulge],
            look2: [look.dust, look.fade, look.cloud, 0.0],
            pose: pose_now,
            to_sun: light.to_sun.extend(scene.intensity).to_array(),
            sun: light.sun.extend(if atlas.is_some() { 1.0 } else { 0.0 }).to_array(),
            sky: light.sky.extend(look.column()).to_array(),
            tint: scene.color.extend(scene.over_water).to_array(),
            noise_at: [hash(scene.seed, 1), hash(scene.seed, 2), hash(scene.seed, 3), 0.0],
            atlas: atlas.map_or([0.0; 4], |(_, [x, y, level])| [*x, *y, *level, 0.0]),
            ground,
            land,
            bake: [0.0; 4],
            shots: [[0.0; 4]; 2],
            smoke,
            debris: [(time % 3600.0) as f32, 0.0, 0.0, 0.0],
            view_projection: view.view_projection.to_cols_array_2d(),
            flash_at: [[0.0, 0.0, 0.0, 1.0]; FLASH_SOURCES],
            flash_color: [[0.0; 4]; FLASH_SOURCES],
        };
        if let Some(lightning) = view.lightning {
            for (i, flash) in lightning.flashes.iter().enumerate() {
                march.flash_at[i] = ((flash.at - scene.origin) / units).extend(flash.reach / units).to_array();
                march.flash_color[i] = (flash.color * lightning.brightness).extend(0.0).to_array();
            }
        }
        let mut work = None;
        if let Some(fast) = &mut gpu.fast {
            let (due, share) = fast.advance(scene, time, passed);
            let (lean, bend, wander, pose) = pose(due.at);
            queue.write_buffer(&fast.params, 0, bytemuck::bytes_of(&MarchParams { lean, bend, wander, pose,
                // The march puts it on its ground.
                ground: [0.0; 4], land: [0.0; 4], bake: [due.slices.start as f32, due.rows.start as f32, due.bake as f32, 0.0], ..march }));
            let cycle = fast.cycle.as_ref().expect("advanced above");
            march.bake[0] = share;
            march.shots = [cycle.newer, cycle.older].map(|bake| {
                let since = time - cycle.shown[bake];
                [(since * RISE) as f32, bake as f32, (since * SPIN) as f32, 0.0]
            });
            work = Some((due, cycle.newer, cycle.older));
        }
        queue.write_buffer(&gpu.march.params, 0, bytemuck::bytes_of(&march));
        queue.write_buffer(&gpu.grade, 0, bytemuck::bytes_of(&light.grade));
        queue.write_buffer(&gpu.composite.params, 0, bytemuck::bytes_of(&Params {
            inverse_view_projection: inverse,
            eye_world: view.eye.extend(units).to_array(),
            target: [2.0 / view.size[0].max(1) as f32, 2.0 / view.size[1].max(1) as f32, gpu.key.1 as f32,
                (scene.intensity * 12.0).min(1.0)],
            picture: [1.0 / size[0] as f32, 1.0 / size[1] as f32, 1.0 / SCALE as f32, 1.0 / SCALE as f32],
        }));

        let sea_points = scene.water.filter(|_| scene.over_water > 0.0).map(|water| {
            let wide = (175.0 * look.width * scene.girth() + 12.0) * units;
            std::array::from_fn::<[f32; 4], SEA_POINTS, _>(|i| {
                let out = Vec2::from_angle(i as f32 * TAU / SEA_POINTS as f32) * wide * if i % 2 == 0 { 1.3 } else { 1.8 };
                let at = Vec3::new(scene.origin.x + out.x, water, scene.origin.z + out.y);
                let shown = view.view_projection * at.extend(1.0);
                // Waves may stand this much nearer.
                let near = view.view_projection * at.lerp(view.eye, 0.08).extend(1.0);
                let (x, y) = (shown.x / shown.w, shown.y / shown.w);
                if shown.w <= 0.0 || near.w <= 0.0 || x.abs() >= 1.0 || y.abs() >= 1.0 { return [0.0; 4]; }
                [(x * 0.5 + 0.5) * view.size[0] as f32, (0.5 - y * 0.5) * view.size[1] as f32, near.z / near.w, 1.0]
            })
        }).filter(|points| points.iter().any(|point| point[3] > 0.0));
        if let Some(points) = &sea_points { queue.write_buffer(&gpu.sea.params, 0, bytemuck::bytes_of(points)); }

        gpu.arrange(device, size, depth, color, atlas.map(|(view, _)| view));
        let Some(picture) = gpu.picture.as_ref() else { return };
        let run = |encoder: &mut wgpu::CommandEncoder, label, targets: &[Option<wgpu::RenderPassColorAttachment>], pass: &Pass, group| {
            let mut encoded = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(label), color_attachments: targets, ..Default::default() });
            encoded.set_pipeline(&pass.pipeline);
            encoded.set_bind_group(0, group, &[]);
            encoded.draw(0..3, 0..1);
        };
        let target = |view, load| Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } });
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        if let Some((fast, (due, ..))) = gpu.fast.as_ref().zip(work.as_ref()) {
            let mut encoded = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Tornado bake"), timestamp_writes: None });
            encoded.set_bind_group(0, &picture.bake[due.bake], &[]);
            if !due.slices.is_empty() {
                encoded.set_pipeline(&fast.pipelines[0]);
                encoded.dispatch_workgroups(STORM[0].div_ceil(8), STORM[1].div_ceil(8), due.slices.len() as u32);
            }
            if !due.rows.is_empty() {
                encoded.set_pipeline(&fast.pipelines[1]);
                encoded.dispatch_workgroups(DECK.div_ceil(8), (due.rows.len() as u32).div_ceil(8), 1);
            }
        }
        let group = &picture.march[work.map_or(0, |(_, newer, older)| if newer == older { BAKES } else { newer })];
        let pieces = if on_land > 0.0 { (DEBRIS * look.debris).round() as u32 } else { 0 };
        if pieces > 0 {
            let mut encoded = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("Tornado debris"),
                color_attachments: &[target(color, wgpu::LoadOp::Load)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default() });
            encoded.set_pipeline(&gpu.debris.pipeline);
            encoded.set_bind_group(0, &picture.debris, &[]);
            encoded.draw(0..36, 0..pieces);
        }
        if sea_points.is_some() { run(encoder, "Tornado sea color", &[target(&gpu.sea_color, wgpu::LoadOp::Load)], &gpu.sea, &picture.sea); }
        run(encoder, "Tornado march", &picture.views.each_ref().map(|view| target(view, clear)), &gpu.march, group);
        run(encoder, "Tornado", &[target(color, wgpu::LoadOp::Load)], &gpu.composite, &picture.composite);
    }
}

impl Gpu {
    /// Where the ground's map lies against the storm, in its metres: `ground` and `land` of the shaders.
    fn survey(&mut self, queue: &wgpu::Queue, scene: &TornadoFrame, units: f32) -> ([f32; 4], [f32; 4]) {
        let water = scene.water.map_or(-1.0e4, |water| (water - scene.origin.y) / units);
        let Some(ground) = &scene.ground else { return ([0.0; 4], [0.0, water, 0.0, 0.0]) };
        if !self.surveyed.as_ref().is_some_and(|held| Arc::ptr_eq(held, ground)) {
            let texels: Vec<u16> = ground.heights.iter().map(|height| crate::materials::f32_to_f16_bits(height / units)).collect();
            queue.write_texture(self.ground.as_image_copy(), bytemuck::cast_slice(&texels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(GROUND_SIDE as u32 * 2), rows_per_image: None }, self.ground.size());
            self.surveyed = Some(ground.clone());
        }
        let zero = (ground.base - scene.origin.y) / units;
        let lowest = ground.heights.iter().fold(f32::MAX, |lowest, height| lowest.min(*height)) / units + zero;
        ([(ground.center[0] - scene.origin.x) / units, (ground.center[1] - scene.origin.z) / units,
            ground.cell * GROUND_SIDE as f32 * 0.5 / units, lowest.max(water).min(0.0)], [zero, water, 0.0, 0.0])
    }

    /// The picture of this size with what it is made from and laid over.
    fn arrange(&mut self, device: &wgpu::Device, size: [u32; 2], depth: &wgpu::TextureView, color: &wgpu::TextureView, atlas: Option<&wgpu::TextureView>) {
        if !self.picture.as_ref().is_some_and(|picture| picture.size == size && picture.depth == *depth && picture.color == *color && picture.atlas.as_ref() == atlas) {
            let views = self.picture.take().filter(|picture| picture.size == size).map_or_else(|| PICTURE.map(|format| {
                device.create_texture(&wgpu::TextureDescriptor { label: Some("Tornado picture"),
                    size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] })
                    .create_view(&Default::default())
            }), |picture| picture.views);
            let texture = wgpu::BindingResource::TextureView;
            let sampler = wgpu::BindingResource::Sampler;
            let group = |layout: &wgpu::BindGroupLayout, resources: &[wgpu::BindingResource]| {
                let entries: Vec<_> = resources.iter().enumerate()
                    .map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource: resource.clone() }).collect();
                device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Tornado"), layout, entries: &entries })
            };
            let ground = self.ground.create_view(&Default::default());
            // tornado_storm.slang; the atlas is not read without a sky of its own.
            let storm = |params: &wgpu::Buffer, more: &[wgpu::BindingResource], layout: &wgpu::BindGroupLayout| {
                let mut resources = vec![params.as_entire_binding(), texture(&self.noise[0]), texture(&self.noise[1]), sampler(&self.repeat),
                    texture(atlas.unwrap_or(&self.noise[1])), sampler(&self.clamp), texture(&ground)];
                resources.extend_from_slice(more);
                group(layout, &resources)
            };
            let march = |more: &[wgpu::BindingResource]| {
                let mut resources = vec![texture(depth), self.grade.as_entire_binding(), texture(&self.grade_lut), texture(&self.sea_color)];
                resources.extend_from_slice(more);
                if let Some((field, _)) = &self.smoke { resources.push(texture(field.view())); }
                storm(&self.march.params, &resources, &self.march.layout)
            };
            let (march, bake) = match &self.fast {
                None => (vec![march(&[])], Vec::new()),
                // By the newer bake; the last for when there is only the first.
                Some(fast) => ((0..=BAKES).map(|newer| {
                    let (newer, older) = if newer == BAKES { (0, 0) } else { (newer, (newer + BAKES - 1) % BAKES) };
                    march(&[texture(&fast.storms[newer]), texture(&fast.storms[older]), texture(&fast.decks), sampler(&fast.turning)])
                }).collect(), fast.storms.iter().map(|storm_view| storm(&fast.params, &[texture(storm_view), texture(&fast.decks)], &fast.layout)).collect()),
            };
            let composite = group(&self.composite.layout, &[
                self.composite.params.as_entire_binding(), texture(depth), texture(&views[0]), texture(&views[1]), texture(&views[2]),
                sampler(&self.clamp),
            ]);
            let sea = group(&self.sea.layout, &[self.sea.params.as_entire_binding(), texture(color), texture(depth)]);
            let debris = storm(&self.march.params, &[self.grade.as_entire_binding(), texture(&self.grade_lut)], &self.debris.layout);
            self.picture = Some(Picture { size, views, depth: depth.clone(), color: color.clone(), atlas: atlas.cloned(), march, bake, composite, sea, debris });
        }
    }

    fn new(device: &wgpu::Device, queue: &wgpu::Queue, key: Key, paths: Paths, noise: Option<[wgpu::TextureView; 2]>, grade_lut: wgpu::TextureView,
        assets: Option<(PathBuf, Option<PathBuf>)>) -> Result<Self, String> {
        let (format, samples) = key;
        let (fast, smoky) = paths;
        // The storm stands without it.
        let smoke = assets.filter(|_| smoky).and_then(|(base, game)| {
            smoke_field(device, queue, &base, game.as_deref()).map_err(|error| eprintln!("Tornado smoke unavailable: {error}")).ok()
        });
        let header = format!("// DJK_ROW_MAJOR\n{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" });
        let storm = |source: &str| source.replace("// DJK_TORNADO_STORM", include_str!("tornado_storm.slang"));
        let graded = |source: String| source.replace("// DJK_WATER_GRADE", include_str!("../shader_modules/slang/tidewater/djk_shared/tw_water_grade.slang"));
        let material = jka_ninja::tornado_smoke_slang().filter(|_| smoke.is_some());
        let march_source = format!("{header}{}{}{}", if fast { "#define DJK_FAST\n" } else { "" }, if material.is_some() { "#define DJK_SMOKE\n" } else { "" },
            graded(storm(include_str!("tornado_march.slang"))).replace("// DJK_NINJA_SMOKE", material.unwrap_or_default()));
        let debris_source = format!("// DJK_ROW_MAJOR\n{}", graded(storm(include_str!("tornado_debris.slang"))));
        let source = format!("{header}{}", include_str!("tornado.slang"));
        let sea_source = format!("{header}{}", include_str!("tornado_sea.slang"));
        let module = |source: &str, entry, stage| crate::renderer::compile_host_slang(device, source, entry, stage);
        let modules = [module(&march_source, "vs_main", Stage::Vertex)?, module(&march_source, "fs_main", Stage::Fragment)?,
            module(&source, "vs_main", Stage::Vertex)?, module(&source, "fs_main", Stage::Fragment)?,
            module(&sea_source, "vs_main", Stage::Vertex)?, module(&sea_source, "fs_main", Stage::Fragment)?];
        let debris_modules = [module(&debris_source, "vs_main", Stage::Vertex)?, module(&debris_source, "fs_main", Stage::Fragment)?];
        let bake_source = format!("// DJK_ROW_MAJOR\n{}", storm(include_str!("tornado_bake.slang")));
        let bakers = if fast { Some([module(&bake_source, "bake_storm", Stage::Compute)?, module(&bake_source, "bake_deck", Stage::Compute)?]) } else { None };
        let made = noise.is_none().then(|| (noise_volume(), noise_plane()));
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let noise = noise.unwrap_or_else(|| {
            let (volume, plane) = made.unwrap_or_default();
            [upload(device, queue, &volume, NOISE_SIZE, wgpu::TextureDimension::D3), upload(device, queue, &plane, PLANE_SIZE, wgpu::TextureDimension::D2)]
        });

        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let texture = |sample_type, view_dimension, multisampled| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled };
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let (flat, volume) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D3);
        let depth = texture(wgpu::TextureSampleType::Depth, flat, samples > 1);
        let image = texture(float, flat, false);
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let buffer = |label, size: usize| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let layout = |label, visibility, bindings: &[wgpu::BindingType]| {
            let entries: Vec<_> = bindings.iter().enumerate()
                .map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility, ty: *ty, count: None }).collect();
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries });
            let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            (layout, whole)
        };
        let pass = |label, bindings: &[wgpu::BindingType], modules: &[wgpu::ShaderModule], targets: &[Option<wgpu::ColorTargetState>], count, params| {
            let (layout, pipeline_layout) = layout(label, wgpu::ShaderStages::FRAGMENT, bindings);
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label), layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &modules[0], entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &modules[1], entry_point: Some("fs_main"),
                    compilation_options: Default::default(), targets }),
                primitive: Default::default(), depth_stencil: None,
                multisample: wgpu::MultisampleState { count, ..Default::default() },
                multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
            });
            Pass { pipeline, layout, params: buffer(label, params) }
        };
        let volumetric = texture(float, volume, false);
        let layered = wgpu::TextureViewDimension::D2Array;
        let storm = [uniform, volumetric, image, filtering, image, filtering, image];
        let mut marched = storm.to_vec();
        marched.extend([depth, uniform, volumetric, image]);
        if fast { marched.extend([volumetric, volumetric, texture(float, layered, false), filtering]); }
        if smoke.is_some() { marched.push(image); }
        let march = pass("Tornado march", &marched, &modules[..2], &PICTURE.map(|format| Some(format.into())), 1, size_of::<MarchParams>());
        let blend = |src_factor, dst_factor| wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        let composite = pass("Tornado", &[uniform, depth, image, image, image, filtering], &modules[2..4], &[Some(wgpu::ColorTargetState {
            format, write_mask: wgpu::ColorWrites::COLOR,
            blend: Some(wgpu::BlendState { color: blend(wgpu::BlendFactor::One, wgpu::BlendFactor::OneMinusSrcAlpha),
                alpha: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::One) }),
        })], samples, size_of::<Params>());
        let mut carried = storm.to_vec();
        carried.extend([uniform, volumetric]);
        let (debris_layout, whole) = layout("Tornado debris", wgpu::ShaderStages::VERTEX_FRAGMENT, &carried);
        let debris = Debris {
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Tornado debris"), layout: Some(&whole),
                vertex: wgpu::VertexState { module: &debris_modules[0], entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &debris_modules[1], entry_point: Some("fs_main"), compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::COLOR })] }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
            }),
            layout: debris_layout,
        };
        // One texel that each frame's color is blended into, premultiplied.
        let sea_format = wgpu::TextureFormat::Rgba16Float;
        let sea = pass("Tornado sea color", &[uniform, texture(wgpu::TextureSampleType::Float { filterable: false }, flat, samples > 1), depth],
            &modules[4..], &[Some(wgpu::ColorTargetState { format: sea_format, write_mask: wgpu::ColorWrites::ALL,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) })], 1, size_of::<[[f32; 4]; SEA_POINTS]>());
        let sea_color = device.create_texture(&wgpu::TextureDescriptor { label: Some("Tornado sea color"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: sea_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }).create_view(&Default::default());
        let sampler = |address| device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Tornado"),
            address_mode_u: address, address_mode_v: address, address_mode_w: address,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let fast = bakers.map(|modules| {
            let written = |format, view_dimension| wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension };
            const FORMATS: [wgpu::TextureFormat; 2] = [wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Rgba16Float];
            let mut bindings = storm.to_vec();
            bindings.extend([written(FORMATS[0], volume), written(FORMATS[1], layered)]);
            let (layout, whole) = layout("Tornado bake", wgpu::ShaderStages::COMPUTE, &bindings);
            let pipeline = |module: &wgpu::ShaderModule, entry| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Tornado bake"), layout: Some(&whole), module, entry_point: Some(entry), compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref() });
            let baked = |dimension, format, [width, height, depth_or_array_layers]: [u32; 3]| device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Tornado bake"), size: wgpu::Extent3d { width, height, depth_or_array_layers }, mip_level_count: 1, sample_count: 1,
                dimension, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING, view_formats: &[] })
                .create_view(&Default::default());
            Fast {
                storms: std::array::from_fn(|_| baked(wgpu::TextureDimension::D3, FORMATS[0], STORM)),
                decks: baked(wgpu::TextureDimension::D2, FORMATS[1], [DECK, DECK, BAKES as u32]),
                pipelines: [pipeline(&modules[0], "bake_storm"), pipeline(&modules[1], "bake_deck")],
                layout, params: buffer("Tornado bake", size_of::<MarchParams>()),
                turning: device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Tornado bake"), address_mode_u: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
                cycle: None,
            }
        });
        let ground = device.create_texture(&wgpu::TextureDescriptor { label: Some("Tornado ground"),
            size: wgpu::Extent3d { width: GROUND_SIDE as u32, height: GROUND_SIDE as u32, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        let grade = buffer("Tornado grade", size_of::<[[f32; 4]; 15]>());
        let (repeat, clamp) = (sampler(wgpu::AddressMode::Repeat), sampler(wgpu::AddressMode::ClampToEdge));
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { key, paths, fast, smoke: smoke.map(|field| (field, None)), debris, ground, surveyed: None, noise, march, composite, sea, sea_color, grade, grade_lut, repeat, clamp, picture: None }),
            Some(error) => Err(error.to_string()),
        }
    }
}

/// Fluid Ninja's field of the smoke, from the textures its solver takes.
fn smoke_field(device: &wgpu::Device, queue: &wgpu::Queue, base: &std::path::Path, game: Option<&std::path::Path>) -> Result<jka_ninja::TornadoSmoke, String> {
    let specs = jka_ninja::tornado_smoke_images().ok_or("Fluid Ninja private provider not included")?;
    let mut assets = super::AssetSearchPath::open_game(base, game).map_err(|error| error.to_string())?;
    let mut views = Vec::with_capacity(specs.len());
    for spec in &specs {
        let asset = assets.read(spec.qpath, 16 * 1024 * 1024).map_err(|error| error.to_string())?
            .ok_or_else(|| format!("required texture missing: {}", spec.qpath))?;
        let data = crate::materials::decode_texture_data_with_color_space(spec.qpath, &asset.bytes, false, spec.mipmaps, spec.srgb)?;
        views.push(super::textures::upload_texture(device, queue, &data).view.clone());
    }
    jka_ninja::TornadoSmoke::new(device, queue, std::array::from_fn(|i| &views[i]))
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[Vec<u8>], size: usize, dimension: wgpu::TextureDimension) -> wgpu::TextureView {
    let extent = |level: usize| {
        let side = (size >> level).max(1) as u32;
        wgpu::Extent3d { width: side, height: side, depth_or_array_layers: if dimension == wgpu::TextureDimension::D3 { side } else { 1 } }
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("Tornado noise"), size: extent(0),
        mip_level_count: levels.len() as u32, sample_count: 1, dimension, format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    for (level, texels) in levels.iter().enumerate() {
        let size = extent(level);
        queue.write_texture(wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..texture.as_image_copy() }, texels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width * 4), rows_per_image: Some(size.height) }, size);
    }
    texture.create_view(&Default::default())
}
