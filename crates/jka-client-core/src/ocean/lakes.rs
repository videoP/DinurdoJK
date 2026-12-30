//! Promoted JKA footprints shaded as Source water on gently displaced clipmaps
//! (a single flat quad at zero amplitude), without an ocean simulation.
use super::{OceanGpu, OceanPvsTileMask, OCEAN_MAX_SURFACES, OCEAN_UNITS_PER_METER};
use blue_water_gpu::{
    lakes::{LakeBindings, LakePipeline, LakeUniforms, LakeVertex},
    map_environment::MapEnvironment,
    original_surface::SurfaceBoundary,
    scene_copy::{SceneCopy, SceneCopyPipelines},
    sky_environment::{CelestialLight, EnvironmentUniforms},
};
use bytemuck::Zeroable;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LakeSettings {
    pub wake_strength: f32,
    /// r_lakeWaveHeight: how far the waves reach above/below the map plane, in metres. 0 is flat.
    pub wave_height: f32,
}
impl Default for LakeSettings {
    fn default() -> Self { Self { wake_strength: 10.0, wave_height: DEFAULT_WAVE_HEIGHT } }
}
impl LakeSettings {
    /// Highest r_lakeWaveHeight, in metres.
    pub const MAX_WAVE_HEIGHT: f32 = 1.0;

    pub fn sanitize(mut self) -> Self {
        self.wake_strength = if self.wake_strength.is_finite() {
            self.wake_strength.clamp(0.0, 10.0)
        } else {
            Self::default().wake_strength
        };
        self.wave_height = if self.wave_height.is_finite() {
            self.wave_height.clamp(0.0, Self::MAX_WAVE_HEIGHT)
        } else {
            DEFAULT_WAVE_HEIGHT
        };
        self
    }
}

const METRES_PER_INCH: f32 = 0.0254;
/// HL2's ripples (6.65 inches), in metres.
const DEFAULT_WAVE_HEIGHT: f32 = 0.17;
/// The same heights in inches, as map shaders give theirs.
const DEFAULT_AMPLITUDE: f32 = DEFAULT_WAVE_HEIGHT / METRES_PER_INCH;
const MAX_AMPLITUDE: f32 = LakeSettings::MAX_WAVE_HEIGHT / METRES_PER_INCH;

impl super::OceanSettings {
    /// Lake wave height (r_lakeWaveHeight) in inches. 0 is flat.
    pub fn lake_amplitude(&self) -> f32 {
        self.lake.sanitize().wave_height / METRES_PER_INCH
    }
}

/// `lake_amplitude` of one pool, with its source hints.
fn pool_amplitude(settings: &super::OceanSettings, source: &super::appearance::PromotedOcean) -> f32 {
    let amplitude = settings.lake_amplitude();
    if !settings.tidewater.source_hints {
        return amplitude;
    }
    let variation = source.heuristic.variation.clamp(0.0, 1.0);
    // Explicit deformVertexes/bulge controls physical displacement; otherwise
    // texture variation is merely weak evidence of surface activity. A flat
    // setting stays flat even when source geometry was wavy.
    let ratio = source.source_deformation
        .filter(|a| a.is_finite() && *a > 0.0)
        .map_or(0.65 + 0.55 * variation, |a| (a / DEFAULT_AMPLITUDE).clamp(0.15, 2.0));
    (amplitude * ratio).clamp(0.0, MAX_AMPLITUDE)
}

/// How much longer than the default waves of `amplitude` inches are (lake.slang `deformation.w`). By the root of the
/// height, so that the tallest stay just under the steepness real waves break at (1/7).
fn wave_stretch(amplitude: f32) -> f32 {
    (amplitude / DEFAULT_AMPLITUDE).max(1.0).sqrt()
}

/// Seconds the surface has travelled along the shared wind (`LakeUniforms::wind`); lake.slang gives each
/// layer its speed, which depends on wave length and not on the wind. A steady wind is a plain
/// function of the clock; a change of wind moves the offset so the surface goes on from where it is.
#[derive(Default)]
struct WindDrift {
    offset: [f64; 2],
    rate: Option<[f64; 2]>,
}
impl WindDrift {
    /// Wind (units per second, 1 m/s) under which the waves slow down, to a stop without wind.
    const CALM: f64 = OCEAN_UNITS_PER_METER as f64;

    fn at(&mut self, wind: super::AtmosphericWind, seconds: f32) -> [f32; 2] {
        let wind = wind.sanitize();
        let speed = (f64::from(wind.speed) / Self::CALM).min(1.0);
        let (sin, cos) = f64::from(wind.direction).to_radians().sin_cos();
        let rate = [cos * speed, sin * speed];
        let old = self.rate.replace(rate).unwrap_or(rate);
        std::array::from_fn(|i| {
            self.offset[i] += f64::from(seconds) * (old[i] - rate[i]);
            (self.offset[i] + f64::from(seconds) * rate[i]) as f32
        })
    }
}

struct Slot {
    bindings: LakeBindings,
    boundary: SurfaceBoundary,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    mesh: LakeMesh,
    first: usize,
    shore: wgpu::TextureView,
    /// `shore` on the CPU, for `relief_at`.
    shore_pixels: Vec<u8>,
    count: u32,
    geometry_key: (usize, [u32; 4], u32, bool),
    horizon: bool,
    ready: bool,
}
/// What the lakes compile and bake for one (samples, format), prepared on a worker.
struct LakePrograms {
    water: LakePipeline,
    scene: SceneCopyPipelines,
    foam: super::wake_foam::WakeFoamPipeline,
    noise: wgpu::TextureView,
    map: MapEnvironment,
}

fn lake_job(config: (u32, wgpu::TextureFormat)) -> crate::pipeline_jobs::PipelineJobKey {
    crate::pipeline_jobs::PipelineJobKey::new("lakes", 0, crate::pipeline_jobs::hash_config(&config))
}

impl LakePrograms {
    fn build(device: &wgpu::Device, queue: &wgpu::Queue, config: (u32, wgpu::TextureFormat)) -> Self {
        let (samples, format) = config;
        let map = MapEnvironment::new(device);
        map.stand_in(queue);
        Self {
            water: LakePipeline::new(device, format, samples, jka_ninja::lake_wake_slang().as_deref()),
            scene: SceneCopyPipelines::with_mirror(device, samples, format),
            foam: super::wake_foam::WakeFoamPipeline::new(device),
            noise: LakePipeline::noise(device, queue, &super::lake_noise::lake_noise(), 128),
            map,
        }
    }
}

pub(super) struct LakeRenderer {
    /// Samples and format its pipelines draw into.
    config: (u32, wgpu::TextureFormat),
    pub scene: SceneCopy,
    pipeline: LakePipeline,
    noise: wgpu::TextureView,
    normal: wgpu::TextureView,
    /// The surface over the eye above its pool's plane, solved with this frame's uniforms.
    eye_sample: Option<super::eye_wave::EyeWaveSample>,
    /// Source water normal frames the slot bindings were built with.
    source_view: Option<wgpu::TextureView>,
    slots: [Option<Slot>; OCEAN_MAX_SURFACES],
    map: MapEnvironment,
    faces: Option<[wgpu::TextureView; 6]>,
    environment: Option<wgpu::BindGroup>,
    environment_view: Option<wgpu::TextureView>,
    pub(super) resources: Option<(Option<wgpu::TextureView>, Option<wgpu::TextureView>)>,
    planar_view: Option<wgpu::TextureView>,
    ripple_view: Option<wgpu::TextureView>,
    ripples: Option<blue_water_gpu::lake_ripples::RippleAtlas>,
    wake_tracker: super::lake_wakes::LakeWakes,
    drift: WindDrift,
    /// The Fluid Ninja lake wake window and its bound outputs (cg_waterwake).
    ninja_lake: super::ninja_lake::NinjaLake,
    ninja_views: Option<(wgpu::TextureView, wgpu::TextureView)>,
    /// `RoomLights::revision` of the slot bindings.
    room_revision: u64,
    /// Fluid Ninja inputs for the lake wake, loaded on first use.
    ninja_assets: Option<NinjaLakeAssets>,
    ninja_assets_failed: bool,
}

/// The Fluid Ninja lake inputs: Coast simulation images and flow map.
pub(super) struct NinjaLakeAssets {
    pub simulation: [wgpu::TextureView; 4],
    pub flow: wgpu::TextureView,
}

// 32 cells across, 0.5m near spacing, doubling toward a finite outer ring.
// Keep the upstream snapping/morph topology. Sky-qualified water adds a flat,
// eight-triangle continuation beyond the quiet outer ring.
struct LakeMesh {
    map: blue_water_gpu::geometry::Clipmap,
    scale: f32,
    vertices: Vec<LakeVertex>,
    indices: Vec<u32>,
    fills: Vec<std::ops::Range<u32>>,
    rings: Vec<u32>,
    /// Zero amplitude: one flat quad over the clipmap's reach, no rings.
    flat: bool,
}
impl LakeMesh {
    #[cfg(test)]
    fn new(bounds: [f32; 4]) -> Self {
        Self::extended(bounds, None, false)
    }
    fn extended(bounds: [f32; 4], horizon: Option<f32>, flat: bool) -> Self {
        let extent = (bounds[2] - bounds[0]).max(bounds[3] - bounds[1]) / OCEAN_UNITS_PER_METER;
        let mut levels = if horizon.is_some() { 4 } else { 1 };
        while levels < 10 && 8.0 * ((1u32 << (levels - 1)) as f32) * 0.9 < extent {
            levels += 1;
        }
        let map = blue_water_gpu::geometry::Clipmap::new(32, levels);
        let scale = (0.5 / map.cell(0) as f32).max(extent / (4096.0 * 0.9));
        let inner = map.half(levels - 1) as f32 * scale;
        let outer_level = (levels - 1) as f32;
        let mut mesh = if flat {
            // Nothing displaces a zero-amplitude surface, so the rings would
            // only rasterize the same plane. One quad spans the clipmap's
            // whole reach about the same snapped centre (vertex w = 1: placed
            // relative to the outer level's frame, like the horizon strip),
            // so footprint clipping, the far clip and the horizon join match.
            let vertices = [[-1.0f32, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]]
                .map(|p| LakeVertex {
                    position: [p[0] * inner, 0.0, p[1] * inner],
                    lake: [0.0, 0.0, outer_level, 1.0],
                })
                .to_vec();
            Self {
                map,
                scale,
                vertices,
                indices: vec![0, 1, 2, 2, 1, 3],
                fills: Vec::new(),
                rings: Vec::new(),
                flat: true,
            }
        } else {
            let built = blue_water_gpu::geometry::build(map, 512.0);
            let end = built.rings[levels - 1] + 32 * 32 * 3 / 4 * 6;
            let vertices = built
                .vertices
                .iter()
                .take((33 * 33 * levels) as usize)
                .map(|v| LakeVertex {
                    position: [v.position[0] * scale, 0.0, v.position[1] * scale],
                    lake: [0.0, 0.0, v.level[0], 0.0],
                })
                .collect();
            Self {
                map,
                scale,
                vertices,
                indices: built.indices[..end as usize].to_vec(),
                fills: built.fills,
                rings: built.rings,
                flat: false,
            }
        };
        if let Some(far) = horizon {
            // Eight triangles connect the quiet outer ring to the far plane.
            // Exact sky-contact clipping still runs per pixel. At least four
            // levels put this join beyond the 32m displacement fade.
            let outer = far.max(inner * 2.0);
            let corners = [[-1., -1.], [-1., 1.], [1., 1.], [1., -1.]];
            for side in 0..4 {
                let a = corners[side];
                let b = corners[(side + 1) % 4];
                let base = mesh.vertices.len() as u32;
                for (p, radius) in [(a, inner), (b, inner), (a, outer), (b, outer)] {
                    mesh.vertices.push(LakeVertex {
                        position: [p[0] * radius, 0., p[1] * radius],
                        lake: [0., 0., outer_level, 1.],
                    });
                }
                mesh.indices
                    .extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
            }
        }
        mesh
    }
    fn count(&self, first: usize) -> u32 {
        if self.flat {
            return self.indices.len() as u32;
        }
        self.fills[first].len() as u32 + self.indices.len() as u32 - self.rings[first]
    }
}

const SHORE_SIZE: u32 = 128;

/// lake.slang `jka_lake_surface`: the relief's height (metres above the plane) at `xz` (metres), `eye_height` metres
/// under the eye. Without the players' ripples, which only tilt the normal.
fn relief_at(lake: &LakeUniforms, shore: &[u8], xz: [f32; 2], eye_height: f32) -> f32 {
    if lake.deformation[1] < 0.5 || lake.deformation[0] <= 0.0 { return 0.0; }
    let t = ((eye_height.abs() - 12.0) / 20.0).clamp(0.0, 1.0);
    let kept = 1.0 - t * t * (3.0 - 2.0 * t);
    if kept <= 0.0 { return 0.0; }
    let noise = super::lake_noise::lake_noise();
    let size = (noise.len() as f32).sqrt() as usize;
    // Bilinear between texel centres, as the samplers read.
    let bilinear = |u: f32, v: f32, size: usize, repeat: bool, texel: &dyn Fn(usize) -> f32| {
        let (x, y) = (u * size as f32 - 0.5, v * size as f32 - 0.5);
        let index = |i: f32| if repeat { (i as i64).rem_euclid(size as i64) as usize } else { (i as i64).clamp(0, size as i64 - 1) as usize };
        let (x0, y0) = (x.floor(), y.floor());
        let row = |y: f32| {
            let (a, b) = (texel(index(y) * size + index(x0)), texel(index(y) * size + index(x0 + 1.0)));
            a + (b - a) * (x - x0)
        };
        let (top, bottom) = (row(y0), row(y0 + 1.0));
        top + (bottom - top) * (y - y0)
    };
    let stretch = lake.deformation[3].max(1.0);
    let (dx, dz) = (lake.wind[0] / stretch.sqrt(), lake.wind[1] / stretch.sqrt());
    let first = bilinear(xz[0] / (32.0 * stretch) - dx * 0.09762, xz[1] / (32.0 * stretch) - dz * 0.09762, size, true, &|i| noise[i][0]);
    let second = bilinear(xz[1] / (40.0 * stretch) + dx * 0.030582 - dz * 0.081791, -xz[0] / (40.0 * stretch) + dx * 0.081791 + dz * 0.030582, size, true, &|i| noise[i][0]);
    let shore = bilinear((xz[0] - lake.mask[0]) * lake.mask[2], (xz[1] - lake.mask[1]) * lake.mask[3], SHORE_SIZE as usize, false,
        &|i| f32::from(shore[i]) / 255.0);
    (first * 0.6 + second * 0.4) * kept * lake.deformation[0] * shore
}

// Cached shoreline attenuation, sampled once per vertex. Conservative texel padding
// pins the real outline (including hole rims); no per-frame edge searches are needed.
fn shore_pixels(bounds: [f32; 4], edges: &[[f32; 4]], size: u32) -> Vec<u8> {
    let step = [
        (bounds[2] - bounds[0]) / size as f32,
        (bounds[3] - bounds[1]) / size as f32,
    ];
    let padding = step[0].hypot(step[1]);
    (0..size * size)
        .map(|i| {
            let p = [
                bounds[0] + (i % size) as f32 * step[0] + step[0] * 0.5,
                bounds[1] + (i / size) as f32 * step[1] + step[1] * 0.5,
            ];
            let distance = edges
                .iter()
                .map(|e| {
                    let d = [e[2] - e[0], e[3] - e[1]];
                    let t = (((p[0] - e[0]) * d[0] + (p[1] - e[1]) * d[1])
                        / (d[0] * d[0] + d[1] * d[1]).max(1e-8))
                    .clamp(0.0, 1.0);
                    (p[0] - e[0] - t * d[0]).hypot(p[1] - e[1] - t * d[1])
                })
                .fold(f32::INFINITY, f32::min);
            let t = ((distance - padding) / (0.75 * OCEAN_UNITS_PER_METER)).clamp(0.0, 1.0);
            (t * t * (3.0 - 2.0 * t) * 255.0) as u8
        })
        .collect()
}
fn shoreline(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pixels: &[u8],
) -> wgpu::TextureView {
    const SIZE: u32 = SHORE_SIZE;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cached lake shoreline fade"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE),
            rows_per_image: Some(SIZE),
        },
        texture.size(),
    );
    texture.create_view(&Default::default())
}
impl OceanGpu {
    pub(super) fn lakes_ready(&self, config: (u32, wgpu::TextureFormat)) -> bool {
        self.lakes.as_ref().is_some_and(|r| r.config == config)
    }

    pub(super) fn request_lakes(
        &self, jobs: &mut crate::pipeline_jobs::PipelineJobManager,
        device: &wgpu::Device, queue: &wgpu::Queue, config: (u32, wgpu::TextureFormat),
    ) {
        if self.lakes_ready(config) { return; }
        let (device, queue) = (device.clone(), queue.clone());
        jobs.request(lake_job(config), "lakes", move || LakePrograms::build(&device, &queue, config));
    }

    /// Take the lakes for this target from their worker. Until then the host keeps the authored water.
    pub(super) fn ensure_lakes(
        &mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager,
        device: &wgpu::Device, queue: &wgpu::Queue, target: (u32, u32, u32, wgpu::TextureFormat),
    ) -> bool {
        let config = (target.2, target.3);
        if self.lakes_ready(config) { return true; }
        let Some(programs) = jobs.take_ready::<LakePrograms>(lake_job(config)) else {
            self.lakes = None;
            self.request_lakes(jobs, device, queue, config);
            return false;
        };
        rverbose!(1, "[ENVIRONMENT READY] lakes activated {config:?}");
        match self.lakes.as_mut() {
            // Only the pipelines follow the target: shorelines, wakes and bindings stay.
            Some(r) => {
                r.config = config;
                r.pipeline.pipeline = programs.water.pipeline;
                r.pipeline.wireframe = programs.water.wireframe;
                if r.scene.pipelines().format() == programs.scene.format() {
                    r.scene.set_pipelines(programs.scene);
                } else {
                    r.scene = SceneCopy::with_pipelines(device, target.0, target.1, programs.scene);
                    // Every slot binds the copies: rebind in `prepare_lakes`.
                    r.resources = None;
                }
            }
            None => self.lakes = Some(LakeRenderer {
                config,
                scene: SceneCopy::with_pipelines(device, target.0, target.1, programs.scene),
                pipeline: programs.water,
                noise: programs.noise,
                eye_sample: None,
                normal: self.lake_normal.clone(),
                source_view: None,
                slots: std::array::from_fn(|_| None),
                map: programs.map,
                faces: None,
                environment: None,
                environment_view: None,
                resources: None,
                room_revision: 0,
                planar_view: None,
                ripple_view: None,
                ripples: None,
                wake_tracker: Default::default(),
                drift: WindDrift::default(),
                ninja_lake: super::ninja_lake::NinjaLake::new(device, programs.foam),
                ninja_views: None,
                ninja_assets: None,
                ninja_assets_failed: false,
            }),
        }
        true
    }

    pub fn set_lake_actors(
        &mut self,
        sources: &std::sync::Arc<Vec<super::interaction::ActorSample>>,
    ) {
        if self.settings.backend == 3 {
            self.lake_actors = std::sync::Arc::clone(sources);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_lakes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &crate::camera::Camera,
        key: (u32, u32, u32, wgpu::TextureFormat),
        jitter: [f32; 2],
        dt: f32,
        frame: u32,
        pvs: &[Option<OceanPvsTileMask>; OCEAN_MAX_SURFACES],
        sky_pvs_mask: super::OceanSlotMask,
        sky_faces: Option<[&wgpu::TextureView; 6]>,
        sky: Option<&blue_water_sky::EnvironmentMap>,
        aerial: Option<&blue_water_render::AerialVolume>,
        cloud: Option<&blue_water_clouds::CloudShadow>,
        seconds: f32,
        planar: Option<super::PlanarCaptures<'_>>,
        camera_water_surface: f32,
        lake_rain: Option<blue_water_gpu::lake_rain::Rain<'_>>,
        ninja_actors: &[jka_river::river_ninja::ActorSample],
        ninja_load: impl FnOnce(bool) -> Result<super::NinjaOceanAssets, String>,
    ) {
        let sunless = self.room_lights.active();
        // No sun on this map: nor a native sky, which it does not show.
        let sky = sky.filter(|_| !sunless);
        let Some(r) = self.lakes.as_mut() else { return; };
        if (r.scene.key.0, r.scene.key.1) != (key.0, key.1) {
            r.scene = SceneCopy::with_pipelines(device, key.0, key.1, r.scene.pipelines().clone());
            // Every slot binds the copies: rebind below.
            r.resources = None;
        }
        if r.scene.set_mirror_divisor(device, self.settings.reflections.divisor()) { r.resources = None; }
        let ripple_origin = super::lake_wakes::LakeWakes::origin(camera.position.to_array());
        let wake_enabled = self.settings.lake.wake_strength > 0.0;
        let wake_visible: [_; OCEAN_MAX_SURFACES] = std::array::from_fn(|i| {
            let sky = self.sky_extend.region(i, sky_pvs_mask).is_some();
            Self::native_pool_visible(pvs[i], sky)
        });
        if wake_enabled {
            let bodies: Vec<_> = self
                .promoted_surfaces
                .iter()
                .filter(|p| {
                    p.descriptor.index < OCEAN_MAX_SURFACES && wake_visible[p.descriptor.index]
                })
                .map(|p| {
                    let i = p.descriptor.index;
                    let sky = self.sky_extend.region(i, sky_pvs_mask);
                    (i, p.descriptor.surface, sky)
                })
                .collect();
            r.wake_tracker.update(
                &self.lake_actors,
                seconds,
                camera.position.to_array(),
                &bodies,
                &self.masks,
            );
        } else {
            r.wake_tracker.clear();
        }
        let ripple_stamps: Vec<_> = (0..OCEAN_MAX_SURFACES)
            .map(|i| {
                if wake_visible[i] {
                    r.wake_tracker.stamps(
                        i,
                        seconds,
                        ripple_origin,
                        self.settings.lake.wake_strength,
                    )
                } else {
                    Vec::new()
                }
            })
            .collect();
        // Atlas layers are a smaller budget than BSP surface slots. Reserve
        // player wakes first, then stamp nearby rain on the remaining planes.
        let mut layers = [None; OCEAN_MAX_SURFACES];
        let mut next = 0;
        for wakes in [true, false] {
            for promoted in &self.promoted_surfaces {
                let i = promoted.descriptor.index;
                if i >= OCEAN_MAX_SURFACES || !wake_visible[i] || layers[i].is_some()
                    || ripple_stamps[i].is_empty() == wakes
                    || next >= blue_water_gpu::lake_ripples::LAYERS as usize { continue; }
                let surface = promoted.descriptor.surface;
                let drops = lake_rain.filter(|_| {
                    let x = camera.position.x;
                    let z = camera.position.z;
                    let half = blue_water_gpu::lake_ripples::SPAN * OCEAN_UNITS_PER_METER * 0.5;
                    surface.minimum[0] <= x + half && surface.maximum[0] >= x - half
                        && surface.minimum[1] <= z + half && surface.maximum[1] >= z - half
                });
                if !wakes && drops.is_none() { continue; }
                let atlas = r.ripples.get_or_insert_with(|| blue_water_gpu::lake_ripples::RippleAtlas::new(device));
                if drops.is_some() { atlas.enable_rain(device); }
                atlas.encode_layer(queue, encoder, next, &ripple_stamps[i],
                    drops.map(|d| (ripple_origin, surface.plane_height, d)));
                layers[i] = Some(next);
                next += 1;
            }
        }
        // Fluid Ninja lake wake (cg_waterwake).
        let ninja_on = jka_ninja::INCLUDED && jka_river::river_ninja::wake_enabled();
        if ninja_on && r.ninja_assets.is_none() && !r.ninja_assets_failed {
            match ninja_load(true) {
                Ok(a) => {
                    let [flow, ..] = a.material;
                    r.ninja_assets = Some(NinjaLakeAssets { simulation: a.simulation, flow });
                }
                Err(e) => { eprintln!("[LAKE NINJA] inputs unavailable: {e}"); r.ninja_assets_failed = true; }
            }
        }
        let ninja = if let (true, Some(assets)) = (ninja_on, r.ninja_assets.as_ref()) {
            let pools: Vec<_> = self.promoted_surfaces.iter()
                .filter(|p| p.descriptor.index < OCEAN_MAX_SURFACES && wake_visible[p.descriptor.index])
                .map(|p| {
                    let s = p.descriptor.surface;
                    super::ninja_lake::LakePool { index: p.descriptor.index, plane: s.plane_height,
                        bounds: [s.minimum[0], s.minimum[1], s.maximum[0], s.maximum[1]] }
                })
                .collect();
            r.ninja_lake.prepare(device, queue, encoder, seconds, camera.position.to_array(), ninja_actors,
                &pools, &self.masks, assets)
        } else {
            r.ninja_lake.idle(queue);
            None
        };
        let ninja_views = ninja.as_ref().map(|n| (n.0.clone(), n.1.clone()));
        let ninja_bind = ninja.as_ref().map(|n| (&n.0, &n.1, &n.2, n.3, &n.4));
        let faces = sky_faces.map(|f| f.map(Clone::clone));
        if r.faces != faces {
            match sky_faces {
                Some(faces) => r.map.bake(device, encoder, faces),
                None => r.map.stand_in(queue),
            }
            r.faces = faces;
        }
        let fallback = &r.map.map;
        let light = CelestialLight {
            direction: glam::Vec3::from_array(
                self.environment.sun_direction_intensity[..3]
                    .try_into()
                    .unwrap(),
            ) * -1.0,
            color: glam::Vec3::from_array(self.environment.sun_color[..3].try_into().unwrap()),
            intensity: if sunless { 0.0 } else { self.environment.map_sun_intensity() },
            night: false,
        };
        queue.write_buffer(
            &fallback.uniforms,
            0,
            bytemuck::bytes_of(&EnvironmentUniforms::new(
                &fallback.layout,
                0,
                &light,
                light.direction,
                -light.direction,
                0.5,
            )),
        );
        let (view, sampler, uniforms) = sky.map_or(
            (&fallback.view, &fallback.sampler, &fallback.uniforms),
            |s| (&s.view, &s.sampler, &s.uniforms),
        );
        if r.environment_view.as_ref() != Some(view) || r.pipeline.grade != self.water_grade {
            r.pipeline.grade = self.water_grade.clone();
            r.environment = Some(r.pipeline.environment(device, view, sampler, uniforms));
            r.environment_view = Some(view.clone());
        }
        let resources = (
            aerial.map(|a| a.volume_view.clone()),
            cloud.map(|c| c.view.clone()),
        );
        let planar_view = planar.map(|p| p.0.clone());
        let ripple_view = r.ripples.as_ref().map(|p| p.view.clone());
        let source_view = self.source_water_normal.clone();
        if r.resources.as_ref() != Some(&resources)
            || r.source_view != source_view
            || r.planar_view != planar_view
            || r.ripple_view != ripple_view
            || r.ninja_views != ninja_views
            || r.room_revision != self.room_lights.revision
        {
            // Bindings retain the viewport copies and live atmosphere resources between frames.
            for (index, slot) in r.slots.iter_mut().enumerate().filter_map(|(i, slot)| Some((i, slot.as_mut()?))) {
                slot.bindings = r.pipeline.bindings(
                    device,
                    &r.scene.color,
                    &r.scene.depth,
                    r.scene.mirror.as_ref(),
                    aerial.map(|a| (&a.volume_view, &a.sampler)),
                    cloud.map(|c| (&c.view, &c.sampler, &c.uniforms)),
                    Some(&slot.shore),
                    Some(&r.noise),
                    planar.map(|p| (p.0, p.1)),
                    Some(&r.normal),
                    self.source_water_normal.as_ref(),
                    r.ripples.as_ref().map(|p| &p.view),
                    self.sky_admission.as_ref().map(|a| &a.0),
                    ninja_bind,
                    self.room_lights.get(index).map(|room| &room.view),
                    self.pool_environments[index].as_ref(),
                    self.pool_cubemaps[index].as_ref().map(|cubemap| &cubemap.view),
                );
            }
            r.resources = Some(resources);
            r.planar_view = planar_view;
            r.source_view = source_view;
            r.ripple_view = ripple_view;
            r.ninja_views = ninja_views;
            r.room_revision = self.room_lights.revision;
        }
        for slot in r.slots.iter_mut().flatten() {
            slot.ready = false;
        }
        // The nearest plane over the eye, whose surface the lens can touch (`Renderer::promoted_pool_over`).
        let at = [camera.position.x, camera.position.z];
        let eye_pool = self.promoted_surfaces.iter()
            .map(|promoted| (promoted.descriptor.index, promoted.descriptor.surface))
            .filter(|(index, s)| *index < OCEAN_MAX_SURFACES && self.masks.contains(*index, at)
                && (0..2).all(|axis| at[axis] >= s.minimum[axis] && at[axis] <= s.maximum[axis]))
            .min_by(|a, b| (a.1.plane_height - camera.position.y).abs().total_cmp(&(b.1.plane_height - camera.position.y).abs()))
            .map(|(index, _)| index);
        r.eye_sample = None;
        let drift = r.drift.at(self.settings.wind, seconds);
        let reflections = self.settings.reflections;
        // The half-resolution pass traces one plane: under water the camera pool's underside, else what the top
        // of the nearest pool below the eye reflects.
        let sides = if camera_water_surface > crate::renderer::NO_WATER_SURFACE { blue_water_gpu::under_mirror::UNDERSIDE }
            else { blue_water_gpu::under_mirror::TOP_SIDE };
        let reflected_plane = (reflections.half_res_ssr() && sides == blue_water_gpu::under_mirror::TOP_SIDE).then(|| {
            let distance2 = |s: &super::OceanSurface| {
                let off = |axis: usize| (s.minimum[axis] - at[axis]).max(at[axis] - s.maximum[axis]).max(0.0);
                off(0).powi(2) + off(1).powi(2) + (camera.position.y - s.plane_height).powi(2)
            };
            self.promoted_surfaces.iter()
                .filter(|promoted| wake_visible.get(promoted.descriptor.index) == Some(&true))
                .map(|promoted| promoted.descriptor.surface)
                .filter(|s| camera.position.y > s.plane_height)
                .min_by(|a, b| distance2(a).total_cmp(&distance2(b)))
                .map(|s| s.plane_height)
        }).flatten();
        let mut mirror = None;
        let mut mirror_planar = None;
        for promoted in &self.promoted_surfaces {
            let index = promoted.descriptor.index;
            if index >= OCEAN_MAX_SURFACES {
                continue;
            }
            let extension = self.sky_extend.region(index, sky_pvs_mask);
            if !Self::native_pool_visible(pvs[index], extension.is_some()) {
                continue;
            }
            let horizon = extension.is_some() && self.sky_extend.infinite;
            let horizon_radius = if horizon {
                (camera.far_distance() / OCEAN_UNITS_PER_METER * 1.05).max(1_000_000.0)
            } else {
                0.0
            };
            let surface = promoted.descriptor.surface;
            let bounds = [
                surface.minimum[0],
                surface.minimum[1],
                surface.maximum[0],
                surface.maximum[1],
            ];
            let start = self.masks.ranges[index][0] as usize * 2;
            let count = self.masks.ranges[index][1] as usize * 2;
            // Amplitude is per pool after source hints; zero needs no relief mesh.
            let amplitude = pool_amplitude(&self.settings, &promoted.descriptor);
            let flat = amplitude <= 0.0;
            let geometry_key = (
                std::sync::Arc::as_ptr(&self.masks) as usize,
                bounds.map(f32::to_bits),
                horizon_radius.to_bits(),
                flat,
            );
            if r.slots[index]
                .as_ref()
                .is_none_or(|s| s.geometry_key != geometry_key)
            {
                let mesh = LakeMesh::extended(bounds, horizon.then_some(horizon_radius), flat);
                let rectangle = [
                    [bounds[0], bounds[1], bounds[2], bounds[1]],
                    [bounds[2], bounds[1], bounds[2], bounds[3]],
                    [bounds[2], bounds[3], bounds[0], bounds[3]],
                    [bounds[0], bounds[3], bounds[0], bounds[1]],
                ];
                let edges = self.masks.boundaries[index]
                    .as_deref()
                    .map(Vec::as_slice)
                    .filter(|edges| !edges.is_empty())
                    .unwrap_or(&rectangle);
                let shore_pixels = shore_pixels(bounds, edges, SHORE_SIZE);
                let shore = shoreline(device, queue, &shore_pixels);
                let bindings = r.pipeline.bindings(
                    device,
                    &r.scene.color,
                    &r.scene.depth,
                    r.scene.mirror.as_ref(),
                    aerial.map(|a| (&a.volume_view, &a.sampler)),
                    cloud.map(|c| (&c.view, &c.sampler, &c.uniforms)),
                    Some(&shore),
                    Some(&r.noise),
                    planar.map(|p| (p.0, p.1)),
                    Some(&r.normal),
                    self.source_water_normal.as_ref(),
                    r.ripples.as_ref().map(|p| &p.view),
                    self.sky_admission.as_ref().map(|a| &a.0),
                    ninja_bind,
                    self.room_lights.get(index).map(|room| &room.view),
                    self.pool_environments[index].as_ref(),
                    self.pool_cubemaps[index].as_ref().map(|cubemap| &cubemap.view),
                );
                use wgpu::util::DeviceExt;
                let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("finite lake clipmap indices"),
                    contents: bytemuck::cast_slice(&mesh.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                let mut boundary = SurfaceBoundary::zeroed();
                boundary.bounds = bounds;
                boundary.scale = [OCEAN_UNITS_PER_METER, 0.0, 0.0, 0.0];
                boundary.counts[0] = (count / 2) as u32;
                boundary.tiles = self.masks.tiles[index];
                boundary.triangles[..count]
                    .copy_from_slice(&self.masks.triangles[start..start + count]);
                boundary.prepare_candidates();
                boundary.counts[3] = 3;
                r.slots[index] = Some(Slot {
                    bindings,
                    boundary,
                    vertices: LakePipeline::vertices(device, &mesh.vertices),
                    count: mesh.count(0),
                    indices,
                    mesh,
                    first: 0,
                    shore,
                    shore_pixels,
                    geometry_key,
                    horizon,
                    ready: false,
                });
            }
            let slot = r.slots[index].as_mut().unwrap();
            slot.horizon = horizon;
            let camera = super::original_surface::surface_camera(
                camera,
                surface.plane_height,
                key.0,
                key.1,
                jitter,
                seconds,
                dt,
                frame,
            );
            queue.write_buffer(&slot.bindings.camera, 0, bytemuck::bytes_of(&camera));
            // The mirror is traced for one plane: pools at another height keep their own color.
            let mirrored = reflections.underside() && reflections.mode != super::WaterReflections::MAP && camera_water_surface > crate::renderer::NO_WATER_SURFACE
                && (camera_water_surface - surface.plane_height).abs() < 0.25 * OCEAN_UNITS_PER_METER;
            // Above the water the same pass traces what the nearest pool's plane reflects.
            let looked_up = reflected_plane.is_some_and(|plane| (plane - surface.plane_height).abs() < 0.25 * OCEAN_UNITS_PER_METER);
            if mirrored || looked_up { mirror = Some(camera); }
            if mirrored {
                mirror_planar = super::planar_underside(planar.filter(|_| reflections.mode == super::WaterReflections::PLANAR),
                    surface.plane_height, camera.position_time[1]);
            }
            let map_image = promoted.descriptor.environment
                .filter(|_| reflections.mode == super::WaterReflections::MAP && self.pool_environments[index].is_some());
            let eye = [camera.position_time[0], camera.position_time[2]];
            let centre = if extension.is_some() {
                eye
            } else {
                [
                    eye[0].clamp(
                        bounds[0] / OCEAN_UNITS_PER_METER,
                        bounds[2] / OCEAN_UNITS_PER_METER,
                    ),
                    eye[1].clamp(
                        bounds[1] / OCEAN_UNITS_PER_METER,
                        bounds[3] / OCEAN_UNITS_PER_METER,
                    ),
                ]
            };
            let distance = (eye[0] - centre[0])
                .hypot(eye[1] - centre[1])
                .hypot(camera.position_time[1]);
            let detail = slot.mesh.map.detail((distance / slot.mesh.scale) as f64);
            slot.first = detail.first;
            slot.count = slot.mesh.count(slot.first);
            let mut uniforms = LakeUniforms::new(aerial.is_some());
            uniforms.wind = [drift[0], drift[1], 0.0, 0.0];
            uniforms.underwater = [
                // Camera underwater: the Source $bottommaterial seen from below.
                f32::from(camera_water_surface > crate::renderer::NO_WATER_SURFACE),
                f32::from(mirrored || map_image.is_some() && reflections.underside()),
                (surface.plane_height - promoted.bottom).max(0.0) / OCEAN_UNITS_PER_METER,
                f32::from(sky.is_some()), // Native sky irradiance available for synthetic water colors.
            ];
            uniforms.room = self.room_lights.get(index).map_or([0.0; 4], |room| room.rect);
            uniforms.appearance[1] = 1.0; // Open-water material (reserved ABI slot).
            uniforms.frames = slot
                .mesh
                .map
                .frames(
                    (centre[0] / slot.mesh.scale) as f64,
                    (centre[1] / slot.mesh.scale) as f64,
                )
                .map(|f| {
                    [
                        f[0] * slot.mesh.scale,
                        f[1] * slot.mesh.scale,
                        f[2] * slot.mesh.scale,
                        f[3] / slot.mesh.scale,
                    ]
                });
            uniforms.clipmap = [32.0, centre[0], centre[1], detail.morph];
            uniforms.deformation = [
                amplitude * 0.0254,
                1.0,
                detail.first as f32,
                wave_stretch(amplitude),
            ];
            uniforms.offset[3] = f32::from(horizon);
            if let Some(layer) = layers[index] {
                uniforms.ripples = [
                    ripple_origin[0],
                    ripple_origin[1],
                    1.0 / blue_water_gpu::lake_ripples::SPAN,
                    layer as f32,
                ];
            }
            // Tidewater's water: the same colors, clarity and source hints.
            let (absorption, scattering) = super::tidewater::pool_medium(&self.settings, &promoted.descriptor);
            uniforms.fresh_absorption = [absorption[0], absorption[1], absorption[2], 0.0];
            uniforms.fresh_backscatter = [scattering[0], scattering[1], scattering[2], 0.0];
            // HL2's $refractamount.
            uniforms.transmission = [0.0, 0.026, 0.0, 0.0];
            uniforms.reflection[1] = if looked_up { 3.0 } else { f32::from(reflections.mode) };
            if self.settings.tidewater.source_hints {
                if let Some(roughness) = promoted.descriptor.roughness.filter(|v| v.is_finite()) {
                    uniforms.appearance[0] = roughness.clamp(0.08, 1.0);
                }
            }
            if reflections.mode == super::WaterReflections::MAP {
                uniforms.reflection = map_image.map_or([-1.0, 0.0, 0.0, 0.0], |image| [-1.0, 4.0, image.scale[0], image.scale[1]]);
            }
            if reflections.off() {
                uniforms.reflection = [-1.0, -1.0, 0.0, 0.0];
            }
            if reflections.mode == super::WaterReflections::CUBEMAP {
                uniforms.reflection = [-1.0, 0.0, 0.0, 0.0];
                if let Some(cubemap) = &self.pool_cubemaps[index] {
                    uniforms.reflection[1] = 5.0;
                    uniforms.cubemap = cubemap.shader_boxes(surface.plane_height);
                }
            }
            // w: how much of the scene (SSR/planar) replaces the sky; 0 leaves the sky only.
            uniforms.tint = [1.0, 1.0, 1.0, reflections.strength];
            if reflections.mode == super::WaterReflections::PLANAR {
                if let Some(slot) = planar.and_then(|(_, _, planes, _)| super::planar_slot(planes, surface.plane_height)) {
                    uniforms.reflection[0] = slot as f32;
                }
            }
            uniforms.mask = [
                bounds[0] / OCEAN_UNITS_PER_METER,
                bounds[1] / OCEAN_UNITS_PER_METER,
                OCEAN_UNITS_PER_METER / (bounds[2] - bounds[0]).max(0.001),
                OCEAN_UNITS_PER_METER / (bounds[3] - bounds[1]).max(0.001),
            ];
            queue.write_buffer(&slot.bindings.uniforms, 0, bytemuck::bytes_of(&uniforms));
            if eye_pool == Some(index) {
                let height = relief_at(&uniforms, &slot.shore_pixels, eye, camera.position_time[1]) * OCEAN_UNITS_PER_METER;
                r.eye_sample = Some(super::eye_wave::EyeWaveSample { slot: index, adapter: height, naive: height, native: Some(height),
                    eye_xz: at, time: self.elapsed });
            }
            // The coarse mesh is clipped to the exact footprint, including holes.
            let mut boundary = slot.boundary;
            boundary.sky_plane[0] = promoted.descriptor.surface.plane_height;
            boundary.sky_uv = self.sky_admission.as_ref().map_or([0.0; 4], |a| a.1);
            if let Some(sky) = extension {
                boundary.counts[1] = sky.count as u32;
                boundary.sky = sky.segments;
                boundary.shelf = sky.shelf;
            } else if let Some(pvs) = pvs[index] {
                boundary.counts[2] = 1;
                for (to, from) in boundary.pvs.iter_mut().zip(pvs.chunks_exact(4)) {
                    to.copy_from_slice(from);
                }
            }
            queue.write_buffer(&slot.bindings.boundary, 0, bytemuck::bytes_of(&boundary));
            slot.ready = true;
        }
        if let Some(target) = r.scene.mirror.as_mut() { target.prepare(device, queue, mirror.as_ref(), sides, mirror_planar); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_ripples_follow_wave_height_and_source_hints() {
        let mut settings = super::super::OceanSettings::default();
        assert!((settings.lake_amplitude() - DEFAULT_AMPLITUDE).abs() < 1e-4);
        let mut wavy = super::super::appearance::tests::pool(0, 0.8);
        wavy.source_deformation = Some(12.0);
        assert!(pool_amplitude(&settings, &wavy) > settings.lake_amplitude());
        settings.tidewater.source_hints = false;
        assert_eq!(pool_amplitude(&settings, &wavy), settings.lake_amplitude());
        settings.lake.wave_height = 9.0;
        assert_eq!(settings.lake_amplitude(), MAX_AMPLITUDE);
        settings.lake.wave_height = 0.0;
        assert_eq!(pool_amplitude(&settings, &wavy), 0.0);
    }

    #[test]
    fn lake_surface_follows_the_wind_without_jumping_when_it_changes() {
        let east = super::super::AtmosphericWind::default();
        let mut drift = WindDrift::default();
        let start = drift.at(east, 100.0);
        assert!((start[0] - 100.0).abs() < 1e-3 && start[1].abs() < 1e-3);
        let turned = super::super::AtmosphericWind { direction: 90.0, speed: 405.0, ..east };
        let same = drift.at(turned, 100.0);
        assert!((same[0] - start[0]).abs() < 1e-3 && (same[1] - start[1]).abs() < 1e-3, "{same:?}");
        let later = drift.at(turned, 101.0);
        assert!((later[0] - start[0]).abs() < 1e-3 && (later[1] - start[1] - 1.0).abs() < 1e-3, "{later:?}");
        let calm = super::super::AtmosphericWind { speed: 0.0, ..east };
        assert_eq!(drift.at(calm, 101.0), drift.at(calm, 500.0), "no wind, still water");
    }

    #[test]
    fn lake_horizon_adds_a_bounded_strip_outside_the_displacement_field() {
        let bounds = [-400., -400., 400., 400.];
        let mesh = LakeMesh::extended(bounds, Some(10_000.), false);
        let finite = LakeMesh::new(bounds);
        let outer = mesh.map.half(mesh.map.levels - 1) as f32 * mesh.scale;
        assert!(
            outer >= 64.0,
            "horizon join must lie beyond displacement fade"
        );
        let horizon: Vec<_> = mesh.vertices.iter().filter(|v| v.lake[3] == 1.0).collect();
        assert_eq!(horizon.len(), 16);
        assert!(horizon
            .iter()
            .all(|v| v.position[0].abs().max(v.position[2].abs()) >= outer));
        assert!(horizon.iter().any(|v| v.position[0].abs() == 10_000.));
        assert!(mesh.count(0) / 3 <= 16_000);
        assert!(finite.vertices.iter().all(|v| v.lake[3] == 0.0));
        assert!(mesh
            .indices
            .iter()
            .all(|&i| (i as usize) < mesh.vertices.len()));

        // Zero amplitude: one quad over the same reach, joined to the same strip.
        let flat = LakeMesh::extended(bounds, Some(10_000.), true);
        assert_eq!(flat.count(0), 6 + 8 * 3);
        assert!(flat.vertices.iter().all(|v| v.lake[3] == 1.0));
        assert!(flat.vertices[..4]
            .iter()
            .all(|v| v.position[0].abs() == outer && v.position[2].abs() == outer));
        assert!(flat.indices.iter().all(|&i| (i as usize) < flat.vertices.len()));
    }

    #[test]
    fn lake_clipmap_covers_finite_pools_with_a_small_bounded_budget() {
        for metres in [3.0, 50.0, 500.0, 10_000.0] {
            let extent = metres * OCEAN_UNITS_PER_METER;
            let mesh = LakeMesh::new([-extent, -extent, 0., 0.]);
            assert!(mesh
                .indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len()));
            assert!(mesh.count(0) / 3 <= 16_000);
            // Leave enough margin for the outer ring's independently snapped centre.
            let outer = mesh.map.levels - 1;
            let coverage = (mesh.map.half(outer) - mesh.map.cell(outer)) as f32 * mesh.scale;
            assert!(
                coverage >= metres,
                "pool size {metres} exceeds coverage {coverage}"
            );
            if outer > 0 {
                assert!(mesh.count(outer) < mesh.count(0));
            }
        }
    }

    #[test]
    fn lake_shore_fade_pins_outer_shores_and_hole_rims() {
        let edges = [
            [0., 0., 400., 0.],
            [400., 0., 400., 400.],
            [400., 400., 0., 400.],
            [0., 400., 0., 0.],
            [160., 160., 240., 160.],
            [240., 160., 240., 240.],
            [240., 240., 160., 240.],
            [160., 240., 160., 160.],
        ];
        let pixels = shore_pixels([0., 0., 400., 400.], &edges, 128);
        assert_eq!(pixels[32 * 128], 0, "outer shoreline must stay flat");
        assert_eq!(pixels[64 * 128 + 51], 0, "hole rim must stay flat");
        assert_eq!(
            pixels[32 * 128 + 32],
            255,
            "interior should keep the full relief"
        );
    }
}
impl OceanGpu {
    /// The pool the eye is in, whose source hints color the water around it. `water_surface`
    /// is the renderer's `camera_water_surface`. None: water without a promoted pool (an
    /// authored ocean box).
    pub fn lake_at(&self, eye: glam::Vec3, water_surface: f32) -> Option<&super::appearance::PromotedOcean> {
        let at = [eye.x, eye.z];
        self.promoted_surfaces.iter()
            .filter_map(|promoted| {
                let (index, s) = (promoted.descriptor.index, promoted.descriptor.surface);
                if index >= OCEAN_MAX_SURFACES { return None; }
                let inside = (0..2).all(|axis| at[axis] >= s.minimum[axis] && at[axis] <= s.maximum[axis])
                    && self.masks.contains(index, at);
                let extended = self.sky_extend.region(index, super::OceanSlotMask::MAX).is_some_and(|region| region.contains(at));
                // The plane first: another pool may lie above or below this one.
                let offset = (s.plane_height - water_surface).abs();
                (inside || extended).then_some((promoted, offset >= 0.75, !inside, offset))
            })
            .min_by(|a, b| (a.1, a.2).cmp(&(b.1, b.2)).then(a.3.total_cmp(&b.3)))
            .map(|(promoted, ..)| &promoted.descriptor)
    }

    /// The relief over the eye in pool `slot`, as the ocean's eye wave.
    pub(super) fn lake_eye_sample(&self, slot: usize) -> Option<super::eye_wave::EyeWaveSample> {
        self.lakes.as_ref()?.eye_sample.filter(|sample| sample.slot == slot)
    }

    /// The lakes' scene copy, for the view from below (`water_medium`).
    pub fn lake_scene(&self) -> Option<&SceneCopy> {
        self.lakes.as_ref().filter(|_| self.settings.backend == 3).map(|r| &r.scene)
    }
}

impl LakeRenderer {
    pub fn triangles(&self, index: usize) -> Option<u64> {
        self.slots
            .get(index)?
            .as_ref()
            .filter(|s| s.ready)
            .map(|s| u64::from(s.count) / 3)
    }
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: super::OceanSlotMask) -> (u32, u32, u64) {
        self.draw_mesh(pass, admitted, false)
    }
    pub fn draw_wireframe<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: super::OceanSlotMask) {
        self.draw_mesh(pass, admitted, true);
    }
    fn draw_mesh<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        admitted: super::OceanSlotMask,
        wireframe: bool,
    ) -> (u32, u32, u64) {
        let Some(env) = &self.environment else {
            return (0, 0, 0);
        };
        let pipeline = if wireframe {
            self.pipeline.wireframe.as_ref()
        } else {
            Some(&self.pipeline.pipeline)
        };
        let Some(pipeline) = pipeline else {
            return (0, 0, 0);
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(2, env, &[]);
        let mut draws = 0;
        for (i, slot) in self.slots.iter().enumerate() {
            let Some(s) = slot
                .as_ref()
                .filter(|s| s.ready && (admitted >> i & 1 != 0 || s.horizon))
            else {
                continue;
            };
            pass.set_bind_group(0, &s.bindings.camera_group, &[]);
            pass.set_bind_group(1, &s.bindings.material, &[]);
            pass.set_vertex_buffer(0, s.vertices.slice(..));
            pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
            if s.mesh.flat {
                pass.draw_indexed(0..s.mesh.indices.len() as u32, 0, 0..1);
                draws += 1;
            } else {
                pass.draw_indexed(s.mesh.fills[s.first].clone(), 0, 0..1);
                pass.draw_indexed(s.mesh.rings[s.first]..s.mesh.indices.len() as u32, 0, 0..1);
                draws += 2;
            }
        }
        (draws, 0, 0)
    }
}
