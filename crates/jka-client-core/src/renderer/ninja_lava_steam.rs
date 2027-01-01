//! r_lavaSteam 1 draws low smoke sprites, 3 plays JKA steam vents, and 4
//! draws wind-driven ground fog without actor simulation. Mode 2 uses Fluid Ninja
//! `MI_FVOL_PASSIVE_BOX_LavaSteam` over each promoted
//! lava sheet, ray marched by the shared `ninja_hvol` stage (lighting cache from the map's
//! sun shadows, half-resolution jittered march, UE composite) instead of UE's volumetric fog
//! grid: the steam's noise billows are far finer than froxel cells, and the march costs only
//! where a steam box is on screen. Density comes from the lava tile generator; the map's
//! light grid near the lava lights it. Nothing is allocated while it is off.
//!
//! Host fixes (not UE parity): one box per lava body, density cut at the first ceiling of
//! the exposure mask (no haze over terrain or caps above buried sheet parts), and a
//! per-frame selection of the bodies whose steam can reach the view (frustum, PVS and
//! areamask, the material's 20 m near fade). No selected body: no march and no
//! steam-driven post path, linear depth or froxel lighting uniform.
use super::{AssetSearchPath, Renderer};
use crate::renderer::ninja_hvol::VolumeParams;
use crate::renderer::ninja_hvol as hvol;
use crate::renderer::ninja_lava::exposure::LavaExposure;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
mod sprites;
mod efx;

/// Boxes marched per frame (nearest visible bodies); the body list itself is unbounded.
pub(in crate::renderer) const MAX_BOXES: usize = 16;
/// FadeByDistanceFromCamera (FadeOutDistance-Invert): zero density within this of the eye.
/// Mirrors lava_steam.wgsl: 10 m (host deviation from the authored 20 m, user choice).
const NEAR_FADE_CM: f32 = 1000.0;
/// Voxel size of the march / lighting cache, map units (about 1 m: about the 78 cm
/// VolumeNoise2 texel at Noise1Scale-UVW .01; 20 units cost ~1.8 ms on mp/ffa5).
const VOXEL_UNITS: f32 = 40.0;
const MAX_RESOLUTION: f32 = 512.0;
const MAX_CACHE: u32 = 64;

static MODE: AtomicU8 = AtomicU8::new(1);
pub fn mode() -> u8 { MODE.load(Ordering::Relaxed) }
pub fn set_mode(value: u8) { MODE.store(value.min(4), Ordering::Relaxed); }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SteamBoxGpu {
    centre_cm: [f32; 4],
    size_cm: [f32; 4],
    light: [f32; 4],
    /// Exposure grid: renderer origin x, z, cell size, plane height (map units).
    mask: [f32; 4],
    /// Grid cells x, z, first cell in the mask buffer.
    mask_dims: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SteamUniform {
    centre_time: [f32; 4],
    half_count: [f32; 4],
    resolution: [f32; 4],
    boxes: [SteamBoxGpu; MAX_BOXES],
}

struct Gpu {
    hv: hvol::Pipeline,
    /// The exposure the mask buffer and the cache capacity came from (identity).
    exposure: usize,
    /// Scene format of the composite pipeline (r_glow and other settings change it).
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    uniform: wgpu::Buffer,
    params: wgpu::Buffer,
    mask: wgpu::Buffer,
    target: Option<([u32; 2], hvol::Target)>,
    noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
    frame: u32,
    /// Temporal accumulation (r_hvolTemporal).
    history: hvol::History,
}

#[derive(Default)]
pub(in crate::renderer) struct NinjaLavaSteamState {
    pub(in crate::renderer) sprites: sprites::SteamSprites,
    pub(in crate::renderer) fog: super::snow_clouds::LavaFog,
    gpu: Option<Box<Gpu>>,
    failed: bool,
    active: bool,
    /// Per-frame scratch: (squared distance to the steam bounds, steam box index).
    selected: Vec<(f32, usize)>,
    /// The light on each of `selected`, this frame.
    light: Vec<SteamLight>,
    overflow_reported: bool,
}

/// The map's light on one lava body.
#[derive(Clone, Copy)]
pub(super) struct SteamLight {
    /// As `SteamBox::light`, but of the relit map.
    pub(super) color: Vec3,
    /// Its share of the light the map was made with, 0..1; 1 on a map that is not relit.
    pub(super) share: f32,
}

/// The melt's red light in the steam (r_lavaRedLight), as a steam colour.
fn melt_glow() -> Vec3 { super::ninja_lava::MELT_LIGHT * (0.4 * super::ninja_lava::red_light()) }

/// Of the daylight colour of the steam sprites, what the melt alone keeps lit (`COLOR` in lava_fog.rs).
const MELT_SHARE: f32 = 0.16;

impl SteamLight {
    /// Factor for a steam colour that was picked by daylight.
    pub(super) fn dim(&self) -> f32 { MELT_SHARE + (1.0 - MELT_SHARE) * self.share }
}

impl Renderer {
    /// The light on the steam of `selected`: the map's own, or on a relit map the light models would have there.
    fn light_lava_steam(&mut self, exposure: &LavaExposure) {
        let relight = self.entity_sun_relight();
        let relit = self.sun_override;
        let grid = self.world.as_ref().and_then(|world| world.entity_light_grid.as_ref()).filter(|_| relit);
        let boxes = self.ninja_lava.steam_boxes();
        let NinjaLavaSteamState { selected, light, .. } = &mut self.ninja_lava_steam;
        light.clear();
        light.extend(selected.iter().map(|&(_, index)| {
            let b = &boxes[index];
            let own = SteamLight { color: Vec3::from_array(b.light), share: 1.0 };
            let Some(grid) = grid else { return own; };
            let body = &exposure.bodies[b.body];
            let (mut old, mut new) = (Vec3::ZERO, Vec3::ZERO);
            for [x, z] in [[0.5, 0.5], [0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] {
                let at = Vec3::new(body.min[0] + (body.max[0] - body.min[0]) * x, body.plane + 16.0,
                    body.min[2] + (body.max[2] - body.min[2]) * z);
                let origin = crate::scene::jka_position(at.to_array());
                let (Some(was), Some(is)) = (grid.sample_classic_entity_light(origin),
                    super::sample_entity_classic_light(grid, origin, relight)) else { continue; };
                old += Vec3::from_array(was.ambient) + Vec3::from_array(was.directed);
                new += Vec3::from_array(is.ambient) + Vec3::from_array(is.directed);
            }
            if old.max_element() <= 0.0 { return own; }
            SteamLight {
                color: own.color * new / old.max(Vec3::splat(1.0)),
                share: (new.element_sum() / old.element_sum()).clamp(0.0, 1.0),
            }
        }));
    }

    /// After `prepare_ninja_lava`, before frame planning: true when the steam is marched
    /// this frame. The caller then enables the post path, linear depth and the froxel
    /// lighting uniform. `view_proj` and `area_mask` describe the main view.
    pub(in crate::renderer) fn prepare_ninja_lava_steam(&mut self, lava_wanted: bool, camera: Vec3,
        view_proj: Mat4, area_mask: Option<&[u8; 32]>) -> bool {
        let mode = mode();
        let state = &mut self.ninja_lava_steam;
        state.active = false;
        state.sprites.count = 0;
        let sprite_mode = matches!(mode, 1 | 3);
        if !sprite_mode || !lava_wanted || state.sprites.jka != (mode == 3) {
            state.sprites = Default::default();
            state.sprites.jka = mode == 3;
        }
        state.fog.active = false;
        if mode != 4 || !lava_wanted { state.fog = Default::default(); }
        if mode != 2 { state.gpu = None; }
        if !lava_wanted || mode == 0 { return false; }
        if mode == 2 && (state.failed || !self.world.as_ref().is_some_and(|w| w.froxel_bind_group.is_some())) {
            return false;
        }
        let Some(exposure) = self.ninja_lava.exposure().cloned() else { return false; };
        {
            let visibility = self.world.as_ref().and_then(|world| world.visibility.as_ref())
                .filter(|_| self.pvs_mode != super::PvsMode::Off);
            let cluster = visibility.and_then(|vis| vis.cluster_at(crate::scene::jka_position(camera.to_array())));
            let area_mask = area_mask.filter(|_| cluster.is_some());
            let near_fade = NEAR_FADE_CM / crate::ninja_fire_debug::CM_PER_MAP_UNIT;
            let state = &mut self.ninja_lava_steam;
            state.selected.clear();
            for (index, b) in self.ninja_lava.steam_boxes().iter().enumerate() {
                let Some((min, mut max)) = exposure.steam_bounds(b.body) else { continue; };
                if mode != 2 {
                    let top = match mode { 3 => efx::TOP, 4 => super::snow_clouds::LavaFog::TOP, _ => sprites::TOP };
                    max[1] = max[1].min(exposure.bodies[b.body].plane + top);
                }
                let (lo, hi) = (Vec3::from_array(min), Vec3::from_array(max));
                let distance_sq = camera.clamp(lo, hi).distance_squared(camera);
                let range = if mode == 4 { super::snow_clouds::LavaFog::RANGE } else { sprites::RANGE };
                if mode != 2 && distance_sq > range * range { continue; }
                // Every point of the bounds inside the near fade: no density reaches the view.
                if mode == 2 && (camera - lo).abs().max((camera - hi).abs()).length() <= near_fade {
                    continue;
                }
                let inside = camera.cmpge(lo).all() && camera.cmple(hi).all();
                if !inside {
                    if !super::aabb_intersects_clip_frustum(min, max, view_proj) {
                        continue;
                    }
                    let leaves = exposure.bodies.get(b.body).and_then(|body| body.steam_leaves.as_deref());
                    if let (Some(vis), Some(leaves)) = (visibility, leaves) {
                        if !vis.leaves_visible(cluster, leaves, area_mask) {
                            continue;
                        }
                    }
                }
                state.selected.push((distance_sq, index));
            }
            if state.selected.is_empty() {
                return false;
            }
            if state.selected.len() > MAX_BOXES {
                state.selected.sort_by(|a, b| a.0.total_cmp(&b.0));
                if !state.overflow_reported {
                    log::warn!("[NINJA LAVA] {} steam bodies in view, using the nearest {MAX_BOXES}", state.selected.len());
                    state.overflow_reported = true;
                }
                state.selected.truncate(MAX_BOXES);
            }
        }
        self.light_lava_steam(&exposure);
        if mode == 4 {
            self.prepare_lava_fog(&exposure, camera);
            return false; // Drawn like the weather's ground fog, see `fog.active`.
        }
        if sprite_mode {
            self.prepare_steam_sprites(&exposure, camera, view_proj);
            return false; // No volume or linear-depth prepass.
        }
        let key = (Arc::as_ptr(&exposure) as usize, self.scene_format());
        if self.ninja_lava_steam.gpu.as_ref().is_none_or(|gpu| (gpu.exposure, gpu.format) != key) {
            match Gpu::new(self, &exposure) {
                Ok(gpu) => self.ninja_lava_steam.gpu = Some(Box::new(gpu)),
                Err(error) => {
                    log::warn!("[NINJA LAVA] Lava steam unavailable ({error})");
                    self.ninja_lava_steam.failed = true;
                    return false;
                }
            }
        }
        let Some(tile) = self.ninja_lava.tile_view() else { return false; };
        let time = self.ninja_lava.time();
        let boxes = self.ninja_lava.steam_boxes();
        let NinjaLavaSteamState { gpu, selected, light, .. } = &mut self.ninja_lava_steam;
        let gpu = gpu.as_mut().expect("created above");
        if gpu.group.as_ref().is_none_or(|(old, _)| old != tile) {
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Ninja lava steam material"),
                layout: &gpu.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: gpu.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(tile) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&gpu.noise) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
                    wgpu::BindGroupEntry { binding: 4, resource: gpu.mask.as_entire_binding() },
                ],
            });
            gpu.group = Some((tile.clone(), group));
        }
        // The march box is the union of this frame's ceiling-clipped volumes; the material
        // still evaluates each body's full authored box (edge mask, vertical gradient).
        let (centre, half) = union_box(selected.iter().filter_map(|&(_, index)| exposure.steam_bounds(boxes[index].body)));
        let resolution = (2.0 * half).to_array().map(|size| (size / VOXEL_UNITS).ceil().clamp(1.0, MAX_RESOLUTION));
        let mut uniform = SteamUniform::zeroed();
        uniform.centre_time = centre.extend(time).to_array();
        uniform.half_count = half.extend(selected.len() as f32).to_array();
        uniform.resolution = [resolution[0], resolution[1], resolution[2], 0.0];
        for ((slot, &(_, index)), light) in uniform.boxes.iter_mut().zip(selected.iter()).zip(light.iter()) {
            let b = &boxes[index];
            let body = &exposure.bodies[b.body];
            let grid = body.grid;
            *slot = SteamBoxGpu {
                centre_cm: [b.centre_cm[0], b.centre_cm[1], b.centre_cm[2], 0.0],
                size_cm: [b.size_cm[0], b.size_cm[1], b.size_cm[2], 0.0],
                light: (light.color + melt_glow()).extend(0.0).to_array(),
                mask: [grid.origin[0], grid.origin[1], grid.cell, body.plane],
                mask_dims: [grid.dims[0] as f32, grid.dims[1] as f32, grid.offset as f32, 0.0],
            };
        }
        self.queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&uniform));
        self.ninja_lava_steam.active = true;
        true
    }

    /// Mode 4 over the selected bodies. The caller gives it a scene target if it is active.
    fn prepare_lava_fog(&mut self, exposure: &Arc<LavaExposure>, eye: Vec3) {
        let key = (self.scene_format(), self.msaa_samples);
        let seconds = self.snow_wind_seconds();
        let wind = self.weather_wind.sanitize().at(seconds);
        let Some(world) = self.world.as_ref() else { return };
        let boxes = self.ninja_lava.steam_boxes();
        let NinjaLavaSteamState { fog, selected, light, .. } = &mut self.ninja_lava_steam;
        let bodies = selected.iter().zip(light.iter()).map(|(&(_, index), light)| (boxes[index].body, light.color));
        fog.prepare(&self.device, &self.queue, &mut self.pipeline_jobs, key, exposure, &world.lava_faces, bodies, melt_glow(),
            eye, wind, seconds, crate::renderer::ninja_lava::lights::tile_mapping(self.ninja_lava.time()));
    }
}

impl NinjaLavaSteamState {
    /// Lighting cache, march and composite onto the HDR scene (before post), after the
    /// other Ninja volumes. `lights` is the froxel lighting group (sun, shadows). Takes
    /// explicit renderer fields so it can run while other frame borrows are live.
    pub(in crate::renderer) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        lights: Option<&wgpu::BindGroup>,
        scene_texture: &wgpu::Texture,
        scene: &wgpu::TextureView,
        linear_depth: &wgpu::TextureView,
        unjittered_view_proj: Mat4,
        camera: Vec3,
    ) {
        if !self.active { return; }
        let Some(lights) = lights else { return; };
        let Some(gpu) = self.gpu.as_mut() else { return; };
        // A target recreated in a different format this frame: skip, prepare rebuilds.
        if scene_texture.format() != gpu.format { return; }
        let viewport = [scene_texture.width().max(1), scene_texture.height().max(1)];
        if gpu.target.as_ref().is_none_or(|(size, _)| *size != viewport) {
            gpu.target = Some((viewport, gpu.hv.create_target(device, &gpu.params, viewport)));
            gpu.history.reset();
        }
        let (prev_view_proj, temporal) = gpu.history.frame_params(unjittered_view_proj, camera);
        let params = VolumeParams {
            unjittered_inv_view_proj: unjittered_view_proj.inverse().to_cols_array_2d(),
            prev_view_proj,
            view_proj: unjittered_view_proj.to_cols_array_2d(),
            jitter: [[0.0; 4]; 4],
            grid: [0; 4],
            grid_z: [0.0; 4],
            view: camera.extend(0.0).to_array(),
            misc: [viewport[0] as f32, viewport[1] as f32, 0.0, 0.0],
            frame: [gpu.frame, hvol::DOWNSAMPLE, temporal[0], temporal[1]],
        };
        gpu.frame = gpu.frame.wrapping_add(1);
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&params));
        let (Some((_, group)), Some((_, target))) = (&gpu.group, &gpu.target) else { return; };
        gpu.hv.encode(device, encoder, &gpu.params, target, lights, group, linear_depth, scene);
        gpu.history.encoded(unjittered_view_proj, camera);
    }
}

/// Axis-aligned union of renderer-space bounds (map units): centre, half extent.
fn union_box(bounds: impl Iterator<Item = ([f32; 3], [f32; 3])>) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for (lo, hi) in bounds {
        min = min.min(Vec3::from_array(lo));
        max = max.max(Vec3::from_array(hi));
    }
    if !min.is_finite() || !max.is_finite() {
        return (Vec3::ZERO, Vec3::ONE);
    }
    ((min + max) * 0.5, (max - min) * 0.5)
}

impl Gpu {
    /// Per map (exposure): the lighting cache is sized for every body's steam at once,
    /// so a changing per-frame selection never reallocates.
    fn new(renderer: &Renderer, exposure: &Arc<LavaExposure>) -> Result<Self, String> {
        let union = union_box((0..exposure.bodies.len()).filter_map(|body| exposure.steam_bounds(body)));
        let images = jka_ninja::lava_images().ok_or("Fluid Ninja is not included in this build")?;
        let material = jka_ninja::lava_steam_wgsl().ok_or("Fluid Ninja is not included in this build")?;
        let device = &renderer.device;
        let mut assets = AssetSearchPath::open_game(&renderer.base, renderer.detail_texture_game.as_deref())
            .map_err(|error| error.to_string())?;
        let noise = super::ninja_hvol::image_view(&mut assets, device, &renderer.queue, images.steam_noise)?;
        let blue_noise = super::ninja_hvol::image_view(&mut assets, device, &renderer.queue,
            jka_ninja::volume_blue_noise())?;
        let resolution = (2.0 * union.1).to_array().map(|size| (size / VOXEL_UNITS).ceil().clamp(1.0, MAX_RESOLUTION));
        // Lighting cache at LightingDownsampleFactor, as the other instances; bounded.
        let cache_size = resolution.map(|axis| (axis as u32).div_ceil(hvol::DOWNSAMPLE).clamp(1, MAX_CACHE));
        let buffer = |label, size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = buffer("Ninja lava steam boxes", std::mem::size_of::<SteamUniform>(), wgpu::BufferUsages::UNIFORM);
        let params = buffer("Ninja lava steam view", std::mem::size_of::<VolumeParams>(), wgpu::BufferUsages::UNIFORM);
        let cells: &[f32] = if exposure.cells.is_empty() { &[0.0] } else { &exposure.cells };
        let mask = wgpu::util::DeviceExt::create_buffer_init(device, &wgpu::util::BufferInitDescriptor {
            label: Some("Ninja lava steam exposure mask"),
            contents: bytemuck::cast_slice(cells),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let texture = |view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja lava steam material"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<SteamUniform>() as u64),
                }),
                entry(1, texture(wgpu::TextureViewDimension::D2)),
                entry(2, texture(wgpu::TextureViewDimension::D3)),
                entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(4, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                }),
            ],
        });
        // RT_FluidTemp14_wrapped_hi and VolumeNoise2 both wrap.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ninja lava steam repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let source = [
            include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_shaders/froxel_fog.wgsl")),
            hvol::COMMON_WGSL,
            include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_shaders/renderer/ninja_lava_steam_hvol.wgsl")),
            material,
            hvol::STAGE_WGSL,
        ].join("\n");
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let hv = hvol::Pipeline::new(device, &renderer.weather.fog.resources.layout, &layout,
            renderer.scene_format(), blue_noise, source, cache_size);
        jka_river::river_ninja::checked_scope(scope)?;
        Ok(Self {
            hv, exposure: Arc::as_ptr(exposure) as usize, format: renderer.scene_format(), layout, group: None, uniform, params, mask,
            target: None, noise, sampler, frame: 0, history: hvol::History::default(),
        })
    }
}
