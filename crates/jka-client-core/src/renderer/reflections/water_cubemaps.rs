//! r_waterReflections 5: parallax-corrected cubemaps over every promoted pool (PROVENANCE.md, "Water cubemaps").
//!
//! A pool is split into cells, each with a probe and the box of the walls around it. The world is drawn once into
//! each probe's cube, one face per frame, and drawn again only when its lighting changes. The water intersects each
//! wave's reflected ray with the box of the nearest probe and looks up what that probe sees there. Texels without
//! geometry stay empty: the water reflects its own sky there.
use super::cubemap::{self, face_view, filter_group, filter_pass, filter_pipeline, view::view_projection};
use super::planar::PLANAR_COLOR_FORMAT;
use crate::ocean::{CubemapProbe, OceanSurface, PoolCubemap};
use crate::renderer::models::pipelines::{create_reflection_world_pipeline, create_world_pipeline};
use crate::renderer::world::pipelines::{
    compile_pipeline_jobs, legacy_fog_pass_jobs, legacy_fog_pass_pipeline_key, reflected_pipeline_key, same_world_surface,
};
use crate::renderer::{
    aabb_intersects_clip_frustum, camera_depth_clear, depth_format, pipeline_hash, BTreeMap, BTreeSet, CameraUniform,
    DrawClass, PipelineJobKey, PipelineKey, Renderer, Vec2, Vec3, WorldBatch, WorldGpu, WorldShaderVariantKey,
};
use wgpu::util::DeviceExt;

/// Probes over all pools: 100 MB at half resolution. With more pools than that, the farthest reflect the sky.
const MAX_PROBES: usize = 24;
/// Smallest cells, in units.
const CELL: f32 = 640.0;
/// Face size at full r_waterReflectionResolution. Half is Rend2's 256.
const FULL_SIZE: u32 = 512;
/// Cube faces to draw. The last one looks straight down, where no reflected ray ends.
const DRAWN_FACES: usize = 5;
const DOWN_FACE: u32 = 5;

/// What a capture depends on.
#[derive(Clone, Copy, PartialEq)]
struct CaptureKey {
    variant: WorldShaderVariantKey,
    size: u32,
    flags: [u32; 2],
    /// Coarse sun direction, color and intensity: a moving sun redraws the pools now and then.
    sun: [i32; 7],
    bakes: u32,
}

struct Pipelines {
    variant: WorldShaderVariantKey,
    world: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    fog: BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline>,
    resolve: wgpu::RenderPipeline,
    downsample: wgpu::RenderPipeline,
}

struct Pool {
    slot: usize,
    surface: OceanSurface,
    key: CaptureKey,
    /// None: no open space over this water.
    cubemap: Option<PoolCubemap>,
}

struct Capture {
    slot: usize,
    surface: OceanSurface,
    key: CaptureKey,
    /// Cells still without a cube, the next one last.
    cells: Vec<Vec<Vec2>>,
    probes: Vec<CubemapProbe>,
    /// One cube per probe.
    cubes: wgpu::Texture,
    /// The cube being drawn, and how many of its faces are.
    raw: wgpu::Texture,
    depth: wgpu::TextureView,
    current: Option<Placement>,
    face: usize,
}

/// `WorldGpu::water_cubemaps`.
#[derive(Default)]
pub(in crate::renderer) struct WaterCubemaps {
    /// Unique per change over all worlds; 0 holds nothing.
    revision: u64,
    pools: Vec<Pool>,
    pipelines: Option<Pipelines>,
    job: Option<(WorldShaderVariantKey, PipelineJobKey)>,
    capture: Option<Capture>,
    /// The pools the cells below are of.
    planned: Vec<OceanSurface>,
    /// Water points of each pool's cells.
    cells: Vec<Vec<Vec<Vec2>>>,
    bakes: u32,
    baking: bool,
}

impl WaterCubemaps {
    pub(in crate::renderer) fn revision(&self) -> u64 { self.revision }

    pub(in crate::renderer) fn iter(&self) -> impl Iterator<Item = (usize, &PoolCubemap)> {
        self.pools.iter().filter_map(|pool| Some((pool.slot, pool.cubemap.as_ref()?)))
    }

    fn finish(&mut self, pool: Pool) {
        self.pools.retain(|held| held.slot != pool.slot);
        self.pools.push(pool);
        self.changed();
    }

    fn changed(&mut self) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.revision = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    probe: Vec3,
    minimum: Vec3,
    maximum: Vec3,
}

fn inside(point: Vec2, triangle: &[[f32; 2]; 3]) -> bool {
    let [a, b, c] = triangle.map(Vec2::from);
    let edges = [(b - a).perp_dot(point - a), (c - b).perp_dot(point - b), (a - c).perp_dot(point - c)];
    edges.iter().all(|&e| e >= 0.0) || edges.iter().all(|&e| e <= 0.0)
}

/// Distance to the first closed point.
fn reach(from: Vec3, direction: Vec3, open: &impl Fn(Vec3) -> bool) -> f32 {
    let mut distance = 0.0_f32;
    while distance < 65536.0 {
        distance += (8.0 + 0.04 * distance).min(64.0);
        if !open(from + direction * distance) { break; }
    }
    distance
}

/// Points all over a pool's water. `triangles` empty: the pool fills its bounds.
fn water_points(surface: &OceanSurface, triangles: &[[[f32; 2]; 3]]) -> Vec<Vec2> {
    const GRID: usize = 24;
    let (low, high) = (Vec2::from(surface.minimum), Vec2::from(surface.maximum));
    let mut water: Vec<Vec2> = (0..GRID * GRID)
        .map(|i| low + (high - low) * (Vec2::new((i % GRID) as f32, (i / GRID) as f32) + 0.5) / GRID as f32)
        .filter(|&point| triangles.is_empty() || triangles.iter().any(|triangle| inside(point, triangle)))
        .collect();
    if water.len() < GRID {
        water.extend(triangles.iter().step_by(triangles.len() / 256 + 1)
            .map(|t| t.iter().fold(Vec2::ZERO, |sum, &p| sum + Vec2::from(p)) / 3.0));
    }
    water
}

/// The points by square cells of about `size`, without the empty cells.
fn split(surface: &OceanSurface, points: &[Vec2], size: f32) -> Vec<Vec<Vec2>> {
    let low = Vec2::from(surface.minimum);
    let extent = (Vec2::from(surface.maximum) - low).max(Vec2::ONE);
    let grid = (extent / size).ceil().max(Vec2::ONE);
    let mut cells = BTreeMap::<[i32; 2], Vec<Vec2>>::new();
    for &point in points {
        let cell = ((point - low) / extent * grid).floor().clamp(Vec2::ZERO, grid - 1.0);
        cells.entry([cell.x as i32, cell.y as i32]).or_default().push(point);
    }
    cells.into_values().collect()
}

/// Every pool's cells: as small as `CELL`, `PoolCubemap::MAX_PROBES` and `MAX_PROBES` allow. They do not depend on
/// the camera, so walking never moves a probe.
fn plan(pools: &[(OceanSurface, Vec<Vec2>)]) -> Vec<Vec<Vec<Vec2>>> {
    let cells = |scale: f32| -> Vec<Vec<Vec<Vec2>>> {
        pools.iter().map(|(surface, points)| {
            let mut size = CELL * scale;
            loop {
                let cells = split(surface, points, size);
                if cells.len() <= PoolCubemap::MAX_PROBES { return cells; }
                size *= 1.15;
            }
        }).collect()
    };
    let mut scale = 1.0;
    loop {
        let plan = cells(scale);
        if plan.iter().map(Vec::len).sum::<usize>() <= MAX_PROBES || plan.iter().all(|cells| cells.len() <= 1) { return plan; }
        scale *= 1.15;
    }
}

/// The probe over the open water nearest the middle of these points, and the box of the walls and ceiling seen
/// from all over them (the median hit of each side).
fn place(plane: f32, water: &[Vec2], open: &impl Fn(Vec3) -> bool) -> Option<Placement> {
    let middle = water.iter().fold(Vec2::ZERO, |sum, &point| sum + point) / water.len().max(1) as f32;
    let mut water = water.to_vec();
    water.sort_by(|a, b| a.distance_squared(middle).total_cmp(&b.distance_squared(middle)));
    for height in [64.0, 32.0, 16.0, 8.0] {
        let spots: Vec<Vec3> = water.iter().map(|p| Vec3::new(p.x, plane + height, p.y)).filter(|&spot| open(spot)).collect();
        let Some(&probe) = spots.first() else { continue };
        let wall = |direction: Vec3, axis: usize| {
            let mut hits: Vec<f32> = spots.iter().step_by(spots.len() / 12 + 1)
                .map(|&spot| (spot + direction * reach(spot, direction, open))[axis]).collect();
            hits.sort_by(f32::total_cmp);
            hits[hits.len() / 2]
        };
        // The probe stays inside: every direction then has one far side.
        let minimum = Vec3::new(wall(-Vec3::X, 0).min(probe.x - 16.0), plane, wall(-Vec3::Z, 2).min(probe.z - 16.0));
        let maximum = Vec3::new(wall(Vec3::X, 0).max(probe.x + 16.0), wall(Vec3::Y, 1).max(probe.y + 16.0), wall(Vec3::Z, 2).max(probe.z + 16.0));
        return Some(Placement { probe, minimum, maximum });
    }
    None
}

/// Squared distance along the ground from the camera to the pool's bounds.
fn distance(surface: &OceanSurface, camera: Vec3) -> f32 {
    let eye = Vec2::new(camera.x, camera.z);
    eye.distance_squared(eye.clamp(Vec2::from(surface.minimum), Vec2::from(surface.maximum)))
}

/// The static world only. Promoted water is not in its own reflection.
fn captured(batch: &WorldBatch) -> bool {
    !batch.is_inline_entity && !batch.source.force_sight_only && batch.ocean_owners == 0
        && batch.source.pipeline.class != DrawClass::Sky
}

/// The main pass's lighting without what is lit, wet or drawn for one frame or one view only.
/// With baked lamps the main pass turns area lights on and off by the lamps near the player, so the captures
/// leave them out: walking must not redraw the pools.
fn capture_variant(active: WorldShaderVariantKey, lamps_baked: bool) -> WorldShaderVariantKey {
    WorldShaderVariantKey {
        planar_reflections: false,
        planar_debug: false,
        ray_traced_shadows: false,
        rt_receiver_glass: false,
        legacy_dlights: false,
        vertex_dlights: false,
        point_lights: active.point_lights && active.map_light_simulation,
        lean_point_lights: false,
        area_lights: active.area_lights && !lamps_baked,
        jump_shade: false,
        weather_surface: false,
        compact_rain: false,
        weather_debug: false,
        forward_cloud_shadows: false,
        water_caustics: false,
        seabed: false,
        dynamic_light_debug: false,
        material_map_debug: 0,
        sky_debug: false,
        material_specialization: false,
        ubershader: false,
        glow_replay: false,
        thermal_replay: false,
        ..active
    }
}

impl Renderer {
    fn water_cubemaps_wanted(&self) -> bool {
        let settings = &self.ocean_settings;
        self.ocean_in_world() && matches!(settings.backend, 3 | 4) && settings.reflections.on()
            && settings.reflections.mode == crate::ocean::WaterReflections::CUBEMAP
            // The slush hides the water's reflections.
            && (settings.backend == 3 || settings.tidewater.frozen <= 0.0)
    }

    /// Draws at most one cube face. The water shows a pool's cubemaps from the frame after the last one.
    pub(in crate::renderer) fn encode_water_cubemaps(&mut self, encoder: &mut wgpu::CommandEncoder, camera: Vec3, time: f32) {
        let wanted = self.water_cubemaps_wanted();
        let Some(world) = self.world.as_mut() else { return };
        let mut state = std::mem::take(&mut world.water_cubemaps);
        if !wanted {
            if state.job.is_some() && state.pipelines.is_none() { self.pipeline_jobs.cancel_slot("water-cubemap", 0); }
            return;
        }
        self.advance_water_cubemaps(&mut state, encoder, camera, time);
        if let Some(world) = self.world.as_mut() { world.water_cubemaps = state; }
    }

    fn advance_water_cubemaps(&mut self, state: &mut WaterCubemaps, encoder: &mut wgpu::CommandEncoder, camera: Vec3, time: f32) {
        let Some(world) = self.world.as_ref() else { return };
        let surface_at = |slot: usize| world.ocean_surfaces.get(slot).copied();
        let held = state.pools.len();
        state.pools.retain(|pool| surface_at(pool.slot) == Some(pool.surface));
        if state.pools.len() != held { state.changed(); }

        let baking = world.sun_bake.capture_pending() || world.static_sun.capture_pending();
        if state.baking && !baking { state.bakes += 1; }
        state.baking = baking;
        if baking { return; }

        let lamps_baked = self.baked_local_lightmap_active() || self.baked_local_lightmap_expected();
        let variant = capture_variant(world.active_pipeline_variant, lamps_baked);
        let sun = if variant.baked_sun_relight || variant.cascaded_shadows {
            let sun = self.active_sun();
            let [x, y, z] = sun.direction.map(|v| (v * 12.0).round() as i32);
            let [r, g, b] = sun.color.map(|v| (v * 8.0).round() as i32);
            [x, y, z, r, g, b, (sun.intensity * 4.0).round() as i32]
        } else { [0; 7] };
        let key = CaptureKey {
            variant,
            size: FULL_SIZE / self.ocean_settings.reflections.divisor(),
            flags: [u32::from(self.static_bsp_ao_enabled), self.classic_world_render_flags()],
            sun,
            bakes: state.bakes,
        };
        if !self.water_cubemap_pipelines(state, variant) { return; }
        let Some(world) = self.world.as_ref() else { return };

        if state.capture.as_ref().is_some_and(|c| c.key != key || surface_at_world(world, c.slot) != Some(c.surface)) {
            state.capture = None;
        }
        let open = |point: Vec3| world.visibility.as_ref()
            .is_some_and(|vis| vis.cluster_at(crate::scene::jka_position(point.to_array())).is_some());
        if state.capture.is_none() {
            if state.planned != world.ocean_surfaces {
                state.planned = world.ocean_surfaces.clone();
                let pools: Vec<_> = state.planned.iter().take(crate::ocean::OCEAN_MAX_SURFACES).enumerate().map(|(slot, surface)| {
                    let triangles = world.ocean_masks.footprints[slot].as_ref().map_or(&[][..], |footprint| &footprint.triangles);
                    (*surface, water_points(surface, triangles))
                }).collect();
                state.cells = plan(&pools);
            }
            let mut near: Vec<usize> = (0..state.cells.len()).collect();
            near.sort_by(|&a, &b| distance(&world.ocean_surfaces[a], camera).total_cmp(&distance(&world.ocean_surfaces[b], camera)));
            near.truncate(MAX_PROBES);
            let Some(&slot) = near.iter().find(|&&slot| !state.pools.iter().any(|pool| pool.slot == slot && pool.key == key)) else { return };
            // Room for it: pools out of reach go first.
            if state.pools.len() >= MAX_PROBES && !state.pools.iter().any(|pool| pool.slot == slot) {
                state.pools.retain(|pool| near.contains(&pool.slot));
                state.changed();
            }
            let surface = world.ocean_surfaces[slot];
            let mut cells = state.cells[slot].clone();
            // Source maps have no tree to find walls with.
            if cells.is_empty() || world.visibility.is_none() {
                state.finish(Pool { slot, surface, key, cubemap: None });
                return;
            }
            // The ones around the camera first.
            let eye = Vec2::new(camera.x, camera.z);
            let away = |cell: &[Vec2]| cell.iter().map(|point| point.distance_squared(eye)).fold(f32::INFINITY, f32::min);
            cells.sort_by(|a, b| away(b).total_cmp(&away(a)));
            let target = |label, format, layers, usage| self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: key.size, height: key.size, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
            });
            state.capture = Some(Capture {
                slot, surface, key, face: 0, current: None, probes: Vec::new(),
                cubes: cubemap::texture(&self.device, "water cubemaps", key.size, 6 * cells.len() as u32, key.size.ilog2() + 1),
                cells,
                raw: target("water cubemap capture", PLANAR_COLOR_FORMAT, 6, wgpu::TextureUsages::TEXTURE_BINDING),
                depth: target("water cubemap depth", depth_format(), 1, wgpu::TextureUsages::empty()).create_view(&Default::default()),
            });
        }
        let (Some(capture), Some(pipelines)) = (state.capture.as_mut(), state.pipelines.as_ref()) else { return };
        if capture.current.is_none() {
            // One search a frame.
            capture.current = capture.cells.pop().and_then(|cell| place(capture.surface.plane_height, &cell, &open));
            capture.face = 0;
        }
        if let Some(at) = capture.current {
            self.draw_water_cubemap_face(world, pipelines, capture, at.probe, encoder, time);
            capture.face += 1;
            if capture.face < DRAWN_FACES { return; }
            self.finish_water_cubemap(world, pipelines, capture, encoder);
            let Placement { probe, minimum, maximum } = at;
            rverbose!(1, "[WATER CUBEMAP] pool {} probe {}: {}x{} at {:.0?}, box {:.0?} to {:.0?}", capture.slot, capture.probes.len(),
                key.size, key.size, probe.to_array(), minimum.to_array(), maximum.to_array());
            capture.probes.push(CubemapProbe { probe: probe.to_array(), minimum: minimum.to_array(), maximum: maximum.to_array() });
            capture.current = None;
        }
        if !capture.cells.is_empty() { return; }
        let Some(Capture { slot, surface, key, probes, cubes, .. }) = state.capture.take() else { return };
        let cubemap = (!probes.is_empty()).then(|| PoolCubemap {
            view: cubes.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::CubeArray), ..Default::default()
            }),
            probes,
        });
        state.finish(Pool { slot, surface, key, cubemap });
    }

    /// Whether the capture's shaders for this lighting are there; compiles them in the background.
    fn water_cubemap_pipelines(&mut self, state: &mut WaterCubemaps, variant: WorldShaderVariantKey) -> bool {
        if state.pipelines.as_ref().is_some_and(|pipelines| pipelines.variant == variant) { return true; }
        if let Some((_, job)) = state.job.filter(|(wanted, _)| *wanted == variant) {
            if let Some(ready) = self.pipeline_jobs.take_ready::<Pipelines>(job) {
                state.pipelines = Some(ready);
                state.job = None;
                return true;
            }
            if self.pipeline_jobs.is_compiling(job) || self.pipeline_jobs.is_failed(job) { return false; }
        }
        let Some(world) = self.world.as_ref() else { return false };
        let keys: Vec<PipelineKey> = world.coarse_batches.iter().filter(|batch| captured(batch))
            .map(|batch| batch.source.pipeline).collect::<BTreeSet<_>>().into_iter().collect();
        let fog_jobs = if variant.legacy_fog { legacy_fog_pass_jobs(&[&world.coarse_batches[..]]) } else { Vec::new() };
        let job = PipelineJobKey::new("water-cubemap", 0, pipeline_hash(&(variant, &keys, &fog_jobs)));
        state.job = Some((variant, job));
        let device = self.device.clone();
        let layout = self.world_pipeline_layout_lean.clone();
        self.pipeline_jobs.request(job, "water cubemap capture", move || {
            // The captures are mirrored like the planar views, so they share those programs.
            let world = compile_pipeline_jobs("water-cubemap", keys.clone(), |&key| create_reflection_world_pipeline(
                &device, &layout, reflected_pipeline_key(key), variant.legacy_fog, variant));
            let fog = compile_pipeline_jobs("water-cubemap-fog", fog_jobs.clone(), |&(key, writes_depth)| create_world_pipeline(
                &device, &layout, PLANAR_COLOR_FORMAT, reflected_pipeline_key(legacy_fog_pass_pipeline_key(key, writes_depth)),
                1, true, true, variant, false, false));
            let shader = crate::renderer::slang_source::no_module(&device);
            Pipelines {
                variant,
                world: keys.into_iter().zip(world).collect(),
                fog: fog_jobs.into_iter().zip(fog).collect(),
                resolve: filter_pipeline(&device, &shader, "fs_water_resolve"),
                downsample: filter_pipeline(&device, &shader, "fs_water_downsample"),
            }
        });
        false
    }

    fn draw_water_cubemap_face(&self, world: &WorldGpu, pipelines: &Pipelines, capture: &Capture, probe: Vec3, encoder: &mut wgpu::CommandEncoder, time: f32) {
        let (matrix, direction) = view_projection(probe, capture.face);
        let uniform = CameraUniform {
            view_proj: matrix.to_cols_array_2d(),
            camera_pos_time: probe.extend(time).to_array(),
            clip_plane: [0.0; 4],
            render_flags: [1, capture.key.flags[0], capture.key.flags[1], 0],
            camera_forward: direction.extend(0.0).to_array(),
            unjittered_view_proj: matrix.to_cols_array_2d(),
            previous_unjittered_view_proj: matrix.to_cols_array_2d(),
            jump_shade: [0.0; 4],
            foliage_wind: [0.0; 4],
            world_features: [0; 4],
        };
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("water cubemap camera"),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let camera = crate::foliage::scene_camera_group(&self.device, Some("water cubemap camera"), &self.camera_layout, &buffer,
            &self.weather.rain.gpu.wind_noise_view, &self.weather.rain.gpu.wind_noise_sampler, Some(self.vanilla_wake_gpu.bindings()));
        // Alpha -1: nothing drawn here, as in the planar water views.
        const EMPTY: wgpu::Color = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: -1.0 };
        fn color(view: &wgpu::TextureView) -> [Option<wgpu::RenderPassColorAttachment<'_>>; 1] {
            [Some(wgpu::RenderPassColorAttachment {
                view, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(EMPTY), store: wgpu::StoreOp::Store },
            })]
        }
        if capture.face == 0 {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("water cubemap down face"),
                color_attachments: &color(&face_view(&capture.raw, DOWN_FACE, 0)),
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
            });
        }
        let target = face_view(&capture.raw, capture.face as u32, 0);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water cubemap capture"),
            color_attachments: &color(&target),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &capture.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(camera_depth_clear()), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
        });
        pass.set_bind_group(0, &camera, &[]);
        pass.set_bind_group(2, &world.lighting_bind_group, &[]);
        pass.set_bind_group(3, &self.shadow_resources.receiver_bind_group, &[]);
        pass.set_bind_group(4, &self.planar_reflection.reflection_pass_bind_group, &[]);
        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        let indices = world.visibility.as_ref()
            .and_then(|vis| vis.cluster_at(crate::scene::jka_position(probe.to_array())))
            .and_then(|cluster| world.coarse_visible_batches_by_cluster.get(cluster))
            .unwrap_or(&world.coarse_all_batches);
        let batches = &world.coarse_batches;
        for (position, &index) in indices.iter().enumerate() {
            let batch = &batches[index];
            if !captured(batch) || !aabb_intersects_clip_frustum(batch.bounds_min, batch.bounds_max, matrix) { continue; }
            if !batch.source.fog_only {
                let Some(pipeline) = pipelines.world.get(&batch.source.pipeline) else { continue };
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &batch.bind_group, &[]);
                pass.draw_indexed(batch.full_indexed_range.clone(), 0, 0..1);
            }
            // The surface's fog goes over its last stage, as in the planar views.
            let fogged = batch.source.legacy_fog_pass
                && self.weather.fog.legacy_uses_separate_pass(
                    batch.source.fog_is_global, batch.source.blend_local_fog_in_stage,
                    batch.source.global_fog_post_eligible, batch.source.legacy_additive_only)
                && (batch.source.fog[3] > 0.001 || self.weather.fog.legacy_drawfog_value() == 1);
            if !fogged || indices.get(position + 1).is_some_and(|&next| same_world_surface(batch, &batches[next])) { continue; }
            let writes_depth = indices[..=position].iter().rev().map(|&index| &batches[index])
                .take_while(|sibling| same_world_surface(batch, sibling))
                .any(|sibling| sibling.source.pipeline.depth_write);
            if let Some(pipeline) = pipelines.fog.get(&(batch.source.pipeline, writes_depth)) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &batch.bind_group, &[]);
                pass.draw_indexed(batch.full_indexed_range.clone(), 0, 0..1);
            }
        }
    }

    /// The drawn faces as color * coverage and coverage, with every mip, into the probe's cube.
    fn finish_water_cubemap(&self, world: &WorldGpu, pipelines: &Pipelines, capture: &Capture, encoder: &mut wgpu::CommandEncoder) {
        let size = capture.raw.width();
        let first = 6 * capture.probes.len() as u32;
        for mip in 0..capture.cubes.mip_level_count() {
            let (pipeline, source) = if mip == 0 { (&pipelines.resolve, cubemap::cube_view(&capture.raw, Some(0))) }
                else { (&pipelines.downsample, capture.cubes.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::Cube),
                    base_mip_level: mip - 1, mip_level_count: Some(1),
                    base_array_layer: first, array_layer_count: Some(6),
                    ..Default::default()
                })) };
            for face in 0..6 {
                let group = filter_group(&self.device, pipeline, &source, &world.reflection_probes.sampler,
                    [(size >> mip).max(1) as f32, face as f32, 0.0, 1.0]);
                filter_pass(encoder, pipeline, &face_view(&capture.cubes, first + face, mip), Some(&group));
            }
        }
    }
}

fn surface_at_world(world: &WorldGpu, slot: usize) -> Option<OceanSurface> {
    world.ocean_surfaces.get(slot).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_follows_the_room_around_a_smaller_pool() {
        let surface = OceanSurface { plane_height: 100.0, minimum: [-200.0, -200.0], maximum: [200.0, 200.0] };
        let open = |p: Vec3| p.x.abs() < 1000.0 && p.z.abs() < 600.0 && p.y > 0.0 && p.y < 500.0;
        let placed = place(surface.plane_height, &water_points(&surface, &[]), &open).unwrap();
        assert!(placed.probe.x.abs() < 10.0 && placed.probe.z.abs() < 10.0);
        assert_eq!(placed.probe.y, 164.0);
        assert_eq!(placed.minimum.y, 100.0);
        assert!((placed.maximum.x - 1000.0).abs() < 64.0 && (placed.minimum.z + 600.0).abs() < 64.0, "{placed:?}");
        assert!((placed.maximum.y - 500.0).abs() < 64.0);
    }

    #[test]
    fn the_probe_avoids_solid_ground_and_holes() {
        let surface = OceanSurface { plane_height: 0.0, minimum: [0.0, 0.0], maximum: [900.0, 900.0] };
        // An island in the middle of the bounds, and no water on the far half.
        let triangles = [[[0.0, 0.0], [900.0, 0.0], [0.0, 900.0]]];
        let island = |p: Vec3| Vec2::new(p.x - 300.0, p.z - 300.0).length() < 150.0;
        let open = |p: Vec3| !island(p) && p.min_element() > -50.0 && p.max_element() < 950.0;
        let water = water_points(&surface, &triangles);
        let placed = place(surface.plane_height, &water, &open).unwrap();
        assert!(open(placed.probe) && inside(Vec2::new(placed.probe.x, placed.probe.z), &triangles[0]));
        assert!(place(surface.plane_height, &water, &|_| false).is_none());
    }

    #[test]
    fn large_pools_get_more_probes_within_the_limits() {
        let pool = |size: f32| {
            let surface = OceanSurface { plane_height: 0.0, minimum: [0.0; 2], maximum: [size; 2] };
            (surface, water_points(&surface, &[]))
        };
        let count = |pools: &[(OceanSurface, Vec<Vec2>)]| plan(pools).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(count(&[pool(500.0), pool(1200.0)]), [1, 4]);
        let sea = count(&[pool(500.0), pool(60000.0)]);
        assert!(sea[0] == 1 && (4..=PoolCubemap::MAX_PROBES).contains(&sea[1]), "{sea:?}");
        let many = count(&vec![pool(2000.0); 10]);
        assert!(many.iter().sum::<usize>() <= MAX_PROBES && !many.contains(&0), "{many:?}");
        assert_eq!(count(&vec![pool(500.0); 30]), [1; 30]);
    }
}
