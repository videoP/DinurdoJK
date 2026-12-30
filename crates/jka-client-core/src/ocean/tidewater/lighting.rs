//! WP10: Tidewater's offscreen caustic splats and underwater lighting maps.
//! No receiver shading is implemented here. The maps are in Tidewater metres.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

// Caustics.js:32-62,159-166; ComputeMips.js:13-22,38-105.
const CAUSTIC_SIZE: [u32; 2] = [512, 256];
const CAUSTIC_MIPS: [u32; 2] = [10, 9];
const CAUSTIC_GRID: [u32; 2] = [436, 218]; // ceil([256,128] * (1 + 2 * 0.35))
const CAUSTIC_STRENGTH: f32 = 0.75;
/// Indices of the fine grid.
const FINE_INDICES: u32 = CAUSTIC_GRID[0] * CAUSTIC_GRID[0] * 6;
/// Two empty DrawIndexedIndirect records (count, instances, first, base, instance): the sort
/// fills the index list from the front for one and from the back for the other.
const SORTED_DRAWS: [u32; 10] = [0, 1, 0, 0, 0, 0, 1, FINE_INDICES, 0, 0];
const WIDE_DRAW: u64 = 20;
// UnderwaterLighting.js:15-16,37-46,112-145.
const MAP_N: u32 = 512;
const MAP_EXTENTS: [f32; 2] = [128.0, 1024.0];
const REACH: f32 = 3.0;
/// Camera travel (m) from the maps' centre that rebakes them without waiting for new waves.
const MAP_RECENTRE_M: f32 = 4.0;
/// The wave field and the sun direction the caustics were drawn for, and whether as noise.
type CausticKey = (u64, [u32; 3], bool);

// Preserve the assembled module's declared dependency layout, as in QUERY.
// The splat VS actually reads only slot 1; the FS reads no resources.
const SPLAT: &[(u32, Kind)] = &[(0, TextureArray), (1, TextureArray), (2, Uniform)];
const SORT: &[(u32, Kind)] = &[(0, TextureArray), (1, TextureArray), (2, Uniform), (3, Storage), (4, Storage)];
const WIDE: &[(u32, Kind)] = &[(0, Texture)];
const CAUSTIC_MIPS_A: &[(u32, Kind)] = &[
    (0, TextureArray), (1, StoreArray), (2, StoreArray), (3, StoreArray), (4, StoreArray), (5, StoreArray),
];
const FINE_MIPS_B: &[(u32, Kind)] = &[
    (0, TextureArray), (1, StoreArray), (2, StoreArray), (3, StoreArray), (4, StoreArray),
];
const BROAD_MIPS_B: &[(u32, Kind)] = &[(0, TextureArray), (1, StoreArray), (2, StoreArray), (3, StoreArray)];
// The bake evaluates waves/mean and detailK; 5-8 are declared dependencies
// of the shared caustics/underwater modules, not extra samples in main.
const LIGHT_MAP: &[(u32, Kind)] = &[
    (0, TextureArray), (1, TextureArray), (2, Uniform), (3, Texture), (4, Uniform),
    (5, Texture), (6, Texture), (7, Uniform), (8, Uniform), (9, Uniform), (10, Store2D), (11, Store2D),
];

struct Splat {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// `sources` are the module with the vertex stage and the one with the fragment stage.
fn splat(device: &wgpu::Device, group0: &wgpu::BindGroupLayout, label: &'static str, sources: [&str; 2], table: &[(u32, Kind)],
    format: wgpu::TextureFormat, write_mask: wgpu::ColorWrites) -> Result<Splat, String> {
    use crate::slang_runtime::Stage;
    let ids: Vec<u32> = table.iter().map(|entry| entry.0).collect();
    let groups: &[&[u32]] = &[&GROUP0, &ids];
    let vs = stage(device, sources[0], "vs", Stage::Vertex, groups, (1, 1, 1))?;
    let fs = stage(device, sources[1], "fs", Stage::Fragment, groups, (1, 1, 1))?;
    let layout = group1_layout(device, label, table, wgpu::ShaderStages::VERTEX_FRAGMENT);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label), bind_group_layouts: &[Some(group0), Some(&layout)], immediate_size: 0,
    });
    // Caustics.js:110-117: add both colour and alpha, no depth/culling.
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add,
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label), layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState {
            module: &fs, entry_point: Some("fs"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask,
            })],
        }),
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
        depth_stencil: None, multisample: Default::default(), multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    });
    Ok(Splat { pipeline, layout })
}

pub(super) struct LightingPipelines {
    splats: [[Splat; 2]; 2],
    /// The steep part of Fine1: sorts its triangles, draws the wide ones at half size, adds them.
    sort: Kernel,
    wide: Splat,
    add_wide: Splat,
    mips_a: [Kernel; 2],
    mips_b: [Kernel; 2],
    maps: [Kernel; 2],
    /// Halves the fish shadow map (`fish_shadow.rs`).
    fish_mip: wgpu::RenderPipeline,
}

impl LightingPipelines {
    pub(super) fn fish_mip(&self) -> &wgpu::RenderPipeline { &self.fish_mip }
    pub(super) fn build(device: &wgpu::Device, group0: &wgpu::BindGroupLayout) -> Result<Self, String> {
        // Isolate optional pipeline validation from the parent's mandatory scope.
        // Always pop this scope, even if the Slang compiler returns Err.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = Self::build_inner(device, group0);
        let validation = futures_lite::future::block_on(scope.pop());
        match (result, validation) {
            (Err(error), _) => Err(error),
            (Ok(_), Some(error)) => Err(error.to_string()),
            (Ok(p), None) => Ok(p),
        }
    }

    fn build_inner(device: &wgpu::Device, group0: &wgpu::BindGroupLayout) -> Result<Self, String> {
        let rgba = wgpu::TextureFormat::Rgba16Float;
        let s = |label, src| splat(device, group0, label, [src; 2], SPLAT, rgba, wgpu::ColorWrites::ALL);
        let k = |label, src, table, workgroup| kernel(device, group0, label, src, table, workgroup);
        Ok(Self {
            splats: [
                [s("Tidewater caustics Fine0", source!("Caustics__causticsFine0"))?, s("Tidewater caustics Fine1", source!("Caustics__causticsFine1"))?],
                [s("Tidewater caustics Broad0", source!("Caustics__causticsBroad0"))?, s("Tidewater caustics Broad1", source!("Caustics__causticsBroad1"))?],
            ],
            sort: k("Tidewater caustics Fine1 sort", source!("Caustics__causticsFine1_sort"), SORT, (8, 8, 1))?,
            // Fine0's fragment stage is Fine1's, written to red.
            wide: splat(device, group0, "Tidewater caustics Fine1 wide", [source!("Caustics__causticsFine1"), source!("Caustics__causticsFine0")],
                SPLAT, wgpu::TextureFormat::R16Float, wgpu::ColorWrites::RED)?,
            add_wide: splat(device, group0, "Tidewater caustics Fine1 add wide", [source!("Caustics__causticsFine1_wide"); 2],
                WIDE, rgba, wgpu::ColorWrites::GREEN)?,
            mips_a: [
                k("Tidewater fine caustics mips A", source!("Caustics__causticsFine_mips_A"), CAUSTIC_MIPS_A, (16, 16, 1))?,
                k("Tidewater broad caustics mips A", source!("Caustics__causticsBroad_mips_A"), CAUSTIC_MIPS_A, (16, 16, 1))?,
            ],
            mips_b: [
                k("Tidewater fine caustics mips B", source!("Caustics__causticsFine_mips_B"), FINE_MIPS_B, (16, 16, 1))?,
                k("Tidewater broad caustics mips B", source!("Caustics__causticsBroad_mips_B"), BROAD_MIPS_B, (8, 8, 1))?,
            ],
            maps: [
                k("Tidewater underwater light map 0", source!("UnderwaterLighting__Underwater_Light_Map_0"), LIGHT_MAP, (8, 8, 1))?,
                k("Tidewater underwater light map 1", source!("UnderwaterLighting__Underwater_Light_Map_1"), LIGHT_MAP, (8, 8, 1))?,
            ],
            fish_mip: mip_pipeline(device, "Tidewater fish shadow mip", fish_shadow::FORMAT)?,
        })
    }
}

// Unlike mip_texture's one-layer case, ComputeMips expects D2Array storage
// AND sampled source views. Raster and receiver views must still be D2.
struct CausticTexture {
    sampled: wgpu::TextureView,
    render: wgpu::TextureView,
    mips: Vec<wgpu::TextureView>,
}

fn caustic_texture(device: &wgpu::Device, label: &str, size: u32, mips: u32) -> CausticTexture {
    use wgpu::TextureUsages as U;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label), size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        mip_level_count: mips, sample_count: 1, dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: U::RENDER_ATTACHMENT | U::STORAGE_BINDING | U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST,
        view_formats: &[],
    });
    let sampled = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2), usage: Some(U::TEXTURE_BINDING), ..Default::default()
    });
    let render = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2), mip_level_count: Some(1), usage: Some(U::RENDER_ATTACHMENT), ..Default::default()
    });
    let mips = (0..mips).map(|level| texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array), base_mip_level: level,
        mip_level_count: Some(1), array_layer_count: Some(1),
        // No RENDER_ATTACHMENT on these D2Array views.
        usage: Some(U::TEXTURE_BINDING | U::STORAGE_BINDING), ..Default::default()
    })).collect();
    CausticTexture { sampled, render, mips }
}

// Caustics.js:50-62, exactly the expanded-grid triangle order.
fn caustic_indices(grid: u32) -> Vec<u32> {
    let row = grid + 1;
    let mut indices = Vec::with_capacity((grid * grid * 6) as usize);
    for y in 0..grid {
        for x in 0..grid {
            let a = y * row + x;
            indices.extend_from_slice(&[a, a + 1, a + row, a + row, a + 1, a + row + 1]);
        }
    }
    indices
}

/// r_tidewaterDiveLamp (`renderer/dive_lamp.rs`), the lamps in use first. The renderer sets positions and
/// ranges in map units; the receivers get metres from the water plane.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct DiveLampParams {
    /// Position, range (0 = off).
    pub position: [[f32; 4]; 4],
    /// Beam direction, outer cone cosine.
    pub direction: [[f32; 4]; 4],
    /// Linear RGB, inner cone cosine.
    pub color: [[f32; 4]; 4],
}
impl DiveLampParams {
    pub fn is_dark(&self) -> bool { self.position[0][3] <= 0.0 }
    /// Positions from `origin` (map units), and ranges, in metres.
    pub(in crate::ocean) fn in_metres(mut self, origin: Vec3) -> Self {
        for lamp in &mut self.position {
            *lamp = [lamp[0] - origin.x, lamp[1] - origin.y, lamp[2] - origin.z, lamp[3]].map(|v| v / OCEAN_UNITS_PER_METER);
        }
        self
    }
}

/// Runtime dynamic lights (sabers, shots, effects) for the corals and the fish, the lights in use first. The BSP
/// and the models have their own light lists. Map units from the renderer, metres in the receivers.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ReefLightParams {
    /// Position, radius (0 = off).
    pub position: [[f32; 4]; ReefLightParams::MAX],
    /// Linear RGB with the intensity applied, radial exponent (0 = the world's default falloff).
    pub color: [[f32; 4]; ReefLightParams::MAX],
}
impl ReefLightParams {
    pub const MAX: usize = 8;
    fn in_metres(mut self, plane: f32) -> Self {
        for light in &mut self.position {
            light[1] -= plane;
            *light = light.map(|v| v / OCEAN_UNITS_PER_METER);
        }
        self
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TidewaterHookParams {
    pub plane: [f32; 4],
    pub sun_dir: [f32; 4],
    pub absorption: [f32; 4],
    pub scattering: [f32; 4],
    pub bounds: [f32; 4],
    pub flags: [f32; 4], // bounded, r_tidewaterDepthDarkening
    pub map_origins: [f32; 4],
    pub map_reach: [f32; 4],
    pub sea_detail: [f32; 8],
    pub caustics: [f32; 4],
    pub wind_time: [f32; 4], // direction.xy, speed, time
    pub lamps: DiveLampParams,
    pub fish: fish_shadow::FishShadowWindow,
    pub coral: fish_shadow::FishShadowWindow,
    /// Last: only the reef receiver declares it (TW_HOST_LIGHTS).
    pub lights: ReefLightParams,
}
const _: () = assert!(std::mem::size_of::<TidewaterHookParams>() == 704);

/// Borrowed receiver resources; generation changes only on resource replacement.
pub struct TidewaterLighting<'a> {
    pub waves0: &'a wgpu::TextureView,
    pub level0: &'a wgpu::TextureView,
    pub waves1: &'a wgpu::TextureView,
    pub level1: &'a wgpu::TextureView,
    pub sea_detail_noise: &'a wgpu::TextureView,
    pub caustics_fine: &'a wgpu::TextureView,
    pub caustics_broad: &'a wgpu::TextureView,
    pub fish_shadow: &'a wgpu::TextureView,
    /// None until corals first cast shadows.
    pub coral_shadow: Option<&'a wgpu::TextureView>,
    pub hook_params: &'a wgpu::Buffer,
    generation: u64,
}
impl TidewaterLighting<'_> {
    pub fn generation(&self) -> u64 { self.generation }
}

fn next_generation() -> u64 {
    static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

pub(super) struct LightingResources {
    caustics: [CausticTexture; 2],
    /// r_waterCausticsNoise, made on first use. The inner None: it failed.
    noise: Option<Option<caustic_noise::CausticNoise>>,
    indices: [wgpu::Buffer; 2],
    splat_groups: [[wgpu::BindGroup; 2]; 2],
    /// Fine1's sorted index list and its two draws, reset from `sort_reset`.
    sorted: wgpu::Buffer,
    sorted_draws: wgpu::Buffer,
    sort_reset: wgpu::Buffer,
    sort_group: wgpu::BindGroup,
    wide: wgpu::TextureView,
    wide_group: wgpu::BindGroup,
    mips_a: [wgpu::BindGroup; 2],
    mips_b: [wgpu::BindGroup; 2],
    // [near/far][waves/level]
    maps: [[MipTexture; 2]; 2],
    map_groups: [wgpu::BindGroup; 2],
    fish_shadow: fish_shadow::ShadowMap,
    /// Made when corals first cast shadows, with the picture it holds.
    coral_shadow: Option<fish_shadow::CoralMap>,
    caustics_params: wgpu::Buffer,
    map_params: wgpu::Buffer,
    // Kept alive for the bake's declared dependency (not the post block).
    _underwater_params: wgpu::Buffer,
    receiver: wgpu::Buffer,
    generation: u64,
    ready: bool,
    /// Encoded for the current prepared view (WP13 post reads the producers
    /// directly; `ready` stays set across frames for the variant key).
    fresh: bool,
    /// What the caustics and the maps were last drawn for.
    caustic_key: Option<CausticKey>,
    map_key: Option<(CausticKey, [u32; 3], [u32; 3])>,
    /// The camera (x, z) and the windows' corners of the last bake.
    map_centre: [f32; 2],
    map_origin: [[f32; 2]; 2],
}

impl LightingResources {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(device: &wgpu::Device, p: &LightingPipelines, displacement: &MipTexture, derivatives: &MipTexture,
        ocean: &wgpu::Buffer, sea_noise: &wgpu::TextureView, sea_detail: &wgpu::Buffer) -> Self {
        use wgpu::BindingResource::TextureView as V;
        use wgpu::BufferUsages as U;
        let init = |label, contents: &[u8]| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label), contents, usage: U::UNIFORM | U::COPY_DST,
        });
        let caustics = std::array::from_fn(|i| caustic_texture(device, ["Tidewater causticsFine", "Tidewater causticsBroad"][i], CAUSTIC_SIZE[i], CAUSTIC_MIPS[i]));
        let indices = std::array::from_fn(|i| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(["Tidewater causticsFine indices", "Tidewater causticsBroad indices"][i]),
            contents: bytemuck::cast_slice(&caustic_indices(CAUSTIC_GRID[i])), usage: U::INDEX | U::COPY_DST,
        }));
        let splat_groups = std::array::from_fn(|i| std::array::from_fn(|j| group(device, "Tidewater caustic splat", &p.splats[i][j].layout,
            &[V(&displacement.sampled), V(&derivatives.sampled), ocean.as_entire_binding()])));
        let sorted = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Tidewater caustics Fine1 sorted"), size: u64::from(FINE_INDICES) * 4,
            usage: U::INDEX | U::STORAGE, mapped_at_creation: false,
        });
        let draws = |label, usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label), contents: bytemuck::cast_slice(&SORTED_DRAWS), usage,
        });
        let sorted_draws = draws("Tidewater caustics Fine1 draws", U::INDIRECT | U::STORAGE | U::COPY_DST);
        let sort_reset = draws("Tidewater caustics Fine1 draws reset", U::COPY_SRC);
        let sort_group = group(device, "Tidewater caustics Fine1 sort", &p.sort.layout, &[V(&displacement.sampled), V(&derivatives.sampled),
            ocean.as_entire_binding(), sorted.as_entire_binding(), sorted_draws.as_entire_binding()]);
        let wide = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tidewater caustics Fine1 wide"),
            size: wgpu::Extent3d { width: CAUSTIC_SIZE[0] / 2, height: CAUSTIC_SIZE[0] / 2, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default());
        let wide_group = group(device, "Tidewater caustics Fine1 wide", &p.add_wide.layout, &[V(&wide)]);
        let mips_a = std::array::from_fn(|i| {
            let views: Vec<_> = caustics[i].mips[..6].iter().map(V).collect();
            group(device, "Tidewater caustic mips A", &p.mips_a[i].layout, &views)
        });
        let mips_b = std::array::from_fn(|i| {
            let views: Vec<_> = caustics[i].mips[5..].iter().map(V).collect();
            group(device, "Tidewater caustic mips B", &p.mips_b[i].layout, &views)
        });
        let maps = std::array::from_fn(|i| std::array::from_fn(|j| mip_texture(device,
            [["Tidewater uwWaves0", "Tidewater uwLevel0"], ["Tidewater uwWaves1", "Tidewater uwLevel1"]][i][j], MAP_N, 1, 1, false)));
        // UniformBlock padding and offsets: SPEC.md:556-560,781-785,810-817.
        let caustics_params = init("Tidewater caustics params", bytemuck::cast_slice(&[CAUSTIC_STRENGTH, 0.0, 0.0, 0.0]));
        let underwater_params = init("Tidewater lighting reach", bytemuck::cast_slice(&[REACH, 0.0, 0.0, 0.0]));
        let map_params = init("Tidewater light map params", bytemuck::cast_slice(&[0.0, 0.0, 0.0, 0.0, REACH, 0.0, 0.0, 0.0]));
        let receiver = init("Tidewater receiver", bytemuck::bytes_of(&TidewaterHookParams::zeroed()));
        let map_groups = std::array::from_fn(|i| group(device, "Tidewater underwater light map", &p.maps[i].layout, &[
            V(&displacement.sampled), V(&derivatives.sampled), ocean.as_entire_binding(), V(sea_noise), sea_detail.as_entire_binding(),
            V(&caustics[0].sampled), V(&caustics[1].sampled), caustics_params.as_entire_binding(), underwater_params.as_entire_binding(),
            map_params.as_entire_binding(), V(&maps[i][0].mips[0]), V(&maps[i][1].mips[0]),
        ]));
        // Renderer recreation (including shared sea detail) gets a fresh ID,
        // even across map loads / OceanGpu instances. Not the TAA frame index.
        let generation = next_generation();
        let fish_shadow = fish_shadow::ShadowMap::fish(device, &p.fish_mip);
        Self { fish_shadow, coral_shadow: None, noise: None, caustics, indices, splat_groups, sorted, sorted_draws, sort_reset, sort_group, wide, wide_group, mips_a, mips_b, maps, map_groups, caustics_params,
            map_params, _underwater_params: underwater_params, receiver, generation, ready: false, fresh: false,
            caustic_key: None, map_key: None, map_centre: [0.0; 2], map_origin: [[0.0; 2]; 2] }
    }

    /// Zero the hook block (plane.z 0: receivers take identity) until this
    /// frame's encode rewrites it. `ready` stays set once the producers have
    /// run: the world/model variant key reads availability, and flipping it
    /// between simulate and encode would respecialize every frame.
    pub(super) fn invalidate(&mut self, queue: &wgpu::Queue) {
        self.fresh = false;
        if self.ready { queue.write_buffer(&self.receiver, 0, bytemuck::bytes_of(&TidewaterHookParams::zeroed())); }
    }

    /// Whether r_waterCausticsNoise can draw.
    pub(super) fn prepare_noise(&mut self, device: &wgpu::Device) -> bool {
        self.noise.get_or_insert_with(|| caustic_noise::CausticNoise::new(device)
            .map_err(|error| eprintln!("[TIDEWATER] r_waterCausticsNoise unavailable: {error}")).ok()).is_some()
    }

    /// `noise`: `prepare_noise` said yes. `maps_read`: something samples the caustic maps, else they are not drawn.
    /// `strength` is r_waterCaustics, `caustic_scale` that under the receivers' ice.
    pub(super) fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, p: &LightingPipelines,
        group0: &wgpu::BindGroup, (field, new_field): (u64, bool), spread: bool, noise: bool, frame: &Frame, plane: f32, bounds: [f32; 4], bounded: f32, sea_detail: [f32; 8], maps_read: bool, strength: f32, caustic_scale: f32, depth_darkening: f32, sort: bool, lamps: DiveLampParams, lights: ReefLightParams) {
        // DinurdoJK: the caustics are a function of the wave field and the sun, and the maps of
        // those, the water's colour and their window. Upstream redraws both every frame; here
        // they follow the wave field (r_tidewaterFftRate). With `spread`, in the two frames after it.
        let bits = |v: [f32; 3]| v.map(f32::to_bits);
        let caustic_key = (field, bits(frame.sun_dir), noise);
        let map_key = (caustic_key, bits(frame.water_absorption), bits(frame.water_scattering));
        let hold = spread && new_field && self.ready;
        // Forgotten while unread, so that they are drawn in the first frame that reads them again.
        if !maps_read { self.caustic_key = None; }
        let draw_caustics = maps_read && self.caustic_key != Some(caustic_key) && !(hold && self.caustic_key.is_some());
        // The receivers fade over the maps' windows: a few metres off centre is out of sight.
        let moved = (0..2).any(|a| (frame.camera_pos[[0, 2][a]] - self.map_centre[a]).abs() > MAP_RECENTRE_M);
        let bake_maps = !self.ready || moved
            || self.map_key != Some(map_key) && !hold && !(spread && draw_caustics);
        if draw_caustics {
        self.caustic_key = Some(caustic_key);
        let noise = self.noise.as_ref().and_then(Option::as_ref).filter(|_| noise);
        if let Some(noise) = noise {
            noise.encode(queue, encoder, [&self.caustics[0].render, &self.caustics[1].render], f64::from(frame.time), frame.wind_dir);
        }
        // DinurdoJK: a steep sea stretches the 4 m layer's triangles until each texel is under a
        // hundred faint ones (4 ms). The compute pass drops those off the target and hands the
        // widest to a half-size one.
        if sort && noise.is_none() {
            encoder.copy_buffer_to_buffer(&self.sort_reset, 0, &self.sorted_draws, 0, std::mem::size_of_val(&SORTED_DRAWS) as u64);
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Tidewater caustics Fine1 sort"), timestamp_writes: None,
                });
                pass.set_pipeline(&p.sort.pipeline);
                pass.set_bind_group(0, group0, &[]);
                pass.set_bind_group(1, &self.sort_group, &[]);
                pass.dispatch_workgroups(CAUSTIC_GRID[0].div_ceil(8), CAUSTIC_GRID[0].div_ceil(8), 1);
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Tidewater caustics Fine1 wide"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.wide, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })], ..Default::default()
            });
            pass.set_pipeline(&p.wide.pipeline);
            pass.set_bind_group(0, group0, &[]);
            pass.set_bind_group(1, &self.splat_groups[0][1], &[]);
            pass.set_index_buffer(self.sorted.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed_indirect(&self.sorted_draws, WIDE_DRAW);
        }
        // Caustics.js:124-142,171-180. One clear per scale, two focal depths.
        let splats = if noise.is_some() { 0 } else { 2 };
        for i in 0..splats {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(["Tidewater caustics fine", "Tidewater caustics broad"][i]),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.caustics[i].render, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })], ..Default::default()
            });
            pass.set_index_buffer(self.indices[i].slice(..), wgpu::IndexFormat::Uint32);
            pass.set_bind_group(0, group0, &[]);
            for j in 0..2 {
                pass.set_pipeline(&p.splats[i][j].pipeline);
                pass.set_bind_group(1, &self.splat_groups[i][j], &[]);
                if sort && (i, j) == (0, 1) {
                    pass.set_index_buffer(self.sorted.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed_indirect(&self.sorted_draws, 0);
                    pass.set_pipeline(&p.add_wide.pipeline);
                    pass.set_bind_group(1, &self.wide_group, &[]);
                    pass.draw(0..3, 0..1);
                    continue;
                }
                pass.draw_indexed(0..CAUSTIC_GRID[i] * CAUSTIC_GRID[i] * 6, 0, 0..1);
            }
        }
        // ComputeMips.js:99-105. Separate dispatch usage scopes; disjoint mip views.
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Tidewater caustics mips"), timestamp_writes: None,
            });
            pass.set_bind_group(0, group0, &[]);
            for i in 0..2 {
                pass.set_pipeline(&p.mips_a[i].pipeline);
                pass.set_bind_group(1, &self.mips_a[i], &[]);
                pass.dispatch_workgroups(CAUSTIC_SIZE[i] / 32, CAUSTIC_SIZE[i] / 32, 1);
                pass.set_pipeline(&p.mips_b[i].pipeline);
                pass.set_bind_group(1, &self.mips_b[i], &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
        }
        }
        if bake_maps {
        self.map_key = Some(map_key);
        self.map_centre = [frame.camera_pos[0], frame.camera_pos[2]];
        // UnderwaterLighting.js:195-210. One upload of both origins before both bakes.
        self.map_origin = MAP_EXTENTS.map(|extent| {
            let texel = extent / MAP_N as f32;
            [frame.camera_pos[0], frame.camera_pos[2]].map(|v| (v / texel).floor() * texel - extent / 2.0)
        });
        let origin = self.map_origin;
        queue.write_buffer(&self.map_params, 0, bytemuck::cast_slice(&[
            origin[0][0], origin[0][1], origin[1][0], origin[1][1], REACH, 0.0, 0.0, 0.0,
        ]));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Tidewater underwater lighting maps"), timestamp_writes: None,
            });
            pass.set_bind_group(0, group0, &[]);
            for i in 0..2 {
                pass.set_pipeline(&p.maps[i].pipeline);
                pass.set_bind_group(1, &self.map_groups[i], &[]);
                pass.dispatch_workgroups(MAP_N / 8, MAP_N / 8, 1);
            }
        }
        }
        // The light shafts' strength.
        queue.write_buffer(&self.caustics_params, 0, bytemuck::cast_slice(&[CAUSTIC_STRENGTH * strength, 0.0, 0.0, 0.0]));
        let origin = self.map_origin;
        let vec4 = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
        queue.write_buffer(&self.receiver, 0, bytemuck::bytes_of(&TidewaterHookParams {
            plane: [plane, OCEAN_UNITS_PER_METER, 1.0, frame.frame_index as f32],
            sun_dir: vec4(frame.sun_dir), absorption: vec4(frame.water_absorption), scattering: vec4(frame.water_scattering),
            bounds, flags: [bounded, depth_darkening, 0.0, 0.0],
            map_origins: [origin[0][0], origin[0][1], origin[1][0], origin[1][1]],
            map_reach: [REACH, 0.0, 0.0, 0.0],
            sea_detail, caustics: [CAUSTIC_STRENGTH * caustic_scale, 0.0, 0.0, 0.0],
            wind_time: [frame.wind_dir[0], frame.wind_dir[1], frame.wind_speed, frame.time],
            lamps: lamps.in_metres(Vec3::Y * plane),
            // `show_fish_shadows` fills it in once the map is drawn.
            fish: Zeroable::zeroed(),
            // `show_coral_shadows` likewise.
            coral: Zeroable::zeroed(),
            lights: lights.in_metres(plane),
        }));
        self.ready = true;
        self.fresh = true;
    }

    /// `encode` ran for the current prepared view.
    pub(super) fn is_fresh(&self) -> bool { self.fresh }
    pub(super) fn fish_shadow(&self) -> &fish_shadow::ShadowMap { &self.fish_shadow }
    /// The corals' map for the light shafts; the fish's stands in until there is one (its window is then zero).
    pub(super) fn coral_shadow(&self) -> &wgpu::TextureView {
        self.coral_shadow.as_ref().map_or(&self.fish_shadow.sampled, |held| &held.map.sampled)
    }
    pub(super) fn draw_coral_shadows(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, mip: &wgpu::RenderPipeline,
        id: u64, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        if fish_shadow::CoralMap::hold(&mut self.coral_shadow, device, encoder, mip, fish_shadow::FORMAT, id, draw) {
            // The receivers bind the new map from the next frame.
            self.generation = next_generation();
        }
    }
    pub(super) fn show_coral_shadows(&self, queue: &wgpu::Queue, window: &fish_shadow::FishShadowWindow) {
        queue.write_buffer(&self.receiver, std::mem::offset_of!(TidewaterHookParams, coral) as u64, bytemuck::bytes_of(window));
    }
    pub(super) fn show_fish_shadows(&self, queue: &wgpu::Queue, window: &fish_shadow::FishShadowWindow) {
        queue.write_buffer(&self.receiver, std::mem::offset_of!(TidewaterHookParams, fish) as u64, bytemuck::bytes_of(window));
    }

    // WP13 consumes the original producer buffers, not the packed receiver ABI.
    pub(super) fn post_caustics(&self) -> Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::Buffer)> {
        self.fresh.then_some((&self.caustics[0].sampled, &self.caustics[1].sampled, &self.caustics_params))
    }

    pub(super) fn accessor<'a>(&'a self, sea_detail_noise: &'a wgpu::TextureView) -> Option<TidewaterLighting<'a>> {
        self.ready.then_some(TidewaterLighting {
            waves0: &self.maps[0][0].sampled, level0: &self.maps[0][1].sampled,
            waves1: &self.maps[1][0].sampled, level1: &self.maps[1][1].sampled,
            sea_detail_noise,
            caustics_fine: &self.caustics[0].sampled, caustics_broad: &self.caustics[1].sampled,
            fish_shadow: &self.fish_shadow.sampled,
            coral_shadow: self.coral_shadow.as_ref().map(|held| &held.map.sampled),
            hook_params: &self.receiver, generation: self.generation,
        })
    }
}
