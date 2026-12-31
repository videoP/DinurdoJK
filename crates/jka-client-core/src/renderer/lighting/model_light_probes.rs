//! The world's relight rule for models (players, props, movers' models). What the relit lightmaps hold, their light
//! grid holds too: the map's own light kept by r_bakedIndirectScale (none of it in Live), the relit sky where a probe
//! sees it, the relit ambient and the map's lamps.
//!
//! A worker traces, once per map, how much sky each side of each light grid probe sees, and the lamps the lightmaps
//! were baked with; neither depends on the sun. model_light_volume.slang composes the light volume from them whenever
//! the sky or a setting changes; rain and ground debris read it too. The light grid (`ModelRelight`) does the same on
//! the CPU. Until the trace is there, or
//! while the world is not relit yet, the models keep the map's own light under the sky's gain.
//!
//! A child of weather_light_sky.rs, not of lightmap_sun.rs: that file's text is part of every bake's cache key.
use super::Probes;
use super::super::{alpha_transmission, bake_worker_count, collect_sun_trace_casters, direct_bake_cache, Geometry, SunTraceCasters};
use crate::renderer::lighting::{lightmap_local, sky_openness_cache};
use crate::renderer::{Arc, EntityAmbientLightingMode, Renderer, StaticAoBvh, Vec3};
use crate::scene;
use blue_water_gpu::water_grade::{Values, WaterGrade};
use rayon::prelude::*;
use std::hash::Hasher;
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc};
use std::time::Instant;
use wgpu::util::DeviceExt;

const SKY_DISK: (&str, &str) = ("relighting", "modelsky");
const LAMP_DISK: (&str, &str) = ("relighting", "modellamps");
const DISK_VERSION: &[u8] = b"model-light-probes-v1";
/// Sky rays per probe, over the whole sphere: every side weighs the same ones.
const SKY_RAYS: usize = 96;
/// A moving clock recomposes the volume at most this often.
const VOLUME_SECONDS: f32 = 0.1;
/// Toward each side, in the order of the volume: +X -X +Y -Y +Z -Z (render space).
const SIDES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];

/// The lamps the installed lightmaps hold.
struct Lamps {
    lights: Vec<(usize, scene::DynamicLight)>,
    shapes: Vec<Option<scene::LampShape>>,
    /// GPU lamp bakes drop light too faint to show.
    cutoff: bool,
    key: u64,
}

struct Traced {
    /// Per probe: the sky each side sees.
    sky: Arc<Vec<[f32; 6]>>,
    /// Laid out as the light volume: rgb lamps, a the sky a side sees, as half floats.
    texels: Arc<Vec<[u16; 4]>>,
    /// `Lamps::key`, 0 without any.
    lamps: u64,
}

struct Pending {
    lamps: u64,
    /// The pipeline comes with the first trace.
    rx: mpsc::Receiver<Result<(Traced, Option<wgpu::ComputePipeline>), String>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}

/// `Params` of model_light_volume.slang.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    /// r_bakedIndirectScale (0 in Live), saturation, power, highlight.
    tone: [f32; 4],
    /// rgb; w 1: the lamps are in.
    ambient: [f32; 4],
    /// rgb; w 1: the map's sun is known, 0: the relit one reaches what sees the sky.
    minlight: [f32; 4],
    weather: super::WeatherLightInputs,
}

#[derive(Clone, PartialEq)]
struct Shown {
    params: Params,
    grade: Option<Values>,
    /// Counts the relit skies (`tick_model_sky_light`).
    sky: u64,
}

struct Volume {
    view: wgpu::TextureView,
    probes: wgpu::TextureView,
    /// What `probes` holds.
    texels: Arc<Vec<[u16; 4]>>,
    daylight: wgpu::TextureView,
    /// Whether `daylight` holds the traced shares.
    shares: bool,
    grade: WaterGrade,
    shown: Option<Shown>,
    at: Instant,
}

/// The world's part (`WeatherLightSky::model_light`).
#[derive(Default)]
pub(in crate::renderer) struct ModelLight {
    traced: Option<Traced>,
    pipeline: Option<wgpu::ComputePipeline>,
    /// The installed lamps' key, for (bake generation, lamps ready).
    lamps_seen: Option<((u64, bool), u64)>,
    pending: Option<Pending>,
    /// Lamps whose trace failed.
    failed: Option<u64>,
    volume: Option<Volume>,
    /// The models read `volume`.
    pub(in crate::renderer) live: bool,
}

impl ModelLight {
    /// The map's own volume was written again.
    pub(in crate::renderer) fn invalidate(&mut self) {
        if let Some(volume) = self.volume.as_mut() { volume.shown = None; }
    }
}

/// Where a side of a probe lies in the light volume.
fn texel([bx, by, bz]: [usize; 3], cell: usize, side: usize) -> usize {
    let (x, y, z) = (cell % bx, cell / bx % by, cell / (bx * by));
    x + bx * (y + side % 2 * by + 2 * by * (z + side / 2 * bz))
}

/// Probes in solid take their neighbours' light, for the filtered light volume.
fn fill_sides<const N: usize>(values: &mut [[f32; N]], valid: &[bool], bounds: [usize; 3]) {
    let [bx, by, bz] = bounds;
    let mut known = valid.to_vec();
    // Twice: the filter also reads the cells diagonal to a lit one.
    for _ in 0..2 {
        let filled: Vec<(usize, [f32; N])> = (0..values.len()).into_par_iter().filter(|&index| !known[index]).filter_map(|index| {
            let at = [index % bx, index / bx % by, index / (bx * by)];
            let (mut sum, mut count) = ([0.0; N], 0.0);
            for (axis, (step, bound)) in [(1, bx), (bx, by), (bx * by, bz)].into_iter().enumerate() {
                let below = (at[axis] > 0).then(|| index - step);
                let above = (at[axis] + 1 < bound).then(|| index + step);
                for near in [below, above].into_iter().flatten().filter(|&near| known[near]) {
                    for (sum, value) in sum.iter_mut().zip(values[near]) { *sum += value; }
                    count += 1.0;
                }
            }
            (count > 0.0).then(|| (index, sum.map(|sum| sum / count)))
        }).collect();
        for (index, value) in filled { (values[index], known[index]) = (value, true); }
    }
}

fn trace(
    geometry: &Geometry, probes: &Probes, lamps: Option<&Lamps>, sky: Option<Arc<Vec<[f32; 6]>>>, cancel: &AtomicBool,
) -> Result<Traced, String> {
    let bounds = probes.bounds.map(|v| v as usize);
    let count = probes.positions.len();
    if count == 0 || bounds.iter().product::<usize>() != count { return Err("no light grid".into()); }
    let key = super::trace_key(&[]);
    let casters = collect_sun_trace_casters(geometry, &key)?;
    let inputs = direct_bake_cache::geometry_key(geometry, &key, &casters).map(|inputs| {
        let mut hash = scene::FoldHasher::default();
        hash.write(DISK_VERSION);
        hash.write_u64(inputs);
        for position in probes.positions.iter().map(|position| position.unwrap_or([f32::MAX; 3])) {
            hash.write(bytemuck::cast_slice(&position));
        }
        hash.finish()
    });
    let disk = |kind, extra: u64| inputs.zip(geometry.disk_cache.as_ref()).map(|(inputs, cache)| {
        let mut hash = scene::FoldHasher::default();
        hash.write_u64(inputs);
        hash.write_u64(extra);
        let key = hash.finish();
        (sky_openness_cache::path(cache, kind, key), key, cache.map_name.as_str())
    });
    let layers = [[count as u32, 1]];
    let read = |kind, extra, channels| {
        let (path, key, map) = disk(kind, extra)?;
        let page = sky_openness_cache::read(&path, key, &layers, channels)?.pop()?;
        sky_openness_cache::prune(&path, map, kind);
        Some(page)
    };
    let write = |kind, extra, channels, page: &[f32]| {
        let Some((path, key, map)) = disk(kind, extra) else { return; };
        match sky_openness_cache::write(&path, key, &layers, channels, &[page]) {
            Ok(_) => { sky_openness_cache::prune(&path, map, kind); }
            Err(error) => eprintln!("[MODEL LIGHT] disk cache write failed: {error}"),
        }
    };
    let split = |page: Vec<f32>| -> Vec<[f32; 6]> { page.chunks_exact(6).map(|side| std::array::from_fn(|i| side[i])).collect() };
    let mut open = sky.or_else(|| read(SKY_DISK, 0, 6).map(|page| Arc::new(split(page))));
    let mut lit = lamps.and_then(|lamps| read(LAMP_DISK, lamps.key, 18));
    if open.is_none() || (lit.is_none() && lamps.is_some()) {
        let SunTraceCasters { triangles, filters, facing, patch_groups, sky, .. } = casters;
        let solid = (!triangles.is_empty())
            .then(|| StaticAoBvh::build(Arc::new(triangles)).map(|bvh| bvh.with_facing(&facing).with_relight_patches(patch_groups)))
            .transpose()?;
        // As the lightmaps' own rays (`visibility_hit`).
        let visibility = |origin: Vec3, toward: Vec3, distance: f32| {
            let mut through = 1.0;
            let blocked = solid.as_ref().and_then(|bvh| bvh.trace_filtered(origin, toward, (distance - 0.1).max(0.0), |index, bary| {
                match alpha_transmission(geometry, &filters, index, bary) {
                    Some(part) => { through *= part; through <= 0.001 }
                    None => false,
                }
            }));
            if blocked.is_some() { 0.0 } else { through }
        };
        let valid: Vec<bool> = probes.positions.iter().map(Option::is_some).collect();
        if open.is_none() {
            let sky = (!sky.is_empty()).then(|| StaticAoBvh::build(Arc::new(sky))).transpose()?;
            let rays: Vec<Vec3> = (0..SKY_RAYS).map(|i| {
                let y = 1.0 - (2.0 * i as f32 + 1.0) / SKY_RAYS as f32;
                let (sin, cos) = (i as f32 * 2.399_963_1).sin_cos();
                let radius = (1.0 - y * y).max(0.0).sqrt();
                Vec3::new(radius * cos, y, radius * sin)
            }).collect();
            let whole = SIDES.map(|side| rays.iter().map(|ray| ray.dot(side).max(0.0)).sum::<f32>());
            let mut seen: Vec<[f32; 6]> = probes.positions.par_iter().map(|position| {
                let (Some(position), Some(sky)) = (position, sky.as_ref()) else { return [0.0; 6]; };
                if cancel.load(Ordering::Relaxed) { return [0.0; 6]; }
                let origin = Vec3::from_array(scene::render_position(*position));
                let mut seen = [0.0; 6];
                for &ray in &rays {
                    let Some(distance) = sky.trace(origin, ray, 131072.0) else { continue; };
                    let part = visibility(origin, ray, distance);
                    if part <= 0.0 { continue; }
                    for (sum, side) in seen.iter_mut().zip(SIDES) { *sum += part * ray.dot(side).max(0.0); }
                }
                std::array::from_fn(|side| (seen[side] / whole[side]).min(1.0))
            }).collect();
            if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }
            fill_sides(&mut seen, &valid, bounds);
            write(SKY_DISK, 0, 6, seen.as_flattened());
            open = Some(Arc::new(seen));
        }
        if let Some(lamps) = lamps.filter(|_| lit.is_none()) {
            let reach: Vec<(Vec3, Vec3)> = lamps.lights.iter().zip(&lamps.shapes).map(|((_, light), shape)| if lamps.cutoff {
                lightmap_local::gpu_fixture_bounds(light, shape.as_ref())
            } else {
                lightmap_local::fixture_bounds(light, shape.as_ref())
            }).collect();
            let mut sides: Vec<[f32; 18]> = probes.positions.par_iter().map_init(Vec::<(Vec3, f32)>::new, |rays, position| {
                let mut sum = [0.0; 18];
                let Some(position) = position else { return sum; };
                if cancel.load(Ordering::Relaxed) { return sum; }
                let origin = Vec3::from_array(scene::render_position(*position));
                for (((_, light), shape), (low, high)) in lamps.lights.iter().zip(&lamps.shapes).zip(&reach) {
                    if !(origin.cmpge(*low).all() && origin.cmple(*high).all()) { continue; }
                    // The six sides ask for the same rays.
                    rays.clear();
                    let seen = std::cell::RefCell::new(&mut *rays);
                    for (side, normal) in SIDES.into_iter().enumerate() {
                        let whole = lightmap_local::fixture_unoccluded(light, shape.as_ref(), origin, normal);
                        let weight = if lamps.cutoff { lightmap_local::gpu_cutoff_weight(light, whole) } else { 1.0 };
                        if whole <= 0.0 || weight <= 0.0 { continue; }
                        let (_, part) = lightmap_local::fixture_irradiance(light, shape.as_ref(), origin, normal, 0, |target| {
                            let mut seen = seen.borrow_mut();
                            if let Some((_, part)) = seen.iter().find(|(at, _)| *at == target) { return *part; }
                            let delta = target - origin;
                            let part = visibility(origin, delta.normalize_or_zero(), delta.length());
                            seen.push((target, part));
                            part
                        });
                        for c in 0..3 { sum[side * 3 + c] += part * weight * light.color[c]; }
                    }
                }
                sum
            }).collect();
            if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }
            fill_sides(&mut sides, &valid, bounds);
            write(LAMP_DISK, lamps.key, 18, sides.as_flattened());
            lit = Some(sides.into_flattened());
        }
    }
    let sky = open.ok_or("no sky trace")?;
    let half = crate::materials::f32_to_f16_bits;
    let mut texels = vec![[0u16; 4]; count * 6];
    for (cell, seen) in sky.iter().enumerate() {
        for side in 0..6 {
            let lamp = |c: usize| lit.as_ref().map_or(0.0, |lit| lit[cell * 18 + side * 3 + c]);
            texels[texel(bounds, cell, side)] = [half(lamp(0)), half(lamp(1)), half(lamp(2)), half(seen[side])];
        }
    }
    Ok(Traced { sky, texels: Arc::new(texels), lamps: lamps.map_or(0, |lamps| lamps.key) })
}

fn volume_pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    use blue_water_gpu::shader_host::entry::{loaded, output, read, sampled, sampler, uniform};
    use crate::renderer::slang_source::{slang_file, SlangSource};
    let volume = wgpu::TextureViewDimension::D3;
    SlangSource::new(slang_file!("lighting/model_light_volume")).compute_pipeline(device, "model light volume", "main", &[
        loaded(0, volume), loaded(1, volume), uniform(2), sampled(3, volume), sampler(4), uniform(5),
        output(6, wgpu::TextureFormat::Rgba16Float, volume), loaded(7, volume), read(8), uniform(9),
    ])
}

impl Renderer {
    /// The lightmaps show the relit world, so the models can: both change over together.
    fn world_relit_for_models(&self) -> bool {
        // Without sky light there is no sky to wait for.
        let dark = self.sky_world_lighting_strength <= 0.0;
        self.sun_override && matches!(self.relighting_mode, 1 | 2)
            && self.sky_world_bake_ab != 0 && self.baked_sun_debug_mode == 0
            && self.world.as_ref().is_some_and(|world| !world.source_map
                && if dark { !world.static_sun.bake_pending() || world.static_sun.weather_light.model_light.live }
                    else { world.static_sun.sky_ready() })
    }

    /// Someone reads the light volume: models lit by it, rain or ground debris.
    fn light_volume_read(&self) -> bool {
        self.dynamic_model_renderer.entity_ambient_lighting == EntityAmbientLightingMode::BevyIrradianceVolume
            || (self.weather.rain.enabled && self.weather.rain.light_grid) || self.weather.ground_debris.active()
    }

    /// The light volume for the models, the rain and the ground debris: the relit one or the map's own.
    fn install_light_volume(&mut self, view: wgpu::TextureView) {
        if let Some(world) = self.world.as_ref() {
            let source = &world._static_light_grid;
            let grid = source.enabled.then_some((&view, &source.lighting_view, &source.sampler, &source.irradiance_volume_uniform_buffer));
            self.weather.rain.install_light_grid(&self.device, grid);
            self.weather.ground_debris.install_light_grid(&self.device, grid);
        }
        self.dynamic_model_renderer.set_irradiance_view(&self.device, view);
    }

    /// `tone`, ambient and minlight as the lightmaps take them (`sync_baked_sun_lightmap_cache`).
    fn model_relight_terms(&self) -> ([f32; 4], [f32; 3], [f32; 3]) {
        let retained = if self.fully_realtime_world() { 0.0 } else { self.baked_indirect_scale.clamp(0.0, 2.0) };
        let map = self.world.as_ref().map_or([0.0; 3], |world| world.source_map_lighting.ambient);
        let target = self.relight_ambient_target();
        (
            [retained, self.baked_indirect_saturation, self.baked_indirect_power, self.baked_indirect_highlight_preserve],
            std::array::from_fn(|c| (target[c] - map[c].max(0.0) * retained).max(0.0)),
            if retained < 1.0 { self.relight_minlight_target() } else { [0.0; 3] },
        )
    }

    /// Once per frame, before the models are prepared: traces, hands the light grid its part and gives the models the
    /// map's own volume back when the world is no longer relit. Never waits for the worker.
    pub(in crate::renderer) fn sync_model_light(&mut self) {
        let relit = self.world_relit_for_models();
        if relit { self.step_model_light_trace(); }
        let grid_light = if relit { self.model_grid_relight() } else { None };
        let volume_wanted = relit && self.light_volume_read();
        let mut own = None;
        if let Some(world) = self.world.as_mut() {
            if let Some(grid) = world.entity_light_grid.as_mut() { grid.model_relight = grid_light; }
            let state = &mut world.static_sun.weather_light.model_light;
            if !volume_wanted && (state.live || state.volume.is_some()) {
                let live = std::mem::take(&mut state.live);
                state.volume = None;
                own = live.then(|| world._static_light_grid.irradiance_volume_view.clone());
            }
        }
        if let Some(view) = own { self.install_light_volume(view); }
        let live = self.model_light_volume_live();
        self.dynamic_model_renderer.set_weather_in_volume(&self.queue, live);
    }

    pub(in crate::renderer) fn model_light_volume_live(&self) -> bool {
        self.world.as_ref().is_some_and(|world| world.static_sun.weather_light.model_light.live)
    }

    /// Whether the lamps are the volume's to add: ray-traced model receivers light the models with them per pixel.
    fn model_lamps_in_light(&self) -> bool {
        !self.dynamic_model_renderer.entity_dlights_rt_per_pixel
    }

    /// The relit sun where no share of the map's own is known: (radiance, toward it).
    pub(in crate::renderer) fn model_open_sun(&self) -> Option<([f32; 3], [f32; 3])> {
        let world = self.world.as_ref()?;
        if !self.runtime_celestial_enabled()
            || world.entity_light_grid.as_ref().is_some_and(|grid| grid.map_toward_sun().is_some()) { return None; }
        let sun = self.relit_celestial();
        let toward = -Vec3::from_array(sun.direction).normalize_or_zero();
        (toward != Vec3::ZERO).then(|| (sun.color.map(|c| c * sun.intensity.max(0.0) / 255.0), toward.to_array()))
    }

    /// The light grid's part, from the sky read back a few frames ago.
    fn model_grid_relight(&self) -> Option<scene::ModelRelight> {
        let sky = self.relit_model_sky_sides()?;
        let traced = self.world.as_ref()?.static_sun.weather_light.model_light.traced.as_ref()?;
        let (tone, ambient, minlight) = self.model_relight_terms();
        // Steps too small to see, finer in the dark, do not relight every prop.
        let step = |v: f32| ((v.max(0.0).sqrt() * 256.0).round() / 256.0).powi(2);
        Some(scene::ModelRelight {
            probes: Arc::clone(&traced.texels),
            sky: sky.map(|side| side.map(step)),
            tone,
            ambient: ambient.map(step),
            minlight: minlight.map(step),
            open_sun: self.model_open_sun().map(|(radiance, toward)| (radiance.map(step), toward)),
            lamps: self.model_lamps_in_light(),
        })
    }

    fn step_model_light_trace(&mut self) {
        let expected = self.added_map_light_sources() != 0;
        let Some(world) = self.world.as_mut() else { return; };
        let state = &mut world.static_sun;
        let ready = expected && state.local_ready();
        // The lamps come from the lightmaps' bake: wait for it, unless there is none to come.
        if expected && !ready && state.bake_pending() { return; }
        let installed = state.local_from.as_ref().filter(|_| ready);
        let seen = (state.generation, ready);
        let light = &mut state.weather_light.model_light;
        if light.lamps_seen.is_none_or(|(at, _)| at != seen) {
            light.lamps_seen = Some((seen, installed.map_or(0, |key| {
                let mut hash = scene::FoldHasher::default();
                hash.write(format!("{:?} {:?} {}", key.locals, key.local_shapes, matches!(key.local_method, 2 | 3)).as_bytes());
                hash.finish().max(1)
            })));
        }
        let wanted = light.lamps_seen.map_or(0, |(_, key)| key);
        if light.pending.as_ref().is_some_and(|pending| pending.lamps != wanted) { light.pending = None; }
        if let Some(pending) = light.pending.as_ref() {
            let result = match pending.rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Err("worker disconnected".into()),
            };
            light.pending = None;
            match result {
                Ok((traced, pipeline)) => {
                    light.traced = Some(traced);
                    if pipeline.is_some() { light.pipeline = pipeline; }
                }
                Err(error) => {
                    eprintln!("[MODEL LIGHT] {error}; models keep the light they had");
                    light.failed = Some(wanted);
                }
            }
        }
        if light.failed == Some(wanted) || light.traced.as_ref().is_some_and(|traced| traced.lamps == wanted) { return; }
        let (Some(geometry), Some(grid)) = (state.geometry.clone(), world.entity_light_grid.as_ref()) else { return; };
        let mut probes = Probes { positions: grid.probe_positions(), bounds: grid.layout().2, size: grid.layout().1 };
        let open = grid.open_space.clone();
        let lamps = installed.map(|key| Lamps {
            lights: key.locals.clone(), shapes: key.local_shapes.clone(),
            cutoff: matches!(key.local_method, 2 | 3), key: wanted,
        });
        let sky = light.traced.as_ref().map(|traced| Arc::clone(&traced.sky));
        let device = light.pipeline.is_none().then(|| self.device.clone());
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let workers = bake_worker_count(0, 1);
        let spawned = std::thread::Builder::new().name("model-light-probes".into()).spawn(move || {
            let started = Instant::now();
            let result = rayon::ThreadPoolBuilder::new().num_threads(workers)
                .start_handler(|_| crate::renderer::lighting::sun_bake::lower_priority()).build()
                .map_err(|error| error.to_string())
                .and_then(|pool| pool.install(|| {
                    if let Some(open) = &open { probes.leave_solid(open); }
                    trace(&geometry, &probes, lamps.as_ref(), sky, &worker_cancel)
                }))
                .map(|traced| (traced, device.map(|device| volume_pipeline(&device))));
            if result.is_ok() {
                println!("[MODEL LIGHT] {} probes, {} lamps ready in {:.2}s ({workers} workers)", probes.positions.len(),
                    lamps.as_ref().map_or(0, |lamps| lamps.lights.len()), started.elapsed().as_secs_f64());
            }
            let _ = tx.send(result);
        });
        match spawned {
            Ok(_) => light.pending = Some(Pending { lamps: wanted, rx, cancel }),
            Err(error) => {
                eprintln!("[MODEL LIGHT] could not start worker: {error}");
                light.failed = Some(wanted);
            }
        }
    }

    /// Before the models draw: the light volume they read, made again when the sky or a setting changed. `model_sky`
    /// holds model_sky_light.slang's result, `sky` counts them. False while the models read the map's own volume.
    pub(in crate::renderer) fn compose_model_light(&mut self, encoder: &mut wgpu::CommandEncoder, model_sky: &wgpu::Buffer, sky: u64) -> bool {
        if !self.light_volume_read() || !self.world_relit_for_models() { return false; }
        let (tone, ambient, minlight) = self.model_relight_terms();
        let weather = self.entity_weather_light().map_or_else(Default::default, |weather| super::WeatherLightInputs {
            hue: [weather.hue[0], weather.hue[1], weather.hue[2], weather.contribution.clamp(0.0, 1.0)], sun: [0.0; 4],
        });
        let lamps = f32::from(u8::from(self.model_lamps_in_light()));
        let grade = self.dynamic_model_renderer.entity_map_grade.map(|taken| taken.grade);
        let Some(world) = self.world.as_mut() else { return false; };
        let known = world.entity_light_grid.as_ref().is_some_and(|grid| grid.map_toward_sun().is_some());
        let shown = Shown {
            params: Params {
                tone, ambient: [ambient[0], ambient[1], ambient[2], lamps],
                minlight: [minlight[0], minlight[1], minlight[2], f32::from(u8::from(known))], weather,
            },
            grade, sky,
        };
        let source = &world._static_light_grid;
        let daylight = &mut world.static_sun.weather_light;
        let state = &mut daylight.model_light;
        let (Some(traced), Some(pipeline)) = (state.traced.as_ref(), state.pipeline.as_ref()) else { return false; };
        let size = source._irradiance_volume_texture.size();
        let cells = wgpu::Extent3d { width: size.width, height: size.height / 2, depth_or_array_layers: size.depth_or_array_layers / 3 };
        let count = (cells.width * cells.height * cells.depth_or_array_layers) as usize;
        if !source.enabled || traced.texels.len() != count * 6 { return false; }
        let texture = |label, size, format, bytes: &[u8]| self.device.create_texture_with_data(&self.queue, &wgpu::TextureDescriptor {
            label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, bytes).create_view(&Default::default());
        let probes = || texture("model light probes", size, wgpu::TextureFormat::Rgba16Float, bytemuck::cast_slice(&traced.texels));
        let volume = state.volume.get_or_insert_with(|| Volume {
            view: self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("relit light volume"), size, mip_level_count: 1, sample_count: 1,
                dimension: wgpu::TextureDimension::D3, format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING, view_formats: &[],
            }).create_view(&Default::default()),
            probes: probes(), texels: Arc::clone(&traced.texels),
            // All daylight until the shares are traced.
            daylight: texture("model daylight", wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                wgpu::TextureFormat::R8Unorm, &[255]),
            shares: false, grade: WaterGrade::new(&self.device), shown: None, at: Instant::now(),
        });
        if !Arc::ptr_eq(&volume.texels, &traced.texels) {
            (volume.probes, volume.texels, volume.shown) = (probes(), Arc::clone(&traced.texels), None);
        }
        if !volume.shares && daylight.map_grade.probes.len() == count {
            volume.daylight = texture("model daylight", cells, wgpu::TextureFormat::R8Unorm, &daylight.map_grade.probes);
            (volume.shares, volume.shown) = (true, None);
        }
        if volume.shown.as_ref() != Some(&shown)
            && (volume.shown.is_none() || volume.at.elapsed().as_secs_f32() >= VOLUME_SECONDS) {
            volume.grade.lut = self.ponlai_grade_lut_view.clone();
            volume.grade.write(&self.queue, &shown.grade.unwrap_or([[0.0; 4]; 15]));
            let params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("model light volume"), contents: bytemuck::bytes_of(&shown.params), usage: wgpu::BufferUsages::UNIFORM,
            });
            let resources = [
                wgpu::BindingResource::TextureView(&source.irradiance_volume_view), wgpu::BindingResource::TextureView(&volume.daylight),
                volume.grade.uniform.as_entire_binding(), wgpu::BindingResource::TextureView(&volume.grade.lut),
                wgpu::BindingResource::Sampler(&self.ponlai_grade_sampler), source.irradiance_volume_uniform_buffer.as_entire_binding(),
                wgpu::BindingResource::TextureView(&volume.view), wgpu::BindingResource::TextureView(&volume.probes),
                model_sky.as_entire_binding(), params.as_entire_binding(),
            ];
            let entries: Vec<_> = resources.into_iter().enumerate()
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding: binding as u32, resource }).collect();
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("model light volume"), layout: &pipeline.get_bind_group_layout(0), entries: &entries,
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("model light volume"), timestamp_writes: None });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(cells.width.div_ceil(4), cells.height.div_ceil(4), cells.depth_or_array_layers.div_ceil(4));
            (volume.shown, volume.at) = (Some(shown), Instant::now());
        }
        if !state.live {
            state.live = true;
            let view = volume.view.clone();
            // The grade is in the new volume.
            daylight.map_grade.drop_volume();
            self.install_light_volume(view);
            self.dynamic_model_renderer.set_weather_in_volume(&self.queue, true);
        }
        true
    }
}
