//! WP10: Tidewater's offscreen caustic splats and underwater lighting maps.
//! No receiver shading is implemented here. The maps are in Tidewater metres.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

// Caustics.js:32-62,159-166; ComputeMips.js:13-22,38-105.
const CAUSTIC_SIZE: [u32; 2] = [512, 256];
const CAUSTIC_MIPS: [u32; 2] = [10, 9];
const CAUSTIC_GRID: [u32; 2] = [436, 218]; // ceil([256,128] * (1 + 2 * 0.35))
const CAUSTIC_STRENGTH: f32 = 0.75;
// UnderwaterLighting.js:15-16,37-46,112-145.
const MAP_N: u32 = 512;
const MAP_EXTENTS: [f32; 2] = [128.0, 1024.0];
const REACH: f32 = 3.0;

// Preserve the assembled module's declared dependency layout, as in QUERY.
// The splat VS actually reads only slot 1; the FS reads no resources.
const SPLAT: &[(u32, Kind)] = &[(0, TextureArray), (1, TextureArray), (2, Uniform)];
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

fn splat(device: &wgpu::Device, group0: &wgpu::BindGroupLayout, label: &'static str, src: &str) -> Result<Splat, String> {
    use crate::slang_runtime::Stage;
    let ids: Vec<u32> = SPLAT.iter().map(|entry| entry.0).collect();
    let groups: &[&[u32]] = &[&GROUP0, &ids];
    let vs = stage(device, src, "vs", Stage::Vertex, groups, (1, 1, 1))?;
    let fs = stage(device, src, "fs", Stage::Fragment, groups, (1, 1, 1))?;
    let layout = group1_layout(device, label, SPLAT, wgpu::ShaderStages::VERTEX_FRAGMENT);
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
                format: wgpu::TextureFormat::Rgba16Float,
                blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::ALL,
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
    mips_a: [Kernel; 2],
    mips_b: [Kernel; 2],
    maps: [Kernel; 2],
}

impl LightingPipelines {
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
        let s = |label, src| splat(device, group0, label, src);
        let k = |label, src, table, workgroup| kernel(device, group0, label, src, table, workgroup);
        Ok(Self {
            splats: [
                [s("Tidewater caustics Fine0", source!("Caustics__causticsFine0"))?, s("Tidewater caustics Fine1", source!("Caustics__causticsFine1"))?],
                [s("Tidewater caustics Broad0", source!("Caustics__causticsBroad0"))?, s("Tidewater caustics Broad1", source!("Caustics__causticsBroad1"))?],
            ],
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

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct TidewaterHookParams {
    pub plane: [f32; 4],
    pub sun_dir: [f32; 4],
    pub absorption: [f32; 4],
    pub scattering: [f32; 4],
    pub bounds: [f32; 4],
    pub flags: [f32; 4],
    pub map_origins: [f32; 4],
    pub map_reach: [f32; 4],
    pub sea_detail: [f32; 8],
    pub caustics: [f32; 4],
    pub wind_time: [f32; 4], // direction.xy, speed, time
}
const _: () = assert!(std::mem::size_of::<TidewaterHookParams>() == 192);

/// Borrowed receiver resources; generation changes only on resource replacement.
pub(crate) struct TidewaterLighting<'a> {
    pub waves0: &'a wgpu::TextureView,
    pub level0: &'a wgpu::TextureView,
    pub waves1: &'a wgpu::TextureView,
    pub level1: &'a wgpu::TextureView,
    pub sea_detail_noise: &'a wgpu::TextureView,
    pub caustics_fine: &'a wgpu::TextureView,
    pub caustics_broad: &'a wgpu::TextureView,
    pub hook_params: &'a wgpu::Buffer,
    generation: u64,
}
impl TidewaterLighting<'_> {
    pub(crate) fn generation(&self) -> u64 { self.generation }
}

pub(super) struct LightingResources {
    caustics: [CausticTexture; 2],
    indices: [wgpu::Buffer; 2],
    splat_groups: [[wgpu::BindGroup; 2]; 2],
    mips_a: [wgpu::BindGroup; 2],
    mips_b: [wgpu::BindGroup; 2],
    // [near/far][waves/level]
    maps: [[MipTexture; 2]; 2],
    map_groups: [wgpu::BindGroup; 2],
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
        static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        Self { caustics, indices, splat_groups, mips_a, mips_b, maps, map_groups, caustics_params,
            map_params, _underwater_params: underwater_params, receiver, generation, ready: false, fresh: false }
    }

    /// Zero the hook block (plane.z 0: receivers take identity) until this
    /// frame's encode rewrites it. `ready` stays set once the producers have
    /// run: the world/model variant key reads availability, and flipping it
    /// between simulate and encode would respecialize every frame.
    pub(super) fn invalidate(&mut self, queue: &wgpu::Queue) {
        self.fresh = false;
        if self.ready { queue.write_buffer(&self.receiver, 0, bytemuck::bytes_of(&TidewaterHookParams::zeroed())); }
    }

    pub(super) fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, p: &LightingPipelines,
        group0: &wgpu::BindGroup, frame: &Frame, plane: f32, bounds: [f32; 4], bounded: f32, sea_detail: [f32; 8], caustic_scale: f32) {
        // Caustics.js:124-142,171-180. One clear per scale, two focal depths.
        for i in 0..2 {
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
        // UnderwaterLighting.js:195-210. One upload of both origins before both bakes.
        let origin = MAP_EXTENTS.map(|extent| {
            let texel = extent / MAP_N as f32;
            [frame.camera_pos[0], frame.camera_pos[2]].map(|v| (v / texel).floor() * texel - extent / 2.0)
        });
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
        let vec4 = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
        queue.write_buffer(&self.receiver, 0, bytemuck::bytes_of(&TidewaterHookParams {
            plane: [plane, OCEAN_UNITS_PER_METER, 1.0, frame.frame_index as f32],
            sun_dir: vec4(frame.sun_dir), absorption: vec4(frame.water_absorption), scattering: vec4(frame.water_scattering),
            bounds, flags: [bounded, 0.0, 0.0, 0.0],
            map_origins: [origin[0][0], origin[0][1], origin[1][0], origin[1][1]],
            map_reach: [REACH, 0.0, 0.0, 0.0],
            sea_detail, caustics: [CAUSTIC_STRENGTH * caustic_scale, 0.0, 0.0, 0.0],
            wind_time: [frame.wind_dir[0], frame.wind_dir[1], frame.wind_speed, frame.time],
        }));
        self.ready = true;
        self.fresh = true;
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
            hook_params: &self.receiver, generation: self.generation,
        })
    }
}
