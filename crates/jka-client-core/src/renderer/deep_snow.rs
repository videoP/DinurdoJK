//! Tracks in deep snow (`q3map_dinurdoSnowDepth`): wobble-fx's snow track simulation (MIT, `deep_snow/LICENSE-wobble-fx.txt`)
//! on the ground `scene::deep_snow` raised. `passes/deep_snow.slang` holds its passes; this is its
//! tracks.mjs and the part of lab.mjs that feeds it, in metres.
//!
//! Ours: its two maps, a sharp one and a wide one, are windows that wrap around the followed player, so only the strip
//! that comes into view is made new; bodies press it with their own feet; and in the window a CDLOD grid (Tidewater's, the ocean's) stands for the
//! map's own mesh: finer toward the eye, each level sliding into the next. Collision never sees any of it.
use super::environment::snow::snow_id_buffer;
use super::screen_slang::{self, ScreenShader};
use super::{aabb_intersects_clip_frustum, GpuVertex, Mat4, Vec2, Vec3, WorldBatch, WorldGpu, WorldPipelineBinding, WorldPipelineVariant};
use blue_water_gpu::cdlod::{Cdlod, CdlodConfig, EVERYTHING};
use crate::scene::deep_snow::{DeepSnow as MapSnow, UNITS_PER_METER};
use crate::scene::{DirectionalSun, DrawBatch};
use bytemuck::{Pod, Zeroable};
use jka_river::river_ninja::{timeline_epoch, ActorKind, ActorSample};
use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Cells across the sharp map. wobble-fx keeps 14 m at 1024 cells on its lighter setting: the same cells, twice as far.
const CELLS: i32 = 2048;
const CELL: f32 = 14.0 / 1024.0;
/// Its window moves by whole blocks, which the smaller copies and the light map divide evenly.
const BLOCK: i32 = 64;
/// The wide map, as wobble-fx has it: 110 m.
const WIDE_CELLS: i32 = 1024;
const WIDE_CELL: f32 = 110.0 / WIDE_CELLS as f32;
const WIDE_BLOCK: i32 = 32;
/// EDGE_BLOCK of the passes.
const EDGE_BLOCK: u32 = 16;
/// What a window of a map always covers around the player, in metres to each side: it stays until the player is a
/// block away, and then rounds to one.
const fn kept(cells: i32, block: i32, cell: f32) -> f32 { (cells / 2 - block - block / 2) as f32 * cell }
/// How far a change of the snow reaches into the light, metres: field.mjs on the sharp map, a big drift on the wide one.
const LIT_AROUND: f32 = 2.4;
const WIDE_LIT_AROUND: f32 = 8.0;
const MIPS: u32 = 6;
const CLODS: u32 = 1024;
/// tracks.mjs.
const MOST: usize = 24;
const STRIPS: i32 = 12;
const STEP: f32 = 1.0 / 60.0;
const SLUMPS: u32 = 3;
const SLUMP_TIME: f32 = 2.2;
/// How far the sun's shadow edge softens with distance (field.mjs).
const SPREAD: f32 = 0.012;
/// The shade's part of the map's light where its lightmap shows none: upstream's then.
const SHADE: f32 = 0.0;
/// Where the sun does not shine, upstream's gray light, as bright as its sunny snow.
const GRAY: f32 = 1.6;
/// sky.mjs, as its page computes it (read from the running page): the sun's height in degrees, the picture's exposure,
/// `sunColor`, and `skylightOn` for level snow and for snow that tips 45 degrees to the sun, away from it and sideways.
const SKY: [(f32, f32, [f32; 3], [f32; 3], [f32; 3], [f32; 3], [f32; 3]); 9] = [
    (1.9, 1.62, [2.643, 0.816, 0.102], [0.084, 0.075, 0.135], [0.142, 0.105, 0.151], [0.111, 0.088, 0.136], [0.105, 0.087, 0.137]),
    (5.6, 1.02, [4.137, 2.216, 0.85], [0.104, 0.142, 0.268], [0.177, 0.199, 0.302], [0.147, 0.176, 0.28], [0.138, 0.168, 0.274]),
    (10.0, 0.846, [4.897, 3.29, 1.858], [0.122, 0.189, 0.389], [0.213, 0.27, 0.45], [0.181, 0.241, 0.415], [0.172, 0.231, 0.406]),
    (16.0, 0.729, [5.376, 4.11, 2.82], [0.139, 0.232, 0.503], [0.25, 0.34, 0.598], [0.216, 0.303, 0.544], [0.21, 0.295, 0.538]),
    (24.0, 0.611, [5.673, 4.675, 3.58], [0.157, 0.273, 0.612], [0.291, 0.411, 0.743], [0.256, 0.366, 0.665], [0.254, 0.363, 0.671]),
    (33.0, 0.5, [5.841, 5.014, 4.074], [0.174, 0.31, 0.706], [0.331, 0.475, 0.867], [0.296, 0.422, 0.77], [0.298, 0.427, 0.788]),
    (45.0, 0.5, [5.957, 5.257, 4.448], [0.194, 0.351, 0.806], [0.377, 0.541, 0.991], [0.342, 0.486, 0.883], [0.349, 0.498, 0.914]),
    (60.0, 0.5, [6.029, 5.414, 4.696], [0.213, 0.39, 0.899], [0.418, 0.596, 1.089], [0.389, 0.549, 0.994], [0.398, 0.565, 1.03]),
    (80.0, 0.5, [6.069, 5.5, 4.835], [0.227, 0.416, 0.961], [0.438, 0.62, 1.126], [0.427, 0.601, 1.088], [0.432, 0.61, 1.106]),
];
/// A leg, as the ball that ploughs (units): a shin and boot are about this wide.
const LEG_RADIUS: f32 = 4.5;
/// The sole under a standing player's ankle joint, and the joint's height that counts as standing.
const ANKLE_HEIGHT: f32 = 4.5;
const PLANTED_ANKLE: f32 = 5.5;
/// From the heel under the ankle to the middle of the sole.
const SOLE_AHEAD: f32 = 3.0;
const TELEPORT: f32 = 192.0;
/// How fast a body falls, and how much of it a landing takes away at least, units a second.
const LANDING_SPEED: f32 = 60.0;
/// Half a body's thickness, and what a pickup takes.
const TORSO_RADIUS: f32 = 7.0;
const ITEM_RADIUS: f32 = 12.0;
/// Snow that falls on what lies still sinks again after this long.
const SINK_AGAIN_MS: i32 = 20_000;
/// weather/melt.rs: how far to each side a lit blade melts snow, and from how high.
const BLADE_REACH: f32 = 12.0;
const BLADE_HEIGHT: f32 = 48.0;
/// Snow up to here over the floor one stands on is in the window, and how far the floor may change before it is read again.
const FLOOR_ABOVE: f32 = 128.0;
const FLOOR_CHANGE: f32 = 48.0;
/// The grid: cells along a piece, metres across the finest (two track cells from corner to corner), levels.
const GRID: u32 = 32;
const LEAF: f32 = 2.0 * GRID as f32 * CELL;
const LEVELS: usize = 5;
/// As many pieces as the shader has room for, a power of two.
const MAX_PIECES: usize = 512;

/// Round shadows on deep snow at a time.
const BLOBS: usize = 16;
const TRACKS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const HEIGHTS: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
const CLOD_HEIGHTS: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
const OWNER: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;
const THICKNESS: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const CLOD_SLOPES: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// Clods and crystals in one tile.
const GRAIN_CELLS: u32 = 2048;
const GRAIN_TILE: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

/// Group 3 bindings 45..=61 of the world shaders (`deep_snow.slang`).
pub(in crate::renderer) struct DeepSnowBinding {
    views: [wgpu::TextureView; 4], uniform: wgpu::Buffer, owner: wgpu::TextureView, triangles: wgpu::Buffer, pieces: wgpu::Buffer,
    /// Height, shape and light of the wide map.
    wide: [wgpu::TextureView; 3],
    /// By blocks of the sharp map: how far around no edge lies.
    edge_free: wgpu::TextureView,
    /// Crystals and clods, made when the snow first shows its own surface.
    crust: [wgpu::TextureView; 2],
    has_crust: bool,
    /// Both in one tile, for `r_deepSnowMaterial 1`.
    grain: wgpu::TextureView,
    has_grain: bool,
    /// What Fluid Ninja's fluid left this tick, and its large tile, ready for the same.
    drifts: [wgpu::TextureView; 2],
    drift_maker: Option<DriftMaker>,
}

/// Half the fluid's: drifts are broad, and this is made anew each tick.
const DRIFT_CELLS: u32 = 1024;
const DRIFT_MIPS: u32 = 6;
struct DriftMaker {
    layout: (wgpu::BindGroupLayout, wgpu::Sampler), uniform: wgpu::Buffer, blank: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>, smaller: Vec<wgpu::BindGroup>, pipelines: [wgpu::RenderPipeline; 2],
    /// The fluid and its step that `drifts` hold.
    holds: (u64, u64),
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct WorldParams { window: [f32; 4], map: [f32; 4], sun: [f32; 4], eye: [f32; 4], look: [f32; 4], sky: SkyLight, levels: [[f32; 4]; LEVELS] }

/// After them in the same buffer: cg_shadows 1's round shadows, which snow with tracks draws itself.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlobParams { count: [f32; 4], blobs: [[[f32; 4]; 2]; BLOBS] }

/// What upstream's sky gives the snow with the sun this high, times its picture's exposure.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct SkyLight { sunlight: [f32; 4], up: [f32; 4], side: [f32; 4], lean: [f32; 4] }
impl SkyLight {
    /// `sun`: toward it, if it shines; `cut`: how much of it the weather takes.
    fn new(sun: Option<Vec3>, cut: f32, map: MapLight) -> Self {
        let height = sun.map_or(33.0, |sun| sun.y.clamp(-1.0, 1.0).asin().to_degrees());
        let next = SKY.iter().position(|row| row.0 > height).unwrap_or(SKY.len() - 1).max(1);
        let (a, b) = (&SKY[next - 1], &SKY[next]);
        let t = ((height - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), t);
        let exposure = a.1 + (b.1 - a.1) * t;
        let shines = if sun.is_some() { 1.0 - cut.clamp(0.0, 1.0) } else { 0.0 };
        let gray = Vec3::splat(GRAY);
        let (toward, away, across) = (mix(a.4, b.4), mix(a.5, b.5), mix(a.6, b.6));
        let under = |sky: Vec3| gray.lerp(sky * exposure, shines);
        let (sunlight, up, side) = (mix(a.2, b.2) * exposure * shines, under(mix(a.3, b.3)), under((toward + away + across * 2.0) * 0.25));
        // picture.mjs `squeeze`, as the world shaders have it, on level snow, whose crystals lean a little.
        let bright = |light: Vec3| { let p = (light * Vec3::new(0.91, 0.94, 0.97)).powf(1.38); (1.05 * p / (p + 0.42)).dot(Vec3::new(0.2126, 0.7152, 0.0722)) };
        let shade = up.lerp(side, 0.4);
        let shade = bright(shade) / bright(shade + sunlight * height.to_radians().sin().max(0.0));
        Self {
            sunlight: sunlight.extend(map.open).to_array(), up: up.extend(map.shade).to_array(), side: side.extend(WIDE_CELLS as f32).to_array(),
            lean: ((toward - away) * 0.5 * exposure * shines).extend(shade.min(0.95)).to_array(),
        }
    }
}

/// The map's light on level ground in the open, the shade's part of that, and what makes snow in the open white.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct MapLight { open: f32, shade: f32, white: Vec3 }
impl Default for MapLight { fn default() -> Self { Self { open: 1.0, shade: SHADE, white: Vec3::ONE } } }
impl MapLight {
    /// Rides along in the levels' spare places. While it snows the weather has given the light its own color.
    fn beside(&self, mut levels: [[f32; 4]; LEVELS], snowing: bool) -> [[f32; 4]; LEVELS] {
        let white = if snowing { Vec3::ONE } else { self.white };
        for (level, white) in levels.iter_mut().zip(white.to_array()) { level[3] = white; }
        levels
    }
}

/// From its own lightmaps: on its deep snow, or on all its ground.
pub(in crate::renderer) fn light_levels(batches: &[DrawBatch], source_to_index: &[Option<u32>], vertices: &[GpuVertex],
    lightmaps: &[crate::materials::TextureData]) -> MapLight {
    let deep = batches.iter().any(|batch| batch.deep_snow);
    let decode = |v: u8| { let v = f32::from(v) / 255.0; if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let mut found: Vec<(f32, f32, Vec3)> = Vec::new();
    let weights = Vec3::new(0.2126, 0.7152, 0.0722);
    for batch in batches.iter().filter(|batch| batch.deep_snow == deep) {
        let Some(image) = batch.lightmap.and_then(|page| lightmaps.get(page)) else { continue };
        let (wide, high) = (image.width as usize, image.height as usize);
        if image.rgba.len() < wide * high * 4 || wide * high == 0 { continue; }
        let ids: Vec<Option<u32>> = batch.vertices.clone().map(|i| source_to_index.get(i as usize).copied().flatten()).collect();
        for corner in ids.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = *corner else { continue };
            let v = [a, b, c].map(|i| vertices[i as usize]);
            if v.iter().any(|v| v.normal[1] < 0.9 && !deep || v.lightmap_uv[0] < 0.0) { continue; }
            let p = v.map(|v| Vec3::from(v.position));
            let area = (p[1] - p[0]).cross(p[2] - p[0]).length();
            let uv: [f32; 2] = std::array::from_fn(|i| (v[0].lightmap_uv[i] + v[1].lightmap_uv[i] + v[2].lightmap_uv[i]) / 3.0);
            let at = ((uv[1] * high as f32) as usize).min(high - 1) * wide + ((uv[0] * wide as f32) as usize).min(wide - 1);
            let rgb = Vec3::from_array(std::array::from_fn(|i| { let v = image.rgba[at * 4 + i]; if image.srgb { decode(v) } else { f32::from(v) / 255.0 } }));
            found.push((rgb.dot(weights), area, rgb));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all: f32 = found.iter().map(|f| f.1).sum();
    let at = |share: f32| { let mut left = all * share; found.iter().find(|f| { left -= f.1; left <= 0.0 }).map_or(0.0, |f| f.0) };
    let (open, shade) = (at(0.8), at(0.03));
    if open < 0.01 { return MapLight::default(); }
    // Upstream's picture is exposed for white snow. A map's sunset stays one: only so much is taken out.
    let sum: Vec3 = found.iter().filter(|f| f.0 >= open * 0.9).map(|f| f.2 * f.1).sum();
    let seen = sum * Vec3::new(0.823, 0.85, 0.877);
    let white = (Vec3::splat(seen.dot(weights)) / seen.max(Vec3::splat(1e-6))).clamp(Vec3::splat(0.8), Vec3::splat(1.25));
    MapLight { open, shade: if shade < open * 0.7 { shade / open } else { SHADE }, white }
}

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
    /// crystals.mjs: what the crust is made of. True when it was made now and has to be bound.
    pub(in crate::renderer) fn make_crust(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if std::mem::replace(&mut self.has_crust, true) { return false; }
        self.crust = [super::snow_crystals::crystals(device, queue), clod_slopes(device, queue)];
        true
    }

    /// The same, as the one tile.
    pub(in crate::renderer) fn make_grain(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if std::mem::replace(&mut self.has_grain, true) { return false; }
        let (crystals, clods) = (super::snow_crystals::crystals(device, queue), clod_slopes(device, queue));
        self.grain = small_tile(device, queue, "Snow grain", GRAIN_CELLS, GRAIN_TILE, "fs_grain", [Some(&crystals), None, Some(&clods), None, None, None, None]);
        true
    }

    /// Fluid Ninja's drifts as the world shaders read them, once for each step of the fluid. True when there are new views to bind.
    fn make_drifts(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, fluid: &crate::surface_deformation::NinjaDrifts<'_>) -> bool {
        let now = (fluid.made, fluid.steps);
        if self.drift_maker.as_ref().is_some_and(|maker| maker.holds == now) { return false; }
        let fresh = self.drift_maker.is_none();
        let other_tile = self.drift_maker.as_ref().is_none_or(|maker| maker.holds.0 != fluid.made);
        if other_tile {
            self.drifts[1] = small_tile(device, queue, "Snow drift tile", 256, GRAIN_TILE, "fs_drift_tile", [Some(fluid.tiles[0]), None, Some(fluid.tiles[1]), None, None, None, None]);
        }
        let maker = self.drift_maker.get_or_insert_with(|| {
            let sheet = texture(device, "Snow drifts", DRIFT_CELLS, DRIFT_MIPS, GRAIN_TILE);
            self.drifts[0] = whole(&sheet);
            let levels: Vec<_> = (0..DRIFT_MIPS).map(|m| level(&sheet, m)).collect();
            let (layout, uniform) = (pass_layout(device), pass_uniform(device));
            let blank = whole(&texture(device, "Deep snow (not read)", 1, 1, TRACKS));
            let smaller = levels[..DRIFT_MIPS as usize - 1].iter().map(|view| pass_group(device, &layout, &uniform, &blank, [None, None, Some(view), None, None, None, None])).collect();
            let pipelines = ["fs_drifts", "fs_clods_smaller"].map(|fragment| pass_pipeline(device, &layout.0, "vs_full", fragment, &[GRAIN_TILE], false));
            DriftMaker { layout, uniform, blank, levels, smaller, pipelines, holds: now }
        });
        maker.holds = now;
        let first = pass_group(device, &maker.layout, &maker.uniform, &maker.blank, [Some(fluid.fluid), None, None, None, None, None, None]);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Snow drifts") });
        draw_tile(&mut encoder, &maker.levels, (&maker.pipelines[0], &first), (&maker.pipelines[1], &maker.smaller));
        queue.submit([encoder.finish()]);
        fresh || other_tile
    }

    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let blank = |format| whole(&texture(device, "Deep snow (none)", 1, 1, format));
        let buffer = |label, size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self {
            views: [blank(HEIGHTS), blank(TRACKS), blank(TRACKS), blank(TRACKS)],
            uniform: buffer("Deep snow", std::mem::size_of::<WorldParams>() + std::mem::size_of::<BlobParams>(), wgpu::BufferUsages::UNIFORM),
            owner: blank(OWNER),
            triangles: buffer("Deep snow triangles (none)", std::mem::size_of::<Triangle>(), wgpu::BufferUsages::STORAGE),
            pieces: buffer("Deep snow grid pieces", MAX_PIECES * 16, wgpu::BufferUsages::UNIFORM),
            wide: [blank(HEIGHTS), blank(TRACKS), blank(TRACKS)],
            edge_free: blank(THICKNESS),
            crust: [blank(wgpu::TextureFormat::Rgba8Snorm), blank(CLOD_SLOPES)],
            has_crust: false,
            grain: blank(GRAIN_TILE),
            has_grain: false,
            drifts: [blank(GRAIN_TILE), blank(GRAIN_TILE)],
            drift_maker: None,
        }
    }

    pub(in crate::renderer) fn layout_entries(first: u32) -> [wgpu::BindGroupLayoutEntry; 17] {
        let both = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let entry = |offset, visibility, ty| wgpu::BindGroupLayoutEntry { binding: first + offset, visibility, ty, count: None };
        let map = |offset, visibility, sample_type| entry(offset, visibility,
            wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false });
        let smooth = wgpu::TextureSampleType::Float { filterable: true };
        let pixel = wgpu::ShaderStages::FRAGMENT;
        [map(0, both, wgpu::TextureSampleType::Float { filterable: false }), map(1, pixel, smooth), map(2, pixel, smooth), map(3, pixel, smooth),
            entry(4, both, screen_slang::buffer(wgpu::BufferBindingType::Uniform)), map(5, pixel, wgpu::TextureSampleType::Uint),
            entry(6, pixel, screen_slang::buffer(wgpu::BufferBindingType::Storage { read_only: true })),
            entry(7, wgpu::ShaderStages::VERTEX, screen_slang::buffer(wgpu::BufferBindingType::Uniform)),
            map(8, pixel, wgpu::TextureSampleType::Float { filterable: false }), map(9, pixel, smooth), map(10, pixel, smooth), map(11, pixel, smooth), map(12, pixel, smooth),
            map(13, pixel, smooth), map(14, pixel, smooth), map(15, pixel, smooth),
            map(16, pixel, wgpu::TextureSampleType::Float { filterable: false })]
    }

    pub(in crate::renderer) fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 17] {
        let entry = |offset, resource| wgpu::BindGroupEntry { binding: first + offset, resource };
        let view = |i: usize| entry(i as u32, wgpu::BindingResource::TextureView(&self.views[i]));
        let more = |offset, view| entry(offset, wgpu::BindingResource::TextureView(view));
        [view(0), view(1), view(2), view(3), entry(4, self.uniform.as_entire_binding()), entry(5, wgpu::BindingResource::TextureView(&self.owner)),
            entry(6, self.triangles.as_entire_binding()), entry(7, self.pieces.as_entire_binding()),
            more(8, &self.wide[0]), more(9, &self.wide[1]), more(10, &self.wide[2]), more(11, &self.crust[0]), more(12, &self.crust[1]),
            more(13, &self.grain), more(14, &self.drifts[0]), more(15, &self.drifts[1]), more(16, &self.edge_free)]
    }

    /// For the characters' shadows on the snow: parameters, heights, light, wide heights.
    pub(in crate::renderer) fn receiver_entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 4] {
        let view = |offset, view| wgpu::BindGroupEntry { binding: first + offset, resource: wgpu::BindingResource::TextureView(view) };
        [wgpu::BindGroupEntry { binding: first, resource: self.uniform.as_entire_binding() }, view(1, &self.views[0]), view(2, &self.views[2]), view(3, &self.wide[0])]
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

/// Moves a window of `cells` after `center` (units) and returns the parts it did not cover before.
fn follow(first: &mut Option<[i32; 2]>, center: Vec3, cells: i32, cell: f32, block: i32) -> Vec<Part> {
    let target = [center.x, center.z].map(|v| ((v / UNITS_PER_METER / cell - cells as f32 * 0.5) / block as f32).round() as i32 * block);
    let window = |[x, z]: [i32; 2]| [x, z, x + cells, z + cells];
    let Some(was) = *first else { *first = Some(target); return vec![window(target)] };
    let moved = [target[0] - was[0], target[1] - was[1]];
    if moved.iter().all(|m| m.abs() <= block) { return Vec::new(); }
    *first = Some(target);
    let (old, new) = (window(was), window(target));
    if moved.iter().any(|m| m.abs() >= cells) { return vec![new]; }
    let mut parts = Vec::new();
    if moved[0] > 0 { parts.push([old[2], new[1], new[2], new[3]]); }
    if moved[0] < 0 { parts.push([new[0], new[1], old[0], new[3]]); }
    if moved[1] > 0 { parts.push([new[0], old[3], new[2], new[3]]); }
    if moved[1] < 0 { parts.push([new[0], new[1], new[2], old[1]]); }
    parts
}

struct Shape { from: [f32; 3], to: [f32; 3], radius: f32, turn: f32 }

/// Where a body's feet were at the last step (units).
struct Walker { id: u16, continuity: i32, time_ms: i32, feet: [Option<Foot>; 2], turn: f32,
    /// The middle of its underside, how fast it rises, and whether it stands.
    bottom: Vec3, rise: Option<f32>, grounded: bool, lying: Option<Lying> }
/// What lies in the snow, as it was last pressed.
#[derive(Clone, Copy)]
struct Lying { from: Vec3, to: Vec3, time_ms: i32 }
#[derive(Clone, Copy)]
struct Foot { at: Vec3, planted: bool, in_snow: bool }

/// A raised triangle as the map draws it (`DeepSnowTriangle`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Triangle { corners: [Corner; 3], ground: [[f32; 4]; 3], info: [u32; 4] }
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
    /// `light_levels`; empty without deep snow.
    light: Option<MapLight>,
}
impl MapGround {
    const SIDE: f32 = 128.0;
    pub(in crate::renderer) fn new(batches: &[DrawBatch], source_to_index: &[Option<u32>], vertices: &[GpuVertex], surfaces: &[u32],
        ground: &HashMap<[u32; 3], (f32, [f32; 3])>, light: MapLight) -> Self {
        let mut map = Self { light: Some(light), ..Self::default() };
        if ground.is_empty() { return map; }
        for weather in [false, true] {
            if weather { map.lasting = map.triangles.len(); }
            for (id, batch) in batches.iter().enumerate() {
                if !batch.deep_snow || (u32::from(batch.surface_material) != super::MATERIAL_SNOW) != weather { continue; }
                let ids: Vec<Option<u32>> = batch.vertices.clone().map(|i| source_to_index.get(i as usize).copied().flatten()).collect();
                for corner in ids.as_chunks::<3>().0 {
                    let [Some(a), Some(b), Some(c)] = *corner else { continue };
                    let v = [a, b, c].map(|i| vertices[i as usize]);
                    let under = v.map(|v| ground.get(&v.position.map(f32::to_bits)).map(|under| (v.position[1] - under.0, under.1)));
                    let [Some((da, na)), Some((db, nb)), Some((dc, nc))] = under else { continue };
                    map.depths.push([da, db, dc]);
                    map.triangles.push(Triangle { info: [id as u32, surfaces.get(a as usize).copied().unwrap_or(u32::MAX), 0, 0],
                        ground: [na, nb, nc].map(|n| [n[0], n[1], n[2], 0.0]),
                        corners: std::array::from_fn(|i| { let v = &v[i]; Corner { position: [v.position[0], v.position[1], v.position[2], v.alpha_cutoff],
                            uv: [v.uv[0], v.uv[1], v.lightmap_uv[0], v.lightmap_uv[1]], color: v.color,
                            normal: [v.normal[0], v.normal[1], v.normal[2], [da, db, dc][i]] } }) });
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
    pub(in crate::renderer) fn over(&self, p: Vec3, snowing: bool) -> Option<f32> { self.around(p, 0.0, snowing).map(|(top, _)| top) }
    /// Its top and the ground it lies on, also from so far `above` it.
    fn around(&self, p: Vec3, above: f32, snowing: bool) -> Option<(f32, f32)> {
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
            (p.y < top + above && p.y > top - depth - 12.0).then_some((top, top - depth))
        })
    }
}

struct Pipelines {
    none: wgpu::RenderPipeline, zero: wgpu::RenderPipeline, ground: wgpu::RenderPipeline, press: wgpu::RenderPipeline, slump: wgpu::RenderPipeline,
    bury: wgpu::RenderPipeline, compose: wgpu::RenderPipeline, smaller: wgpu::RenderPipeline, light: wgpu::RenderPipeline, light_smooth: wgpu::RenderPipeline,
    clods: wgpu::RenderPipeline, clods_smaller: wgpu::RenderPipeline, block_heights: wgpu::RenderPipeline, edge_free: wgpu::RenderPipeline, wide_none: wgpu::RenderPipeline, wide_ground: wgpu::RenderPipeline,
    wide_compose: wgpu::RenderPipeline, wide_smaller: wgpu::RenderPipeline, wide_light: wgpu::RenderPipeline,
}

/// A piece of the grid in the window, and the snow's lowest and highest spot there.
struct Piece { low: Vec3, high: Vec3 }

pub(in crate::renderer) struct DeepSnow {
    pipelines: Pipelines,
    uniform: wgpu::Buffer,
    wide_uniform: wgpu::Buffer,
    /// Its triangles in metres, with the snow's depth, its slope over the ground and the ground's; none before the map's mesh is there.
    raster: Option<wgpu::Buffer>,
    /// What the world's vertex buffer shows.
    snowing: bool,
    ground: Arc<MapGround>,
    sun: Option<Vec3>,
    /// How strong the drifts are in the map's mesh.
    drifts: f32,
    views: Views,
    groups: Groups,
    /// Which of the two track maps is the current one.
    now: usize,
    /// First cell of the window; none before the first frame.
    first: Option<[i32; 2]>,
    /// The same of the wide map.
    wide_first: Option<[i32; 2]>,
    clods_ready: bool,
    time_ms: Option<i32>,
    owed: f32,
    epoch: u64,
    /// Height of the player when last on the ground, and the one the window was read for.
    standing: Option<f32>,
    read_for: f32,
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
    /// Light and glow: smooth, and as worked out on half the cells.
    light: [wgpu::TextureView; 2], glow: [wgpu::TextureView; 2], depth: wgpu::TextureView, clods: Vec<wgpu::TextureView>, thickness: Vec<wgpu::TextureView>,
    /// Lowest and highest untrodden snow in each block, and how far around it no edge lies.
    block_heights: wgpu::TextureView, edge_free: wgpu::TextureView,
    wide: WideViews,
}
struct WideViews {
    untouched: wgpu::TextureView, slopes: wgpu::TextureView, shape: Vec<wgpu::TextureView>, thickness: Vec<wgpu::TextureView>,
    light: wgpu::TextureView, depth: wgpu::TextureView,
}
struct Groups {
    /// Reads nothing that a pass writes.
    plain: wgpu::BindGroup,
    /// By the track map they read.
    tracks: [wgpu::BindGroup; 2],
    /// By the level they read.
    smaller: Vec<wgpu::BindGroup>,
    light: wgpu::BindGroup,
    light_smooth: wgpu::BindGroup,
    clods: Vec<wgpu::BindGroup>,
    edge_free: wgpu::BindGroup,
    wide: WideGroups,
}
struct WideGroups { plain: wgpu::BindGroup, compose: wgpu::BindGroup, smaller: Vec<wgpu::BindGroup>, light: wgpu::BindGroup }

/// What every pass can read, and how: `passes/deep_snow.slang`.
fn pass_layout(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::Sampler) {
    let stages = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
    let mut entries = vec![
        wgpu::BindGroupLayoutEntry { binding: 0, visibility: stages, ty: screen_slang::buffer(wgpu::BufferBindingType::Uniform), count: None },
        wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
    ];
    entries.extend((2..2 + READS as u32).map(|binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None }));
    (device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Deep snow passes"), entries: &entries }),
        device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Deep snow"), address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() }))
}
/// tracks, untouched, clods, heights, detail, thickness, lie; what a pass does not read, or writes, is blank.
const READS: usize = 7;
fn pass_group(device: &wgpu::Device, (layout, sampler): &(wgpu::BindGroupLayout, wgpu::Sampler), uniform: &wgpu::Buffer, blank: &wgpu::TextureView,
    reads: [Option<&wgpu::TextureView>; READS]) -> wgpu::BindGroup {
    let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }];
    entries.extend(reads.iter().enumerate().map(|(i, view)| wgpu::BindGroupEntry { binding: 2 + i as u32,
        resource: wgpu::BindingResource::TextureView(view.unwrap_or(blank)) }));
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Deep snow pass"), layout, entries: &entries })
}
fn pass_pipeline(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, vertex: &str, fragment: &str, formats: &[wgpu::TextureFormat], depth: bool) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Deep snow passes"), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
    let module = super::slang_source::no_module(device);
    let buffers = [Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4] })];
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
}
fn pass_uniform(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("Deep snow passes"), size: std::mem::size_of::<Params>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}

/// A tile and its smaller copies, each drawn from the one before.
fn draw_tile(encoder: &mut wgpu::CommandEncoder, levels: &[wgpu::TextureView], first: (&wgpu::RenderPipeline, &wgpu::BindGroup), smaller: (&wgpu::RenderPipeline, &[wgpu::BindGroup])) {
    for (mip, view) in levels.iter().enumerate() {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("Deep snow clods"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        pass.set_pipeline(if mip == 0 { first.0 } else { smaller.0 });
        pass.set_bind_group(0, if mip == 0 { first.1 } else { &smaller.1[mip - 1] }, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// crystals.mjs `genClods`: how the clumps tip the surface.
fn clod_slopes(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    small_tile(device, queue, "Snow clod slopes", CLODS, CLOD_SLOPES, "fs_clod_slopes", [None; READS])
}
/// A tile that is drawn once, with its smaller copies.
fn small_tile(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, side: u32, format: wgpu::TextureFormat, fragment: &str,
    reads: [Option<&wgpu::TextureView>; READS]) -> wgpu::TextureView {
    let mips = side.ilog2() + 1;
    let tile = texture(device, label, side, mips, format);
    let levels: Vec<_> = (0..mips).map(|m| level(&tile, m)).collect();
    let (layout, uniform) = (pass_layout(device), pass_uniform(device));
    let blank = whole(&texture(device, "Deep snow (not read)", 1, 1, TRACKS));
    let group = |reads| pass_group(device, &layout, &uniform, &blank, reads);
    let smaller: Vec<_> = levels[..mips as usize - 1].iter().map(|view| group([None, None, Some(view), None, None, None, None])).collect();
    let build = |fragment| pass_pipeline(device, &layout.0, "vs_full", fragment, &[format], false);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
    draw_tile(&mut encoder, &levels, (&build(fragment), &group(reads)), (&build("fs_clods_smaller"), &smaller));
    queue.submit([encoder.finish()]);
    whole(&tile)
}

fn look() -> [f32; 4] {
    [crate::scene::deep_snow::GLOW.get(), crate::scene::deep_snow::GLINTS.get(), kept(WIDE_CELLS, WIDE_BLOCK, WIDE_CELL) * UNITS_PER_METER, WIDE_CELL]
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
        let (thickness_all, thickness) = maps("Deep snow thickness", MIPS, THICKNESS);
        let lit = |label| { let t = texture(device, label, side, 2, TRACKS); (whole(&t), [level(&t, 0), level(&t, 1)]) };
        let ((light_all, light), (glow_all, glow)) = (lit("Deep snow light"), lit("Deep snow glow"));
        let wide_side = WIDE_CELLS as u32;
        let wide_maps = |label, format| { let t = texture(device, label, wide_side, MIPS, format); (whole(&t), (0..MIPS).map(|m| level(&t, m)).collect::<Vec<_>>()) };
        let (wide_shape_all, wide_shape) = wide_maps("Deep snow wide shape", TRACKS);
        let (wide_thickness_all, wide_thickness) = wide_maps("Deep snow wide thickness", THICKNESS);
        let clod_mips = CLODS.ilog2() + 1;
        let clod_map = texture(device, "Deep snow clods", CLODS, clod_mips, CLOD_HEIGHTS);
        let one = |label, side, format| whole(&texture(device, label, side, 1, format));
        let views = Views {
            tracks: [one("Deep snow tracks A", side, TRACKS), one("Deep snow tracks B", side, TRACKS)],
            untouched: one("Deep snow untouched", side, HEIGHTS), owner: one("Deep snow triangle under a cell", side, OWNER), heights, detail,
            light, glow,
            depth: one("Deep snow raster depth", side, DEPTH), clods: (0..clod_mips).map(|m| level(&clod_map, m)).collect(), thickness,
            block_heights: one("Deep snow block heights", side / EDGE_BLOCK, HEIGHTS), edge_free: one("Deep snow edge free", side / EDGE_BLOCK, THICKNESS),
            wide: WideViews { untouched: one("Deep snow wide untouched", wide_side, HEIGHTS), slopes: one("Deep snow wide mesh slopes", wide_side, TRACKS),
                shape: wide_shape, thickness: wide_thickness, light: one("Deep snow wide light", wide_side, TRACKS), depth: one("Deep snow wide raster depth", wide_side, DEPTH) },
        };
        binding.wide = [views.wide.untouched.clone(), wide_shape_all.clone(), views.wide.light.clone()];
        binding.views = [heights_all.clone(), detail_all.clone(), light_all, glow_all];
        binding.owner = views.owner.clone();
        binding.edge_free = views.edge_free.clone();
        let (uniform, wide_uniform) = (pass_uniform(device), pass_uniform(device));
        let layout = pass_layout(device);
        let blank = one("Deep snow (not read)", 1, TRACKS);
        let group = |reads| pass_group(device, &layout, &uniform, &blank, reads);
        let wide_group = |reads| pass_group(device, &layout, &wide_uniform, &blank, reads);
        let clods_all = whole(&clod_map);
        let groups = Groups {
            plain: group([None; READS]),
            tracks: std::array::from_fn(|i| group([Some(&views.tracks[i]), Some(&views.untouched), Some(&clods_all), None, None, None, None])),
            smaller: (0..MIPS as usize - 1).map(|m| group([None, None, None, Some(&views.heights[m]), Some(&views.detail[m]), Some(&views.thickness[m]), None])).collect(),
            light: group([None, None, None, None, Some(&detail_all), Some(&thickness_all), Some(&wide_shape_all)]),
            light_smooth: group([Some(&views.light[1]), None, None, None, Some(&views.wide.light), None, Some(&views.glow[1])]),
            clods: views.clods[..clod_mips as usize - 1].iter().map(|view| group([None, None, Some(view), None, None, None, None])).collect(),
            edge_free: group([Some(&views.block_heights), None, None, None, None, None, None]),
            wide: WideGroups {
                plain: wide_group([None; READS]),
                compose: wide_group([None, Some(&views.wide.untouched), None, None, None, None, Some(&views.wide.slopes)]),
                smaller: (0..MIPS as usize - 1).map(|m| wide_group([None, None, None, None, Some(&views.wide.shape[m]), Some(&views.wide.thickness[m]), None])).collect(),
                light: wide_group([None, None, None, None, None, Some(&wide_thickness_all), Some(&wide_shape_all)]),
            },
        };
        let build = |vertex: &str, fragment: &str, formats: &[_], depth| pass_pipeline(device, &layout.0, vertex, fragment, formats, depth);
        let full = |fragment, formats: &[_]| build("vs_full", fragment, formats, false);
        let pipelines = Pipelines {
            none: full("fs_none", &[HEIGHTS, OWNER]), zero: full("fs_zero", &[TRACKS]), ground: build("vs_ground", "fs_ground", &[HEIGHTS, OWNER], true),
            press: full("fs_press", &[TRACKS]), slump: full("fs_slump", &[TRACKS]), bury: full("fs_bury", &[TRACKS]),
            compose: full("fs_compose", &[TRACKS, HEIGHTS, THICKNESS]), smaller: full("fs_smaller", &[TRACKS, HEIGHTS, THICKNESS]), light: full("fs_light", &[TRACKS, TRACKS]),
            light_smooth: full("fs_light_smooth", &[TRACKS, TRACKS]),
            clods: full("fs_clods", &[CLOD_HEIGHTS]), clods_smaller: full("fs_clods_smaller", &[CLOD_HEIGHTS]),
            block_heights: full("fs_block_heights", &[HEIGHTS]), edge_free: full("fs_edge_free", &[THICKNESS]),
            wide_none: full("fs_none_wide", &[HEIGHTS, TRACKS]), wide_ground: build("vs_ground", "fs_ground_wide", &[HEIGHTS, TRACKS], true),
            wide_compose: full("fs_compose_wide", &[TRACKS, THICKNESS]), wide_smaller: full("fs_smaller_wide", &[TRACKS, THICKNESS]), wide_light: full("fs_light_wide", &[TRACKS]),
        };
        let cdlod = Cdlod::new(CdlodConfig { grid_size: GRID, leaf_size: f64::from(LEAF), levels: LEVELS, max_instances: MAX_PIECES, ..Default::default() });
        let corners: Vec<GpuVertex> = cdlod.vertices.iter().map(|&position| GpuVertex { position, uv: [0.0; 2], lightmap_uv: [0.0; 2],
            normal: [0.0, 1.0, 0.0], color: [1.0; 4], alpha_cutoff: 1.0 }).collect();
        let init = |label, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let (corner_buffer, indices) = (init("Deep snow grid", bytemuck::cast_slice(&corners), wgpu::BufferUsages::VERTEX),
            init("Deep snow grid indices", bytemuck::cast_slice(&cdlod.indices), wgpu::BufferUsages::INDEX));
        Some(Self {
            pipelines, uniform, wide_uniform, raster: None, snowing: true, ground: Arc::default(),
            sun: sun.filter(|sun| sun.intensity > 0.0).map(|sun| -Vec3::from_array(sun.direction).normalize_or_zero()).filter(|sun| sun.y > 0.0), drifts: map.drifts,
            views, groups, now: 0, first: None, wide_first: None, clods_ready: false, time_ms: None, owed: 0.0, epoch: timeline_epoch(), standing: None, read_for: 0.0, walkers: Vec::new(), waiting: VecDeque::new(),
            moving: 0.0, sliding: None, before: None, marked: None, filling: 0.0, fading: VecDeque::new(),
            corners: corner_buffer, indices, ids: snow_id_buffer(device, corners.len()), cdlod, pieces: Vec::new(), runs: Vec::new(),
        })
    }

    fn window(&self) -> Part { let [x, z] = self.first.unwrap_or_default(); [x, z, x + CELLS, z + CELLS] }
    fn wide_window(&self) -> Part { let [x, z] = self.wide_first.unwrap_or_default(); [x, z, x + WIDE_CELLS, z + WIDE_CELLS] }

    /// One pass over the parts of `targets` that lie in the sharp map's window.
    fn pass(&self, encoder: &mut wgpu::CommandEncoder, targets: &[&wgpu::TextureView], pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup,
        part: Part, mip: u32, ground: bool) {
        self.pass_in(encoder, targets, pipeline, group, part, mip, ground.then_some(&self.views.depth), self.window());
    }
    /// The same in any window. With `depth` it draws the raised triangles.
    fn pass_in(&self, encoder: &mut wgpu::CommandEncoder, targets: &[&wgpu::TextureView], pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup,
        part: Part, mip: u32, depth: Option<&wgpu::TextureView>, window: Part) {
        let Some(part) = clip(part, window) else { return };
        let ground = depth.is_some();
        let (part, n) = (smaller(part, mip), (window[2] - window[0]) >> mip);
        let attachments: Vec<_> = targets.iter().map(|view| Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })).collect();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Deep snow"), color_attachments: &attachments,
            depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment { view,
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
        self.pass(encoder, &[&v.detail[0], &v.heights[0], &v.thickness[0]], &self.pipelines.compose, &self.groups.tracks[self.now], shape, 0, false);
        for mip in 1..MIPS {
            let m = mip as usize;
            self.pass(encoder, &[&v.detail[m], &v.heights[m], &v.thickness[m]], &self.pipelines.smaller, &self.groups.smaller[m - 1], shape, mip, false);
        }
        self.pass(encoder, &[&v.light[1], &v.glow[1]], &self.pipelines.light, &self.groups.light, grow(part, LIT_AROUND), 1, false);
        self.pass(encoder, &[&v.light[0], &v.glow[0]], &self.pipelines.light_smooth, &self.groups.light_smooth, grow(part, LIT_AROUND + 4.0 * CELL), 0, false);
    }

    /// The wide map in these parts of its window, from the mesh to its light.
    fn make_wide(&self, encoder: &mut wgpu::CommandEncoder, parts: &[Part]) {
        let (v, p, g, window) = (&self.views.wide, &self.pipelines, &self.groups.wide, self.wide_window());
        let wider = |part: Part, cells: i32| [part[0] - cells, part[1] - cells, part[2] + cells, part[3] + cells];
        for &part in parts {
            self.pass_in(encoder, &[&v.untouched, &v.slopes], &p.wide_none, &g.plain, part, 0, None, window);
            self.pass_in(encoder, &[&v.untouched, &v.slopes], &p.wide_ground, &g.plain, part, 0, Some(&v.depth), window);
        }
        for &part in parts {
            self.pass_in(encoder, &[&v.shape[0], &v.thickness[0]], &p.wide_compose, &g.compose, wider(part, 1), 0, None, window);
            for mip in 1..MIPS {
                let m = mip as usize;
                self.pass_in(encoder, &[&v.shape[m], &v.thickness[m]], &p.wide_smaller, &g.smaller[m - 1], wider(part, 1), mip, None, window);
            }
        }
        for &part in parts {
            self.pass_in(encoder, &[&v.light], &p.wide_light, &g.light, wider(part, (WIDE_LIT_AROUND / WIDE_CELL) as i32), 0, None, window);
        }
    }

    fn make_clods(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if std::mem::replace(&mut self.clods_ready, true) { return; }
        draw_tile(encoder, &self.views.clods, (&self.pipelines.clods, &self.groups.plain), (&self.pipelines.clods_smaller, &self.groups.clods));
    }

    /// Where the bottom of a body touched down since the last step. A bunny hop is on the ground for one
    /// command, which falls between two steps, and its jump pose keeps the ankles off the ground: the fall
    /// before and the rise after it tell where it was.
    fn landing(&self, last: &Walker, now: &Walker) -> Option<Vec3> {
        let (fall, rise) = (last.rise?, now.rise?);
        if last.grounded || fall > -LANDING_SPEED || rise - fall < LANDING_SPEED || last.bottom.distance(now.bottom) > TELEPORT { return None; }
        let passed = now.time_ms.wrapping_sub(last.time_ms) as f32 * 0.001;
        if !(0.0..0.25).contains(&passed) { return None; }
        // Down at one speed, on at the other.
        let fell = ((now.bottom.y - rise * passed - last.bottom.y) / (fall - rise)).clamp(0.0, passed);
        let mut spot = last.bottom.lerp(now.bottom, if passed > 0.0 { fell / passed } else { 1.0 });
        spot.y = (last.bottom.y + fall * fell).min(now.bottom.y);
        // Other players are seen between two snapshots, which cuts the tip off.
        let (_, ground) = self.ground.around(Vec3::new(spot.x, spot.y.max(now.bottom.y.min(last.bottom.y) - 8.0), spot.z), 0.0, self.snowing)?;
        if spot.y < ground + 8.0 { spot.y = ground; }
        Some(spot)
    }

    /// Lit blades melt the snow round and below them (`r_snowMelt`), as long as they are there.
    fn melt(&mut self, blades: &[(Vec3, Vec3)], seconds: f32) {
        for &(a, b) in blades {
            if ![a, b, (a + b) * 0.5].iter().any(|&p| p.is_finite() && self.ground.around(p, BLADE_HEIGHT, self.snowing).is_some()) { continue; }
            let metres = |p: Vec3| p.to_array().map(|v| v / UNITS_PER_METER);
            let (from, to) = (metres(a), metres(b));
            if clip(cells([from[0].min(to[0]), from[2].min(to[2])], [from[0].max(to[0]), from[2].max(to[2])]), self.window()).is_none() { continue; }
            self.waiting.push_back(Shape { from, to, radius: BLADE_REACH / UNITS_PER_METER, turn: -seconds });
        }
    }

    /// One round shape from end to end, pressed when it moves. Nothing where neither end is in the snow.
    fn lie(&mut self, last: Option<Lying>, now: Lying, radius: f32, id: u16) -> Option<Lying> {
        let sunk = |p: Vec3| { let under = p - Vec3::Y * radius; self.ground.over(under, self.snowing).is_some_and(|top| top - under.y > 0.6) };
        if !now.from.is_finite() || !now.to.is_finite() || !(sunk(now.from) || sunk(now.to)) { return None; }
        let moved = last.map_or(0.0, |last| last.from.distance(now.from).max(last.to.distance(now.to))) / UNITS_PER_METER;
        if let Some(last) = last.filter(|last| moved <= 0.004 && now.time_ms.wrapping_sub(last.time_ms) < SINK_AGAIN_MS + i32::from(id % 16) * 500) { return Some(last); }
        let metres = |p: Vec3| p.to_array().map(|v| v / UNITS_PER_METER);
        let moved = if moved * UNITS_PER_METER > TELEPORT { 0.0 } else { moved };
        self.waiting.push_back(Shape { from: metres(now.from), to: metres(now.to), radius: radius / UNITS_PER_METER, turn: moved.max(1e-5) });
        Some(now)
    }

    /// What the bodies did to the snow since the last step.
    fn bodies(&mut self, actors: &[ActorSample]) {
        let epoch = timeline_epoch();
        if self.epoch != epoch { self.walkers.clear(); self.epoch = epoch; }
        let old = std::mem::take(&mut self.walkers);
        let window = self.window();
        for actor in actors {
            let at = [actor.origin_map[0], -actor.origin_map[1]].map(|v| v / UNITS_PER_METER);
            if !matches!(actor.kind, ActorKind::Player | ActorKind::Item) || clip(cells(at, at.map(|v| v + CELL)), window).is_none() || self.walkers.iter().any(|w| w.id == actor.id) { continue; }
            let last = old.iter().find(|w| w.id == actor.id && w.continuity == actor.continuity && w.time_ms <= actor.time_ms);
            let scale = 0.5 * (actor.maxs_map[0] - actor.mins_map[0]) / 15.0;
            let velocity = actor.velocity_map_s.unwrap_or_default();
            let mut walker = Walker { id: actor.id, continuity: actor.continuity, time_ms: actor.time_ms, feet: [None; 2], turn: last.map_or(0.0, |w| w.turn),
                bottom: Vec3::new(actor.origin_map[0], actor.mins_map[2], -actor.origin_map[1]), rise: actor.velocity_map_s.map(|v| v[2]), grounded: actor.grounded, lying: None };
            let was_lying = last.and_then(|last| last.lying);
            if actor.kind == ActorKind::Item {
                let middle = walker.bottom + Vec3::Y * ITEM_RADIUS;
                walker.lying = self.lie(was_lying, Lying { from: middle, to: middle, time_ms: actor.time_ms }, ITEM_RADIUS, actor.id);
                self.walkers.push(walker);
                continue;
            }
            // Pelvis to head: above the snow in a body that stands.
            if let Some([Some(pelvis), Some(head)]) = actor.river_bones.map(|bones| [bones[6], bones[7]]) {
                let [from, to] = [pelvis, head].map(|bone| { let [x, y, z] = bone.position_map; Vec3::new(x, z.max(actor.mins_map[2] + TORSO_RADIUS * scale), -y) });
                walker.lying = self.lie(was_lying, Lying { from, to, time_ms: actor.time_ms }, TORSO_RADIUS * scale, actor.id);
            }
            // Which way the walker is heading, x and z of render space.
            if velocity[0].hypot(velocity[1]) > 20.0 { walker.turn = velocity[0].atan2(-velocity[1]); }
            let landed = last.and_then(|last| self.landing(last, &walker));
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
                let mut was = last.and_then(|w| w.feet[side]).filter(|was| was.at.distance(sole) <= TELEPORT);
                // The leg went down to where the body landed, and from there on to where it is now.
                if let Some(landed) = landed {
                    let down = Vec3::new(landed.x + sole.x - walker.bottom.x, landed.y, landed.z + sole.z - walker.bottom.z);
                    if down.y < sole.y - 0.5 && self.ground.over(down, self.snowing).is_some_and(|top| top - down.y > 0.6) {
                        let radius = LEG_RADIUS * scale;
                        let metres = |p: Vec3| [p.x, p.y + radius, p.z].map(|v| v / UNITS_PER_METER);
                        let from = was.filter(|was| was.in_snow).map_or(down, |was| was.at);
                        self.waiting.push_back(Shape { from: metres(from), to: metres(down), radius: radius / UNITS_PER_METER, turn: 0.0 });
                        was = Some(Foot { at: down, planted: false, in_snow: true });
                    }
                }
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
        let metres: Vec<[f32; 8]> = ground.triangles.iter().zip(&ground.depths).flat_map(|(t, depths)| std::array::from_fn::<_, 3, _>(|i| {
            let [x, y, z, _] = t.corners[i].position;
            let [x, y, z, depth] = [x, y, z, depths[i]].map(|v| v / UNITS_PER_METER);
            let slope = |n: [f32; 4]| [-n[0], -n[2]].map(|v| v / n[1].max(0.2));
            let (top, under) = (slope(t.corners[i].normal), slope(t.ground[i]));
            [x, y, z, depth, top[0] - under[0], top[1] - under[1], under[0], under[1]]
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
            // A pixel on the piece's border may read the cell across it, whose ground may be another batch's.
            let beside = 2.0 * CELL;
            for x in at(x - beside)..=at(x + size + beside) { for z in at(z - beside)..=at(z + size + beside) {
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
        snowfall: f32, sun_cut: f32, wind: Vec2, actors: &[ActorSample], blades: &[(Vec3, Vec3)], water: bool) {
        let passed = time_ms.wrapping_sub(self.time_ms.replace(time_ms).unwrap_or(time_ms));
        // A demo that was wound on or back: the tracks belong to another time.
        if !(0..2000).contains(&passed) { self.start_over(); }
        // A jump past a roof does not make it the floor.
        let airborne = actors.iter().any(|actor| actor.kind == ActorKind::Player && !actor.grounded
            && Vec3::new(actor.origin_map[0], actor.origin_map[2], -actor.origin_map[1]).distance(center) < 1.0);
        let standing = match self.standing { Some(standing) if airborne => standing, _ => center.y };
        self.standing = Some(standing);
        let fresh = follow(&mut self.first, center, CELLS, CELL, BLOCK);
        let wide_fresh = follow(&mut self.wide_first, center, WIDE_CELLS, WIDE_CELL, WIDE_BLOCK);
        let other_floor = fresh.first() != Some(&self.window()) && (standing - self.read_for).abs() > FLOOR_CHANGE;
        if other_floor || fresh.first() == Some(&self.window()) { self.read_for = standing; }
        self.owed = (self.owed + passed.clamp(0, 250) as f32 * 0.001).min(3.0 * STEP);
        let steps = (self.owed / STEP) as u32;
        self.owed -= steps as f32 * STEP;
        if steps > 0 {
            self.bodies(actors);
            self.melt(blades, steps as f32 * STEP);
        }

        let wind = wind.try_normalize().unwrap_or(Vec2::new(0.93, 0.37));
        let [x, z] = self.first.unwrap_or_default();
        let sun = self.sun.unwrap_or(Vec3::ZERO);
        let mut params = Params { window: [x as f32, z as f32, CELLS as f32, CELL], sun: [sun.x, sun.y, sun.z, SPREAD], misc: [0.0, 0.0, wind.x, wind.y],
            raster: [(self.read_for + FLOOR_ABOVE) / UNITS_PER_METER, self.drifts, 1.0 / (WIDE_CELLS as f32 * WIDE_CELL), 2.0], starts: [[0.0; 4]; MOST], ends: [[0.0; 4]; MOST] };
        let encoder = || device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Deep snow") });
        // First the wide map: the sharp one's light reads how the mesh lies from it.
        if !wide_fresh.is_empty() || other_floor {
            let [x, z] = self.wide_first.unwrap_or_default();
            let wide = Params { window: [x as f32, z as f32, WIDE_CELLS as f32, WIDE_CELL], raster: [params.raster[0], params.raster[1], params.raster[2], 1.0], ..params };
            queue.write_buffer(&self.wide_uniform, 0, bytemuck::bytes_of(&wide));
            let mut encoder = encoder();
            let parts = if other_floor { vec![self.wide_window()] } else { wide_fresh };
            self.make_wide(&mut encoder, &parts);
            queue.submit([encoder.finish()]);
        }
        if !fresh.is_empty() || other_floor {
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
            let mut encoder = encoder();
            self.make_clods(&mut encoder);
            // On another floor the tracks stay.
            let read = if other_floor { vec![self.window()] } else { fresh.clone() };
            for &part in &read {
                self.pass(&mut encoder, &[&self.views.untouched, &self.views.owner], &self.pipelines.none, &self.groups.plain, part, 0, false);
                self.pass(&mut encoder, &[&self.views.untouched, &self.views.owner], &self.pipelines.ground, &self.groups.plain, part, 0, true);
            }
            for &part in &fresh {
                for tracks in &self.views.tracks { self.pass(&mut encoder, &[tracks], &self.pipelines.zero, &self.groups.plain, part, 0, false); }
            }
            let (v, p) = (&self.views, &self.pipelines);
            for (target, pipeline, group) in [(&v.block_heights, &p.block_heights, &self.groups.tracks[0]), (&v.edge_free, &p.edge_free, &self.groups.edge_free)] {
                draw_tile(&mut encoder, std::slice::from_ref(target), (pipeline, group), (pipeline, &[]));
            }
            // What lies beside a spot shapes it (`windswept`), and some of that was still unknown before.
            for &part in &read { self.compose(&mut encoder, grow(part, 1.0)); }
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
        queue.write_buffer(&binding.uniform, 0, bytemuck::bytes_of(&WorldParams {
            window: [center.x, center.z, kept(CELLS, BLOCK, CELL) * UNITS_PER_METER, UNITS_PER_METER],
            map: [CELLS as f32, CELL * UNITS_PER_METER, 1.0, if water { 1.0 } else { 0.0 }],
            sun: [sun.x, sun.y, sun.z, f32::from(u8::from(self.snowing))],
            eye: [eye.x, eye.y, eye.z, floor / UNITS_PER_METER],
            look: look(), sky: SkyLight::new(self.sun, sun_cut, self.ground.light.unwrap_or_default()),
            levels: self.ground.light.unwrap_or_default().beside(std::array::from_fn(|i| self.cdlod.morph[i]), self.snowing),
        }));
    }

    fn start_over(&mut self) {
        (self.first, self.wide_first) = (None, None);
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
            let room = if radius < 0.0 { 0.36 } else if turn < 0.0 { radius + 0.1 } else { radius * 4.4 + 0.03 };
            part = join(part, Some(cells([a[0].min(b[0]) - room, a[2].min(b[2]) - room], [a[0].max(b[0]) + room, a[2].max(b[2]) + room])));
        }
        params.misc[1] = count as f32;
        part
    }

    /// The grid, once for each batch whose snow lies in the window; the pixels keep to their own.
    pub(in crate::renderer) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, world: &'a WorldGpu, pipelines: &'a WorldPipelineVariant,
        view_proj: Mat4, current_pipeline: &mut Option<WorldPipelineBinding>) {
        self.draw_grid(pass, world, view_proj, |pass, batch| {
            let Some((binding, pipeline)) = pipelines.pipeline(batch, false) else { return false };
            if *current_pipeline != Some(binding) {
                pass.set_pipeline(pipeline);
                *current_pipeline = Some(binding);
            }
            true
        });
        *current_pipeline = None;
    }

    /// Every piece on screen, with what `bind` sets for its batch. Leaves the world's buffers bound.
    pub(in crate::renderer) fn draw_grid<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, world: &'a WorldGpu, view_proj: Mat4,
        mut bind: impl FnMut(&mut wgpu::RenderPass<'a>, &'a WorldBatch) -> bool) {
        if self.runs.is_empty() { return; }
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.ids.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let seen: Vec<bool> = self.pieces.iter().map(|piece| aabb_intersects_clip_frustum(piece.low.to_array(), piece.high.to_array(), view_proj)).collect();
        for (id, run) in &self.runs {
            let Some(batch) = world.coarse_batches.get(*id as usize) else { continue };
            if !bind(pass, batch) { continue; }
            let mut next = run.start;
            while next < run.end {
                let from = next;
                while next < run.end && seen[next as usize] { next += 1; }
                if next == from { next += 1; continue; }
                pass.set_bind_group(1, &batch.bind_group, &[]);
                let first = (*id + 1) * MAX_PIECES as u32;
                pass.draw_indexed(0..self.cdlod.indices.len() as u32, 0, first + from..first + next);
            }
        }
        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    }
}

impl super::Renderer {
    /// Before a map's first pipelines: whether it has such snow is part of their key.
    pub(in crate::renderer) fn install_deep_snow(&mut self, map: &MapSnow, sun: Option<DirectionalSun>) {
        let had = self.deep_snow.is_some();
        self.deep_snow = DeepSnow::new(&self.device, &mut self.shadow_resources.deep_snow, map, sun);
        if self.deep_snow.is_none() && had { self.shadow_resources.deep_snow = DeepSnowBinding::new(&self.device); }
        if had || self.deep_snow.is_some() { self.rebuild_weather_surface_receiver_bind_group(); }
        // The map's resources are synced and bound after this.
        self.surface_deformation.set_deep_snow(&self.queue, self.deep_snow.is_some() && self.ninja_snow_volume.deep_material);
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

    /// After the fluid's step, or its place and its picture would be a tick apart.
    pub(in crate::renderer) fn prepare_snow_drifts(&mut self) {
        if !self.surface_deformation.deep_snow() { return; }
        let Some(fluid) = self.surface_deformation.ninja_drifts() else { return };
        if self.shadow_resources.deep_snow.make_drifts(&self.device, &self.queue, &fluid) { self.rebuild_weather_surface_receiver_bind_group(); }
    }

    pub(in crate::renderer) fn prepare_deep_snow(&mut self, center: Vec3, camera: Vec3) {
        if self.surface_deformation.deep_snow() && self.shadow_resources.deep_snow.make_grain(&self.device, &self.queue) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
        if self.surface_deformation.weather_crust() && self.shadow_resources.deep_snow.make_crust(&self.device, &self.queue) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
        if self.deep_snow.is_none() {
            if !self.surface_deformation.weather_ground() || self.surface_deformation.weather_sand() { return; }
            // Flat snow is lit by the same sky.
            let sun = self.snow_sun();
            let sun = (sun.intensity > 0.0).then(|| -Vec3::from_array(sun.direction).normalize_or_zero()).filter(|sun| sun.y > 0.0);
            let toward = sun.unwrap_or(Vec3::ZERO);
            let light = self.world.as_ref().and_then(|world| world.deep_snow_ground.light).unwrap_or_default();
            self.queue.write_buffer(&self.shadow_resources.deep_snow.uniform, 0, bytemuck::bytes_of(&WorldParams {
                window: [0.0, 0.0, 1.0, UNITS_PER_METER], map: [1.0, 1.0, 0.0, 0.0], sun: [toward.x, toward.y, toward.z, 1.0], eye: [0.0; 4],
                look: look(), sky: SkyLight::new(sun, self.weather_sun_cut(), light), levels: light.beside([[0.0; 4]; LEVELS], true),
            }));
            return;
        }
        let seconds = self.snow_wind_seconds();
        let time_ms = self.weather_server_time_ms.unwrap_or((seconds * 1000.0) as i32);
        let wind = Vec2::from_array(self.weather_wind.sanitize().at(seconds));
        let falling = self.surface_deformation.weather_ground() && !self.surface_deformation.weather_sand();
        self.show_weather_snow(falling);
        let blades: Vec<(Vec3, Vec3)> = self.cloud_foreground.iter().filter(|_| self.ninja_snow_volume.melt != 0)
            .map(|blade| (Vec3::from(blade.start), Vec3::from(blade.end))).collect();
        let sun_cut = self.weather_sun_cut();
        let water = self.ninja_snow_volume.melt == 2;
        let Some(snow) = self.deep_snow.as_mut() else { return };
        snow.prepare(&self.device, &self.queue, &self.shadow_resources.deep_snow, center, camera, time_ms, if falling { 1.0 } else { 0.0 }, if falling { sun_cut } else { 0.0 }, wind,
            self.river_ninja_entities.as_deref().map_or(&[], Vec::as_slice), &blades, water);
    }

    /// The round shadows that deep snow draws itself: middle, radius and darkness.
    pub(in crate::renderer) fn write_snow_blobs(&self, blobs: &[(Vec3, f32, f32)]) {
        let Some(snow) = &self.deep_snow else { return };
        let mut params = BlobParams { count: [0.0; 4], blobs: [[[0.0; 4]; 2]; BLOBS] };
        for &(at, radius, shade) in blobs {
            let count = params.count[0] as usize;
            if count == BLOBS { break; }
            let Some((top, ground)) = snow.ground.around(at, 64.0, snow.snowing) else { continue };
            // As far up and down as a mark is projected, from the snow's top and its ground.
            params.blobs[count] = [[at.x, at.y, at.z, radius], [shade, ground - 20.0, top + 32.0, 0.0]];
            params.count[0] += 1.0;
        }
        self.queue.write_buffer(&self.shadow_resources.deep_snow.uniform, std::mem::size_of::<WorldParams>() as u64, bytemuck::bytes_of(&params));
    }
}

impl DeepSnow {
    /// Whether a piece of the map's surface is this snow or the ground under it.
    pub(in crate::renderer) fn covers(&self, p: Vec3) -> bool { self.ground.around(p, 2.0, self.snowing).is_some() }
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

    /// The sharp map's end glides with the player, so all it covers has to be there wherever the window stands.
    #[test]
    fn a_window_always_covers_what_it_keeps() {
        let mut first = None;
        for step in 0..4000 {
            let at = Vec3::new(step as f32 * 3.7, 0.0, (step as f32 * 0.01).sin() * 900.0);
            follow(&mut first, at, CELLS, CELL, BLOCK);
            let [x, z] = first.unwrap();
            for (low, v) in [(x, at.x), (z, at.z)] {
                let v = v / UNITS_PER_METER;
                assert!(low as f32 * CELL <= v - kept(CELLS, BLOCK, CELL) && (low + CELLS) as f32 * CELL >= v + kept(CELLS, BLOCK, CELL));
            }
        }
    }
}
