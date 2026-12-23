//! Host of the cheap ground fog, a port of AtSaturn's CC0 Godot "ground fog"
//! (fog/ground_fog.gd): a 48 m square of fog around the player that follows the
//! ground. A 256 x 256 shallow-water step (one draw, at most 60 times a second) lets
//! bodies push it away and lets it flow back; one grid mesh draws it.
//!
//! Host changes:
//! - The ground comes from the weather field instead of ray casts, on a grid that
//!   repeats every window so that moving uploads only the new rows and columns.
//!   As upstream: a floor under an overhang counts, not the roof above it, unless
//!   the ground itself rises that high. Ground without open sky has no fog.
//! - Bodies: the followed player, other players (limbs from the shared Fluid Ninja
//!   joints), movers and missiles. See ground_fog_sim.slang.
//! - The weather wind carries the noise layers and the trails in the fluid.
//! - No exclusion areas, shape mask or shadows.
use super::{
    bind, color_pass, depth, linear_sampler, pipeline, sampler, texture, uniform, uniform_buffer,
    CloudLight, CloudView, PassDesc, Slot, TargetKey, OVER,
};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::{environment::snow::spawn_snow_shell_job, Mat4, Vec2, Vec3};
use crate::weather::CpuField;
use bytemuck::{Pod, Zeroable};
use jka_river::river_ninja::{ActorKind, ActorSample, RiverBone, RIVER_BONE_COUNT};
use std::sync::{mpsc, Arc};
use wgpu::util::DeviceExt;

const SIM_SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/effects/ground_fog_sim.slang"));
const DRAW_SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/effects/ground_fog.slang"));
const MASK_BINDINGS: &[u32] = &[0, 1];
const SIM_BINDINGS: &[u32] = &[0, 2, 3, 4, 5, 6];
const DRAW_BINDINGS: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7];
const STATE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

const UNITS: f32 = 1.0 / 0.0254; // map units per metre
/// radius 24, resolution 256.
const SIZE: f32 = 48.0 * UNITS;
const CELLS: usize = 256;
const CELL: f32 = SIZE / CELLS as f32;
const HALF: i32 = CELLS as i32 / 2;
const FOG_HEIGHT: f32 = 0.46 * UNITS;
/// max_surface_height, over the player's feet.
const MAX_SURFACE_HEIGHT: f32 = 1.0 * UNITS;
/// The player hull's bottom under the entity origin.
const FEET: f32 = 24.0;
/// Rows read again per step after the player has changed height.
const ROWS_PER_STEP: usize = 2;
const HEIGHT_CHANGE: f32 = 16.0;
const STEP: f32 = 1.0 / 60.0;
const LONGEST_STEP: f32 = 0.05;
/// Half floats hold a quarter unit this far from the base height.
const REBASE: f32 = 512.0;
const NO_GROUND: f32 = -2000.0;
const NO_BODY: f32 = 2000.0;

const MAX_BRUSHES: usize = 64;
const MAX_BURSTS: usize = 8;
const MAX_LIMBS: usize = 384;
const RADIUS_SCALE: f32 = 0.1;
const LAND_SPEED: f32 = 2.5;
const BURST_LIFE: f32 = 0.6;
const BURST_SPREAD: f32 = 0.35;
/// Noise layers: repeats per metre (hill_scale .03 and that times 1.7, coverage_scale,
/// the two wisp layers, as in the shader) and their share of the wind's speed. Unequal
/// shares keep the shape changing on its way. The authored drifts are a fixed breeze.
const LAYERS: [(f32, f32); 5] = [(0.03, 1.0), (0.051, 0.75), (0.015, 0.9), (0.2, 1.0), (0.13, 0.8)];
/// morph_speed: how much of its drift the second hill layer has sideways.
const MORPH: f32 = 0.5;
/// Fade-in once the ground is known, per second.
const APPEAR: f32 = 1.0;

/// Limbs between joint slots (`river_ninja_pose`), with their radius in map units.
const LIMBS: [(usize, usize, f32); 13] = [
    (0, 0, 5.0), (1, 1, 5.0), (2, 0, 3.4), (3, 1, 3.4), (6, 2, 4.2), (6, 3, 4.2),
    (6, 8, 6.5), (8, 9, 6.5), (9, 7, 4.5), (9, 10, 4.0), (9, 11, 4.0), (10, 4, 3.0), (11, 5, 3.0),
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SimParams {
    window: [f32; 4],
    scroll: [f32; 4],
    counts: [u32; 4],
    brushes_from: [[f32; 4]; MAX_BRUSHES],
    brushes_to: [[f32; 4]; MAX_BRUSHES],
    bursts: [[f32; 4]; MAX_BURSTS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Limb {
    a: [f32; 4],
    b: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawParams {
    window: [f32; 4],
    player: [f32; 4],
    hill_pan: [f32; 4],
    cover_pan: [f32; 4],
    wisp_pan: [f32; 4],
    to_sun: [f32; 4],
    sun: [f32; 4],
    ambient: [f32; 4],
    color: [f32; 4],
}

/// Ground height (map units, `NO_GROUND` for none) and openness around the player.
/// Cell (x, z) of the world is texel (x mod 256, z mod 256).
struct Ground {
    centre: [i32; 2],
    texels: Vec<[f32; 2]>,
}

fn ground_cell(field: &CpuField, x: i32, z: i32, feet: f32) -> [f32; 2] {
    let (x, z) = ((x as f32 + 0.5) * CELL, (z as f32 + 0.5) * CELL);
    field.fog_ground(x, z, feet + MAX_SURFACE_HEIGHT).unwrap_or([f32::NEG_INFINITY, 0.0])
}

fn texel_of(cell: i32) -> usize { cell.rem_euclid(CELLS as i32) as usize }

impl Ground {
    fn build(field: &CpuField, centre: [i32; 2], feet: f32) -> Self {
        let mut texels = vec![[0.0; 2]; CELLS * CELLS];
        for z in centre[1] - HALF..centre[1] + HALF {
            for x in centre[0] - HALF..centre[0] + HALF {
                texels[texel_of(z) * CELLS + texel_of(x)] = ground_cell(field, x, z, feet);
            }
        }
        Self { centre, texels }
    }

    fn at(&self, xz: Vec2) -> [f32; 2] {
        self.texels[texel_of((xz.y / CELL).floor() as i32) * CELLS + texel_of((xz.x / CELL).floor() as i32)]
    }
}

/// The part of the ground texture to write.
#[derive(Clone, Copy)]
enum Strip { All, Row(usize), Column(usize) }

fn upload_ground(queue: &wgpu::Queue, texture: &wgpu::Texture, ground: &Ground, base: f32, strip: Strip) {
    let (x, z, width, height) = match strip {
        Strip::All => (0, 0, CELLS, CELLS),
        Strip::Row(z) => (0, z, CELLS, 1),
        Strip::Column(x) => (x, 0, 1, CELLS),
    };
    let texels: Vec<[u16; 2]> = (0..width * height).map(|i| {
        let [y, open] = ground.texels[(z + i / width) * CELLS + x + i % width];
        [(y - base).clamp(NO_GROUND, -NO_GROUND), open].map(crate::materials::f32_to_f16_bits)
    }).collect();
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture, mip_level: 0, origin: wgpu::Origin3d { x: x as u32, y: z as u32, z: 0 }, aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&texels),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width as u32 * 4), rows_per_image: None },
        wgpu::Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 },
    );
}

struct Body {
    id: u16,
    continuity: i32,
    centre: Vec3,
    /// Metres per second.
    fall: f32,
    seen: bool,
}

struct Burst {
    at: Vec2,
    radius: f32,
    impact: f32,
    age: f32,
}

struct Pipelines {
    mask: wgpu::RenderPipeline,
    sim: wgpu::RenderPipeline,
    draw: wgpu::RenderPipeline,
}

pub(in crate::renderer) struct GroundFog {
    key: TargetKey,
    field: Arc<CpuField>,
    pipelines: Slot<Pipelines>,
    mask_layout: wgpu::BindGroupLayout,
    sim_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    view: wgpu::Buffer,
    sim_params: wgpu::Buffer,
    draw_params: wgpu::Buffer,
    limbs: wgpu::Buffer,
    indices: wgpu::Buffer,
    ground_texture: wgpu::Texture,
    ground_view: wgpu::TextureView,
    mask_view: wgpu::TextureView,
    state: [wgpu::TextureView; 2],
    mask_group: wgpu::BindGroup,
    sim_groups: [wgpu::BindGroup; 2],
    noise: wgpu::TextureView,
    clamp: wgpu::Sampler,
    repeat: wgpu::Sampler,

    ground: Option<Ground>,
    job: Option<mpsc::Receiver<Ground>>,
    /// Height the ground texture counts from.
    base: f32,
    /// Feet height the rows were read for, and how many are still to be read again.
    feet: f32,
    rows_left: usize,
    /// State texture the last step wrote.
    current: usize,
    /// Limb count of the step to encode.
    queued: Option<u32>,
    bodies: Vec<Body>,
    bursts: Vec<Burst>,
    clock: Option<f32>,
    pending: f32,
    presence: f32,
    pans: [Vec2; LAYERS.len()],
    detail: f32,
}

impl GroundFog {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, key: TargetKey, field: Arc<CpuField>) -> Self {
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let mask_layout = layout("JKA ground fog bodies", &[uniform(0), super::entry(1, wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None,
        })]);
        let sim_layout = layout("JKA ground fog fluid", &[uniform(0), texture(2), texture(3), texture(4), sampler(5), sampler(6)]);
        let draw_layout = layout("JKA ground fog", &[
            uniform(0), depth(1, key.1), uniform(2), texture(3), texture(4), texture(5), sampler(6), sampler(7),
        ]);
        let target = |label, side: usize, format, usage| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | usage, view_formats: &[],
        });
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let state = ["JKA ground fog fluid A", "JKA ground fog fluid B"]
            .map(|label| target(label, CELLS, STATE_FORMAT, attachment).create_view(&Default::default()));
        // Twice the simulation's resolution, as upstream.
        let mask_view = target("JKA ground fog bodies", CELLS * 2, MASK_FORMAT, attachment).create_view(&Default::default());
        let ground_texture = target("JKA ground fog ground", CELLS, wgpu::TextureFormat::Rg16Float, wgpu::TextureUsages::COPY_DST);
        let ground_view = ground_texture.create_view(&Default::default());
        let sim_params = uniform_buffer(device, "JKA ground fog fluid", size_of::<SimParams>());
        let limbs = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA ground fog limbs"), size: (MAX_LIMBS * size_of::<Limb>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let side = CELLS as u32 + 1;
        let indices: Vec<u32> = (0..(CELLS * CELLS) as u32).flat_map(|i| {
            let corner = i / CELLS as u32 * side + i % CELLS as u32;
            // Counter-clockwise from above.
            [corner, corner + side, corner + 1, corner + 1, corner + side, corner + side + 1]
        }).collect();
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA ground fog mesh"), contents: bytemuck::cast_slice(&indices), usage: wgpu::BufferUsages::INDEX,
        });
        let clamp = linear_sampler(device, wgpu::AddressMode::ClampToEdge);
        let repeat = linear_sampler(device, wgpu::AddressMode::Repeat);
        let mask_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA ground fog bodies"), layout: &mask_layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: sim_params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: limbs.as_entire_binding() },
            ],
        });
        let sim_groups = std::array::from_fn(|from| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA ground fog fluid"), layout: &sim_layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: sim_params.as_entire_binding() },
                bind(2, &state[from]), bind(3, &ground_view), bind(4, &mask_view),
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&clamp) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&repeat) },
            ],
        }));
        Self {
            key, field, pipelines: Slot::Pending, mask_layout, sim_layout, draw_layout,
            view: uniform_buffer(device, "JKA ground fog view", size_of::<CloudView>()),
            draw_params: uniform_buffer(device, "JKA ground fog", size_of::<DrawParams>()),
            sim_params, limbs, indices, ground_texture, ground_view, mask_view, state, mask_group, sim_groups,
            noise: noise_texture(device, queue), clamp, repeat,
            ground: None, job: None, base: 0.0, feet: 0.0, rows_left: 0, current: 0, queued: None,
            bodies: Vec::new(), bursts: Vec::new(), clock: None, pending: 0.0, presence: 0.0,
            pans: [Vec2::ZERO; LAYERS.len()], detail: 0.0,
        }
    }

    pub fn is_for(&self, key: TargetKey, field: &Arc<CpuField>) -> bool {
        self.key == key && Arc::ptr_eq(&self.field, field)
    }

    fn ensure_pipelines(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager) -> bool {
        if matches!(self.pipelines, Slot::Pending) {
            let job = PipelineJobKey::new("ground fog", 0, hash_config(&self.key));
            match jobs.take_ready::<Result<Pipelines, String>>(job) {
                Some(Ok(ready)) => self.pipelines = Slot::Ready(ready),
                Some(Err(error)) => {
                    log::warn!("[SNOW] ground fog unavailable ({error})");
                    self.pipelines = Slot::Failed;
                }
                None => {
                    let pipeline_layout = |layout| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("JKA ground fog"), bind_group_layouts: &[Some(layout)], immediate_size: 0,
                    });
                    let (mask, sim, draw) = (
                        pipeline_layout(&self.mask_layout), pipeline_layout(&self.sim_layout), pipeline_layout(&self.draw_layout));
                    let (device, (format, msaa_depth)) = (device.clone(), self.key);
                    jobs.request(job, "ground fog", move || Ok::<_, String>(Pipelines {
                        mask: pipeline(&device, PassDesc {
                            source: SIM_SOURCE, entries: ["gf_mask_vs", "gf_mask_fs"], bindings: MASK_BINDINGS, layout: &mask,
                            format: MASK_FORMAT, cull: None, msaa_depth: false,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Min,
                                },
                                alpha: wgpu::BlendComponent::REPLACE,
                            }),
                        })?,
                        sim: pipeline(&device, PassDesc {
                            source: SIM_SOURCE, entries: ["gf_sim_vs", "gf_sim_fs"], bindings: SIM_BINDINGS, layout: &sim,
                            format: STATE_FORMAT, cull: None, msaa_depth: false, blend: None,
                        })?,
                        draw: pipeline(&device, PassDesc {
                            source: DRAW_SOURCE, entries: ["fog_vs", "fog_fs"], bindings: DRAW_BINDINGS, layout: &draw,
                            format, cull: Some(wgpu::Face::Back), msaa_depth, blend: Some(OVER),
                        })?,
                    }));
                }
            }
        }
        matches!(self.pipelines, Slot::Ready(_))
    }

    /// Follows the player and queues the fluid step. True when there is fog to draw.
    /// `wind` along render x and z, map units per second.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, jobs: &mut PipelineJobManager, follow: Vec3,
        actors: &[ActorSample], wind: [f32; 2], light: CloudLight, seconds: f32,
    ) -> bool {
        self.queued = None;
        if !self.ensure_pipelines(device, jobs) || !follow.is_finite() { return false; }
        let dt = self.clock.replace(seconds).map_or(0.0, |last| (seconds - last).clamp(0.0, 0.25));
        let wind = Vec2::from_array(wind);
        self.pan(dt, wind);
        self.pending += dt;
        let feet = follow.y - FEET;
        let cell = [follow.x, follow.z].map(|v| (v / CELL).round() as i32);

        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(ground) => {
                    self.job = None;
                    self.base = self.feet;
                    upload_ground(queue, &self.ground_texture, &ground, self.base, Strip::All);
                    self.ground = Some(ground);
                    // Whatever the fluid did belongs to another place.
                    self.bodies.clear();
                    self.bursts.clear();
                    self.presence = 0.0;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.job = None,
            }
        }
        let away = |centre: [i32; 2]| (0..2).any(|i| (cell[i] - centre[i]).abs() >= HALF);
        if self.ground.as_ref().is_none_or(|ground| away(ground.centre)) {
            self.ground = None;
            if self.job.is_none() {
                let (tx, rx) = mpsc::channel();
                let field = Arc::clone(&self.field);
                spawn_snow_shell_job(move || { let _ = tx.send(Ground::build(&field, cell, feet)); });
                self.job = Some(rx);
                self.feet = feet;
            }
            return false;
        }
        self.presence = (self.presence + APPEAR * dt).min(1.0);
        if self.pending >= STEP {
            let dt = std::mem::take(&mut self.pending).min(LONGEST_STEP);
            self.step(queue, cell, feet, actors, wind, dt);
        }
        let Some(ground) = &self.ground else { return false };
        let corner = window_corner(ground.centre);
        let params = DrawParams {
            window: [corner.x, corner.y, SIZE, self.base],
            player: [follow.x, feet, follow.z, self.presence * self.presence * (3.0 - 2.0 * self.presence)],
            hill_pan: [self.pans[0].x, self.pans[0].y, self.pans[1].x, self.pans[1].y],
            cover_pan: [self.pans[2].x, self.pans[2].y, self.detail, 0.0],
            wisp_pan: [self.pans[3].x, self.pans[3].y, self.pans[4].x, self.pans[4].y],
            to_sun: light.to_sun.extend(0.0).to_array(),
            sun: light.sun.extend(0.0).to_array(),
            ambient: light.ambient.extend(0.0).to_array(),
            color: light.color.extend(0.0).to_array(),
        };
        queue.write_buffer(&self.draw_params, 0, bytemuck::bytes_of(&params));
        true
    }

    /// The noise moves against its offset, so the offsets run upwind.
    fn pan(&mut self, dt: f32, wind: Vec2) {
        let metres = wind / UNITS * dt;
        for (i, (pan, (scale, share))) in self.pans.iter_mut().zip(LAYERS).enumerate() {
            let along = match i {
                1 => metres + metres.perp() * MORPH,
                // `turned` in the shader.
                4 => Vec2::new(0.8, 0.6).rotate(metres),
                _ => metres,
            };
            *pan = (*pan - along * (scale * share)).rem_euclid(Vec2::ONE);
        }
        // Ten whole detail cycles.
        self.detail = (self.detail + dt).rem_euclid(12.0);
    }

    fn step(&mut self, queue: &wgpu::Queue, cell: [i32; 2], feet: f32, actors: &[ActorSample], wind: Vec2, dt: f32) {
        let Some(ground) = &mut self.ground else { return };
        // `_shift_heights`: only the new strips are read.
        let moved = [cell[0] - ground.centre[0], cell[1] - ground.centre[1]];
        let new_cells = |moved: i32, centre: i32| if moved > 0 { centre + HALF - moved..centre + HALF } else { centre - HALF..centre - HALF - moved };
        let mut strips = Vec::new();
        ground.centre = cell;
        for x in new_cells(moved[0], cell[0]) {
            for z in cell[1] - HALF..cell[1] + HALF {
                ground.texels[texel_of(z) * CELLS + texel_of(x)] = ground_cell(&self.field, x, z, feet);
            }
            strips.push(Strip::Column(texel_of(x)));
        }
        let read_row = |ground: &mut Ground, z: i32| for x in cell[0] - HALF..cell[0] + HALF {
            ground.texels[texel_of(z) * CELLS + texel_of(x)] = ground_cell(&self.field, x, z, feet);
        };
        for z in new_cells(moved[1], cell[1]) {
            read_row(ground, z);
            strips.push(Strip::Row(texel_of(z)));
        }
        // `rows_per_frame`: another storey may be the ground now.
        if (feet - self.feet).abs() > HEIGHT_CHANGE {
            self.feet = feet;
            self.rows_left = CELLS;
        }
        for _ in 0..ROWS_PER_STEP.min(self.rows_left) {
            self.rows_left -= 1;
            let z = cell[1] - HALF + self.rows_left as i32;
            read_row(ground, z);
            strips.push(Strip::Row(texel_of(z)));
        }
        if (feet - self.base).abs() > REBASE {
            self.base = feet;
            strips = vec![Strip::All];
        }
        for strip in strips { upload_ground(queue, &self.ground_texture, ground, self.base, strip); }

        let corner = window_corner(cell);
        let mut params = SimParams::zeroed();
        params.window = [corner.x, corner.y, SIZE, dt];
        let drift = wind * dt / SIZE;
        params.scroll = [moved[0] as f32 / CELLS as f32, moved[1] as f32 / CELLS as f32, drift.x, drift.y];
        let limbs = self.update_bodies(actors, corner, dt, &mut params);
        self.update_bursts(corner, dt, &mut params);
        queue.write_buffer(&self.sim_params, 0, bytemuck::bytes_of(&params));
        if !limbs.is_empty() { queue.write_buffer(&self.limbs, 0, bytemuck::cast_slice(&limbs)); }
        self.queued = Some(limbs.len() as u32);
    }

    /// `_update_brushes`, and the limbs for the body mask.
    fn update_bodies(&mut self, actors: &[ActorSample], corner: Vec2, dt: f32, params: &mut SimParams) -> Vec<Limb> {
        let Some(ground) = &self.ground else { return Vec::new() };
        let mut limbs = Vec::new();
        let mut brushes: Vec<(f32, [f32; 4], [f32; 4])> = Vec::new();
        for body in &mut self.bodies { body.seen = false; }
        let to_uv = |p: Vec3| (Vec2::new(p.x, p.z) - corner) / SIZE;
        for actor in actors.iter().filter(|actor| matches!(actor.kind,
            ActorKind::Player | ActorKind::Mover | ActorKind::Missile | ActorKind::FogMover | ActorKind::FogMissile)) {
            let [a, b] = [actor.mins_map, actor.maxs_map].map(|p| Vec3::from(jka_render_core::coordinates::render_position(p)));
            let (low, high) = (a.min(b), a.max(b));
            let centre = (low + high) * 0.5;
            let uv = to_uv(centre);
            if !low.is_finite() || !high.is_finite() || uv.min_element() < 0.0 || uv.max_element() > 1.0 { continue; }
            let floor = ground.at(Vec2::new(centre.x, centre.z))[0];
            let above = low.y - floor;
            // The mask only matters where something reaches into the fog.
            if above < FOG_HEIGHT { add_limbs(&mut limbs, actor, low, high, self.base); }

            let known = self.bodies.iter().position(|body| body.id == actor.id && body.continuity == actor.continuity);
            let last = known.map_or(centre, |i| self.bodies[i].centre);
            let previous_fall = known.map_or(0.0, |i| self.bodies[i].fall);
            let fall = (centre.y - last.y) / UNITS / dt.max(0.001);
            let body = Body { id: actor.id, continuity: actor.continuity, centre, fall, seen: true };
            match known { Some(i) => self.bodies[i] = body, None => self.bodies.push(body) }

            let radius = (high.x - low.x).max(high.z - low.z) * 0.5;
            // Fell fast and stopped inside the fog: it landed.
            if previous_fall < -LAND_SPEED && fall > previous_fall * 0.5 && above < FOG_HEIGHT {
                self.bursts.push(Burst { at: Vec2::new(centre.x, centre.z), radius, impact: (-previous_fall).min(12.0), age: 0.0 });
                if self.bursts.len() > MAX_BURSTS { self.bursts.remove(0); }
            }
            // Fades out over the half metre above the fog.
            let strength = 1.0 - ((above - FOG_HEIGHT) / (0.5 * UNITS)).clamp(0.0, 1.0);
            if strength <= 0.0 { continue; }
            let from = to_uv(last);
            let velocity = (uv - from) / dt.max(0.001);
            brushes.push((centre.distance_squared(last), [from.x, from.y, radius * RADIUS_SCALE / SIZE, strength], [uv.x, uv.y, velocity.x, velocity.y]));
        }
        self.bodies.retain(|body| body.seen);
        // More bodies than slots: the fastest win.
        brushes.sort_by(|a, b| b.0.total_cmp(&a.0));
        brushes.truncate(MAX_BRUSHES);
        params.counts[0] = brushes.len() as u32;
        for (i, (_, from, to)) in brushes.into_iter().enumerate() {
            params.brushes_from[i] = from;
            params.brushes_to[i] = to;
        }
        limbs
    }

    /// `_update_bursts`.
    fn update_bursts(&mut self, corner: Vec2, dt: f32, params: &mut SimParams) {
        self.bursts.retain_mut(|burst| { burst.age += dt; burst.age < BURST_LIFE });
        params.counts[1] = self.bursts.len() as u32;
        for (slot, burst) in params.bursts.iter_mut().zip(&self.bursts) {
            let t = burst.age / BURST_LIFE;
            let grow = 1.0 - (1.0 - t) * (1.0 - t);
            let radius = burst.radius + burst.impact * BURST_SPREAD * grow * UNITS;
            let uv = (burst.at - corner) / SIZE;
            *slot = [uv.x, uv.y, radius / SIZE, (burst.impact / 8.0).clamp(0.3, 1.0) * (1.0 - t)];
        }
    }

    /// The queued fluid step.
    pub fn encode(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let (Slot::Ready(pipelines), Some(limbs)) = (&self.pipelines, self.queued.take()) else { return };
        {
            let clear = wgpu::Color { r: f64::from(NO_BODY), ..wgpu::Color::TRANSPARENT };
            let mut pass = color_pass(encoder, "JKA ground fog bodies", &self.mask_view, wgpu::LoadOp::Clear(clear));
            if limbs > 0 {
                pass.set_pipeline(&pipelines.mask);
                pass.set_bind_group(0, &self.mask_group, &[]);
                pass.draw(0..6, 0..limbs);
            }
        }
        let to = 1 - self.current;
        let mut pass = color_pass(encoder, "JKA ground fog fluid", &self.state[to], wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&pipelines.sim);
        pass.set_bind_group(0, &self.sim_groups[self.current], &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.current = to;
    }

    pub fn set_view(&self, queue: &wgpu::Queue, view_proj: Mat4, camera: Vec3) {
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&CloudView::new(view_proj, camera)));
    }

    pub fn draw(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, scene: &wgpu::TextureView, depth: &wgpu::TextureView) {
        let Slot::Ready(pipelines) = &self.pipelines else { return };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA ground fog"), layout: &self.draw_layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.view.as_entire_binding() },
                bind(1, depth),
                wgpu::BindGroupEntry { binding: 2, resource: self.draw_params.as_entire_binding() },
                bind(3, &self.state[self.current]), bind(4, &self.ground_view), bind(5, &self.noise),
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&self.repeat) },
            ],
        });
        let mut pass = color_pass(encoder, "JKA ground fog", scene, wgpu::LoadOp::Load);
        pass.set_pipeline(&pipelines.draw);
        pass.set_bind_group(0, &group, &[]);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..(CELLS * CELLS * 6) as u32, 0, 0..1);
    }
}

fn window_corner(centre: [i32; 2]) -> Vec2 {
    Vec2::new((centre[0] - HALF) as f32 * CELL, (centre[1] - HALF) as f32 * CELL)
}

fn add_limbs(limbs: &mut Vec<Limb>, actor: &ActorSample, low: Vec3, high: Vec3, base: f32) {
    let start = limbs.len();
    let bones: Option<&[Option<RiverBone>; RIVER_BONE_COUNT]> = actor.river_bones.as_ref();
    for (a, b, radius) in bones.iter().flat_map(|bones| LIMBS.iter().filter_map(|&(a, b, radius)| Some((bones[a]?, bones[b]?, radius)))) {
        let end = |bone: RiverBone, w: f32| {
            let [x, y, z] = jka_render_core::coordinates::render_position(bone.position_map);
            [x, y - base, z, w]
        };
        limbs.push(Limb { a: end(a, radius), b: end(b, 0.0) });
    }
    if limbs.len() == start {
        // No skeleton: the box the entity fills (a point for some missiles).
        let grow = if high == low { Vec3::splat(4.0) } else { Vec3::ZERO };
        let (low, high) = (low - grow, high + grow);
        limbs.push(Limb { a: [low.x, low.y - base, low.z, 0.0], b: [high.x, high.y - base, high.z, 1.0] });
    }
    limbs.truncate(MAX_LIMBS);
}

/// Stand-in for the scene's NoiseTexture2D (FastNoiseLite simplex, frequency .02, two
/// octaves, 256 texels, seamless): `r` has its feature size, `g` is smoke for the wisps,
/// many octaves pushed around by the first noise.
fn noise_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let mut size = NOISE_SIDE;
    let hills = hill_noise(size);
    let smoke = wave_noise(size, 40, 2, |k| if k < 3.0 { 0.0 } else { k.powf(-1.9) });
    let mut level: Vec<[f32; 2]> = (0..size * size).map(|i| {
        let (x, y) = (i % size, i / size);
        let push = [hills[i], hills[(y + size / 3) % size * size + (x + size / 4) % size]];
        let at = Vec2::new(x as f32, y as f32) + (Vec2::from_array(push) - 0.5) * (0.11 * size as f32);
        let (base, f) = (at.floor(), at - at.floor());
        let texel = |dx: i32, dy: i32| {
            let wrap = |v: f32, d: i32| (v as i32 + d).rem_euclid(size as i32) as usize;
            smoke[wrap(base.y, dy) * size + wrap(base.x, dx)]
        };
        let row = |dy: i32| texel(0, dy) * (1.0 - f.x) + texel(1, dy) * f.x;
        [hills[i], row(0) * (1.0 - f.y) + row(1) * f.y]
    }).collect();
    let mips = size.ilog2() + 1;
    let extent = |size: usize| wgpu::Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA ground fog noise"), size: extent(size),
        mip_level_count: mips, sample_count: 1, dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
    });
    for mip in 0..mips {
        let bytes: Vec<[u8; 2]> = level.iter().map(|texel| texel.map(|v| (v * 255.0).round() as u8)).collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: mip, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&bytes),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size as u32 * 2), rows_per_image: None },
            extent(size),
        );
        let half = size / 2;
        level = (0..half * half).map(|i| {
            let at = i / half * 2 * size + i % half * 2;
            std::array::from_fn(|c| 0.25 * (level[at][c] + level[at + 1][c] + level[at + size][c] + level[at + size + 1][c]))
        }).collect();
        size = half;
    }
    texture.create_view(&Default::default())
}

const NOISE_SIDE: usize = 256;

/// About five hills per side, and an octave above at half the strength.
fn hill_noise(side: usize) -> Vec<f32> {
    let ring = |k: f32, centre: f32| (-((k - centre) / (0.35 * centre)).powi(2)).exp() / centre;
    wave_noise(side, 15, 1, |k| ring(k, 5.0) + 0.5 * ring(k, 10.0))
}

/// Noise that repeats by itself and, unlike noise on a lattice, has no preferred
/// direction: waves of random phase, `strength` by their number per side, up to `top`.
/// Mean .5, deviation .2, clamped to 0..1.
fn wave_noise(side: usize, top: i32, seed: u32, strength: impl Fn(f32) -> f32) -> Vec<f32> {
    let circle: Vec<Vec2> = (0..side).map(|i| Vec2::from_angle(i as f32 / side as f32 * std::f32::consts::TAU)).collect();
    let turn = |k: i32, at: usize| circle[(k * at as i32).rem_euclid(side as i32) as usize];
    let mut random = seed.wrapping_mul(0x9e37_79b9) | 1;
    let mut out = vec![0.0_f32; side * side];
    let mut row = vec![Vec2::ZERO; side];
    // Half of the plane: the other waves are the same ones run backwards.
    for ky in 0..=top {
        row.fill(Vec2::ZERO);
        for kx in -top..=top {
            if ky == 0 && kx <= 0 { continue; }
            let k = ((kx * kx + ky * ky) as f32).sqrt();
            let strength = if k > top as f32 { 0.0 } else { strength(k) };
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            if strength < 1.0e-5 { continue; }
            let wave = Vec2::from_angle((random >> 8) as f32 / 16_777_216.0 * std::f32::consts::TAU) * strength;
            for (x, sum) in row.iter_mut().enumerate() { *sum += turn(kx, x).rotate(wave); }
        }
        for y in 0..side {
            let along = turn(ky, y);
            for (value, wave) in out[y * side..][..side].iter_mut().zip(&row) {
                *value += wave.x * along.x - wave.y * along.y;
            }
        }
    }
    let deviation = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt().max(1.0e-6);
    for value in &mut out { *value = (0.5 + 0.2 * *value / deviation).clamp(0.0, 1.0); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_across_its_edges_and_the_same_along_and_across() {
        let side = 64;
        let noise = hill_noise(side);
        let at = |x: usize, y: usize| noise[y % side * side + x % side];
        let step = |dx: usize, dy: usize, xs: std::ops::Range<usize>| {
            let count = (xs.len() * side) as f32;
            xs.flat_map(|x| (0..side).map(move |y| (x, y))).map(|(x, y)| (at(x + dx, y + dy) - at(x, y)).powi(2)).sum::<f32>() / count
        };
        let (along, across) = (step(1, 0, 0..side), step(0, 1, 0..side));
        assert!((0.6..1.7).contains(&(along / across)), "{along} {across}");
        assert!(step(1, 0, side - 1..side) < along * 3.0);
    }

    #[test]
    fn a_standing_player_reaches_the_ground_with_both_feet() {
        let bone = |x: f32, z: f32| Some(RiverBone { position_map: [x, 0.0, z], parent_distance_map: 1.0 });
        let mut bones = [None; RIVER_BONE_COUNT];
        (bones[0], bones[1], bones[2], bones[3]) = (bone(-6.0, 5.0), bone(6.0, 5.0), bone(-6.0, 22.0), bone(6.0, 22.0));
        let actor = ActorSample {
            id: 1, kind: ActorKind::Player, continuity: 0, time_ms: 0, origin_map: [0.0; 3], mins_map: [0.0; 3],
            maxs_map: [0.0; 3], velocity_map_s: None, grounded: true, river_bones: Some(bones),
        };
        let mut limbs = Vec::new();
        add_limbs(&mut limbs, &actor, Vec3::ZERO, Vec3::ONE, 0.0);
        assert_eq!(limbs.len(), 4);
        assert!(limbs.iter().take(2).all(|limb| limb.a[1] - limb.a[3] <= 0.0));
    }
}
