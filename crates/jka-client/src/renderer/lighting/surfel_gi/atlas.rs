//! Persistent *receiver* atlas for the Wicked surfel cache. This is a JKA
//! integration, not an upstream Wicked surfel feature. It does not change
//! light transport, surfel placement, or the SH/depth-moment representation.
use super::{ATLAS_PAGE_ID_BIT, Core, Frame, binding, image, pipeline};
use crate::renderer::{
    GpuImage,
    screen_slang::SurfelShader,
    lighting::radiance_cascades::rnm_bake::{BakeSource, place_luxel},
};
use wgpu::util::DeviceExt;

const MIB: u64 = 1024 * 1024;
const NATIVE_GPU_BUDGET: u64 = 128 * MIB;
// Explicit packed experiments can be large (8K output alone is 512 MiB).
// Worst case 8K fully covered is 2.5 GiB including 32-byte receivers.
const PACKED_GPU_BUDGET: u64 = 2560 * MIB;
const CHUNK_BYTES: u64 = 16 * MIB;
const RASTER_BLOCK: u32 = 512;
const ATLAS_CPU_BUDGET: u64 = 256 * MIB;

pub(super) struct Chunk {
    pub(super) records: wgpu::Buffer,
    pub(super) count: u32,
}

/// Probes per frame refreshed from the surfel cache (6 gathers each).
const PROBE_BUDGET: u32 = 8192;
/// Probe lattice cap; the spacing grows from 48 units until the map fits.
const PROBE_LIMIT: u64 = 65536;

/// World-space receivers for surfaces without lightmap UVs (probes.wgsl).
pub(super) struct ProbeGrid {
    texture: wgpu::Texture,
    unused: wgpu::Texture,
    output: wgpu::TextureView,
    points: wgpu::Buffer,
    dims: [u32; 3],
    origin: [f32; 3],
    spacing: f32,
    cursor: u32,
    gather: wgpu::ComputePipeline,
    clear: wgpu::ComputePipeline,
}

impl ProbeGrid {
    /// A lattice over the lightmapped geometry's bounds. Points inside solid
    /// BSP leaves are nudged into open space as q3map2 TraceGrid nudges
    /// lightgrid points (rnm_bake::place_probes), else left unlit.
    fn new(device: &wgpu::Device, core_source: &str, source: &BakeSource) -> Option<Self> {
        let (mut lo, mut hi) = (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN));
        for t in source.triangles {
            for p in t.positions {
                let p = glam::Vec3::from_array(p);
                if p.is_finite() {
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        if !hi.cmpge(lo).all() {
            return None;
        }
        let limit = device.limits().max_texture_dimension_3d;
        let mut spacing = 48.0_f32;
        let dims = loop {
            let d = ((hi - lo) / spacing).ceil().as_uvec3() + glam::UVec3::ONE;
            if u64::from(d.x) * u64::from(d.y) * u64::from(d.z) <= PROBE_LIMIT
                && d.x <= limit && d.y <= limit && d.z * 6 <= limit
            {
                break d;
            }
            spacing *= 1.25;
        };
        let mut seed = 0x2545_f491_u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        let open = |p: glam::Vec3| source.visibility
            .is_none_or(|v| v.cluster_at(crate::scene::jka_position(p.to_array())).is_some());
        let mut points = Vec::with_capacity((dims.x * dims.y * dims.z) as usize);
        let mut unlit = 0usize;
        for z in 0..dims.z {
            for y in 0..dims.y {
                for x in 0..dims.x {
                    let base = lo + glam::Vec3::new(x as f32, y as f32, z as f32) * spacing;
                    let mut found = open(base).then_some(base);
                    let mut step = 0.0_f32;
                    while found.is_none() && { step += 0.005; step <= 1.0 } {
                        let jitter = glam::Vec3::new(random() - 0.5, random() - 0.5, random() - 0.5);
                        let p = base + jitter * (step * spacing);
                        if open(p) {
                            found = Some(p);
                        }
                    }
                    if found.is_none() {
                        unlit += 1;
                    }
                    points.push(found.map_or([0.0; 4], |p| [p.x, p.y, p.z, 1.0]));
                }
            }
        }
        let texture = |label, size: [u32; 3]| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        });
        let grid = texture("Surfel probe grid", [dims.x, dims.y, dims.z * 6]);
        let unused = texture("Surfel probe grid unused slot", [1, 1, 1]);
        let output = grid.create_view(&Default::default());
        let module = crate::renderer::screen_slang::surfel_program(device, "Surfel probe grid", SurfelShader::Probes,
            format!("{core_source}\n{}", include_str!("probes.wgsl")));
        eprintln!(
            "[SurfelGI probes] {}x{}x{} probes at {spacing:.0} units, {unlit} in solid, {:.2} MiB",
            dims.x,
            dims.y,
            dims.z,
            (points.len() * (16 + 6 * 8)) as f64 / MIB as f64
        );
        Some(Self {
            texture: grid,
            unused,
            output,
            points: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Surfel probe points"),
                contents: bytemuck::cast_slice(&points),
                usage: wgpu::BufferUsages::STORAGE,
            }),
            dims: dims.to_array(),
            origin: lo.to_array(),
            spacing,
            cursor: 0,
            gather: pipeline(device, &module, "probe_gather"),
            clear: crate::renderer::lighting::radiance_cascades::hybrid::program(device).pipeline(device,"clear_volume"),
        })
    }

    fn reset(&mut self, device:&wgpu::Device, encoder:&mut wgpu::CommandEncoder) {
        self.cursor=0;
        let size=self.texture.size();
        crate::renderer::lighting::radiance_cascades::hybrid::dispatch(device,encoder,&self.clear,&[image(8,&self.output)],
            [size.width.div_ceil(4),size.height.div_ceil(4),size.depth_or_array_layers.div_ceil(4)]);
    }
    fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, core: &Core, frame: &Frame) {
        let total = self.dims.iter().product::<u32>();
        let count = PROBE_BUDGET.min(total);
        let update = [self.cursor, count, total, 0, self.dims[0], self.dims[1], self.dims[2], 0];
        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Surfel probe update window"),
            contents: bytemuck::cast_slice(&update),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let mut entries = Vec::from([
            binding(0, &frame.uniform),
            binding(1, &core.surfels),
            binding(3, &core.grid),
            binding(4, &core.cell_ids),
            binding(6, &core.states),
            binding(22, &self.points),
            binding(23, &params),
            image(24, &self.output),
        ]);
        entries.extend(core.moments.sampled());
        super::dispatch_entries(device, encoder, &self.gather, &entries, [count.div_ceil(64), 1]);
        self.cursor = (self.cursor + count) % total;
    }
}

pub(super) struct Atlas {
    id: u64,
    size: [u32; 2],
    layers: u32,
    layout: [u32; 4], // columns, tile width, tile height, source page count; 0 = native
    pages: Vec<GpuImage>,
    material_images: Option<(wgpu::Texture, wgpu::Texture)>,
    output: wgpu::TextureView,
    chunks: Vec<Chunk>,
    chunk: usize,
    cursor: u32,
    reconstruct: wgpu::ComputePipeline,
    clear: wgpu::ComputePipeline,
    probes: Option<ProbeGrid>,
    updated: Vec<(wgpu::Buffer, u32, u32)>,
}
impl Atlas {
    pub(super) fn new(
        device: &wgpu::Device,
        core_source: &str,
        source: BakeSource,
        requested: u32,
    ) -> Result<Self, String> {
        let page_count =
            u32::try_from(source.sizes.len()).map_err(|_| "surfel atlas: page count overflow")?;
        if page_count == 0
            || source.triangles.is_empty()
            || source.sizes.iter().any(|s| s.contains(&0))
        {
            return Err("surfel atlas: no valid BSP pages".into());
        }
        let native = source
            .sizes
            .iter()
            .fold([1, 1], |a, s| [a[0].max(s[0]), a[1].max(s[1])]);
        let packed = requested != 0;
        // A regular grid of authored pages, not a new chart unwrapping/packing
        // algorithm. Preserve each page's UV parameterization; clamp sampling
        // to its own tile. The exact square output may contain unused pixels.
        let (size, tile, layers, layout) = if packed {
            let columns = (page_count - 1).isqrt() + 1;
            let t = requested / columns;
            if t < 4 {
                return Err("surfel atlas: too many BSP pages for requested size".into());
            }
            ([requested; 2], [t; 2], 1, [columns, t, t, page_count])
        } else {
            (native, native, page_count, [0; 4])
        };
        let limits = device.limits();
        if size == [1, 1]
            || size.iter().any(|&n| {
                n > limits.max_texture_dimension_2d
                    || n > 65535
                    || n.div_ceil(8) > limits.max_compute_workgroups_per_dimension
            })
            || layers > limits.max_texture_array_layers
            || layers > limits.max_compute_workgroups_per_dimension
            || limits.max_bindings_per_bind_group < 22
            || limits.max_storage_textures_per_shader_stage < 1
        {
            return Err("surfel atlas: invalid extent or device limits".into());
        }
        let plane = u64::from(size[0]) * u64::from(size[1]);
        let pixels = plane
            .checked_mul(u64::from(layers))
            .ok_or("surfel atlas: pixel count overflow")?;
        let budget = if packed {
            PACKED_GPU_BUDGET
        } else {
            NATIVE_GPU_BUDGET
        };
        if (!packed && plane > ATLAS_CPU_BUDGET / 128) || pixels > budget / 8 {
            return Err("surfel atlas: texture exceeds CPU/GPU budget".into());
        }
        let texture_bytes = pixels * 8;
        let max_luxels = (budget - texture_bytes) / 32;
        let chunk_capacity = (CHUNK_BYTES
            .min(u64::from(limits.max_storage_buffer_binding_size))
            .min(limits.max_buffer_size)
            / 32) as usize;
        if chunk_capacity == 0 {
            return Err("surfel atlas: no receiver storage capacity".into());
        }
        let mut triangles_by_page = vec![Vec::new(); page_count as usize];
        for triangle in source.triangles {
            if let Some(page) = triangles_by_page.get_mut(triangle.texture) {
                page.push(triangle);
            }
        }
        let mut chunks = Vec::new();
        let mut records = Vec::<[f32; 8]>::with_capacity(chunk_capacity);
        let flush = |records: &mut Vec<[f32; 8]>, chunks: &mut Vec<Chunk>| {
            if records.is_empty() {
                return;
            }
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Surfel atlas static luxel chunk"),
                contents: bytemuck::cast_slice(records),
                usage: wgpu::BufferUsages::STORAGE,
            });
            chunks.push(Chunk {
                records: buffer,
                count: records.len() as u32,
            });
            records.clear();
        };
        let mut total = 0u64;
        let mut solid = 0u64;
        for (page, triangles) in triangles_by_page.into_iter().enumerate() {
            if triangles.is_empty() {
                continue;
            }
            let triangles: Vec<_> = triangles
                .into_iter()
                .map(|triangle| {
                    let mut triangle = triangle.clone();
                    triangle.texture = 0;
                    triangle
                })
                .collect();
            let origin = if packed {
                [
                    (page as u32 % layout[0]) * tile[0],
                    (page as u32 / layout[0]) * tile[1],
                ]
            } else {
                [0; 2]
            };
            let layer = if packed { 0 } else { page as u32 };
            // Packed pages can be thousands of texels wide. Rasterize bounded
            // subrects using the existing BSP rasterizer, including its exact
            // nearest-chart gutter. Translate UVs into the subrect's domain;
            // texel centers, triangle ordering and nearest distances are unchanged.
            let step = if packed { [RASTER_BLOCK; 2] } else { tile };
            for by in (0..tile[1]).step_by(step[1] as usize) {
                for bx in (0..tile[0]).step_by(step[0] as usize) {
                    let block = [step[0].min(tile[0] - bx), step[1].min(tile[1] - by)];
                    let block_triangles;
                    let input = if packed {
                        block_triangles = triangles
                            .iter()
                            .filter_map(|t| {
                                let uv = t.uvs.map(|v| {
                                    [
                                        v[0] * tile[0] as f32 - bx as f32,
                                        v[1] * tile[1] as f32 - by as f32,
                                    ]
                                });
                                // Include triangles within the rasterizer's 1.5-texel
                                // gutter (and its half-texel center convention).
                                if (0..2).any(|axis| {
                                    uv.iter().all(|v| v[axis] < -2.0)
                                        || uv.iter().all(|v| v[axis] > block[axis] as f32 + 2.0)
                                }) {
                                    return None;
                                }
                                let mut t = t.clone();
                                t.uvs =
                                    uv.map(|v| [v[0] / block[0] as f32, v[1] / block[1] as f32]);
                                Some(t)
                            })
                            .collect::<Vec<_>>();
                        &block_triangles[..]
                    } else {
                        &triangles[..]
                    };
                    if input.is_empty() {
                        continue;
                    }
                    let (mut samples, mut owners) =
                        crate::renderer::static_ao::bvh::rasterize_lightmap_band(
                            input,
                            &[block],
                            1.5,
                        );
                    for (pixel, (sample, owner)) in samples
                        .pop()
                        .expect("one block")
                        .into_iter()
                        .zip(owners.pop().expect("one block"))
                        .enumerate()
                    {
                        let Some(sample) = sample else { continue };
                        if owner == 0 {
                            continue;
                        }
                        let n = glam::Vec3::from_array(sample.normal).normalize_or_zero();
                        let p = glam::Vec3::from_array(sample.position);
                        if !n.is_finite() || n.length_squared() < 0.5 || !p.is_finite() {
                            continue;
                        }
                        let Some(p) = place_luxel(source.visibility, p, n) else {
                            solid += 1;
                            continue;
                        };
                        let x = origin[0] + bx + (pixel % block[0] as usize) as u32;
                        let y = origin[1] + by + (pixel / block[0] as usize) as u32;
                        if total >= max_luxels {
                            return Err(
                                "surfel atlas: covered luxels exceed GPU storage budget".into()
                            );
                        }
                        records.push([
                            p.x,
                            p.y,
                            p.z,
                            f32::from_bits(layer),
                            n.x,
                            n.y,
                            n.z,
                            f32::from_bits(x | (y << 16)),
                        ]);
                        total += 1;
                        if records.len() == chunk_capacity {
                            flush(&mut records, &mut chunks);
                        }
                    }
                }
            }
        }
        flush(&mut records, &mut chunks);
        if total == 0 {
            return Err("surfel atlas: no covered BSP luxels".into());
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Surfel dynamic BSP irradiance pages"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        });
        let output = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let view_page = |page| {
            GpuImage::new(
                texture.clone(),
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("Surfel dynamic BSP page"),
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    base_array_layer: if packed { 0 } else { page },
                    array_layer_count: Some(1),
                    ..Default::default()
                }),
            )
        };
        let pages = if packed {
            vec![view_page(0); page_count as usize]
        } else {
            (0..page_count).map(view_page).collect()
        };
        let mut shader = core_source.to_owned();
        shader.push('\n');
        shader.push_str(include_str!("atlas.wgsl"));
        let module = crate::renderer::screen_slang::surfel_program(device, "Wicked surfel texture-space receiver", SurfelShader::Atlas, shader);
        static NEXT: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(ATLAS_PAGE_ID_BIT);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        eprintln!(
            "[SurfelGI atlas] {page_count} BSP pages, {layers} texture layers {}x{}, tiles {}x{}, {total} covered/gutter luxels, {solid} solid rejects, {} receiver chunks, {:.2} MiB GPU (atlas + receiver records)",
            size[0],
            size[1],
            tile[0],
            tile[1],
            chunks.len(),
            (texture_bytes + total * 32) as f64 / MIB as f64
        );
        let probes = ProbeGrid::new(device, core_source, &source);
        Ok(Self {
            id,
            size,
            layers,
            layout,
            pages,
            material_images: None,
            output,
            chunks,
            chunk: 0,
            cursor: 0,
            reconstruct: pipeline(device, &module, "atlas_reconstruct"),
            clear: pipeline(device, &module, "atlas_clear"),
            probes,
            updated: Vec::new(),
        })
    }
    pub(super) fn new_material(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        core_source: &str,
        world: &crate::renderer::WorldGpu,
        density: u32,
    ) -> Result<Self, String> {
        let data = super::material_atlas::build(device, queue, world, density)?;
        let output = data.texture.create_view(&Default::default());
        let mut source = include_str!("atlas.wgsl").to_owned();
        for (from, to) in [
            (
                "texture_storage_2d_array<rgba16float,write>",
                "texture_storage_3d<rgba16float,write>",
            ),
            (
                "vec2<i32>(i32(xy&65535u),i32(xy>>16u)),i32(page),",
                "vec3<i32>(i32(xy&65535u),i32(xy>>16u),i32(page)),",
            ),
            (
                "gid.xy>=textureDimensions(atlas_out)",
                "gid>=textureDimensions(atlas_out)",
            ),
            ("vec2<i32>(gid.xy),i32(gid.z),", "vec3<i32>(gid),"),
        ] {
            if source.matches(from).count() != 1 {
                return Err("material GI: shared atlas shader addressing changed".into());
            }
            source = source.replace(from, to);
        }
        let module = crate::renderer::screen_slang::surfel_program(device, "Surfel material UV receiver", SurfelShader::Material,
            format!("{core_source}\n{source}"));
        Ok(Self {
            id: 0,
            size: data.size,
            layers: data.layers,
            layout: [0; 4],
            pages: Vec::new(),
            material_images: Some((data.texture, data.metadata)),
            output,
            chunks: data.chunks,
            chunk: 0,
            cursor: 0,
            reconstruct: pipeline(device, &module, "atlas_reconstruct"),
            clear: pipeline(device, &module, "atlas_clear"),
            probes: None,
            updated: Vec::new(),
        })
    }

    /// Images for the GI slots: the material atlas (method 5) or, for the
    /// lightmap atlas, the probe grid in the point slot.
    pub(super) fn material_images(&self) -> Option<(wgpu::Texture, wgpu::Texture)> {
        self.material_images
            .clone()
            .or_else(|| self.probes.as_ref().map(|p| (p.texture.clone(), p.unused.clone())))
    }

    /// Probe grid origin (render space) and spacing, when the grid exists.
    pub(super) fn probe_volume(&self) -> Option<([f32; 3], f32)> {
        self.probes.as_ref().map(|p| (p.origin, p.spacing))
    }

    pub(super) fn updated(&self) -> &[(wgpu::Buffer, u32, u32)] { &self.updated }
    pub(super) fn layout(&self) -> [u32; 4] {
        self.layout
    }
    pub(super) fn pages(&self) -> Option<(u64, &[GpuImage])> {
        (!self.pages.is_empty()).then_some((self.id, self.pages.as_slice()))
    }
    pub(super) fn reset(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        self.chunk = 0;
        self.cursor = 0;
        self.updated.clear();
        if let Some(probes)=&mut self.probes { probes.reset(device,encoder); }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Surfel atlas clear"),
            layout: &self.clear.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 21,
                resource: wgpu::BindingResource::TextureView(&self.output),
            }],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Surfel atlas invalidate"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.clear);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(
            self.size[0].div_ceil(8),
            self.size[1].div_ceil(8),
            self.layers,
        );
    }
    pub(super) fn record(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        core: &Core,
        frame: &Frame,
    ) {
        self.updated.clear();
        if let Some(probes) = &mut self.probes {
            probes.record(device, encoder, core, frame);
        }
        self.record_texels(device, encoder, core, frame);
    }

    fn record_texels(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        core: &Core,
        frame: &Frame,
    ) {
        // Bound total work across chunks. Stop at a full sweep boundary so
        // no texel is updated twice in one frame. Each record owns one texel.
        let mut remaining = crate::renderer::surfel_atlas_texels();
        while remaining > 0 {
            let chunk = &self.chunks[self.chunk];
            let count = remaining
                .min(
                    device
                        .limits()
                        .max_compute_workgroups_per_dimension
                        .saturating_mul(64),
                )
                .min(chunk.count - self.cursor);
            if count == 0 {
                return;
            }
            let update = [self.cursor, count, chunk.count, 0];
            let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Surfel atlas update window"),
                contents: bytemuck::cast_slice(&update),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let mut entries = Vec::from([
                binding(0, &frame.uniform),
                binding(1, &core.surfels),
                binding(3, &core.grid),
                binding(4, &core.cell_ids),
                binding(6, &core.states),
                binding(19, &chunk.records),
                binding(20, &params),
                image(21, &self.output),
            ]);
            entries.extend(core.moments.sampled());
            super::dispatch_entries(
                device,
                encoder,
                &self.reconstruct,
                &entries,
                [count.div_ceil(64), 1],
            );
            self.updated.push((chunk.records.clone(), self.cursor, count));
            self.cursor += count;
            remaining -= count;
            if self.cursor == chunk.count {
                self.cursor = 0;
                self.chunk += 1;
                if self.chunk == self.chunks.len() {
                    self.chunk = 0;
                    break;
                }
            }
        }
    }
}
