//! Host side of the Fluid Ninja Live "Grass" level (`r_grassStyle 3`; its material and
//! flying grass also serve the Hybrid's Godot blades, `r_grassStyle 1`): SM_Grass
//! clumps of NS_SurfaceAlignedMeshes with MI_Grass1_Dark_NonMasked, bent by the
//! interactive wind area NinjaLive_Area_Wind, and the grass torn off by it
//! (`ninja_debris`). The provider owns the shaders, the mesh and the solver;
//! authority and every host adapter: DinurdoJK-ninja docs/GRASS.md.
//!
//! The clump population is planted with the map (`scene::vegetation`), one record
//! per ground tile of a clump. This module selects visible tiles and draws them.
use super::{
    clump_lods::{self, TriangleLod}, interaction::GrassImpact, ninja_debris::{DebrisRoots, GrassDebris}, smoothstep,
    texture_entry, BladeVertex, ClipFrustum, GrassDrawStats, GrassMapGpu, BLADE_ATTRIBUTES,
};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use glam::{Mat4, Vec3, Vec4};
use jka_river::river_ninja::{ActorHistory, ActorKind, ActorSample};
use std::collections::BTreeMap;
use std::ops::Range;
use wgpu::util::DeviceExt;

pub(super) const CM_PER_UNIT: f32 = 2.54;
const METRES_PER_UNIT: f32 = 0.0254;
/// Drawn LODs: SM_Grass LOD0 and LOD1, then `TRIANGLE_LODS`, made from its LOD2 (two
/// blunt triangles a blade), which itself is drawn into the shadow map only.
const LODS: usize = 5;
const MESH_LODS: usize = 3;
const TRIANGLE_LODS: [TriangleLod; LODS - 2] = [
    TriangleLod { blades: 30, width: 2.8 }, TriangleLod { blades: 16, width: 3.8 }, TriangleLod { blades: 5, width: 4.8 },
];
/// Index ranges in `ClumpMesh`: the file's three LODs, then `TRIANGLE_LODS`.
const MESHES: usize = MESH_LODS + TRIANGLE_LODS.len();
const SHADOW_MESH: usize = MESH_LODS - 1;
const LOD_MESH: [usize; LODS] = [0, 1, 3, 4, 5];
/// From this LOD on every tile is drawn with the same mesh: fewer draws, and at that
/// distance the clumps' own yaw is variety enough.
const SHARED_LOD: usize = 3;
const TILES: usize = jka_ninja::GRASS_CLUMP_LAYOUT.tiles * jka_ninja::GRASS_CLUMP_LAYOUT.tiles;
const VERTEX_STRIDE: u64 = 28;
/// Host distances for a clump of the level's own size, metres; shorter grass switches
/// nearer in proportion. (The level sets no instance culling.) `LOD_METRES[n]`: where
/// LOD n + 1 takes over from LOD n. `r_grassQuality` scales these and THIN_METRES.
const LOD_METRES: [(f32, f32); LODS - 1] = [(4.0, 6.0), (8.0, 11.5), (17.0, 24.0), (50.0, 70.0)];
/// Beyond this the drawn share falls with the square of the distance, and the shader
/// widens the drawn tiles over the ground of the others, up to MAX_SPREAD.
const THIN_METRES: f32 = 12.0;
const MAX_SPREAD: f32 = 6.0;
/// As far as the Godot blades reach (`SOURCE_MAP_RADIUS_METERS`).
const FADE_METRES: (f32, f32) = (292.0, 325.0);
/// Clumps this near cast shadows, whatever their LOD.
const SHADOW_METRES: (f32, f32) = (8.0, 11.0);
pub use jka_client_core::grass::{QUALITY_SCALE, MAX_QUALITY};
/// Hybrid blades against Godot's: height and width.
const HYBRID_SIZE: [f32; 2] = [0.7, 0.8];
/// Each LOD is drawn in this many steps from near to far, so that near tiles hide the
/// ones behind them before those are shaded.
const BANDS: usize = 4;
/// How far a vertex can leave its rest place, in tile heights. Wind, per unit of
/// strength: `ng_vertex` at the brightest texel of the wind noise (.753 linear).
const WIND_BEND: f32 = 0.83;
/// The fluid's push in the wind area: what the patch bounds of `scene::vegetation` allow.
const FLUID_BEND: f32 = 1.4;
/// NonFluidsimWind: WindSpeed 2 pans the noise (.06, .06) texture lengths a second
/// (length .12 * sqrt 2 with the material's own multiplier).
const WIND_PAN_PER_SECOND: f32 = 0.12 * std::f32::consts::SQRT_2;
const MAX_WIND_STRENGTH: f32 = 2.5;
/// Half height of the wind area's overlap volume (ExtentsXYZ 40, 40, 20 m).
const FIELD_HALF_HEIGHT: f32 = 1000.0 / CM_PER_UNIT;
/// Two composite texels, one painter texel.
const WINDOW_QUANTUM_CM: f32 = jka_ninja::GRASS_FIELD_EXTENT_CM / 256.0;
/// Width of a walking player's stroke (map units): the feet, not the 30-unit hull.
const TRAMPLE_WIDTH: f32 = 13.0;
const BURST_MS: i32 = 150;
/// A longer jump of the clock is a seek: the air and the flying grass restart.
const MAX_STEP_SECONDS: f64 = 2.0;

/// Sorted bindings per group, for the Slang binding remap.
pub(super) const RECEIVER: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7];
pub(super) const CAMERA: &[u32] = &[0, 1, 2, 3, 4];
const MATERIAL: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
const COLOR_GROUPS: &[&[u32]] = &[CAMERA, MATERIAL, &[0], RECEIVER];
const BLADE_ATTRIBUTE_STRIDE: u64 = std::mem::size_of::<BladeVertex>() as u64;
const SHADOW_GROUPS: &[&[u32]] = &[&[0], MATERIAL, &[0]];

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 5] = [
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 12, shader_location: 1 },
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 16, shader_location: 2 },
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Unorm16x2, offset: 20, shader_location: 3 },
    // Canopy visibility (tools/grass/bake_visibility.py).
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 24, shader_location: 5 },
];
/// Burning pipelines only.
const BLADE_ROOT_ATTRIBUTES: [wgpu::VertexAttribute; 1] =
    [wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 0, shader_location: 6 }];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 1] =
    [wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 0, shader_location: 4 }];

pub enum Slot<T> { Pending, Ready(T), Failed }

/// Wind for this frame: UE heading (unit xy), strength as the material takes it (1 =
/// default JKA wind, clamped) and the air's real speed.
#[derive(Clone, Copy)]
pub(super) struct ClumpWind { pub heading: [f32; 2], pub strength: f32, pub speed_cm: f32, pub pan: [f32; 2] }

/// The asset pack's images, decoded and uploaded by the host.
pub struct ClumpMedia {
    pub mesh: Vec<u8>,
    /// Albedo, normal, displacement mask, colour noise, wind noise.
    pub material: [wgpu::TextureView; 5],
    pub debris: wgpu::TextureView,
    pub simulation: [wgpu::TextureView; 3],
}

/// Per-patch data the renderer keeps on the CPU for its clump tiles.
pub(super) struct ClumpPatch {
    /// Each record in record order: root in 1/255 of the patch's box, then its tile.
    records: Vec<[u8; 4]>,
    /// Box of the roots (render units): minimum and 1/255 of the size.
    origin: Vec3,
    step: Vec3,
    /// Largest record height, render units.
    height: f32,
    /// Mean clump size against the level's.
    scale: f32,
}

impl ClumpPatch {
    pub(super) fn new(records: &[crate::scene::GrassInstance]) -> Self {
        let layout = &jka_ninja::GRASS_CLUMP_LAYOUT;
        let size = |height: f32| clump_size(height);
        let sum: f32 = records.iter().map(|record| size(record.height)).sum();
        let largest = records.iter().map(|record| size(record.height)).fold(0.0, f32::max);
        let roots = || records.iter().map(|record| Vec3::from_array(record.position));
        let origin = roots().reduce(Vec3::min).unwrap_or_default();
        let step = (roots().reduce(Vec3::max).unwrap_or_default() - origin) / 255.0;
        Self {
            records: records.iter().zip(roots()).map(|(record, root)| {
                let [x, y, z] = ((root - origin) / step.max(Vec3::splat(1.0e-6))).round().to_array().map(|v| v as u8);
                [x, y, z, record.ground_tint_rgba[2]]
            }).collect(),
            origin,
            step,
            height: largest * layout.shown_cm / CM_PER_UNIT,
            scale: (sum / records.len().max(1) as f32).max(0.05),
        }
    }
}

/// Size of the grass of an authored height against the level's clumps.
fn clump_size(height: f32) -> f32 {
    f32::from_bits(height.to_bits() & 0xffff_ff00) * CM_PER_UNIT / jka_ninja::GRASS_CLUMP_LAYOUT.shown_cm
}

/// How far a clump record of an authored height sits under the ground, map units.
pub(super) fn clump_sink(height: f32) -> f32 { clump_size(height) * jka_ninja::GRASS_CLUMP_LAYOUT.sink_cm / CM_PER_UNIT }

/// Where flying grass may leave a patch.
#[derive(Default)]
pub(super) struct DebrisPatch {
    /// UE cm (f32 bits), then baked rgb | scale * 63.75.
    pub roots: Vec<[u32; 4]>,
    /// Ground the records stand for, m^2.
    pub area: f32,
}

impl DebrisPatch {
    pub(super) fn new(records: &[crate::scene::GrassInstance], clumps: bool) -> Self {
        const RECORDS_PER_ROOT: usize = 5;
        let layout = &jka_ninja::GRASS_CLUMP_LAYOUT;
        let count = records.len().div_ceil(RECORDS_PER_ROOT).min(if clumps { 64 } else { 24 });
        // Clump records sit `sink_cm` under the ground the grass leaves.
        let sink = if clumps { layout.sink_cm } else { 0.0 };
        let area = if clumps {
            let tile_area = layout.spacing_cm[0] * layout.spacing_cm[1] * 1.0e-4 / layout.tile_mask.count_ones() as f32;
            records.iter().map(|record| clump_size(record.height).powi(2)).sum::<f32>() * tile_area
        } else {
            // Blades have no cell of their own: count the 16-unit squares they stand in.
            const SQUARE: f32 = 16.0;
            let squares: std::collections::HashSet<[i32; 2]> = records.iter()
                .map(|record| [record.position[0], record.position[2]].map(|v| (v / SQUARE).floor() as i32)).collect();
            squares.len() as f32 * (SQUARE * METRES_PER_UNIT).powi(2)
        };
        Self {
            roots: (0..count).map(|index| {
                let record = &records[index * records.len() / count];
                let scale = clump_size(record.height);
                let [x, y, z] = record.position;
                let [r, g, b, _] = record.baked_light_rgba;
                [(x * CM_PER_UNIT).to_bits(), (-z * CM_PER_UNIT).to_bits(), (y * CM_PER_UNIT + sink * scale).to_bits(),
                    u32::from_le_bytes([r, g, b, (scale * 63.75).clamp(0.0, 255.0) as u8])]
            }).collect(),
            area,
        }
    }
}

struct ClumpMesh {
    vertices: wgpu::Buffer,
    /// Blade root of each vertex, read by the burning pipelines only.
    blade_roots: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Index range per mesh (`LOD_MESH`) and tile.
    ranges: [[Range<u32>; TILES]; MESHES],
    /// The tile `SHARED_LOD` and later draw for all.
    shared_tile: usize,
    /// Farthest vertex from a tile's root, in tile heights.
    reach: f32,
}

impl ClumpMesh {
    /// "NGRS" file of tools/grass/build_grass_mesh.py.
    fn parse(device: &wgpu::Device, bytes: &[u8]) -> Result<Self, String> {
        let word = |index: usize| bytes.get(index * 4..index * 4 + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| "grass clump mesh is truncated".to_string());
        if bytes.get(..4) != Some(b"NGRS") || word(1)? != 2 { return Err("not a grass clump mesh (NGRS 2)".into()); }
        let (vertex_count, index_count) = (word(2)?, word(3)?);
        if word(4)? as usize != MESH_LODS || word(5)? as usize != TILES || vertex_count == 0 || vertex_count > 65_536 {
            return Err("unexpected grass clump mesh layout".into());
        }
        let table = 6 + TILES * 2;
        let mut ranges: [[Range<u32>; TILES]; MESHES] = std::array::from_fn(|_| std::array::from_fn(|_| 0..0));
        let vertices = (table + MESH_LODS * TILES * 2) * 4;
        let indices = vertices + vertex_count as usize * VERTEX_STRIDE as usize;
        let end = indices + index_count as usize * 2;
        for (lod, tiles) in ranges.iter_mut().enumerate().take(MESH_LODS) {
            for (tile, range) in tiles.iter_mut().enumerate() {
                let at = table * 4 + (lod * TILES + tile) * 8;
                let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .ok_or("grass clump mesh is truncated");
                let (first, count) = (word(at)?, word(at + 4)?);
                let end = first.checked_add(count).filter(|end| *end <= index_count)
                    .ok_or("grass clump mesh range out of bounds")?;
                *range = first..end;
            }
        }
        let index_bytes = bytes.get(indices..end).ok_or("grass clump mesh is truncated")?;
        if index_bytes.chunks_exact(2).any(|i| u32::from(u16::from_le_bytes([i[0], i[1]])) >= vertex_count) {
            return Err("grass clump mesh index out of bounds".into());
        }
        let mut indices_u16: Vec<u16> = index_bytes.chunks_exact(2).map(|i| u16::from_le_bytes([i[0], i[1]])).collect();
        let mut vertex_bytes = bytes[vertices..indices].to_vec();
        for (lod, shape) in TRIANGLE_LODS.iter().enumerate() {
            for tile in 0..TILES {
                ranges[MESH_LODS + lod][tile] = clump_lods::append(
                    &mut vertex_bytes, VERTEX_STRIDE as usize, &mut indices_u16, ranges[MESH_LODS - 1][tile].clone(), shape);
            }
        }
        let reach = vertex_bytes.chunks_exact(VERTEX_STRIDE as usize).map(|vertex| {
            Vec3::from_array(std::array::from_fn(|axis| f32::from_le_bytes(std::array::from_fn(|byte| vertex[axis * 4 + byte])))).length()
        }).fold(0.0, f32::max) * jka_ninja::GRASS_CLUMP_LAYOUT.scale / jka_ninja::GRASS_CLUMP_LAYOUT.shown_cm;
        let shared_tile = (0..TILES).max_by_key(|tile| ranges[MESH_LODS - 1][*tile].len()).unwrap_or(0);
        let blade_roots = clump_lods::blade_roots(&vertex_bytes, VERTEX_STRIDE as usize, &indices_u16, ranges.iter().flatten().cloned());
        if indices_u16.len() % 2 == 1 { indices_u16.push(0); } // whole words
        let buffer = |label, contents: &[u8], usage| device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        Ok(Self {
            vertices: buffer("Ninja grass clump vertices", &vertex_bytes, wgpu::BufferUsages::VERTEX),
            blade_roots: buffer("Ninja grass blade roots", bytemuck::cast_slice(&blade_roots), wgpu::BufferUsages::VERTEX),
            indices: buffer("Ninja grass clump indices", bytemuck::cast_slice(&indices_u16), wgpu::BufferUsages::INDEX),
            ranges,
            shared_tile,
            reach,
        })
    }
}

/// One indexed draw: an instance range of the visible list. `shadow`: the casters, on
/// screen or not; they are drawn into the shadow map only.
struct ClumpDraw { chunk: u32, mesh: u8, tile: u8, shadow: bool, instances: Range<u32> }

/// Visible clumps of one frame.
#[derive(Default)]
pub struct PreparedClumps { draws: Vec<ClumpDraw> }

/// Followed wind area; None until it can be created, then for good if it failed.
struct WindArea {
    field: Option<jka_ninja::GrassField>,
    failed: bool,
    history: ActorHistory,
    tracks: Vec<jka_ninja::WakeTrack>,
    bursts: Vec<jka_ninja::GrassBurst>,
    last_time: Option<f64>,
    pan: [f32; 2],
}

struct BurnPipelines {
    active: bool,
    color: Slot<wgpu::RenderPipeline>,
    shadow: Slot<wgpu::RenderPipeline>,
    blade_color: Slot<wgpu::RenderPipeline>,
    blade_shadow: Slot<wgpu::RenderPipeline>,
}

impl BurnPipelines {
    const NEW: Self = Self {
        active: false, color: Slot::Pending, shadow: Slot::Pending, blade_color: Slot::Pending, blade_shadow: Slot::Pending,
    };

    /// `burnt` while the grass burns and once it is there, else `plain`.
    fn choose<'a>(&self, burnt: &'a Slot<wgpu::RenderPipeline>, plain: &'a Slot<wgpu::RenderPipeline>) -> Option<&'a wgpu::RenderPipeline> {
        match (burnt, plain) {
            (Slot::Ready(pipeline), _) if self.active => Some(pipeline),
            (_, Slot::Ready(pipeline)) => Some(pipeline),
            _ => None,
        }
    }
}

pub struct NinjaClumps {
    clump_source: &'static str,
    mesh: ClumpMesh,
    material: [wgpu::TextureView; 5],
    simulation: [wgpu::TextureView; 3],
    material_layout: wgpu::BindGroupLayout,
    color_layout: wgpu::PipelineLayout,
    shadow_layout: wgpu::PipelineLayout,
    uniform: wgpu::Buffer,
    globals: wgpu::Buffer,
    wrap: wgpu::Sampler,
    clamp: wgpu::Sampler,
    group: wgpu::BindGroup,
    burn_field: wgpu::TextureView,
    wind: WindArea,
    color: Slot<wgpu::RenderPipeline>,
    shadow: Slot<wgpu::RenderPipeline>,
    wire: Slot<wgpu::RenderPipeline>,
    /// Hybrid: the prepared Godot blades in this material.
    blade_layout: wgpu::PipelineLayout,
    blade_shadow_layout: wgpu::PipelineLayout,
    blade_color: Slot<wgpu::RenderPipeline>,
    blade_shadow: Slot<wgpu::RenderPipeline>,
    blade_wire: Slot<wgpu::RenderPipeline>,
    /// The same with the burn field, drawn only while something is burnt.
    burning: BurnPipelines,
    visible: wgpu::Buffer,
    visible_capacity: u32,
    /// Per-frame selection storage: visible patches (distance, index), records per
    /// (LOD, band, chunk, tile), then all in draw order.
    patches: Vec<(f32, usize)>,
    buckets: Vec<Vec<u32>>,
    selected: Vec<u32>,
    debris: Option<GrassDebris>,
}

/// What `prepare` needs of the frame.
pub(super) struct ClumpFrame<'a> {
    pub map: &'a GrassMapGpu,
    pub camera: Vec3,
    pub player: Option<Vec3>,
    pub view_proj: Mat4,
    pub pvs_cluster: Option<usize>,
    pub server_time_ms: Option<i32>,
    pub frame_time: f32,
    pub heading: [f32; 2],
    pub strength: f32,
    pub actors: &'a [ActorSample],
    pub impacts: &'a [GrassImpact],
    pub front_to_back: bool,
    /// `r_grassQuality`.
    pub quality: u8,
    /// `r_windVisuals`: amount of flying grass, 0 = off.
    pub debris: f32,
    pub format: wgpu::TextureFormat,
    pub samples: u32,
    pub legacy_fog: bool,
    /// `r_grassBurning`: `ClumpUniform.burn`, zero while nothing is burnt; None when off.
    pub burn: Option<[f32; 4]>,
}

pub(crate) fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}
pub(crate) fn uniform_ty() -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}
pub(crate) fn storage_ty(read_only: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None }
}
pub(crate) fn sampler_ty() -> wgpu::BindingType { wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering) }

/// Native Slang pipeline creation inside validation and internal-error scopes.
pub(super) fn scoped<T>(device: &wgpu::Device, compute: bool, build: impl FnOnce() -> T) -> Result<T, String> {
    use wgpu::hal::djk_shader_progress::{self as progress, Origin};
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = if compute {
        progress::with_native_compute(Some(Origin::Slang), build)
    } else {
        progress::with_native_pair(Some((Origin::Slang, Origin::Slang)), build)
    };
    let validation = futures_lite::future::block_on(validation.pop());
    let internal = futures_lite::future::block_on(internal.pop());
    match validation.or(internal) { Some(error) => Err(error.to_string()), None => Ok(result) }
}

/// Take a finished job, or request it. True when the slot is ready.
pub fn poll<T: Send + 'static>(
    slot: &mut Slot<T>, jobs: &mut PipelineJobManager, key: PipelineJobKey, label: &'static str,
    build: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> bool {
    if matches!(slot, Slot::Pending) {
        match jobs.take_ready::<Result<T, String>>(key) {
            Some(Ok(value)) => *slot = Slot::Ready(value),
            Some(Err(error)) => {
                log::warn!("[NINJA GRASS] {label} unavailable ({error})");
                *slot = Slot::Failed;
            }
            None => { jobs.request(key, label, build); }
        }
    }
    matches!(slot, Slot::Ready(_))
}

pub(super) fn fog_defines(legacy_fog: bool) -> BTreeMap<String, String> {
    legacy_fog.then(|| ("DJK_NG_LEGACY_FOG".to_string(), "1".to_string())).into_iter().collect()
}

pub(super) fn opaque_depth() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: wgpu::TextureFormat::Depth32Float,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

fn vertex_buffers() -> [Option<wgpu::VertexBufferLayout<'static>>; 3] {
    [
        Some(wgpu::VertexBufferLayout { array_stride: VERTEX_STRIDE, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTEX_ATTRIBUTES }),
        Some(wgpu::VertexBufferLayout { array_stride: 4, step_mode: wgpu::VertexStepMode::Instance, attributes: &INSTANCE_ATTRIBUTES }),
        Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &BLADE_ROOT_ATTRIBUTES }),
    ]
}

fn blade_vertex_buffers() -> [Option<wgpu::VertexBufferLayout<'static>>; 1] {
    [Some(wgpu::VertexBufferLayout {
        array_stride: BLADE_ATTRIBUTE_STRIDE, step_mode: wgpu::VertexStepMode::Vertex, attributes: &BLADE_ATTRIBUTES,
    })]
}

#[derive(Clone, Copy, PartialEq)]
enum Pass { Color, Wire, Shadow }

/// What a pipeline draws: the clumps, or the Hybrid's blades.
#[derive(Clone, Copy, PartialEq)]
enum Geometry { Clumps, Blades }

fn build_pipeline(
    device: &wgpu::Device, source: &str, layout: &wgpu::PipelineLayout, geometry: Geometry, pass: Pass,
    format: wgpu::TextureFormat, samples: u32, legacy_fog: bool, burn: bool,
) -> Result<wgpu::RenderPipeline, String> {
    let shadow = pass == Pass::Shadow;
    let blades = geometry == Geometry::Blades;
    let (mut defines, groups) = if shadow {
        (BTreeMap::from([("DJK_NG_SHADOW".to_string(), "1".to_string())]), SHADOW_GROUPS)
    } else { (fog_defines(legacy_fog), COLOR_GROUPS) };
    if blades { defines.insert("DJK_NG_BLADE".to_string(), "1".to_string()); }
    if burn { defines.insert("DJK_NG_BURN".to_string(), "1".to_string()); }
    let vs_entry = match (blades, shadow) {
        (false, false) => "ng_vs",
        (false, true) => "ng_shadow_vs",
        (true, false) => "ng_blade_vs",
        (true, true) => "ng_blade_shadow_vs",
    };
    let (clump_buffers, blade_buffers) = (vertex_buffers(), blade_vertex_buffers());
    let buffers: &[_] = if blades { &blade_buffers } else if burn { &clump_buffers } else { &clump_buffers[..2] };
    let fs_entry = if pass == Pass::Wire { "ng_wire_fs" } else { "ng_fs" };
    let stage = |entry, stage| crate::renderer::prepare_slang_stage(device, source, entry, stage, &defines, groups, (1, 1, 1));
    let vs = stage(vs_entry, Stage::Vertex)?;
    let fs = if shadow { None } else { Some(stage(fs_entry, Stage::Fragment)?) };
    let targets = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
    let mut depth = opaque_depth();
    if pass == Pass::Wire {
        depth.depth_write_enabled = Some(false);
        depth.depth_compare = Some(wgpu::CompareFunction::Always);
    }
    let cache = crate::pipeline_cache::get();
    scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(match (geometry, pass) {
            (Geometry::Clumps, Pass::Color) => "Ninja grass clumps",
            (Geometry::Clumps, Pass::Wire) => "Ninja grass clump wireframe",
            (Geometry::Clumps, Pass::Shadow) => "Ninja grass clump shadow",
            (Geometry::Blades, Pass::Color) => "Hybrid grass blades",
            (Geometry::Blades, Pass::Wire) => "Hybrid grass wireframe",
            (Geometry::Blades, Pass::Shadow) => "Hybrid grass shadow",
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &vs, entry_point: Some(vs_entry), compilation_options: Default::default(), buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            // The file's triangles run counter-clockwise about their normals.
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None, // two-sided material
            polygon_mode: if pass == Pass::Wire { wgpu::PolygonMode::Line } else { wgpu::PolygonMode::Fill },
            ..Default::default()
        },
        depth_stencil: Some(depth),
        multisample: wgpu::MultisampleState { count: if shadow { 1 } else { samples }, ..Default::default() },
        fragment: fs.as_ref().map(|module| wgpu::FragmentState {
            module, entry_point: Some(fs_entry), compilation_options: Default::default(), targets: &targets,
        }),
        multiview_mask: None,
        cache: cache.as_ref(),
    }))
}

impl NinjaClumps {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        device: &wgpu::Device, queue: &wgpu::Queue, assets: &jka_ninja::GrassClumpAssets, media: ClumpMedia,
        globals: &wgpu::Buffer, camera_layout: &wgpu::BindGroupLayout, receiver_layout: &wgpu::BindGroupLayout,
        caster_layout: &wgpu::BindGroupLayout, instance_layout: &wgpu::BindGroupLayout, prepared_layout: &wgpu::BindGroupLayout,
        burn_field: &wgpu::TextureView,
    ) -> Result<Self, String> {
        let mesh = ClumpMesh::parse(device, &media.mesh)?;
        let vf = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja grass clump material"),
            entries: &[
                entry(0, vf, uniform_ty()), entry(1, vf, uniform_ty()), entry(2, vf, sampler_ty()), entry(3, vf, sampler_ty()),
                texture_entry(4), texture_entry(5), texture_entry(6), texture_entry(7), texture_entry(8), texture_entry(9),
                super::burn::layout_entry(10),
            ],
        });
        let color = |label, records| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(camera_layout), Some(&material_layout), Some(records), Some(receiver_layout)],
            immediate_size: 0,
        });
        let caster = |label, records| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(caster_layout), Some(&material_layout), Some(records)],
            immediate_size: 0,
        });
        let (color_layout, shadow_layout) = (color("Ninja grass clumps", instance_layout), caster("Ninja grass clump shadow", instance_layout));
        let (blade_layout, blade_shadow_layout) = (color("Hybrid grass", prepared_layout), caster("Hybrid grass shadow", prepared_layout));
        let sampler = |label, mode| device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(label),
            address_mode_u: mode, address_mode_v: mode, address_mode_w: mode,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let wrap = sampler("Ninja grass wrap", wgpu::AddressMode::Repeat);
        let clamp = sampler("Ninja grass clamp", wgpu::AddressMode::ClampToEdge);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja grass wind uniform"), size: 96,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        // No field yet: any texture will do, `window.w` keeps the shaders off it.
        let group = material_group(device, &material_layout, globals, &uniform, &wrap, &clamp, &media.material, &media.material[4], burn_field);
        let debris = GrassDebris::new(
            device, queue, assets, globals, camera_layout, receiver_layout, &media.debris, &media.material[4], &wrap, &clamp,
        ).map_err(|error| log::warn!("[NINJA GRASS] flying grass unavailable ({error})")).ok();
        let visible_capacity = 16_384;
        Ok(Self {
            clump_source: assets.clump, mesh, material: media.material, simulation: media.simulation,
            material_layout, color_layout, shadow_layout, uniform, globals: globals.clone(), wrap, clamp, group,
            burn_field: burn_field.clone(),
            wind: WindArea {
                field: None, failed: false, history: ActorHistory::default(), tracks: Vec::new(),
                bursts: Vec::new(), last_time: None, pan: [0.0; 2],
            },
            color: Slot::Pending, shadow: Slot::Pending, wire: Slot::Pending,
            blade_layout, blade_shadow_layout,
            blade_color: Slot::Pending, blade_shadow: Slot::Pending, blade_wire: Slot::Pending,
            burning: BurnPipelines::NEW,
            visible: visible_buffer(device, visible_capacity), visible_capacity,
            patches: Vec::new(), buckets: Vec::new(), selected: Vec::new(), debris,
        })
    }

    /// Format, sample count or legacy fog changed.
    pub(super) fn reset_pipelines(&mut self) {
        self.color = Slot::Pending;
        self.wire = Slot::Pending;
        self.blade_color = Slot::Pending;
        self.blade_wire = Slot::Pending;
        self.burning.color = Slot::Pending;
        self.burning.blade_color = Slot::Pending;
        if let Some(debris) = &mut self.debris { debris.reset_draw(); }
    }

    /// New map or timeline: still air, no flying grass.
    pub(super) fn clear(&mut self) {
        if let Some(field) = &mut self.wind.field { field.invalidate(); }
        self.wind.history.reset();
        self.wind.last_time = None;
        if let Some(debris) = &mut self.debris { debris.clear(); }
    }

    /// The clump material cannot be built here: the Godot blades stand in.
    pub(super) fn failed(&self) -> bool { matches!(self.color, Slot::Failed) }

    /// The same for the Hybrid's material.
    pub(super) fn blades_failed(&self) -> bool { matches!(self.blade_color, Slot::Failed) }

    fn poll_color(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, geometry: Geometry,
        format: wgpu::TextureFormat, samples: u32, legacy_fog: bool,
    ) -> bool {
        let (slot, layout, family, label) = match geometry {
            Geometry::Clumps => (&mut self.color, &self.color_layout, "grass-clump-color", "clump material"),
            Geometry::Blades => (&mut self.blade_color, &self.blade_layout, "grass-hybrid-color", "hybrid material"),
        };
        let (device, layout, source) = (device.clone(), layout.clone(), self.clump_source);
        poll(slot, jobs, PipelineJobKey::new(family, 0, hash_config(&(format, samples, legacy_fog))), label, move ||
            build_pipeline(&device, source, &layout, geometry, Pass::Color, format, samples, legacy_fog, false))
    }

    /// Request the materials in use for another scene target; `prepare` finds them by
    /// their job key after `reset_pipelines`.
    pub(super) fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
        format: wgpu::TextureFormat, samples: u32, legacy_fog: bool,
    ) {
        if matches!(self.color, Slot::Ready(_)) {
            let current = std::mem::replace(&mut self.color, Slot::Pending);
            self.poll_color(jobs, device, Geometry::Clumps, format, samples, legacy_fog);
            self.color = current;
        }
        if matches!(self.blade_color, Slot::Ready(_)) {
            let current = std::mem::replace(&mut self.blade_color, Slot::Pending);
            self.poll_color(jobs, device, Geometry::Blades, format, samples, legacy_fog);
            self.blade_color = current;
        }
    }

    /// None while the pipelines are not there: no grass is drawn yet.
    pub(super) fn prepare(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue, frame: &ClumpFrame<'_>,
    ) -> Option<(PreparedClumps, GrassDrawStats)> {
        let (format, samples, legacy_fog) = (frame.format, frame.samples, frame.legacy_fog);
        let source = self.clump_source;
        let ready = self.poll_color(jobs, device, Geometry::Clumps, format, samples, legacy_fog);
        let key = PipelineJobKey::new("grass-clump-shadow", 0, 0);
        let (job_device, layout) = (device.clone(), self.shadow_layout.clone());
        poll(&mut self.shadow, jobs, key, "clump shadow", move ||
            build_pipeline(&job_device, source, &layout, Geometry::Clumps, Pass::Shadow, format, samples, false, false));
        if let Some(debris) = &mut self.debris {
            debris.set_amount(frame.debris);
            debris.ensure_pipelines(jobs, device, format, samples, legacy_fog);
        }
        if !ready { return None; }
        self.ensure_burning(jobs, device, Geometry::Clumps, frame);

        let (delta, wind) = self.step_wind(device, queue, frame);
        let prepared = self.select(device, queue, frame, wind.strength);
        if let Some(debris) = &mut self.debris {
            let follow = frame.player.unwrap_or(frame.camera);
            let roots = DebrisRoots { map: frame.map, follow };
            let window = window_uniform(self.wind.field.as_ref());
            debris.prepare(queue, roots, window, wind, delta);
        }
        Some(prepared)
    }

    /// Pipelines with the burn field, once the plain ones are there: before the first fire.
    fn ensure_burning(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, geometry: Geometry, frame: &ClumpFrame<'_>) {
        self.burning.active = frame.burn.is_some_and(|burn| burn[2] > 0.0);
        if frame.burn.is_none() { return; }
        let source = self.clump_source;
        let slots = &mut self.burning;
        let (color, shadow, layouts, names, labels) = match geometry {
            Geometry::Clumps => (&mut slots.color, &mut slots.shadow, [&self.color_layout, &self.shadow_layout],
                ["grass-clump-burn", "grass-clump-burn-shadow"], ["burning clumps", "burning clump shadow"]),
            Geometry::Blades => (&mut slots.blade_color, &mut slots.blade_shadow, [&self.blade_layout, &self.blade_shadow_layout],
                ["grass-hybrid-burn", "grass-hybrid-burn-shadow"], ["burning hybrid", "burning hybrid shadow"]),
        };
        let (format, samples, legacy_fog) = (frame.format, frame.samples, frame.legacy_fog);
        let (job_device, layout) = (device.clone(), layouts[0].clone());
        poll(color, jobs, PipelineJobKey::new(names[0], 0, hash_config(&(format, samples, legacy_fog))), labels[0], move ||
            build_pipeline(&job_device, source, &layout, geometry, Pass::Color, format, samples, legacy_fog, true));
        let (job_device, layout) = (device.clone(), layouts[1].clone());
        poll(shadow, jobs, PipelineJobKey::new(names[1], 0, 0), labels[1], move ||
            build_pipeline(&job_device, source, &layout, geometry, Pass::Shadow, format, samples, false, true));
    }

    /// Hybrid frame: the flying grass and the material's uniform; the blades themselves
    /// are the caller's. False while the pipelines are not there.
    pub(super) fn prepare_blades(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue, frame: &ClumpFrame<'_>,
    ) -> bool {
        let (format, samples, legacy_fog, source) = (frame.format, frame.samples, frame.legacy_fog, self.clump_source);
        let ready = self.poll_color(jobs, device, Geometry::Blades, format, samples, legacy_fog);
        let key = PipelineJobKey::new("grass-hybrid-shadow", 0, 0);
        let (job_device, layout) = (device.clone(), self.blade_shadow_layout.clone());
        poll(&mut self.blade_shadow, jobs, key, "hybrid shadow", move ||
            build_pipeline(&job_device, source, &layout, Geometry::Blades, Pass::Shadow, format, samples, false, false));
        if let Some(debris) = &mut self.debris {
            debris.set_amount(frame.debris);
            debris.ensure_pipelines(jobs, device, format, samples, legacy_fog);
        }
        if !ready { return false; }
        self.ensure_burning(jobs, device, Geometry::Blades, frame);

        // No wind area: Godot's own wind and player contact move the blades.
        let (_, delta, wind) = self.advance_air(frame);
        self.write_uniform(queue, [0.0; 4], wind, frame);
        if let Some(debris) = &mut self.debris {
            let follow = frame.player.unwrap_or(frame.camera);
            debris.prepare(queue, DebrisRoots { map: frame.map, follow }, [0.0; 4], wind, delta as f32);
        }
        true
    }

    /// The presented time, the step to it and the weather wind. A seek restarts the air.
    fn advance_air(&mut self, frame: &ClumpFrame<'_>) -> (f64, f64, ClumpWind) {
        let area = &mut self.wind;
        let now = frame.server_time_ms.map_or(f64::from(frame.frame_time), |ms| f64::from(ms) * 0.001);
        // The presented clock may step back a little (snapshot correction): hold still.
        let now = area.last_time.filter(|last| (0.0..0.25).contains(&(last - now))).unwrap_or(now);
        let delta = area.last_time.replace(now).map_or(0.0, |last| now - last);
        if delta < 0.0 || delta > MAX_STEP_SECONDS {
            if let Some(field) = &mut area.field { field.invalidate(); }
            if let Some(debris) = &mut self.debris { debris.clear(); }
        }
        let delta = if (0.0..=MAX_STEP_SECONDS).contains(&delta) { delta } else { 0.0 };
        let strength = frame.strength.clamp(0.0, MAX_WIND_STRENGTH);
        for axis in 0..2 {
            area.pan[axis] = (area.pan[axis] + frame.heading[axis] * strength * WIND_PAN_PER_SECOND * delta as f32).rem_euclid(1.0);
        }
        let speed_cm = frame.strength.max(0.0) * crate::ocean::AtmosphericWind::default().speed * CM_PER_UNIT;
        (now, delta, ClumpWind { heading: frame.heading, strength, speed_cm, pan: area.pan })
    }

    /// `ClumpUniform`.
    fn write_uniform(&self, queue: &wgpu::Queue, window: [f32; 4], wind: ClumpWind, frame: &ClumpFrame<'_>) {
        let scale = quality_scale(frame.quality);
        let uniform = [
            window,
            [wind.heading[0], wind.heading[1], wind.strength, 0.0],
            [wind.pan[0], wind.pan[1], 0.0, 0.0],
            [1.0 / (THIN_METRES * scale), MAX_SPREAD, 1.0 / scale, 0.0],
            [HYBRID_SIZE[0], HYBRID_SIZE[1], 1.0 / HYBRID_SIZE[0], 0.0],
            frame.burn.unwrap_or_default(),
        ];
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&uniform));
    }

    /// Advance the wind area around the followed body and write the clump uniform.
    /// Returns the frame's time step and wind.
    fn step_wind(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &ClumpFrame<'_>) -> (f32, ClumpWind) {
        let (now, delta, wind) = self.advance_air(frame);
        let area = &mut self.wind;
        if area.field.is_none() && !area.failed {
            let [painter, density, amplitude] = &self.simulation;
            match jka_ninja::GrassField::new(device, queue, [painter, density, amplitude]) {
                Ok(field) => {
                    self.group = material_group(device, &self.material_layout, &self.globals, &self.uniform,
                        &self.wrap, &self.clamp, &self.material, field.view(), &self.burn_field);
                    if let Some(debris) = &mut self.debris { debris.set_field(device, field.view(), &self.material[4]); }
                    area.field = Some(field);
                }
                Err(error) => {
                    log::warn!("[NINJA GRASS] interactive wind unavailable ({error})");
                    area.failed = true;
                }
            }
        }
        if let Some(field) = &mut area.field {
            let follow = frame.player.unwrap_or(frame.camera);
            let snap = |v: f32| (v * CM_PER_UNIT / WINDOW_QUANTUM_CM).round() * WINDOW_QUANTUM_CM;
            area.tracks.clear();
            // In the air a player leaves the history, so a landing starts without a stroke
            // from the last step: a bunny hop does not touch the grass.
            area.history.update(frame.actors.iter().filter(|actor| actor.grounded).copied());
            let (low, high) = (follow.y - FIELD_HALF_HEIGHT, follow.y + FIELD_HALF_HEIGHT);
            // One stroke as wide as the feet per player, moved by the body. (Upstream tracks every
            // bone: turning or gesturing on the spot would flatten the grass.)
            for track in area.history.tracks() {
                let current = track.current;
                if current.kind != ActorKind::Player || current.maxs_map[2] < low || current.mins_map[2] > high { continue; }
                if area.tracks.len() >= jka_ninja::GRASS_MAX_TRACKS { break; }
                let cm = |p: [f32; 3]| p.map(|v| v * CM_PER_UNIT);
                area.tracks.push(jka_ninja::WakeTrack {
                    actor_id: current.id, slot: 0, continuity: current.continuity, time_ms: current.time_ms,
                    origin_cm: cm(current.origin_map), previous_cm: track.previous.map(|p| cm(p.origin_map)),
                    source: jka_ninja::WakeTrackSource::Skeletal {
                        parent_distance_cm: TRAMPLE_WIDTH * CM_PER_UNIT,
                    },
                });
            }
            area.bursts.clear();
            if let Some(now) = frame.server_time_ms {
                area.bursts.extend(frame.impacts.iter()
                    .filter(|impact| (0..BURST_MS).contains(&now.saturating_sub(impact.time_ms)))
                    .take(jka_ninja::GRASS_MAX_BURSTS)
                    .map(|impact| {
                        let p = impact.position();
                        jka_ninja::GrassBurst {
                            position_cm: [p.x * CM_PER_UNIT, -p.z * CM_PER_UNIT, p.y * CM_PER_UNIT],
                            radius_cm: impact.radius() * CM_PER_UNIT,
                            strength: impact.strength(),
                            age_seconds: (now - impact.time_ms) as f32 * 0.001,
                        }
                    }));
            }
            let step = jka_ninja::GrassFieldFrame {
                centre_cm: [snap(follow.x), snap(-follow.z)],
                tracks: &area.tracks, bursts: &area.bursts,
                time: now as f32, delta,
            };
            if let Err(error) = field.step(device, queue, &step) {
                log::warn!("[NINJA GRASS] interactive wind stopped ({error})");
                field.invalidate();
                area.field = None;
                area.failed = true;
            }
        }
        self.write_uniform(queue, window_uniform(self.wind.field.as_ref()), wind, frame);
        (delta as f32, wind)
    }

    /// Visible tiles by LOD, distance band, storage chunk and tile.
    fn select(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &ClumpFrame<'_>, wind: f32,
    ) -> (PreparedClumps, GrassDrawStats) {
        /// After the bands of every LOD: the shadow casters.
        const SHADOW: usize = LODS * BANDS;
        let quality = quality_scale(frame.quality);
        let map = frame.map;
        let mut stats = GrassDrawStats::default();
        let frustum = ClipFrustum::new(frame.view_proj);
        let [window_x, window_y, inverse_extent, window_valid] = window_uniform(self.wind.field.as_ref());
        let rest_reach = self.mesh.reach + WIND_BEND * wind;
        // Buckets in draw order: LOD and band, storage chunk, tile.
        let chunks = map.instance_chunks.len();
        let buckets = &mut self.buckets;
        buckets.iter_mut().for_each(Vec::clear);
        buckets.resize_with((SHADOW + 1) * chunks * TILES, Vec::new);
        let patches = &mut self.patches;
        patches.clear();
        map.visit_visible(frame.camera, frame.view_proj, frame.pvs_cluster, FADE_METRES.1 / METRES_PER_UNIT, &mut stats,
            |_, index, distance| patches.push((distance, index)));
        if frame.front_to_back { patches.sort_unstable_by(|a, b| a.0.total_cmp(&b.0)); }
        for &(distance, index) in patches.iter() {
            let (patch, bounds) = (&map.patches[index], &map.bounds[index]);
            let Some(clumps) = &patch.clumps else { continue };
            let metres = distance * METRES_PER_UNIT;
            let near = metres / (clumps.scale * quality); // distance in clump sizes
            let mut share = 1.0 - smoothstep(FADE_METRES.0, FADE_METRES.1, metres);
            let spread = (near / THIN_METRES).clamp(1.0, MAX_SPREAD);
            share /= spread * spread;
            // Records are seed-sorted, so a prefix is an even sample of the patch.
            let count = clumps.records.len();
            let kept = ((count as f32 * share).ceil() as usize).min(count);
            if kept == 0 || share <= 0.0 { stats.lod_empty += 1; continue; }
            stats.patches_visible += 1;
            // Records from `starts[n]` on are drawn with LOD n or finer.
            let mut starts = [0; LODS];
            for lod in (0..LODS - 1).rev() {
                let (from, to) = LOD_METRES[lod];
                starts[lod] = ((kept as f32 * smoothstep(from, to, near)).round() as usize).max(starts[lod + 1]);
            }
            let casting = (kept as f32 * smoothstep(SHADOW_METRES.0, SHADOW_METRES.1, metres / clumps.scale)).round() as usize;

            // The view planes through this patch, in the units its records are stored in.
            let window_gap = [bounds.center.x * CM_PER_UNIT - window_x, -bounds.center.z * CM_PER_UNIT - window_y]
                .map(|v| (v * inverse_extent - 0.5).abs() - 0.5);
            let in_window = window_valid > 0.5
                && window_gap[0].max(window_gap[1]) < bounds.radius * CM_PER_UNIT * inverse_extent;
            let reach = clumps.height * (rest_reach * spread + if in_window { FLUID_BEND } else { 0.0 }) + clumps.step.max_element();
            let mut planes = [Vec4::ZERO; 6];
            let mut cutting = 0;
            for plane in frustum.cutting(bounds.center, bounds.radius) {
                let normal = plane.truncate();
                planes[cutting] = (normal * clumps.step).extend(normal.dot(clumps.origin) + plane.w + reach);
                cutting += 1;
            }
            let planes = &planes[..cutting];

            let slot = |slot: usize| (slot * chunks + patch.chunk as usize) * TILES;
            let mut end = kept;
            for lod in 0..LODS {
                let range = starts[lod]..std::mem::replace(&mut end, starts[lod]);
                let from = if lod == 0 { 0.0 } else { LOD_METRES[lod - 1].0 };
                let to = LOD_METRES.get(lod).map_or(FADE_METRES.1, |span| span.1);
                let band = if frame.front_to_back {
                    (((near - from) / (to - from) * BANDS as f32).max(0.0) as usize).min(BANDS - 1)
                } else { 0 };
                let shown = slot(lod * BANDS + band);
                for index in range {
                    let [x, y, z, tile] = clumps.records[index];
                    if usize::from(tile) >= TILES { continue; }
                    let root = Vec4::new(f32::from(x), f32::from(y), f32::from(z), 1.0);
                    if planes.iter().all(|plane| plane.dot(root) >= 0.0) {
                        let tile = if lod >= SHARED_LOD { self.mesh.shared_tile } else { usize::from(tile) };
                        buckets[shown + tile].push(patch.instances.start + index as u32);
                    }
                }
            }
            for index in casting..kept {
                let tile = usize::from(clumps.records[index][3]);
                if tile < TILES { buckets[slot(SHADOW) + tile].push(patch.instances.start + index as u32); }
            }
        }
        let visible = &mut self.selected;
        visible.clear();
        let mut draws = Vec::new();
        for (bucket, instances) in buckets.iter().enumerate().filter(|(_, instances)| !instances.is_empty()) {
            let (slot, chunk, tile) = (bucket / (chunks * TILES), bucket / TILES % chunks, bucket % TILES);
            let shadow = slot == SHADOW;
            let mesh = if shadow { SHADOW_MESH } else { LOD_MESH[slot / BANDS] };
            let triangles = self.mesh.ranges[mesh][tile].len() as u64 / 3;
            if triangles == 0 { continue; }
            let first = visible.len() as u32;
            let count = instances.len() as u64;
            visible.extend_from_slice(instances);
            draws.push(ClumpDraw { chunk: chunk as u32, mesh: mesh as u8, tile: tile as u8, shadow, instances: first..visible.len() as u32 });
            if shadow { continue; }
            stats.draw_calls += 1;
            stats.triangles += count * triangles;
            *match mesh { 0 => &mut stats.high_blades, 1 => &mut stats.mid_blades, _ => &mut stats.low_blades } += count;
        }
        stats.submit_calls = stats.draw_calls;
        if visible.len() as u32 > self.visible_capacity {
            self.visible_capacity = (visible.len() as u32).next_power_of_two();
            self.visible = visible_buffer(device, self.visible_capacity);
        }
        if !visible.is_empty() { queue.write_buffer(&self.visible, 0, bytemuck::cast_slice(visible)); }
        (PreparedClumps { draws }, stats)
    }

    pub(super) fn encode(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(debris) = &mut self.debris { debris.dispatch(encoder); }
    }

    fn draw_ranges(&self, pass: &mut wgpu::RenderPass<'_>, map: &GrassMapGpu, prepared: &PreparedClumps, shadow: bool) {
        if prepared.draws.is_empty() { return; }
        pass.set_vertex_buffer(0, self.mesh.vertices.slice(..));
        pass.set_vertex_buffer(1, self.visible.slice(..));
        pass.set_vertex_buffer(2, self.mesh.blade_roots.slice(..));
        pass.set_index_buffer(self.mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
        let mut bound = None;
        // Near detail first (bucket order), for early depth rejection.
        for draw in prepared.draws.iter().filter(|draw| draw.shadow == shadow) {
            if bound != Some(draw.chunk) {
                bound = Some(draw.chunk);
                pass.set_bind_group(2, &map.instance_chunks[draw.chunk as usize].bind_group, &[]);
            }
            pass.draw_indexed(self.mesh.ranges[usize::from(draw.mesh)][usize::from(draw.tile)].clone(), 0, draw.instances.clone());
        }
    }

    pub(super) fn draw(
        &self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup,
        map: &GrassMapGpu, prepared: &PreparedClumps,
    ) {
        let Some(pipeline) = self.burning.choose(&self.burning.color, &self.color) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_bind_group(3, receiver, &[]);
        self.draw_ranges(pass, map, prepared, false);
        if let Some(debris) = &self.debris { debris.draw(pass, camera, receiver); }
    }

    /// Nearest clumps only, on screen or not, with SM_Grass's lowest mesh.
    pub(super) fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, caster: &wgpu::BindGroup, map: &GrassMapGpu, prepared: &PreparedClumps) {
        let Some(pipeline) = self.burning.choose(&self.burning.shadow, &self.shadow) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, caster, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        self.draw_ranges(pass, map, prepared, true);
    }

    pub(super) fn ensure_wireframe(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) {
        let key = PipelineJobKey::new("grass-clump-wire", 0, hash_config(&(format, samples)));
        let device = device.clone();
        let (layout, source) = (self.color_layout.clone(), self.clump_source);
        poll(&mut self.wire, jobs, key, "clump wireframe", move ||
            build_pipeline(&device, source, &layout, Geometry::Clumps, Pass::Wire, format, samples, false, false));
    }

    pub(super) fn draw_wireframe(
        &self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup,
        map: &GrassMapGpu, prepared: &PreparedClumps,
    ) {
        let Slot::Ready(pipeline) = &self.wire else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_bind_group(3, receiver, &[]);
        self.draw_ranges(pass, map, prepared, false);
    }

    /// Bind everything of a Hybrid draw but the blade meshes. False: not there yet.
    pub(super) fn bind_blades(
        &self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup, blades: &wgpu::BindGroup, wire: bool,
    ) -> bool {
        let pipeline = if wire {
            match &self.blade_wire { Slot::Ready(pipeline) => Some(pipeline), _ => None }
        } else { self.burning.choose(&self.burning.blade_color, &self.blade_color) };
        let Some(pipeline) = pipeline else { return false };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_bind_group(2, blades, &[]);
        pass.set_bind_group(3, receiver, &[]);
        true
    }

    pub(super) fn bind_blade_shadow(&self, pass: &mut wgpu::RenderPass<'_>, caster: &wgpu::BindGroup, blades: &wgpu::BindGroup) -> bool {
        let Some(pipeline) = self.burning.choose(&self.burning.blade_shadow, &self.blade_shadow) else { return false };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, caster, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_bind_group(2, blades, &[]);
        true
    }

    pub(super) fn draw_debris(&self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup) {
        if let Some(debris) = &self.debris { debris.draw(pass, camera, receiver); }
    }

    pub(super) fn ensure_blade_wireframe(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) {
        let key = PipelineJobKey::new("grass-hybrid-wire", 0, hash_config(&(format, samples)));
        let (device, layout, source) = (device.clone(), self.blade_layout.clone(), self.clump_source);
        poll(&mut self.blade_wire, jobs, key, "hybrid wireframe", move ||
            build_pipeline(&device, source, &layout, Geometry::Blades, Pass::Wire, format, samples, false, false));
    }
}

pub(super) fn quality_scale(quality: u8) -> f32 { QUALITY_SCALE[usize::from(quality.min(MAX_QUALITY))] }

/// `ClumpUniform.window`: min corner (UE cm), inverse extent, valid.
fn window_uniform(field: Option<&jka_ninja::GrassField>) -> [f32; 4] {
    let half = jka_ninja::GRASS_FIELD_EXTENT_CM * 0.5;
    field.and_then(|field| field.centre_cm())
        .map_or([0.0; 4], |[x, y]| [x - half, y - half, 1.0 / jka_ninja::GRASS_FIELD_EXTENT_CM, 1.0])
}

fn visible_buffer(device: &wgpu::Device, capacity: u32) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Ninja grass visible clumps"), size: u64::from(capacity) * 4,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
    })
}

fn material_entries<'a>(
    globals: &'a wgpu::Buffer, uniform: &'a wgpu::Buffer, wrap: &'a wgpu::Sampler, clamp: &'a wgpu::Sampler,
    material: &'a [wgpu::TextureView; 5], field: &'a wgpu::TextureView,
    burn: &'a wgpu::TextureView,
) -> [wgpu::BindGroupEntry<'a>; 11] {
    let view = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
    [
        wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(wrap) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(clamp) },
        view(4, &material[0]), view(5, &material[1]), view(6, &material[2]), view(7, &material[3]), view(8, &material[4]),
        view(9, field), view(10, burn),
    ]
}

#[allow(clippy::too_many_arguments)]
fn material_group(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, globals: &wgpu::Buffer, uniform: &wgpu::Buffer,
    wrap: &wgpu::Sampler, clamp: &wgpu::Sampler, material: &[wgpu::TextureView; 5], field: &wgpu::TextureView,
    burn: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ninja grass clump material"),
        layout,
        entries: &material_entries(globals, uniform, wrap, clamp, material, field, burn),
    })
}
