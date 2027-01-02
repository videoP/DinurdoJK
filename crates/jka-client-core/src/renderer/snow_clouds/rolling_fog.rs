//! `r_rollingFog`: fog that lies on the promoted ocean, rolls in over the shore and trails off inland. As with the
//! ground fog (ground_fog.rs) its shape is written into a small texture first; a few slices of each view ray then add it
//! up at half the screen's size, laid over the scene along its depth edges (rolling_fog.slang), before the effects that
//! write no depth. A map of the coast, built once per map on a worker, says how far each place is from the shore,
//! which way the land is, and what stands or lies over it, so that no fog gets into rooms.
use super::{
    bind, color_pass, depth, entry, linear_sampler, pipeline, pipeline_onto, sampler, texture, uniform, uniform_buffer, CloudView,
    PassDesc, Slot, TargetKey, OVER,
};
use super::ground_fog::{noise_texture, DRIFT, UNITS};
use crate::ocean::{coast_bed::Source, OceanSurface};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::{tornado::Light, Mat4, Renderer, Vec2, Vec3};
use crate::weather::CpuField;
use bytemuck::{Pod, Zeroable};
use std::sync::{mpsc, Arc};

const SOURCE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/rolling_fog.slang"));
const GRADE: &str = include_str!("../../shader_modules/slang/tidewater/djk_shared/tw_water_grade.slang");
const LAYER_BINDINGS: &[u32] = &[2, 3, 4, 5, 6];
const BINDINGS: &[u32] = &[0, 1, 2, 3, 6, 7, 8, 9, 11];
const LAY_BINDINGS: &[u32] = &[1, 10];
const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LAYER: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The layer texture, as in the shader: texels a side of a level, metres a texel of the finest, and how much coarser
/// each is than the last. The coarsest reaches as far as the fog is drawn.
const LAYER_SIDE: u32 = 384;
const LAYER_TEXEL: f32 = 0.75;
const LAYER_RATIO: f32 = 4.25;
const LEVELS: usize = 3;
/// Ponlai's sea fog: `fogTop` 35 m and `fogWidth` 25 m.
const HEIGHT: f32 = 45.0;
/// Its `visibility` is a mean 500 m; the banks here are the thick part of it.
const VISIBILITY: f32 = 200.0;
/// Nothing is drawn farther away, map units.
const RANGE: f32 = 2500.0 * UNITS;
/// Metres inland: where the front starts, how far it comes, and how far it draws back again and again.
const FROM: f32 = -260.0;
const REACH: f32 = 65.0;
const EBB: f32 = 30.0;
/// Seconds it takes to roll in, and between two returns.
const ARRIVAL: f32 = 75.0;
const TIDE: f32 = 200.0;
/// Metres a phase of the flow carries the banks (TRAVEL in the shader), and its least and greatest speed, m/s.
const TRAVEL: f32 = 30.0;
const SPEED: [f32; 2] = [1.2, 5.0];
/// The coast map: least cell size and room around the sea, map units, and most cells a side.
const CELL: f32 = 48.0;
const MARGIN: f32 = 4800.0;
const SIDE: usize = 512;
/// Land narrower than about twice this (piers, posts, rocks) does not hold the fog back, metres.
const SPECK: f32 = 4.0;
const FAR: f32 = 1000.0;
/// Cells along the sea's bounds that are not trusted: the walls of the sky box stand there.
const RIM: usize = 4;
/// Metres past the bounds at which all is open sea, as far out as one can look.
const OPEN: f32 = 100.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    window: [f32; 4],
    shape: [f32; 4],
    roll: [f32; 4],
    to_sun: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    atlas: [f32; 4],
    levels: [[f32; 4]; LEVELS],
}

struct Coast {
    origin: [f32; 2],
    size: [usize; 2],
    cell: f32,
    /// Distance to the shore (m, seaward positive), cover over the sea (m), way to the land.
    texels: Vec<[f32; 4]>,
}

enum CoastSlot {
    Building(mpsc::Receiver<Result<Coast, String>>),
    Ready { view: wgpu::TextureView, window: [f32; 4] },
    Failed,
}

struct Pipelines {
    layer: wgpu::RenderPipeline,
    march: wgpu::RenderPipeline,
    lay: wgpu::RenderPipeline,
}

struct Gpu {
    key: TargetKey,
    layer_layout: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    lay_layout: wgpu::BindGroupLayout,
    pipelines: Slot<Pipelines>,
    /// The march and its size.
    picture: Option<([u32; 2], wgpu::TextureView)>,
    view: wgpu::Buffer,
    params: wgpu::Buffer,
    grade: wgpu::Buffer,
    noise: wgpu::TextureView,
    layer: wgpu::TextureView,
    lut: wgpu::TextureView,
    no_atlas: wgpu::TextureView,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
}

/// Allocated while the fog is on.
#[derive(Default)]
pub(in crate::renderer) struct RollingFog {
    /// Drawn this frame.
    pub(in crate::renderer) active: bool,
    gpu: Option<Box<Gpu>>,
    coast: Option<(Arc<Source>, CoastSlot)>,
    clock: Option<f32>,
    /// Seconds since it set in, and the flow's phase with its count of cycles.
    age: f32,
    phase: f32,
    plane: f32,
    /// The sky shown is the map's painted one.
    painted_sky: bool,
}

/// The sea the fog comes from: the widest promoted one.
pub(in crate::renderer) fn widest(surfaces: &[OceanSurface]) -> Option<usize> {
    let area = |s: &OceanSurface| (s.maximum[0] - s.minimum[0]) * (s.maximum[1] - s.minimum[1]);
    (0..surfaces.len()).max_by(|&a, &b| area(&surfaces[a]).total_cmp(&area(&surfaces[b])))
}

/// Metres inland of the front, `age` seconds after the fog set in.
fn front(age: f32) -> f32 {
    let t = (age / ARRIVAL).clamp(0.0, 1.0);
    let arrived = FROM + (REACH - FROM) * t * (2.0 - t);
    arrived - EBB * (0.5 - 0.5 * ((age - ARRIVAL).max(0.0) / TIDE * std::f32::consts::TAU).cos())
}

/// The squares of the layer texture around the eye, render x and z in metres: corner and texel size. They move by whole
/// texels, or the billows would shimmer.
fn levels(eye: [f32; 2]) -> [[f32; 4]; LEVELS] {
    std::array::from_fn(|i| {
        let texel = LAYER_TEXEL * LAYER_RATIO.powi(i as i32);
        let corner = eye.map(|v| ((v / texel).round() - 0.5 * LAYER_SIDE as f32) * texel);
        [corner[0], corner[1], texel, 0.0]
    })
}

impl RollingFog {
    pub(in crate::renderer) fn clear(&mut self) { if self.gpu.is_some() || self.coast.is_some() { *self = Self::default(); } }

    /// Whether it draws this frame. `wind`: render x and z, map units per second.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, jobs: &mut PipelineJobManager, key: TargetKey,
        lut: &wgpu::TextureView, source: &Arc<Source>, slot: usize, sea: &OceanSurface, field: &Arc<CpuField>,
        eye: Vec3, wind: [f32; 2], seconds: f32,
    ) -> bool {
        self.active = false;
        if self.gpu.as_ref().is_none_or(|gpu| gpu.key != key) { self.gpu = Some(Box::new(Gpu::new(device, queue, key, lut))); }
        if self.coast.as_ref().is_none_or(|(of, _)| !Arc::ptr_eq(of, source)) {
            let (tx, rx) = mpsc::channel();
            let (map, sea, field) = (Arc::clone(source), sea.clone(), Arc::clone(field));
            let started = std::thread::Builder::new().name("rolling-fog-coast".into())
                .spawn(move || { let _ = tx.send(coast(&map, slot, &sea, &field)); });
            let slot = if started.is_ok() { CoastSlot::Building(rx) } else { CoastSlot::Failed };
            self.coast = Some((Arc::clone(source), slot));
            (self.age, self.clock) = (0.0, None);
        }
        let Some((_, coast)) = &mut self.coast else { return false };
        if let CoastSlot::Building(result) = coast {
            *coast = match result.try_recv() {
                Ok(Ok(map)) => upload(device, queue, &map),
                Err(mpsc::TryRecvError::Empty) => return false,
                Ok(Err(error)) => {
                    log::warn!("[WATER] rolling fog unavailable: {error}");
                    CoastSlot::Failed
                }
                Err(mpsc::TryRecvError::Disconnected) => CoastSlot::Failed,
            };
        }
        if !self.gpu.as_mut().is_some_and(|gpu| gpu.ready(device, jobs)) || matches!(coast, CoastSlot::Failed) { return false; }
        self.plane = sea.plane_height;
        let dt = self.clock.replace(seconds).map_or(0.0, |last| (seconds - last).clamp(0.0, 0.25));
        self.age += dt;
        let speed = (Vec2::from_array(wind).length() / UNITS * DRIFT).clamp(SPEED[0], SPEED[1]);
        // The offsets of the cycles repeat after a hundred.
        self.phase = (self.phase + dt * speed / TRAVEL).rem_euclid(100.0);
        // From below the sea the water's own medium is all there is.
        self.active = eye.y > self.plane;
        self.active
    }

    /// Once the scene's sky is known: this frame's view and light.
    pub(in crate::renderer) fn draw(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, scene: &wgpu::TextureView,
        depth: &wgpu::TextureView, view_proj: Mat4, camera: Vec3, light: &Light,
    ) {
        let (Some(gpu), Some((_, CoastSlot::Ready { view: coast, window }))) = (&mut self.gpu, &self.coast) else { return };
        let Slot::Ready(pipelines) = &gpu.pipelines else { return };
        let full = depth.texture().size();
        let size = [full.width.div_ceil(2), full.height.div_ceil(2)];
        if gpu.picture.as_ref().is_none_or(|(of, _)| *of != size) {
            gpu.picture = Some((size, device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Rolling fog picture"), size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: PICTURE,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
            }).create_view(&Default::default())));
        }
        let Some((_, picture)) = &gpu.picture else { return };
        let atlas = light.atlas.as_ref();
        queue.write_buffer(&gpu.view, 0, bytemuck::bytes_of(&CloudView::new(view_proj, camera)));
        queue.write_buffer(&gpu.grade, 0, bytemuck::bytes_of(&light.grade));
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&Params {
            window: *window,
            shape: [self.plane, HEIGHT, 3.912 / VISIBILITY, RANGE],
            roll: [front(self.age), self.phase.fract(), (self.phase + 0.5).fract(), self.phase.floor()],
            to_sun: light.to_sun.extend(0.0).to_array(),
            sun: light.sun.extend(0.0).to_array(),
            sky: light.sky.extend(f32::from(self.painted_sky)).to_array(),
            atlas: atlas.map_or([0.0; 4], |(_, [x, y, mip])| [*x, *y, *mip, 1.0]),
            levels: levels([camera.x / UNITS, camera.z / UNITS]),
        }));
        let layer = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rolling fog layer"), layout: &gpu.layer_layout, entries: &[
                wgpu::BindGroupEntry { binding: 2, resource: gpu.params.as_entire_binding() },
                bind(3, coast),
                bind(4, &gpu.noise),
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&gpu.repeat) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&gpu.clamp) },
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rolling fog"), layout: &gpu.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: gpu.view.as_entire_binding() },
                bind(1, depth),
                wgpu::BindGroupEntry { binding: 2, resource: gpu.params.as_entire_binding() },
                bind(3, coast),
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&gpu.clamp) },
                bind(7, atlas.map_or(&gpu.no_atlas, |(view, _)| view)),
                wgpu::BindGroupEntry { binding: 8, resource: gpu.grade.as_entire_binding() },
                bind(9, &gpu.lut),
                bind(11, &gpu.layer),
            ],
        });
        let lay = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rolling fog lay"), layout: &gpu.lay_layout, entries: &[bind(1, depth), bind(10, picture)],
        });
        for (label, target, load, pipeline, group) in [
            ("Rolling fog layer", &gpu.layer, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), &pipelines.layer, &layer),
            ("Rolling fog march", picture, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), &pipelines.march, &group),
            ("Rolling fog", scene, wgpu::LoadOp::Load, &pipelines.lay, &lay),
        ] {
            let mut pass = color_pass(encoder, label, target, load);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn plane_texture(device: &wgpu::Device, label: &str, size: [usize; 2]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size[0] as u32, height: size[1] as u32, depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
    })
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, map: &Coast) -> CoastSlot {
    let texture = plane_texture(device, "Rolling fog coast", map.size);
    let texels: Vec<[u16; 4]> = map.texels.iter().map(|t| t.map(crate::materials::f32_to_f16_bits)).collect();
    queue.write_texture(
        texture.as_image_copy(), bytemuck::cast_slice(&texels),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(map.size[0] as u32 * 8), rows_per_image: None },
        texture.size(),
    );
    let extent = map.size.map(|n| n as f32 * map.cell);
    CoastSlot::Ready {
        view: texture.create_view(&Default::default()),
        window: [map.origin[0], map.origin[1], 1.0 / extent[0], 1.0 / extent[1]],
    }
}

fn coast(source: &Source, slot: usize, sea: &OceanSurface, field: &CpuField) -> Result<Coast, String> {
    let extent = [0, 1].map(|a| sea.maximum[a] - sea.minimum[a] + 2.0 * MARGIN);
    if !extent.iter().all(|v| v.is_finite() && *v > 0.0) { return Err("the sea has no extent".into()); }
    let cell = CELL.max(extent[0].max(extent[1]) / (SIDE - 1) as f32);
    let origin = [sea.minimum[0] - MARGIN, sea.minimum[1] - MARGIN];
    let size = extent.map(|v| ((v / cell).ceil() as usize).clamp(4, SIDE));
    let open = source.sea_mask(slot, sea.plane_height, [origin[0] + 0.5 * cell, origin[1] + 0.5 * cell], size, cell)?;
    // The map ends with its water. The cells past it repeat its edge, so that no coast is made up there.
    let bounds = [0, 1].map(|a| {
        let at = |bound: f32| ((bound - origin[a]) / cell) as usize;
        let high = at(sea.maximum[a]).saturating_sub(RIM).min(size[a] - 1);
        [(at(sea.minimum[a]) + RIM).min(high), high]
    });
    let inside = |v: usize, a: usize| v.clamp(bounds[a][0], bounds[a][1]);
    let mut wet: Vec<f32> = (0..size[0] * size[1])
        .map(|i| f32::from(open[inside(i / size[0], 1) * size[0] + inside(i % size[0], 0)])).collect();
    let metres = cell / UNITS;
    let reach = (SPECK / metres).ceil() as usize;
    for _ in 0..2 { blur(&mut wet, size[0], reach); }
    let wet: Vec<bool> = wet.iter().map(|w| *w > 0.5).collect();

    let to_land = distances(&wet, size[0], false);
    let to_sea = distances(&wet, size[0], true);
    let shore: Vec<f32> = to_land.iter().zip(&to_sea).map(|(land, sea)| ((land - sea) * metres).clamp(-FAR, FAR)).collect();
    // Smooth enough that the ways from two shores do not meet in a seam.
    let mut slope = shore.clone();
    for _ in 0..3 { blur(&mut slope, size[0], (12.0 / metres).ceil() as usize); }

    let info = field.info();
    let cover: Vec<f32> = field.cover_heights().collect();
    let cover_at = |x: f32, z: f32| {
        let u = (x - info.min_xz[0]) * info.inv_extent_xz[0] * info.width as f32;
        let v = (z - info.min_xz[1]) * info.inv_extent_xz[1] * info.height as f32;
        if u < 0.0 || v < 0.0 || u >= info.width as f32 || v >= info.height as f32 { return 0.0; }
        let top = cover.get(v as usize * info.width as usize + u as usize).copied().unwrap_or(f32::NEG_INFINITY);
        ((top - sea.plane_height) / UNITS).clamp(0.0, FAR)
    };
    let texels = (0..shore.len()).map(|i| {
        let (x, z) = (i % size[0], i / size[0]);
        let past = x.abs_diff(inside(x, 0)).max(z.abs_diff(inside(z, 1)));
        let at = |x: usize, z: usize| slope[z * size[0] + x];
        let rise = Vec2::new(at((x + 1).min(size[0] - 1), z) - at(x.saturating_sub(1), z),
            at(x, (z + 1).min(size[1] - 1)) - at(x, z.saturating_sub(1)));
        // Weak where two shores pull either way: the fog stands there.
        let inland = -(rise / (2.0 * metres)).clamp_length_max(1.0);
        let cover = if past > 0 { 0.0 } else { cover_at(origin[0] + (x as f32 + 0.5) * cell, origin[1] + (z as f32 + 0.5) * cell) };
        [seaward(shore[i], past as f32 * metres), cover, inland.x, inland.y]
    }).collect();
    Ok(Coast { origin, size, cell, texels })
}

/// The distance to the shore `past` metres beyond the map: only sky is seen there, and the sea is to reach its horizon.
/// The map's own distances are taken before this, so no fog comes ashore from there.
fn seaward(shore: f32, past: f32) -> f32 {
    let t = (past / OPEN).clamp(0.0, 1.0);
    shore + (FAR - shore) * t * t * (3.0 - 2.0 * t)
}

/// Mean over `reach` cells to every side, edges repeated.
fn blur(cells: &mut [f32], width: usize, reach: usize) {
    let height = cells.len() / width;
    let mut line = Vec::new();
    let mut run = |cells: &mut [f32], first: usize, step: usize, count: usize| {
        line.clear();
        line.extend((0..count).map(|i| cells[first + i * step]));
        let at = |i: isize| line[i.clamp(0, count as isize - 1) as usize];
        let reach = reach as isize;
        let mut sum: f32 = (-reach..=reach).map(at).sum();
        for i in 0..count as isize {
            cells[first + i as usize * step] = sum / (2 * reach + 1) as f32;
            sum += at(i + reach + 1) - at(i - reach);
        }
    };
    for z in 0..height { run(cells, z * width, 1, width); }
    for x in 0..width { run(cells, x, width, height); }
}

impl Renderer {
    /// Ahead of the frame's plan: whether the fog draws. Fog of the map's own wins over it.
    pub(in crate::renderer) fn prepare_rolling_fog(&mut self, wanted: bool, eye: Vec3) -> bool {
        self.rolling_fog.active = false;
        if !self.blue_water_environment.rolling_fog || !self.ocean_enabled { self.rolling_fog.clear(); return false; }
        let fog = &self.weather.fog;
        if !wanted || fog.legacy_effective() || fog.legacy_added_fog().is_some() || fog.has_global_fog() || fog.local_fog_count() != 0 { return false; }
        self.ensure_weather_occlusion();
        let (Some(world), Some(source), Some(field)) =
            (self.world.as_ref(), self.upstream_shore_source.as_ref(), self.weather.rain.shared_field()) else { return false };
        let Some(slot) = widest(&world.ocean_surfaces) else { return false };
        let key = (self.scene_format(), self.msaa_samples);
        let seconds = self.snow_wind_seconds();
        self.rolling_fog.painted_sky = !self.ponlai_lights_scene();
        let wind = self.weather_wind.sanitize().at(seconds);
        self.rolling_fog.prepare(&self.device, &self.queue, &mut self.pipeline_jobs, key, &self.ponlai_grade_lut_view, source, slot,
            &world.ocean_surfaces[slot], field, eye, wind, seconds)
    }
}

/// Cells to the nearest one that is `target`, by the two passes of a chamfer transform.
fn distances(cells: &[bool], width: usize, target: bool) -> Vec<f32> {
    const SLANT: f32 = std::f32::consts::SQRT_2;
    let height = cells.len() / width;
    let mut out: Vec<f32> = cells.iter().map(|c| if *c == target { 0.0 } else { 1.0e6 }).collect();
    let mut relax = |x: usize, z: usize, near: [(isize, isize, f32); 4]| {
        let mut best = out[z * width + x];
        for (dx, dz, far) in near {
            let (nx, nz) = (x as isize + dx, z as isize + dz);
            if nx < 0 || nz < 0 || nx >= width as isize || nz >= height as isize { continue; }
            best = best.min(out[nz as usize * width + nx as usize] + far);
        }
        out[z * width + x] = best;
    };
    for z in 0..height { for x in 0..width { relax(x, z, [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, SLANT), (1, -1, SLANT)]); } }
    for z in (0..height).rev() { for x in (0..width).rev() { relax(x, z, [(1, 0, 1.0), (0, 1, 1.0), (1, 1, SLANT), (-1, 1, SLANT)]); } }
    out
}

impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, key: TargetKey, lut: &wgpu::TextureView) -> Self {
        let layer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Rolling fog layer"), entries: &[uniform(2), texture(3), texture(4), sampler(5), sampler(6)],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Rolling fog"), entries: &[
                uniform(0), depth(1, key.1 > 1), uniform(2), texture(3), sampler(6), texture(7), uniform(8), texture(11),
                entry(9, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3, multisampled: false,
                }),
            ],
        });
        let lay_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Rolling fog lay"), entries: &[depth(1, key.1 > 1), texture(10)],
        });
        Self {
            key, layer_layout, layout, lay_layout, pipelines: Slot::Pending, picture: None, lut: lut.clone(),
            view: uniform_buffer(device, "Rolling fog view", size_of::<CloudView>()),
            params: uniform_buffer(device, "Rolling fog", size_of::<Params>()),
            grade: uniform_buffer(device, "Rolling fog grade", size_of::<[[f32; 4]; 15]>()),
            noise: noise_texture(device, queue),
            layer: device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Rolling fog layer"),
                size: wgpu::Extent3d { width: LAYER_SIDE * LEVELS as u32, height: LAYER_SIDE, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: LAYER,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
            }).create_view(&Default::default()),
            no_atlas: plane_texture(device, "Rolling fog without a sky", [1, 1]).create_view(&Default::default()),
            repeat: linear_sampler(device, wgpu::AddressMode::Repeat), clamp: linear_sampler(device, wgpu::AddressMode::ClampToEdge),
        }
    }

    fn ready(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager) -> bool {
        if matches!(self.pipelines, Slot::Pending) {
            let job = PipelineJobKey::new("rolling fog", 0, hash_config(&self.key));
            match jobs.take_ready::<Result<Pipelines, String>>(job) {
                Some(Ok(ready)) => self.pipelines = Slot::Ready(ready),
                Some(Err(error)) => {
                    log::warn!("[WATER] rolling fog unavailable ({error})");
                    self.pipelines = Slot::Failed;
                }
                None => {
                    let [layer_layout, layout, lay_layout] = [&self.layer_layout, &self.layout, &self.lay_layout].map(|layout| {
                        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                            label: Some("Rolling fog"), bind_group_layouts: &[Some(layout)], immediate_size: 0,
                        })
                    });
                    let (device, (format, samples)) = (device.clone(), self.key);
                    jobs.request(job, "rolling fog", move || {
                        let source = &SOURCE.replace("// DJK_WATER_GRADE", GRADE);
                        Ok::<_, String>(Pipelines {
                            layer: pipeline(&device, PassDesc {
                                source, entries: ["rolling_fog_vs", "rolling_fog_layer_fs"], bindings: LAYER_BINDINGS, layout: &layer_layout,
                                vertices: &[], format: LAYER, blend: None, cull: None, samples: 1,
                            })?,
                            march: pipeline_onto(&device, PassDesc {
                                source, entries: ["rolling_fog_vs", "rolling_fog_fs"], bindings: BINDINGS, layout: &layout,
                                vertices: &[], format: PICTURE, blend: None, cull: None, samples,
                            }, 1)?,
                            lay: pipeline(&device, PassDesc {
                                source, entries: ["rolling_fog_vs", "rolling_fog_lay_fs"], bindings: LAY_BINDINGS, layout: &lay_layout,
                                vertices: &[], format, blend: Some(OVER), cull: None, samples,
                            })?,
                        })
                    });
                }
            }
        }
        matches!(self.pipelines, Slot::Ready(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_count_cells_to_the_shore() {
        // Land in the left two columns of 8 x 4.
        let wet: Vec<bool> = (0..32).map(|i| i % 8 >= 2).collect();
        let (land, sea) = (distances(&wet, 8, false), distances(&wet, 8, true));
        assert_eq!([land[8 + 1], land[8 + 2], land[8 + 7]], [0.0, 1.0, 6.0]);
        assert_eq!([sea[8], sea[8 + 1], sea[8 + 2]], [2.0, 1.0, 0.0]);
    }

    #[test]
    fn blur_keeps_flat_ground_and_drops_specks() {
        let mut flat = vec![1.0; 40];
        blur(&mut flat, 8, 2);
        assert!(flat.iter().all(|v| (v - 1.0).abs() < 1e-5));
        let mut speck = vec![1.0; 81];
        speck[40] = 0.0;
        blur(&mut speck, 9, 1);
        assert!(speck[40] > 0.5);
    }

    #[test]
    fn past_the_map_all_is_open_sea() {
        assert_eq!(seaward(-300.0, 0.0), -300.0);
        assert_eq!(seaward(-300.0, OPEN), FAR);
        // The coast map holds that much of it.
        assert!(OPEN < MARGIN / UNITS);
    }

    #[test]
    fn the_layer_moves_by_whole_texels_and_reaches_the_range() {
        let (here, there) = (levels([10.0, -20.0]), levels([10.2, -20.0]));
        for (a, b) in here.iter().zip(&there) {
            let moved = (b[0] - a[0]) / a[2];
            assert!((moved - moved.round()).abs() < 1e-3);
        }
        assert!(0.5 * LAYER_SIDE as f32 * here[LEVELS - 1][2] > RANGE / UNITS);
    }

    #[test]
    fn the_front_comes_in_and_ebbs() {
        assert_eq!(front(0.0), FROM);
        assert!((front(ARRIVAL) - REACH).abs() < 1e-3);
        assert!((front(ARRIVAL + TIDE * 0.5) - (REACH - EBB)).abs() < 1e-2);
    }
}
