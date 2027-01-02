//! Host of the cheap ground fog, a port of AtSaturn's CC0 Godot "ground fog"
//! (fog/ground_fog.gd): a 48 m square of fog around the player that follows the
//! ground. A 256 x 256 shallow-water step (one draw, at most 60 times a second) lets
//! bodies push it away and lets it flow back; a second draw turns that into the fog's
//! thickness, and one full-screen draw adds it up along the view rays.
//!
//! Host changes:
//! - The ground comes from the weather field instead of ray casts, on a grid that
//!   repeats every window so that moving uploads only the new rows and columns.
//!   As upstream: a floor under an overhang counts, not the roof above it, unless
//!   the ground itself rises that high. Ground without open sky has no fog.
//! - Bodies: the followed player, other players (limbs from the shared Fluid Ninja
//!   joints), movers and missiles. See ground_fog_sim.slang.
//! - The weather wind carries the noise layers and the trails in the fluid
//!   (`DRIFT` of its speed; air is slower along the ground).
//! - Bodies push by their speed through the carried fog, not over the ground, so that
//!   it parts around one standing in the wind. See `hurry` in ground_fog_sim.slang.
//! - The light is the lightmap under the fog, softened (floor_light.rs), so the fog is as
//!   bright and as coloured as its ground. The light grid stands in where there is none. Over ground in weather light it takes the weather's light instead.
//! - No exclusion areas, shape mask or shadows.
use super::{
    bind, color_pass, depth, linear_sampler, pipeline, sampler, texture, uniform, uniform_buffer,
    map_light_at, CloudLight, CloudView, MapLightSource, PassDesc, Slot, TargetKey, OVER,
};
use super::floor_light::{FloorLight, FloorPipelines};
use crate::renderer::{textures::GpuImage, StaticAoLightmapTriangle};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::{environment::snow::spawn_snow_shell_job, Mat4, Vec2, Vec3};
use crate::renderer::deep_snow::MapGround;
use crate::weather::CpuField;
use bytemuck::{Pod, Zeroable};
use jka_river::river_ninja::{ActorKind, ActorSample, RiverBone, RIVER_BONE_COUNT};
use std::sync::{mpsc, Arc};

const SIM_SOURCE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/ground_fog_sim.slang"));
const DRAW_SOURCE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/ground_fog.slang"));
const MASK_BINDINGS: &[u32] = &[0, 1];
const SIM_BINDINGS: &[u32] = &[0, 2, 3, 4, 5, 6];
const BAKE_BINDINGS: &[u32] = &[2, 3, 4, 5, 6, 7];
const DRAW_BINDINGS: &[u32] = &[0, 1, 2, 3, 5, 6, 7, 8, 9];
const STATE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

pub(super) const UNITS: f32 = 1.0 / 0.0254; // map units per metre
/// radius 24, resolution 256.
const SIZE: f32 = 48.0 * UNITS;
const CELLS: usize = 256;
const CELL: f32 = SIZE / CELLS as f32;
const HALF: i32 = CELLS as i32 / 2;
/// Height of the layer in metres, about knee height.
const FOG_HEIGHT: f32 = 0.64;
/// Share of the ground it covers, 0 separate banks, 1 everywhere.
const COVERAGE: f32 = 0.6;
/// Share of the weather wind's speed it moves at.
pub(super) const DRIFT: f32 = 0.5;
/// Per metre at `r_groundFogDensity 1`.
const FOG_DENSITY: f32 = 4.0;
/// Light cells per side of the window; a light grid cell is 64 map units, one of these 30.
const LIGHT_CELLS: usize = 64;
const LIGHT_CELL: f32 = SIZE / LIGHT_CELLS as f32;
/// Where over the ground the light is read, map units.
const LIGHT_HEIGHT: f32 = 32.0;
/// Light rows read again per step, for changed light.
const LIGHT_ROWS_PER_STEP: usize = 1;
/// max_surface_height, over the player's feet.
const MAX_SURFACE_HEIGHT: f32 = 1.0 * UNITS;
/// The player hull's bottom under the entity origin.
const FEET: f32 = 24.0;
/// The ground is read again once the player stands this much higher or lower.
const HEIGHT_CHANGE: f32 = 16.0;
/// A cell whose ground moved by more has another floor now, map units.
const NEW_FLOOR: f32 = 8.0;
/// Cells around it that take their floor from it (`floor_at` in ground_fog.slang).
const FLOOR_REACH: i32 = 3;
/// Seconds the fog on the old floor gets to fade out (LEAVE in ground_fog_sim.slang).
const LEAVE_TIME: f32 = 0.3;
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
/// Upstream .35, for falls half as fast as an ordinary jump's here.
const BURST_SPREAD: f32 = 0.12;
/// Noise layers: repeats per metre (hill_scale .03 and that times 1.7, coverage_scale,
/// the two wisp layers, as in the shader) and their share of the wind's speed. Unequal
/// shares keep the shape changing on its way. The authored drifts are a fixed breeze.
pub(super) const LAYERS: [(f32, f32); 5] = [(0.03, 1.0), (0.051, 0.75), (0.03, 0.9), (0.2, 1.0), (0.13, 0.8)];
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
    shape: [f32; 4],
    light: [f32; 4],
    color: [f32; 4],
}

/// Ground height (map units, infinite for none) and openness around the player.
/// Cell (x, z) of the world is texel (x mod 256, z mod 256).
struct Ground {
    centre: [i32; 2],
    texels: Vec<[f32; 2]>,
    /// Cells that are about to get another floor: their fog fades out.
    leaving: Vec<bool>,
}

/// Ground read again from another height, and the cells it changes.
struct NewFloor {
    ground: Ground,
    changed: Vec<bool>,
    any: bool,
    /// Seconds until it replaces the old one; None before the fade has begun.
    wait: Option<f32>,
}

/// What the worker sends: the first ground here, or a new floor for the current one.
enum GroundJob { First(Ground), Floor(NewFloor) }

/// What the fog lies on: the weather field's ground, or the deep snow over it.
#[derive(Clone)]
pub(in crate::renderer) struct FogFloor {
    pub field: Arc<CpuField>,
    pub snow: Option<Arc<MapGround>>,
    /// Ground that is not snow itself has its snow too.
    pub snowing: bool,
}

impl FogFloor {
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.field, &other.field) && self.snowing == other.snowing && match (&self.snow, &other.snow) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    fn cell(&self, x: i32, z: i32, feet: f32) -> [f32; 2] {
        let (x, z) = ((x as f32 + 0.5) * CELL, (z as f32 + 0.5) * CELL);
        let Some([y, open]) = self.field.fog_ground(x, z, feet + MAX_SURFACE_HEIGHT) else { return [f32::NEG_INFINITY, 0.0] };
        let top = self.snow.as_ref().and_then(|snow| snow.over(Vec3::new(x, y, z), self.snowing));
        [top.map_or(y, |top| top.max(y)), open]
    }
}

fn texel_of(cell: i32) -> usize { cell.rem_euclid(CELLS as i32) as usize }

impl Ground {
    fn build(field: &FogFloor, centre: [i32; 2], feet: f32) -> Self {
        let mut texels = vec![[0.0; 2]; CELLS * CELLS];
        for z in centre[1] - HALF..centre[1] + HALF {
            for x in centre[0] - HALF..centre[0] + HALF {
                texels[texel_of(z) * CELLS + texel_of(x)] = field.cell(x, z, feet);
            }
        }
        Self { centre, texels, leaving: vec![false; CELLS * CELLS] }
    }

    fn read(&mut self, field: &FogFloor, x: i32, z: i32, feet: f32) {
        let i = texel_of(z) * CELLS + texel_of(x);
        self.texels[i] = field.cell(x, z, feet);
        self.leaving[i] = false;
    }

    /// The cells of `next` whose floor is not the one of `texels`, and those around them.
    fn changes(next: Ground, texels: &[[f32; 2]]) -> NewFloor {
        let other = |i: usize| {
            let [a, b] = [texels[i][0], next.texels[i][0]];
            a.is_finite() != b.is_finite() || (a - b).abs() > NEW_FLOOR
        };
        let mut changed = vec![false; CELLS * CELLS];
        let mut any = false;
        for i in (0..CELLS * CELLS).filter(|&i| other(i)) {
            any = true;
            let (x, z) = ((i % CELLS) as i32, (i / CELLS) as i32);
            for z in z - FLOOR_REACH..=z + FLOOR_REACH {
                for x in x - FLOOR_REACH..=x + FLOOR_REACH { changed[texel_of(z) * CELLS + texel_of(x)] = true; }
            }
        }
        NewFloor { ground: next, changed, any, wait: None }
    }

    /// Takes over the cells of `next` that are still in the window.
    fn replace_with(&mut self, next: &Ground) {
        let from = |i: usize| (self.centre[i].max(next.centre[i]) - HALF)..(self.centre[i].min(next.centre[i]) + HALF);
        for z in from(1) {
            for x in from(0) {
                let i = texel_of(z) * CELLS + texel_of(x);
                self.texels[i] = next.texels[i];
            }
        }
        self.leaving.fill(false);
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
        let at = (z + i / width) * CELLS + x + i % width;
        let [y, open] = ground.texels[at];
        let open = if ground.leaving[at] { -open.max(0.01) } else { open };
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

/// Light of the map's light grid just over the ground, as shown on screen (1 = a fully
/// lit texture), times `a`; `a` is 0 where the grid knows nothing. Cell (x, z) of the
/// world is texel (x mod 64, z mod 64).
struct MapLight {
    centre: Option<[i32; 2]>,
    texels: Vec<[u16; 4]>,
    row: usize,
}

impl MapLight {
    fn new() -> Self { Self { centre: None, texels: vec![[0; 4]; LIGHT_CELLS * LIGHT_CELLS], row: 0 } }

    /// Reads the cells that came into the window and the next row of the others.
    fn update(&mut self, source: &MapLightSource, ground: &Ground) {
        const SIDE: i32 = LIGHT_CELLS as i32;
        let ratio = (CELLS / LIGHT_CELLS) as i32;
        let centre = ground.centre.map(|c| c.div_euclid(ratio));
        let last = self.centre.replace(centre);
        let refresh = self.row;
        self.row = (self.row + LIGHT_ROWS_PER_STEP) % LIGHT_CELLS;
        for z in centre[1] - SIDE / 2..centre[1] + SIDE / 2 {
            let again = (0..LIGHT_ROWS_PER_STEP).any(|i| (refresh + i) % LIGHT_CELLS == z.rem_euclid(SIDE) as usize);
            for x in centre[0] - SIDE / 2..centre[0] + SIDE / 2 {
                let known = last.is_some_and(|last| (0..2).all(|i| {
                    let from_last = [x, z][i] - last[i];
                    (-SIDE / 2..SIDE / 2).contains(&from_last)
                }));
                if known && !again { continue; }
                let at = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * LIGHT_CELL;
                let floor = ground.at(at)[0];
                let light = if floor.is_finite() { map_light_at(source, Vec3::new(at.x, floor + LIGHT_HEIGHT, at.y)) } else { [0.0; 4] };
                self.texels[z.rem_euclid(SIDE) as usize * LIGHT_CELLS + x.rem_euclid(SIDE) as usize] = light.map(crate::materials::f32_to_f16_bits);
            }
        }
    }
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
    bake: wgpu::RenderPipeline,
    draw: wgpu::RenderPipeline,
    floor: FloorPipelines,
}

pub(in crate::renderer) struct GroundFog {
    key: TargetKey,
    on: FogFloor,
    pipelines: Slot<Pipelines>,
    mask_layout: wgpu::BindGroupLayout,
    sim_layout: wgpu::BindGroupLayout,
    bake_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    view: wgpu::Buffer,
    sim_params: wgpu::Buffer,
    draw_params: wgpu::Buffer,
    limbs: wgpu::Buffer,
    ground_texture: wgpu::Texture,
    light_texture: wgpu::Texture,
    ground_view: wgpu::TextureView,
    floor_light: FloorLight,
    /// The window moved or its ground changed.
    floor_changed: bool,
    /// Ground and thickness of the fog, `fog_bake_fs`.
    layer_view: wgpu::TextureView,
    mask_view: wgpu::TextureView,
    state: [wgpu::TextureView; 2],
    mask_group: wgpu::BindGroup,
    sim_groups: [wgpu::BindGroup; 2],
    bake_groups: [wgpu::BindGroup; 2],
    noise: wgpu::TextureView,
    clamp: wgpu::Sampler,
    repeat: wgpu::Sampler,

    ground: Option<Ground>,
    map_light: MapLight,
    job: Option<mpsc::Receiver<GroundJob>>,
    new_floor: Option<NewFloor>,
    /// Height the ground texture counts from.
    base: f32,
    /// Feet height the ground was read for.
    feet: f32,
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
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, key: TargetKey, on: FogFloor) -> Self {
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let mask_layout = layout("JKA ground fog bodies", &[uniform(0), super::entry(1, wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None,
        })]);
        let sim_layout = layout("JKA ground fog fluid", &[uniform(0), texture(2), texture(3), texture(4), sampler(5), sampler(6)]);
        let draw_layout = layout("JKA ground fog", &[
            uniform(0), depth(1, key.1 > 1), uniform(2), texture(3), texture(5), sampler(6), sampler(7), texture(8), texture(9),
        ]);
        let bake_layout = layout("JKA ground fog layer", &[uniform(2), texture(3), texture(4), texture(5), sampler(6), sampler(7)]);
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
        let layer_view = target("JKA ground fog layer", CELLS, STATE_FORMAT, attachment).create_view(&Default::default());
        let light_texture = target("JKA ground fog light", LIGHT_CELLS, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::COPY_DST);
        let light_view = light_texture.create_view(&Default::default());
        let noise = noise_texture(device, queue);
        let draw_params = uniform_buffer(device, "JKA ground fog", size_of::<DrawParams>());
        let floor_light = FloorLight::new(device, &draw_params, &light_view);
        let sim_params = uniform_buffer(device, "JKA ground fog fluid", size_of::<SimParams>());
        let limbs = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA ground fog limbs"), size: (MAX_LIMBS * size_of::<Limb>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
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
        let bake_groups = std::array::from_fn(|from| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA ground fog layer"), layout: &bake_layout, entries: &[
                wgpu::BindGroupEntry { binding: 2, resource: draw_params.as_entire_binding() },
                bind(3, &state[from]), bind(4, &ground_view), bind(5, &noise),
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&clamp) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&repeat) },
            ],
        }));
        Self {
            key, on, pipelines: Slot::Pending, mask_layout, sim_layout, bake_layout, draw_layout,
            view: uniform_buffer(device, "JKA ground fog view", size_of::<CloudView>()),
            draw_params, sim_params, limbs, ground_texture, light_texture, ground_view, floor_light, floor_changed: true, layer_view, mask_view, state,
            mask_group, sim_groups, bake_groups, noise, clamp, repeat,
            ground: None, map_light: MapLight::new(), job: None, new_floor: None, base: 0.0, feet: 0.0, current: 0, queued: None,
            bodies: Vec::new(), bursts: Vec::new(), clock: None, pending: 0.0, presence: 0.0,
            pans: [Vec2::ZERO; LAYERS.len()], detail: 0.0,
        }
    }

    pub fn is_for(&self, key: TargetKey, on: &FogFloor) -> bool {
        self.key == key && self.on.same(on)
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
                    let [mask, sim, bake, draw] = [&self.mask_layout, &self.sim_layout, &self.bake_layout, &self.draw_layout].map(pipeline_layout);
                    let floor = self.floor_light.layouts().map(pipeline_layout);
                    let (device, (format, samples)) = (device.clone(), self.key);
                    jobs.request(job, "ground fog", move || Ok::<_, String>(Pipelines {
                        floor: FloorLight::pipelines(&device, floor.each_ref())?,
                        mask: pipeline(&device, PassDesc {
                            source: SIM_SOURCE, entries: ["gf_mask_vs", "gf_mask_fs"], bindings: MASK_BINDINGS, layout: &mask, vertices: &[],
                            format: MASK_FORMAT, cull: None, samples: 1,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Min,
                                },
                                alpha: wgpu::BlendComponent::REPLACE,
                            }),
                        })?,
                        sim: pipeline(&device, PassDesc {
                            source: SIM_SOURCE, entries: ["gf_sim_vs", "gf_sim_fs"], bindings: SIM_BINDINGS, layout: &sim, vertices: &[],
                            format: STATE_FORMAT, cull: None, samples: 1, blend: None,
                        })?,
                        bake: pipeline(&device, PassDesc {
                            source: DRAW_SOURCE, entries: ["fog_vs", "fog_bake_fs"], bindings: BAKE_BINDINGS, layout: &bake, vertices: &[],
                            format: STATE_FORMAT, cull: None, samples: 1, blend: None,
                        })?,
                        draw: pipeline(&device, PassDesc {
                            source: DRAW_SOURCE, entries: ["fog_vs", "fog_fs"], bindings: DRAW_BINDINGS, layout: &draw, vertices: &[],
                            format, cull: None, samples, blend: Some(OVER),
                        })?,
                    }));
                }
            }
        }
        matches!(self.pipelines, Slot::Ready(_))
    }

    /// Follows the player and queues the fluid step. True when there is fog to draw.
    /// `wind` along render x and z, map units per second; `map_light` if the fog takes it,
    /// with the triangles of the map's lightmaps if they hold its present light.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, jobs: &mut PipelineJobManager, follow: Vec3,
        actors: &[ActorSample], wind: [f32; 2], density: f32, light: CloudLight,
        map_light: Option<MapLightSource>, lightmapped: Option<&Arc<Vec<StaticAoLightmapTriangle>>>, seconds: f32,
    ) -> bool {
        self.queued = None;
        if !self.ensure_pipelines(device, jobs) || !follow.is_finite() { return false; }
        let dt = self.clock.replace(seconds).map_or(0.0, |last| (seconds - last).clamp(0.0, 0.25));
        let wind = Vec2::from_array(wind) * DRIFT;
        let height = FOG_HEIGHT;
        self.pan(dt, wind);
        self.pending += dt;
        self.floor_light.prepare(device, lightmapped, dt);
        let feet = follow.y - FEET;
        let cell = [follow.x, follow.z].map(|v| (v / CELL).round() as i32);

        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(GroundJob::Floor(floor)) => {
                    self.job = None;
                    self.new_floor = floor.any.then_some(floor);
                }
                Ok(GroundJob::First(ground)) => {
                    self.job = None;
                    self.base = self.feet;
                    upload_ground(queue, &self.ground_texture, &ground, self.base, Strip::All);
                    self.ground = Some(ground);
                    self.floor_changed = true;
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
            self.new_floor = None;
            if self.job.is_none() {
                let (tx, rx) = mpsc::channel();
                let field = self.on.clone();
                spawn_snow_shell_job(move || { let _ = tx.send(GroundJob::First(Ground::build(&field, cell, feet))); });
                self.job = Some(rx);
                self.feet = feet;
            }
            return false;
        }
        self.presence = (self.presence + APPEAR * dt).min(1.0);
        if self.pending >= STEP {
            let dt = std::mem::take(&mut self.pending).min(LONGEST_STEP);
            self.step(queue, cell, follow, actors, wind, height, dt);
            if let (Some(source), Some(ground)) = (&map_light, &self.ground) {
                self.map_light.update(source, ground);
                upload_light(queue, &self.light_texture, &self.map_light);
            }
        }
        let Some(ground) = &self.ground else { return false };
        let corner = window_corner(ground.centre);
        let params = DrawParams {
            window: [corner.x, corner.y, SIZE, self.base],
            player: [follow.x, feet, follow.z, self.presence * self.presence * (3.0 - 2.0 * self.presence)],
            hill_pan: [self.pans[0].x, self.pans[0].y, self.pans[1].x, self.pans[1].y],
            cover_pan: [self.pans[2].x, self.pans[2].y, self.detail, 0.0],
            wisp_pan: [self.pans[3].x, self.pans[3].y, self.pans[4].x, self.pans[4].y],
            shape: [FOG_DENSITY * density, COVERAGE, height, f32::from(u8::from(map_light.is_some()))],
            // Fog scatters the sun every way: half of it, as a wrapped diffuse averages.
            light: (light.ambient + light.sun * 0.5).extend(0.0).to_array(),
            color: light.color.extend(0.0).to_array(),
        };
        queue.write_buffer(&self.draw_params, 0, bytemuck::bytes_of(&params));
        true
    }

    fn pan(&mut self, dt: f32, wind: Vec2) {
        pan_layers(&mut self.pans, dt, wind);
        // Ten whole detail cycles.
        self.detail = (self.detail + dt).rem_euclid(12.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, queue: &wgpu::Queue, cell: [i32; 2], follow: Vec3, actors: &[ActorSample], wind: Vec2, height: f32, dt: f32) {
        let feet = follow.y - FEET;
        let Some(ground) = &mut self.ground else { return };
        let mut strips = Vec::new();
        // `rows_per_frame`: another storey may be the ground now. Upstream reads it again
        // row by row, which leaves half of it on the old floor for a while. Here all of it
        // is read by a worker, the fog on the old floor fades out, and then it changes.
        // Not in a jump: the floor stays the one jumped from.
        if let Some(floor) = &mut self.new_floor {
            let wait = floor.wait.get_or_insert_with(|| {
                ground.leaving.copy_from_slice(&floor.changed);
                strips = vec![Strip::All];
                LEAVE_TIME + dt
            });
            *wait -= dt;
            if *wait <= 0.0 {
                ground.replace_with(&floor.ground);
                strips = vec![Strip::All];
                self.new_floor = None;
            }
        } else if self.job.is_none() && (feet - self.feet).abs() > HEIGHT_CHANGE && standing(actors, follow) {
            self.feet = feet;
            let (tx, rx) = mpsc::channel();
            let (field, centre, texels) = (self.on.clone(), ground.centre, ground.texels.clone());
            spawn_snow_shell_job(move || {
                let _ = tx.send(GroundJob::Floor(Ground::changes(Ground::build(&field, centre, feet), &texels)));
            });
            self.job = Some(rx);
        }
        // Everything is read for the same height.
        let feet_read = self.feet;
        // `_shift_heights`: only the new strips are read.
        let moved = [cell[0] - ground.centre[0], cell[1] - ground.centre[1]];
        let new_cells = |moved: i32, centre: i32| if moved > 0 { centre + HALF - moved..centre + HALF } else { centre - HALF..centre - HALF - moved };
        ground.centre = cell;
        for x in new_cells(moved[0], cell[0]) {
            for z in cell[1] - HALF..cell[1] + HALF { ground.read(&self.on, x, z, feet_read); }
            strips.push(Strip::Column(texel_of(x)));
        }
        for z in new_cells(moved[1], cell[1]) {
            for x in cell[0] - HALF..cell[0] + HALF { ground.read(&self.on, x, z, feet_read); }
            strips.push(Strip::Row(texel_of(z)));
        }
        if (feet - self.base).abs() > REBASE {
            self.base = feet;
            strips = vec![Strip::All];
        }
        self.floor_changed |= moved != [0, 0] || !strips.is_empty();
        for strip in strips { upload_ground(queue, &self.ground_texture, ground, self.base, strip); }

        let corner = window_corner(cell);
        let mut params = SimParams::zeroed();
        params.window = [corner.x, corner.y, SIZE, dt];
        let drift = wind * dt / SIZE;
        params.scroll = [moved[0] as f32 / CELLS as f32, moved[1] as f32 / CELLS as f32, drift.x, drift.y];
        params.counts[2] = height.to_bits();
        let limbs = self.update_bodies(actors, corner, height * UNITS, wind, dt, &mut params);
        self.update_bursts(corner, dt, &mut params);
        queue.write_buffer(&self.sim_params, 0, bytemuck::bytes_of(&params));
        if !limbs.is_empty() { queue.write_buffer(&self.limbs, 0, bytemuck::cast_slice(&limbs)); }
        self.queued = Some(limbs.len() as u32);
    }

    /// `_update_brushes`, and the limbs for the body mask.
    fn update_bodies(&mut self, actors: &[ActorSample], corner: Vec2, fog_top: f32, wind: Vec2, dt: f32, params: &mut SimParams) -> Vec<Limb> {
        let Some(ground) = &self.ground else { return Vec::new() };
        let mut limbs = Vec::new();
        let mut brushes: Vec<(f32, [f32; 4], [f32; 4])> = Vec::new();
        for body in &mut self.bodies { body.seen = false; }
        let to_uv = |p: Vec3| (Vec2::new(p.x, p.z) - corner) / SIZE;
        for actor in actors.iter().filter(|actor| matches!(actor.kind,
            ActorKind::Player | ActorKind::Mover | ActorKind::Missile)) {
            let [a, b] = [actor.mins_map, actor.maxs_map].map(|p| Vec3::from(jka_render_core::coordinates::render_position(p)));
            let (low, high) = (a.min(b), a.max(b));
            let centre = (low + high) * 0.5;
            let uv = to_uv(centre);
            if !low.is_finite() || !high.is_finite() || uv.min_element() < 0.0 || uv.max_element() > 1.0 { continue; }
            let floor = ground.at(Vec2::new(centre.x, centre.z))[0];
            let above = low.y - floor;
            // The mask only matters where something reaches into the fog.
            if above < fog_top { add_limbs(&mut limbs, actor, low, high, self.base); }

            let known = self.bodies.iter().position(|body| body.id == actor.id && body.continuity == actor.continuity);
            let last = known.map_or(centre, |i| self.bodies[i].centre);
            let previous_fall = known.map_or(0.0, |i| self.bodies[i].fall);
            let fall = (centre.y - last.y) / UNITS / dt.max(0.001);
            let body = Body { id: actor.id, continuity: actor.continuity, centre, fall, seen: true };
            match known { Some(i) => self.bodies[i] = body, None => self.bodies.push(body) }

            let radius = (high.x - low.x).max(high.z - low.z) * 0.5;
            // Fell fast and stopped inside the fog: it landed.
            if previous_fall < -LAND_SPEED && fall > previous_fall * 0.5 && above < fog_top {
                self.bursts.push(Burst { at: Vec2::new(centre.x, centre.z), radius, impact: (-previous_fall).min(12.0), age: 0.0 });
                if self.bursts.len() > MAX_BURSTS { self.bursts.remove(0); }
            }
            // Fades out over the half metre above the fog.
            let strength = 1.0 - ((above - fog_top) / (0.5 * UNITS)).clamp(0.0, 1.0);
            if strength <= 0.0 { continue; }
            let from = to_uv(last);
            // The fluid moves with the fog: this is the body's speed through it.
            let velocity = (uv - from) / dt.max(0.001) - wind / SIZE;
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

    /// The queued fluid step, the fog's shape after it, and its light. `lightmaps` are the
    /// world's pages, if they hold its present light.
    pub fn encode(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, lightmaps: Option<&[GpuImage]>) {
        let (Slot::Ready(pipelines), Some(limbs)) = (&self.pipelines, self.queued.take()) else { return };
        if let Some(ground) = &self.ground {
            self.floor_light.encode(device, encoder, &pipelines.floor, &self.draw_params, &self.ground_view, lightmaps,
                window_corner(ground.centre), SIZE, std::mem::take(&mut self.floor_changed));
        }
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
        let mut pass = color_pass(encoder, "JKA ground fog layer", &self.layer_view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&pipelines.bake);
        pass.set_bind_group(0, &self.bake_groups[to], &[]);
        pass.draw(0..3, 0..1);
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
                bind(3, &self.state[self.current]), bind(5, &self.noise),
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&self.repeat) },
                bind(8, &self.layer_view), bind(9, self.floor_light.view()),
            ],
        });
        let mut pass = color_pass(encoder, "JKA ground fog", scene, wgpu::LoadOp::Load);
        pass.set_pipeline(&pipelines.draw);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The noise moves against its offset, so the offsets run upwind. `wind` in map units/s.
pub(super) fn pan_layers(pans: &mut [Vec2; LAYERS.len()], dt: f32, wind: Vec2) {
    let metres = wind / UNITS * dt;
    for (i, (pan, (scale, share))) in pans.iter_mut().zip(LAYERS).enumerate() {
        let along = match i {
            1 => metres + metres.perp() * MORPH,
            // `turned` in the shader.
            4 => Vec2::new(0.8, 0.6).rotate(metres),
            _ => metres,
        };
        *pan = (*pan - along * (scale * share)).rem_euclid(Vec2::ONE);
    }
}

fn upload_light(queue: &wgpu::Queue, texture: &wgpu::Texture, light: &MapLight) {
    queue.write_texture(
        texture.as_image_copy(), bytemuck::cast_slice(&light.texels),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(LIGHT_CELLS as u32 * 8), rows_per_image: None },
        wgpu::Extent3d { width: LIGHT_CELLS as u32, height: LIGHT_CELLS as u32, depth_or_array_layers: 1 },
    );
}

/// Whether the player at `follow` stands on something; also true without a player there.
fn standing(actors: &[ActorSample], follow: Vec3) -> bool {
    actors.iter().filter(|actor| actor.kind == ActorKind::Player)
        .map(|actor| (Vec3::from(jka_render_core::coordinates::render_position(actor.origin_map)).distance_squared(follow), actor.grounded))
        .filter(|(distance, _)| *distance < 64.0 * 64.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .is_none_or(|(_, grounded)| grounded)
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
pub(super) fn noise_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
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
