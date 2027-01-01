//! Tracks in deep snow (`q3map_dinurdoSnowDepth`): wobble-fx's snow track simulation (MIT, `deep_snow/LICENSE-wobble-fx.txt`)
//! on the ground `scene::deep_snow` raised. `passes/deep_snow.slang` holds its passes; this is its
//! tracks.mjs and the part of lab.mjs that feeds it, in metres.
//!
//! Ours: the map is a window that wraps around the followed player, so only the strip that comes into view is made
//! new; bodies press it with their own feet; and in the window a CDLOD grid (Tidewater's, the ocean's) stands for the
//! map's own mesh: finer toward the eye, each level sliding into the next. Collision never sees any of it.
use super::environment::snow::snow_id_buffer;
use super::screen_slang::{self, ScreenShader};
use super::{aabb_intersects_clip_frustum, GpuVertex, Mat4, Vec2, Vec3, WorldGpu, WorldPipelineBinding, WorldPipelineVariant};
use blue_water_gpu::cdlod::{Cdlod, CdlodConfig, EVERYTHING};
use crate::scene::deep_snow::{DeepSnow as MapSnow, UNITS_PER_METER};
use crate::scene::{DirectionalSun, DrawBatch};
use bytemuck::{Pod, Zeroable};
use jka_river::river_ninja::{timeline_epoch, ActorKind, ActorSample};
use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Cells across the window. wobble-fx keeps 14 m at 1024 cells on its lighter setting: the same cells, twice as far.
const CELLS: i32 = 2048;
const CELL: f32 = 14.0 / 1024.0;
/// The window moves by whole blocks, which the smaller copies and the light map divide evenly.
const BLOCK: i32 = 64;
const MIPS: u32 = 6;
const CLODS: u32 = 1024;
/// tracks.mjs.
const MOST: usize = 24;
const STRIPS: i32 = 12;
const STEP: f32 = 1.0 / 60.0;
const SLUMPS: u32 = 3;
const SLUMP_TIME: f32 = 1.1;
/// How far the sun's shadow edge softens with distance (field.mjs).
const SPREAD: f32 = 0.012;
/// The sun's share of daylight on open snow. The baked light does not say; a clear day is near this.
const SUN_SHARE: f32 = 0.6;
/// A leg, as the ball that ploughs (units): a shin and boot are about this wide.
const LEG_RADIUS: f32 = 4.5;
/// The sole under a standing player's ankle joint, and the joint's height that counts as standing.
const ANKLE_HEIGHT: f32 = 4.5;
const PLANTED_ANKLE: f32 = 5.5;
/// From the heel under the ankle to the middle of the sole.
const SOLE_AHEAD: f32 = 3.0;
const TELEPORT: f32 = 192.0;
/// The grid: cells along a piece, metres across the finest (two track cells from corner to corner), levels.
const GRID: u32 = 32;
const LEAF: f32 = 2.0 * GRID as f32 * CELL;
const LEVELS: usize = 5;
/// As many pieces as the shader has room for, a power of two.
const MAX_PIECES: usize = 512;

const TRACKS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const HEIGHTS: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
const CLOD_HEIGHTS: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
const OWNER: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

/// Group 3 bindings 45..=52 of the world shaders (`deep_snow.slang`).
pub(in crate::renderer) struct DeepSnowBinding { views: [wgpu::TextureView; 4], uniform: wgpu::Buffer, owner: wgpu::TextureView, triangles: wgpu::Buffer, pieces: wgpu::Buffer }

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct WorldParams { window: [f32; 4], map: [f32; 4], sun: [f32; 4], eye: [f32; 4], levels: [[f32; 4]; LEVELS] }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params { window: [f32; 4], sun: [f32; 4], misc: [f32; 4], raster: [f32; 4], starts: [[f32; 4]; MOST], ends: [[f32; 4]; MOST] }

fn texture(device: &wgpu::Device, label: &str, side: u32, mips: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    let sampled = if format == DEPTH { wgpu::TextureUsages::empty() } else { wgpu::TextureUsages::TEXTURE_BINDING };
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label), size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 }, mip_level_count: mips,
        sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | sampled, view_formats: &[],
    })
}
fn whole(texture: &wgpu::Texture) -> wgpu::TextureView { texture.create_view(&Default::default()) }
fn level(texture: &wgpu::Texture, mip: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: mip, mip_level_count: Some(1), ..Default::default() })
}

impl DeepSnowBinding {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let blank = |format| whole(&texture(device, "Deep snow (none)", 1, 1, format));
        let buffer = |label, size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self {
            views: [blank(HEIGHTS), blank(TRACKS), blank(TRACKS), blank(TRACKS)],
            uniform: buffer("Deep snow", std::mem::size_of::<WorldParams>(), wgpu::BufferUsages::UNIFORM),
            owner: blank(OWNER),
            triangles: buffer("Deep snow triangles (none)", std::mem::size_of::<Triangle>(), wgpu::BufferUsages::STORAGE),
            pieces: buffer("Deep snow grid pieces", MAX_PIECES * 16, wgpu::BufferUsages::UNIFORM),
        }
    }

    pub(in crate::renderer) fn layout_entries(first: u32) -> [wgpu::BindGroupLayoutEntry; 8] {
        let both = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let entry = |offset, visibility, ty| wgpu::BindGroupLayoutEntry { binding: first + offset, visibility, ty, count: None };
        let map = |offset, visibility, sample_type| entry(offset, visibility,
            wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false });
        let smooth = wgpu::TextureSampleType::Float { filterable: true };
        let pixel = wgpu::ShaderStages::FRAGMENT;
        [map(0, both, wgpu::TextureSampleType::Float { filterable: false }), map(1, pixel, smooth), map(2, pixel, smooth), map(3, pixel, smooth),
            entry(4, both, screen_slang::buffer(wgpu::BufferBindingType::Uniform)), map(5, pixel, wgpu::TextureSampleType::Uint),
            entry(6, pixel, screen_slang::buffer(wgpu::BufferBindingType::Storage { read_only: true })),
            entry(7, wgpu::ShaderStages::VERTEX, screen_slang::buffer(wgpu::BufferBindingType::Uniform))]
    }

    pub(in crate::renderer) fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 8] {
        let entry = |offset, resource| wgpu::BindGroupEntry { binding: first + offset, resource };
        let view = |i: usize| entry(i as u32, wgpu::BindingResource::TextureView(&self.views[i]));
        [view(0), view(1), view(2), view(3), entry(4, self.uniform.as_entire_binding()), entry(5, wgpu::BindingResource::TextureView(&self.owner)),
            entry(6, self.triangles.as_entire_binding()), entry(7, self.pieces.as_entire_binding())]
    }
}

/// A part of the map: world cells west, north, east, south.
type Part = [i32; 4];
fn join(a: Option<Part>, b: Option<Part>) -> Option<Part> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, b) => a.or(b),
    }
}
fn clip(part: Part, window: Part) -> Option<Part> {
    let p = [part[0].max(window[0]), part[1].max(window[1]), part[2].min(window[2]), part[3].min(window[3])];
    (p[0] < p[2] && p[1] < p[3]).then_some(p)
}
fn grow(part: Part, metres: f32) -> Part {
    let room = (metres / CELL).ceil() as i32;
    [part[0] - room, part[1] - room, part[2] + room, part[3] + room]
}
/// A box in metres, as cells.
fn cells(low: [f32; 2], high: [f32; 2]) -> Part {
    [(low[0] / CELL).floor() as i32, (low[1] / CELL).floor() as i32, (high[0] / CELL).ceil() as i32, (high[1] / CELL).ceil() as i32]
}
/// Where a stretch of world cells lies in a map of `n` that wraps around.
fn wrapped(from: i32, to: i32, n: i32) -> [(u32, u32); 2] {
    let (at, long) = (from.rem_euclid(n), (to - from).min(n));
    let first = long.min(n - at);
    [(at as u32, first as u32), (0, (long - first) as u32)]
}
/// The same part on a copy 2^`mip` times smaller.
fn smaller(part: Part, mip: u32) -> Part {
    let up = |v: i32| (v + (1 << mip) - 1) >> mip;
    [part[0] >> mip, part[1] >> mip, up(part[2]), up(part[3])]
}

struct Shape { from: [f32; 3], to: [f32; 3], radius: f32, turn: f32 }

/// Where a body's feet were at the last step (units).
struct Walker { id: u16, continuity: i32, time_ms: i32, feet: [Option<Foot>; 2], turn: f32 }
#[derive(Clone, Copy)]
struct Foot { at: Vec3, planted: bool, in_snow: bool }

/// A raised triangle as the map draws it (`DeepSnowTriangle`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Triangle { corners: [Corner; 3], info: [u32; 4] }
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Corner { position: [f32; 4], uv: [f32; 4], color: [f32; 4], normal: [f32; 4] }

/// The raised snow on a 128-unit square.
struct Square {
    low: f32,
    high: f32,
    triangles: Vec<u32>,
    /// World batches with snow here, each with its first triangle.
    batches: Vec<(u32, u32)>,
}

/// The map's raised triangles: what the window's maps are made from, and what the grid's pixels look up.
#[derive(Default)]
pub(in crate::renderer) struct MapGround {
    /// Those that wait for the weather come last, from `lasting` on.
    triangles: Vec<Triangle>,
    /// Height of the snow over the ground at their corners, units.
    depths: Vec<[f32; 3]>,
    lasting: usize,
    squares: HashMap<(i32, i32), Square>,
}
impl MapGround {
    const SIDE: f32 = 128.0;
    pub(in crate::renderer) fn new(batches: &[DrawBatch], source_to_index: &[Option<u32>], vertices: &[GpuVertex], surfaces: &[u32],
        ground: &HashMap<[u32; 3], (f32, [f32; 3])>) -> Self {
        let mut map = Self::default();
        if ground.is_empty() { return map; }
        for weather in [false, true] {
            if weather { map.lasting = map.triangles.len(); }
            for (id, batch) in batches.iter().enumerate() {
                if !batch.deep_snow || (u32::from(batch.surface_material) != super::MATERIAL_SNOW) != weather { continue; }
                let ids: Vec<Option<u32>> = batch.vertices.clone().map(|i| source_to_index.get(i as usize).copied().flatten()).collect();
                for corner in ids.as_chunks::<3>().0 {
                    let [Some(a), Some(b), Some(c)] = *corner else { continue };
                    let v = [a, b, c].map(|i| vertices[i as usize]);
                    let under = v.map(|v| ground.get(&v.position.map(f32::to_bits)).map(|under| v.position[1] - under.0));
                    let [Some(da), Some(db), Some(dc)] = under else { continue };
                    map.depths.push([da, db, dc]);
                    map.triangles.push(Triangle { info: [id as u32, surfaces.get(a as usize).copied().unwrap_or(u32::MAX), 0, 0],
                        corners: v.map(|v| Corner { position: [v.position[0], v.position[1], v.position[2], v.alpha_cutoff],
                            uv: [v.uv[0], v.uv[1], v.lightmap_uv[0], v.lightmap_uv[1]], color: v.color, normal: [v.normal[0], v.normal[1], v.normal[2], 0.0] }) });
                }
            }
        }
        let at = |v: f32| (v / Self::SIDE).floor() as i32;
        for (i, (t, depths)) in map.triangles.iter().zip(&map.depths).enumerate() {
            let fold = |axis: usize, pick: fn(f32, f32) -> f32| pick(pick(t.corners[0].position[axis], t.corners[1].position[axis]), t.corners[2].position[axis]);
            let (low, high) = (fold(1, f32::min) - depths.iter().copied().fold(0.0, f32::max), fold(1, f32::max));
            for x in at(fold(0, f32::min))..=at(fold(0, f32::max)) { for z in at(fold(2, f32::min))..=at(fold(2, f32::max)) {
                let square = map.squares.entry((x, z)).or_insert(Square { low, high, triangles: Vec::new(), batches: Vec::new() });
                (square.low, square.high) = (square.low.min(low), square.high.max(high));
                square.triangles.push(i as u32);
                if square.batches.last().is_none_or(|last| last.0 != t.info[0]) { square.batches.push((t.info[0], i as u32)); }
            } }
        }
        map
    }
    fn shown(&self, triangle: u32, snowing: bool) -> bool { snowing || (triangle as usize) < self.lasting }
    /// The snow over a point that is neither above it nor under its ground.
    fn over(&self, p: Vec3, snowing: bool) -> Option<f32> {
        let square = self.squares.get(&((p.x / Self::SIDE).floor() as i32, (p.z / Self::SIDE).floor() as i32))?;
        square.triangles.iter().filter(|&&i| self.shown(i, snowing)).find_map(|&i| {
            let [a, b, c] = self.triangles[i as usize].corners.map(|corner| corner.position);
            let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
            if area.abs() < 1e-4 { return None; }
            let v = ((p.x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (p.z - a[2])) / area;
            let w = ((b[0] - a[0]) * (p.z - a[2]) - (p.x - a[0]) * (b[2] - a[2])) / area;
            if v < -1e-3 || w < -1e-3 || v + w > 1.002 { return None; }
            let mix = |[a, b, c]: [f32; 3]| a + (b - a) * v + (c - a) * w;
            let (top, depth) = (mix([a[1], b[1], c[1]]), mix(self.depths[i as usize]));
            (p.y < top && p.y > top - depth - 12.0).then_some(top)
        })
    }
}

struct Pipelines {
    none: wgpu::RenderPipeline, zero: wgpu::RenderPipeline, ground: wgpu::RenderPipeline, press: wgpu::RenderPipeline, slump: wgpu::RenderPipeline,
    bury: wgpu::RenderPipeline, compose: wgpu::RenderPipeline, smaller: wgpu::RenderPipeline, light: wgpu::RenderPipeline,
    clods: wgpu::RenderPipeline, clods_smaller: wgpu::RenderPipeline,
}

/// A piece of the grid in the window, and the snow's lowest and highest spot there.
struct Piece { low: Vec3, high: Vec3 }

pub(in crate::renderer) struct DeepSnow {
    pipelines: Pipelines,
    uniform: wgpu::Buffer,
    /// Its triangles in metres, with the snow's depth; none before the map's mesh is there.
    raster: Option<wgpu::Buffer>,
    /// What the world's vertex buffer shows.
    snowing: bool,
    ground: Arc<MapGround>,
    sun: Option<Vec3>,
    views: Views,
    groups: Groups,
    /// Which of the two track maps is the current one.
    now: usize,
    /// First cell of the window; none before the first frame.
    first: Option<[i32; 2]>,
    clods_ready: bool,
    time_ms: Option<i32>,
    owed: f32,
    epoch: u64,
    walkers: Vec<Walker>,
    waiting: VecDeque<Shape>,
    /// Seconds of slumping left.
    moving: f32,
    sliding: Option<Part>,
    /// The part that changed last, still missing from the other copy.
    before: Option<Part>,
    /// The part that anything has touched since the snow was fresh.
    marked: Option<Part>,
    filling: f32,
    fading: VecDeque<Part>,
    // The grid.
    cdlod: Cdlod,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    ids: wgpu::Buffer,
    pieces: Vec<Piece>,
    /// World batch and the pieces it has snow on.
    runs: Vec<(u32, Range<u32>)>,
}

struct Views {
    tracks: [wgpu::TextureView; 2], untouched: wgpu::TextureView, owner: wgpu::TextureView, heights: Vec<wgpu::TextureView>, detail: Vec<wgpu::TextureView>,
    light: wgpu::TextureView, glow: wgpu::TextureView, depth: wgpu::TextureView, clods: Vec<wgpu::TextureView>,
}
struct Groups {
    /// Reads nothing that a pass writes.
    plain: wgpu::BindGroup,
    /// By the track map they read.
    tracks: [wgpu::BindGroup; 2],
    /// By the level they read.
    smaller: Vec<wgpu::BindGroup>,
    light: wgpu::BindGroup,
    clods: Vec<wgpu::BindGroup>,
}

/// A run of the world's vertices that has deep snow only while it snows.
pub(in crate::renderer) struct WeatherVertices { first: u32, raised: Vec<GpuVertex>, bare: Vec<GpuVertex> }

/// The weather's vertices in the world's vertex buffer. `ground` is `scene::deep_snow::DeepSnow::ground`.
pub(in crate::renderer) fn weather_vertices(batches: &[DrawBatch], source_to_index: &[Option<u32>], vertices: &[GpuVertex],
    ground: &HashMap<[u32; 3], (f32, [f32; 3])>) -> Vec<WeatherVertices> {
    if ground.is_empty() { return Vec::new(); }
    let mut ids: Vec<u32> = batches.iter().filter(|batch| batch.deep_snow && u32::from(batch.surface_material) != super::MATERIAL_SNOW)
        .flat_map(|batch| batch.vertices.clone()).filter_map(|i| *source_to_index.get(i as usize)?).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut parts = Vec::<WeatherVertices>::new();
    for id in ids {
        let raised = vertices[id as usize];
        let Some(&(height, normal)) = ground.get(&raised.position.map(f32::to_bits)) else { continue };
        let without = GpuVertex { position: [raised.position[0], height, raised.position[2]], normal, ..raised };
        match parts.last_mut() {
            Some(part) if part.first + part.raised.len() as u32 == id => { part.raised.push(raised); part.bare.push(without); }
            _ => parts.push(WeatherVertices { first: id, raised: vec![raised], bare: vec![without] }),
        }
    }
    parts
}

impl DeepSnow {
    pub(in crate::renderer) fn new(device: &wgpu::Device, binding: &mut DeepSnowBinding, map: &MapSnow,
        sun: Option<DirectionalSun>) -> Option<Self> {
        if map.ground.is_empty() { return None; }
        if !device.features().contains(wgpu::Features::FLOAT32_FILTERABLE) {
            eprintln!("[DEEP SNOW] this GPU cannot filter 32-bit float maps: the snow keeps its depth but takes no tracks");
            return None;
        }
        let side = CELLS as u32;
        let maps = |label, n, format| { let t = texture(device, label, side, n, format); (whole(&t), (0..n).map(|m| level(&t, m)).collect::<Vec<_>>()) };
        let (heights_all, heights) = maps("Deep snow heights", MIPS, HEIGHTS);
        let (detail_all, detail) = maps("Deep snow detail", MIPS, TRACKS);
        let clod_mips = CLODS.ilog2() + 1;
        let clod_map = texture(device, "Deep snow clods", CLODS, clod_mips, CLOD_HEIGHTS);
        let one = |label, side, format| whole(&texture(device, label, side, 1, format));
        let views = Views {
            tracks: [one("Deep snow tracks A", side, TRACKS), one("Deep snow tracks B", side, TRACKS)],
            untouched: one("Deep snow untouched", side, HEIGHTS), owner: one("Deep snow triangle under a cell", side, OWNER), heights, detail,
            light: one("Deep snow light", side / 2, TRACKS), glow: one("Deep snow glow", side / 2, TRACKS),
            depth: one("Deep snow raster depth", side, DEPTH), clods: (0..clod_mips).map(|m| level(&clod_map, m)).collect(),
        };
        binding.views = [heights_all.clone(), detail_all.clone(), views.light.clone(), views.glow.clone()];
        binding.owner = views.owner.clone();
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Deep snow passes"), size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Deep snow"), address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let stages = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let mut entries = vec![
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: stages, ty: screen_slang::buffer(wgpu::BufferBindingType::Uniform), count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ];
        entries.extend((2..7).map(|binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None }));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Deep snow passes"), entries: &entries });
        let blank = one("Deep snow (not read)", 1, TRACKS);
        // tracks, untouched, clods, heights, detail; what a pass does not read, or writes, is blank.
        let group = |reads: [Option<&wgpu::TextureView>; 5]| {
            let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) }];
            entries.extend(reads.iter().enumerate().map(|(i, view)| wgpu::BindGroupEntry { binding: 2 + i as u32,
                resource: wgpu::BindingResource::TextureView(view.unwrap_or(&blank)) }));
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Deep snow pass"), layout: &layout, entries: &entries })
        };
        let clods_all = whole(&clod_map);
        let groups = Groups {
            plain: group([None; 5]),
            tracks: std::array::from_fn(|i| group([Some(&views.tracks[i]), Some(&views.untouched), Some(&clods_all), None, None])),
            smaller: (0..MIPS as usize - 1).map(|m| group([None, None, None, Some(&views.heights[m]), Some(&views.detail[m])])).collect(),
            light: group([None, None, None, Some(&heights_all), Some(&detail_all)]),
            clods: views.clods[..clod_mips as usize - 1].iter().map(|view| group([None, None, Some(view), None, None])).collect(),
        };
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Deep snow passes"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let module = super::slang_source::no_module(device);
        let build = |vertex: &str, fragment: &str, formats: &[wgpu::TextureFormat], depth: bool| {
            let buffers = [Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x4] })];
            let targets: Vec<_> = formats.iter().map(|&format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })).collect();
            screen_slang::render(device, ScreenShader::DeepSnow, &wgpu::RenderPipelineDescriptor {
                label: Some(fragment), layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vertex), compilation_options: Default::default(), buffers: if depth { &buffers } else { &[] } },
                primitive: Default::default(),
                depth_stencil: depth.then(|| wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fragment), compilation_options: Default::default(), targets: &targets }),
                multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
            })
        };
        let full = |fragment, formats: &[_]| build("vs_full", fragment, formats, false);
        let pipelines = Pipelines {
            none: full("fs_none", &[HEIGHTS, OWNER]), zero: full("fs_zero", &[TRACKS]), ground: build("vs_ground", "fs_ground", &[HEIGHTS, OWNER], true),
            press: full("fs_press", &[TRACKS]), slump: full("fs_slump", &[TRACKS]), bury: full("fs_bury", &[TRACKS]),
            compose: full("fs_compose", &[TRACKS, HEIGHTS]), smaller: full("fs_smaller", &[TRACKS, HEIGHTS]), light: full("fs_light", &[TRACKS, TRACKS]),
            clods: full("fs_clods", &[CLOD_HEIGHTS]), clods_smaller: full("fs_clods_smaller", &[CLOD_HEIGHTS]),
        };
        let cdlod = Cdlod::new(CdlodConfig { grid_size: GRID, leaf_size: f64::from(LEAF), levels: LEVELS, max_instances: MAX_PIECES, ..Default::default() });
        let corners: Vec<GpuVertex> = cdlod.vertices.iter().map(|&position| GpuVertex { position, uv: [0.0; 2], lightmap_uv: [0.0; 2],
            normal: [0.0, 1.0, 0.0], color: [1.0; 4], alpha_cutoff: 1.0 }).collect();
        let init = |label, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let (corner_buffer, indices) = (init("Deep snow grid", bytemuck::cast_slice(&corners), wgpu::BufferUsages::VERTEX),
            init("Deep snow grid indices", bytemuck::cast_slice(&cdlod.indices), wgpu::BufferUsages::INDEX));
        Some(Self {
            pipelines, uniform, raster: None, snowing: true, ground: Arc::default(),
            sun: sun.filter(|sun| sun.intensity > 0.0).map(|sun| -Vec3::from_array(sun.direction).normalize_or_zero()).filter(|sun| sun.y > 0.0),
            views, groups, now: 0, first: None, clods_ready: false, time_ms: None, owed: 0.0, epoch: timeline_epoch(), walkers: Vec::new(), waiting: VecDeque::new(),
            moving: 0.0, sliding: None, before: None, marked: None, filling: 0.0, fading: VecDeque::new(),
            corners: corner_buffer, indices, ids: snow_id_buffer(device, corners.len()), cdlod, pieces: Vec::new(), runs: Vec::new(),
        })
    }

    fn window(&self) -> Part { let [x, z] = self.first.unwrap_or_default(); [x, z, x + CELLS, z + CELLS] }

    /// One pass over the parts of `targets` that lie in the window.
    fn pass(&self, encoder: &mut wgpu::CommandEncoder, targets: &[&wgpu::TextureView], pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup,
        part: Part, mip: u32, ground: bool) {
        let Some(part) = clip(part, self.window()) else { return };
        let (part, n) = (smaller(part, mip), CELLS >> mip);
        let attachments: Vec<_> = targets.iter().map(|view| Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })).collect();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Deep snow"), color_attachments: &attachments,
            depth_stencil_attachment: ground.then(|| wgpu::RenderPassDepthStencilAttachment { view: &self.views.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
            timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        let raster = self.raster.as_ref().filter(|_| ground);
        if let Some(raster) = raster { pass.set_vertex_buffer(0, raster.slice(..)); } else if ground { return; }
        let corners = 3 * if self.snowing { self.ground.triangles.len() } else { self.ground.lasting } as u32;
        for (x, wide) in wrapped(part[0], part[2], n) {
            for (y, high) in wrapped(part[1], part[3], n) {
                if wide == 0 || high == 0 { continue; }
                pass.set_scissor_rect(x, y, wide, high);
                if ground { pass.draw(0..corners, 0..4); } else { pass.draw(0..3, 0..1); }
            }
        }
    }

    /// tracks.mjs `run`: both copies have to end up the same, so redo what the other one missed.
    fn run(&mut self, encoder: &mut wgpu::CommandEncoder, pick: fn(&Pipelines) -> &wgpu::RenderPipeline, part: Part) {
        let Some(whole) = join(Some(part), self.before) else { return };
        let next = 1 - self.now;
        self.pass(encoder, &[&self.views.tracks[next]], pick(&self.pipelines), &self.groups.tracks[self.now], whole, 0, false);
        self.now = next;
        self.before = Some(part);
    }

    /// field.mjs `reshape` and `relight`, where something changed.
    fn compose(&self, encoder: &mut wgpu::CommandEncoder, part: Part) {
        let shape = grow(part, 0.05);
        let v = &self.views;
        self.pass(encoder, &[&v.detail[0], &v.heights[0]], &self.pipelines.compose, &self.groups.tracks[self.now], shape, 0, false);
        for mip in 1..MIPS {
            let m = mip as usize;
            self.pass(encoder, &[&v.detail[m], &v.heights[m]], &self.pipelines.smaller, &self.groups.smaller[m - 1], shape, mip, false);
        }
        self.pass(encoder, &[&v.light, &v.glow], &self.pipelines.light, &self.groups.light, grow(part, 1.6), 1, false);
    }

    fn make_clods(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if std::mem::replace(&mut self.clods_ready, true) { return; }
        for (mip, view) in self.views.clods.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("Deep snow clods"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            pass.set_pipeline(if mip == 0 { &self.pipelines.clods } else { &self.pipelines.clods_smaller });
            pass.set_bind_group(0, if mip == 0 { &self.groups.plain } else { &self.groups.clods[mip - 1] }, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Moves the window after `center` and returns the parts it did not cover before.
    fn follow(&mut self, center: Vec3) -> Vec<Part> {
        let target = [center.x, center.z].map(|v| ((v / UNITS_PER_METER / CELL - CELLS as f32 * 0.5) / BLOCK as f32).round() as i32 * BLOCK);
        let Some(old) = self.first else { self.first = Some(target); return vec![self.window()] };
        let moved = [target[0] - old[0], target[1] - old[1]];
        if moved.iter().all(|m| m.abs() <= BLOCK) { return Vec::new(); }
        let old = self.window();
        self.first = Some(target);
        let new = self.window();
        if moved.iter().any(|m| m.abs() >= CELLS) { return vec![new]; }
        let mut parts = Vec::new();
        if moved[0] > 0 { parts.push([old[2], new[1], new[2], new[3]]); }
        if moved[0] < 0 { parts.push([new[0], new[1], old[0], new[3]]); }
        if moved[1] > 0 { parts.push([new[0], old[3], new[2], new[3]]); }
        if moved[1] < 0 { parts.push([new[0], new[1], new[2], old[1]]); }
        parts
    }

    /// What the bodies did to the snow since the last step.
    fn bodies(&mut self, actors: &[ActorSample]) {
        let epoch = timeline_epoch();
        if self.epoch != epoch { self.walkers.clear(); self.epoch = epoch; }
        let old = std::mem::take(&mut self.walkers);
        let window = self.window();
        for actor in actors {
            let at = [actor.origin_map[0], -actor.origin_map[1]].map(|v| v / UNITS_PER_METER);
            if actor.kind != ActorKind::Player || clip(cells(at, at.map(|v| v + CELL)), window).is_none() || self.walkers.iter().any(|w| w.id == actor.id) { continue; }
            let last = old.iter().find(|w| w.id == actor.id && w.continuity == actor.continuity && w.time_ms <= actor.time_ms);
            let scale = 0.5 * (actor.maxs_map[0] - actor.mins_map[0]) / 15.0;
            let velocity = actor.velocity_map_s.unwrap_or_default();
            let mut walker = Walker { id: actor.id, continuity: actor.continuity, time_ms: actor.time_ms, feet: [None; 2], turn: last.map_or(0.0, |w| w.turn) };
            // Which way the walker is heading, x and z of render space.
            if velocity[0].hypot(velocity[1]) > 20.0 { walker.turn = velocity[0].atan2(-velocity[1]); }
            let ankles = actor.river_bones.map(|bones| [bones[0], bones[1]]);
            for side in 0..2 {
                // A body without a skeleton ploughs with one leg in its middle.
                let foot = match ankles {
                    Some(ankles) => ankles[side].map(|bone| bone.position_map),
                    None => (side == 0).then(|| [actor.origin_map[0], actor.origin_map[1], actor.mins_map[2] + ANKLE_HEIGHT]),
                };
                let Some([x, y, z]) = foot.filter(|p| p.iter().all(|v| v.is_finite())) else { continue };
                let sole = Vec3::new(x, (z - ANKLE_HEIGHT * scale).max(actor.mins_map[2]), -y);
                let planted = actor.grounded && ankles.is_some() && z - actor.mins_map[2] <= PLANTED_ANKLE * scale;
                let in_snow = self.ground.over(sole, self.snowing).is_some_and(|top| top - sole.y > 0.6);
                let was = last.and_then(|w| w.feet[side]).filter(|was| was.at.distance(sole) <= TELEPORT);
                let mut foot = Foot { at: sole, planted, in_snow };
                if in_snow {
                    let radius = LEG_RADIUS * scale;
                    let metres = |p: Vec3| [p.x, p.y + radius, p.z].map(|v| v / UNITS_PER_METER);
                    // ball.mjs: nothing under 4 mm; on the way in, straight down.
                    let from = was.filter(|was| was.in_snow).map_or(sole, |was| was.at);
                    if was.is_none_or(|was| !was.in_snow) || from.distance(sole) > 0.004 * UNITS_PER_METER {
                        self.waiting.push_back(Shape { from: metres(from), to: metres(sole), radius: radius / UNITS_PER_METER, turn: 0.0 });
                    } else {
                        foot.at = from;
                    }
                    if planted && was.is_some_and(|was| !was.planted) {
                        let left = side == 0;
                        // Feet turn out a little.
                        let turn = walker.turn + if left { 0.12 } else { -0.12 };
                        let at = [sole.x + turn.sin() * SOLE_AHEAD, sole.y, sole.z + turn.cos() * SOLE_AHEAD].map(|v| v / UNITS_PER_METER);
                        self.waiting.push_back(Shape { from: at, to: at, radius: if left { -2.0 } else { -1.0 }, turn });
                    }
                }
                walker.feet[side] = Some(foot);
            }
            self.walkers.push(walker);
        }
    }

    /// Once the map's mesh is there.
    fn take_ground(&mut self, device: &wgpu::Device, binding: &mut DeepSnowBinding, ground: &Arc<MapGround>) {
        if ground.triangles.is_empty() { return; }
        let metres: Vec<[f32; 4]> = ground.triangles.iter().zip(&ground.depths).flat_map(|(t, depths)| std::array::from_fn::<_, 3, _>(|i| {
            let [x, y, z, _] = t.corners[i].position;
            [x, y, z, depths[i]].map(|v| v / UNITS_PER_METER)
        })).collect();
        let init = |label, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        self.raster = Some(init("Deep snow ground", bytemuck::cast_slice(&metres), wgpu::BufferUsages::VERTEX));
        binding.triangles = init("Deep snow triangles", bytemuck::cast_slice(&ground.triangles), wgpu::BufferUsages::STORAGE);
        self.ground = Arc::clone(ground);
        self.start_over();
    }

    /// The pieces of the grid around the eye, `height` metres over the ground, and what lies on them.
    fn lay_grid(&mut self, queue: &wgpu::Queue, binding: &DeepSnowBinding, eye: glam::DVec3) {
        self.cdlod.update(eye, [EVERYTHING; 6], Default::default());
        self.pieces.clear();
        self.runs.clear();
        let window = self.window();
        let (mut nodes, mut wants) = (Vec::with_capacity(MAX_PIECES), Vec::new());
        for &node in &self.cdlod.node_array {
            let [x, z, size, _] = node;
            // A corner may slide to the next wider lattice.
            if clip(cells([x, z], [x + size, z + size]), window).is_none() { continue; }
            let at = |v: f32| (v * UNITS_PER_METER / MapGround::SIDE).floor() as i32;
            let (mut low, mut high, id) = (f32::MAX, f32::MIN, nodes.len() as u32);
            for x in at(x)..=at(x + size) { for z in at(z)..=at(z + size) {
                let Some(square) = self.ground.squares.get(&(x, z)) else { continue };
                (low, high) = (low.min(square.low), high.max(square.high));
                wants.extend(square.batches.iter().filter(|(_, t)| self.ground.shown(*t, self.snowing)).map(|&(batch, _)| (batch, id)));
            } }
            if wants.last().is_none_or(|&(_, last)| last != id) { continue; }
            // Thrown-up rims stand a little over the snow.
            self.pieces.push(Piece { low: Vec3::new(x * UNITS_PER_METER - 24.0, low, z * UNITS_PER_METER - 24.0),
                high: Vec3::new((x + size) * UNITS_PER_METER + 24.0, high + 12.0, (z + size) * UNITS_PER_METER + 24.0) });
            nodes.push(node);
        }
        wants.sort_unstable();
        wants.dedup();
        for (batch, id) in wants {
            match self.runs.last_mut() {
                Some((last, run)) if *last == batch && run.end == id => run.end += 1,
                _ => self.runs.push((batch, id..id + 1)),
            }
        }
        if !nodes.is_empty() { queue.write_buffer(&binding.pieces, 0, bytemuck::cast_slice(&nodes)); }
    }

    /// Once a frame, before anything draws the world.
    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, binding: &DeepSnowBinding, center: Vec3, camera: Vec3, time_ms: i32,
        snowfall: f32, wind: Vec2, actors: &[ActorSample]) {
        let passed = time_ms.wrapping_sub(self.time_ms.replace(time_ms).unwrap_or(time_ms));
        // A demo that was wound on or back: the tracks belong to another time.
        if !(0..2000).contains(&passed) { self.start_over(); }
        let fresh = self.follow(center);
        self.owed = (self.owed + passed.clamp(0, 250) as f32 * 0.001).min(3.0 * STEP);
        let steps = (self.owed / STEP) as u32;
        self.owed -= steps as f32 * STEP;
        if steps > 0 { self.bodies(actors); }

        let wind = wind.try_normalize().unwrap_or(Vec2::new(0.93, 0.37));
        let [x, z] = self.first.unwrap_or_default();
        let sun = self.sun.unwrap_or(Vec3::ZERO);
        let mut params = Params { window: [x as f32, z as f32, CELLS as f32, CELL], sun: [sun.x, sun.y, sun.z, SPREAD], misc: [0.0, 0.0, wind.x, wind.y],
            raster: [(center.y + 128.0) / UNITS_PER_METER, 0.0, 0.0, 0.0], starts: [[0.0; 4]; MOST], ends: [[0.0; 4]; MOST] };
        let encoder = || device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Deep snow") });
        if !fresh.is_empty() {
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
            let mut encoder = encoder();
            self.make_clods(&mut encoder);
            for &part in &fresh {
                self.pass(&mut encoder, &[&self.views.untouched, &self.views.owner], &self.pipelines.none, &self.groups.plain, part, 0, false);
                self.pass(&mut encoder, &[&self.views.untouched, &self.views.owner], &self.pipelines.ground, &self.groups.plain, part, 0, true);
                for tracks in &self.views.tracks { self.pass(&mut encoder, &[tracks], &self.pipelines.zero, &self.groups.plain, part, 0, false); }
            }
            for &part in &fresh { self.compose(&mut encoder, part); }
            queue.submit([encoder.finish()]);
        }

        // A crowd takes more than one batch; each needs the uniform to itself.
        let mut pressed: Option<Part> = None;
        while let Some(part) = self.batch(&mut params) {
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
            let mut encoder = encoder();
            self.run(&mut encoder, |p| &p.press, part);
            queue.submit([encoder.finish()]);
            pressed = join(pressed, Some(part));
        }
        if pressed.is_some() {
            self.marked = join(self.marked, pressed);
            self.sliding = if self.moving > 0.0 { join(self.sliding, pressed) } else { pressed };
            self.moving = SLUMP_TIME;
        }

        // lab.mjs: nothing refills by itself but by this much.
        self.filling += steps as f32 * STEP * 0.004 * (0.35 + snowfall);
        let bury = self.filling >= 0.004 && self.fading.is_empty();
        if bury { params.misc[0] = std::mem::take(&mut self.filling); }
        if steps > 0 && (self.moving > 0.0 || bury && self.marked.is_some() || !self.fading.is_empty()) {
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
            let mut encoder = encoder();
            if self.moving > 0.0 {
                if let Some(part) = self.sliding {
                    for _ in 0..SLUMPS * steps.min(2) { self.run(&mut encoder, |p| &p.slump, part); }
                    self.compose(&mut encoder, part);
                }
                self.moving -= steps as f32 * STEP;
            }
            if bury {
                self.marked = self.marked.and_then(|part| clip(part, self.window()));
                if let Some(part) = self.marked {
                    self.run(&mut encoder, |p| &p.bury, part);
                    // Tracks that fill up by themselves change too little to see, so they come in strips.
                    let high = part[3] - part[1];
                    self.fading = (0..STRIPS).map(|i| [part[0], part[1] + high * i / STRIPS, part[2], part[1] + high * (i + 1) / STRIPS]).collect();
                }
            }
            if let Some(part) = self.fading.pop_front() { self.compose(&mut encoder, part); }
            queue.submit([encoder.finish()]);
        }
        // Where the player stands; the levels are laid by the eye's height over it.
        let floor = center.y - 24.0;
        let eye = Vec3::new(camera.x, (camera.y - floor).max(0.0), camera.z) / UNITS_PER_METER;
        self.lay_grid(queue, binding, eye.as_dvec3());
        let half = CELLS as f32 * 0.5;
        queue.write_buffer(&binding.uniform, 0, bytemuck::bytes_of(&WorldParams {
            window: [(x as f32 + half) * CELL * UNITS_PER_METER, (z as f32 + half) * CELL * UNITS_PER_METER, half * CELL * UNITS_PER_METER, UNITS_PER_METER],
            map: [CELLS as f32, CELL * UNITS_PER_METER, 1.0, if self.sun.is_some() { SUN_SHARE } else { 0.0 }],
            sun: [sun.x, sun.y, sun.z, f32::from(u8::from(self.snowing))],
            eye: [eye.x, eye.y, eye.z, floor / UNITS_PER_METER], levels: std::array::from_fn(|i| self.cdlod.morph[i]),
        }));
    }

    fn start_over(&mut self) {
        self.first = None;
        self.walkers.clear();
        self.waiting.clear();
        self.fading.clear();
        (self.moving, self.filling) = (0.0, 0.0);
        (self.sliding, self.before, self.marked) = (None, None, None);
    }

    /// The next shapes to press and the part they reach.
    fn batch(&mut self, params: &mut Params) -> Option<Part> {
        let mut part = None;
        let count = self.waiting.len().min(MOST);
        for (i, shape) in self.waiting.drain(..count).enumerate() {
            let Shape { from: a, to: b, radius, turn } = shape;
            params.starts[i] = [a[0], a[1], a[2], radius];
            params.ends[i] = [b[0], b[1], b[2], turn];
            let room = if radius < 0.0 { 0.36 } else { radius * 4.4 + 0.03 };
            part = join(part, Some(cells([a[0].min(b[0]) - room, a[2].min(b[2]) - room], [a[0].max(b[0]) + room, a[2].max(b[2]) + room])));
        }
        params.misc[1] = count as f32;
        part
    }

    /// The grid, once for each batch whose snow lies in the window; the pixels keep to their own.
    pub(in crate::renderer) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, world: &'a WorldGpu, pipelines: &'a WorldPipelineVariant,
        view_proj: Mat4, current_pipeline: &mut Option<WorldPipelineBinding>) {
        if self.runs.is_empty() { return; }
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.ids.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let seen: Vec<bool> = self.pieces.iter().map(|piece| aabb_intersects_clip_frustum(piece.low.to_array(), piece.high.to_array(), view_proj)).collect();
        for (id, run) in &self.runs {
            let Some(batch) = world.coarse_batches.get(*id as usize) else { continue };
            let Some((binding, pipeline)) = pipelines.pipeline(batch, false) else { continue };
            let mut next = run.start;
            while next < run.end {
                let from = next;
                while next < run.end && seen[next as usize] { next += 1; }
                if next == from { next += 1; continue; }
                if *current_pipeline != Some(binding) {
                    pass.set_pipeline(pipeline);
                    *current_pipeline = Some(binding);
                }
                pass.set_bind_group(1, &batch.bind_group, &[]);
                let first = (*id + 1) * MAX_PIECES as u32;
                pass.draw_indexed(0..self.cdlod.indices.len() as u32, 0, first + from..first + next);
            }
        }
        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        *current_pipeline = None;
    }
}

impl super::Renderer {
    /// Before a map's first pipelines: whether it has such snow is part of their key.
    pub(in crate::renderer) fn install_deep_snow(&mut self, map: &MapSnow, sun: Option<DirectionalSun>) {
        let had = self.deep_snow.is_some();
        self.deep_snow = DeepSnow::new(&self.device, &mut self.shadow_resources.deep_snow, map, sun);
        if self.deep_snow.is_none() && had { self.shadow_resources.deep_snow = DeepSnowBinding::new(&self.device); }
        if had || self.deep_snow.is_some() { self.rebuild_weather_surface_receiver_bind_group(); }
    }

    pub(in crate::renderer) fn install_deep_snow_mesh(&mut self) {
        let (Some(snow), Some(world)) = (&mut self.deep_snow, &self.world) else { return };
        snow.take_ground(&self.device, &mut self.shadow_resources.deep_snow, &world.deep_snow_ground);
        self.rebuild_weather_surface_receiver_bind_group();
    }

    /// Ground that is not snow itself rises while it snows and sinks back after: every pass reads these vertices.
    fn show_weather_snow(&mut self, falling: bool) {
        let (Some(snow), Some(world)) = (&mut self.deep_snow, &self.world) else { return };
        if snow.snowing == falling { return; }
        snow.snowing = falling;
        if world.deep_snow_weather.is_empty() { return; }
        for part in &world.deep_snow_weather {
            self.queue.write_buffer(&world.vertex_buffer, u64::from(part.first) * std::mem::size_of::<GpuVertex>() as u64,
                bytemuck::cast_slice(if falling { &part.raised } else { &part.bare }));
        }
        snow.start_over();
        // Both were made from the other ground.
        self.ray_traced_shadows = None;
        self.shadow_resources.static_cascades = [None; super::SHADOW_CASCADES];
        self.shadow_resources.rendered_generations = [0; super::SHADOW_CASCADES];
    }

    pub(in crate::renderer) fn prepare_deep_snow(&mut self, center: Vec3, camera: Vec3) {
        if self.deep_snow.is_none() { return; }
        let seconds = self.snow_wind_seconds();
        let time_ms = self.weather_server_time_ms.unwrap_or((seconds * 1000.0) as i32);
        let wind = Vec2::from_array(self.weather_wind.sanitize().at(seconds));
        let falling = self.surface_deformation.weather_ground() && !self.surface_deformation.weather_sand();
        self.show_weather_snow(falling);
        let Some(snow) = self.deep_snow.as_mut() else { return };
        snow.prepare(&self.device, &self.queue, &self.shadow_resources.deep_snow, center, camera, time_ms, if falling { 1.0 } else { 0.0 }, wind,
            self.river_ninja_entities.as_deref().map_or(&[], Vec::as_slice));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_wraps_around_the_map() {
        assert_eq!(wrapped(-10, 20, 2048), [(2038, 10), (0, 20)]);
        assert_eq!(wrapped(2048, 2100, 2048), [(0, 52), (0, 0)]);
        assert_eq!(wrapped(-64, 1984, 2048), [(1984, 64), (0, 1984)]);
        assert_eq!(smaller([-3, 5, 4, 9], 1), [-2, 2, 2, 5]);
    }
}
