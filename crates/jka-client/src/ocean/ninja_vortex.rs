//! Fluid Ninja whirlpool (FNL 2 `Levels/Misc/Water_Sparse_DoubleSim_Vortex`) on the Ninja
//! oceans (Ocean2 / Coast). Each jaPRO `misc_sailing_current` vortex draws the demo's funnel
//! mesh `SM_plane_200x200_Twisted`, scaled to the marker's radius, shaded by the private
//! `MI_Water_Vortex_Simulated_Normal` port over its own twister sim (`VortexField`,
//! TileMap1). The sea is cut inside 0.85 R (`jka_vortex_hole`); the funnel's rim hands its
//! geometry and colour over to the sea between 0.7 R and R (ninja_vortex_surface.wgsl).
//! This module owns only host resources, placement and scheduling.
use blue_water_gpu::shader_composer;
use jka_river::river_ninja::checked_scope;
use super::ninja_ocean::{b, buf, s, sampler, t, texture, uniform};
use super::{OCEAN_MAX_SURFACES, OCEAN_UNITS_PER_METER};

/// Funnels per pool (`NinjaVortexDraw::items`, `SurfaceBoundary::vortex`).
pub(crate) const MAX_PER_POOL: usize = 2;
/// The sea's cut, over the radius (`jka_vortex_hole`).
const HOLE_FRACTION: f32 = 0.85;
/// Vertices across the funnel mesh (200 x 200 plane).
const MESH_CELLS: f32 = 199.0;
const VERTEX_STRIDE: u64 = 40;

/// Decoded inputs (`jka_ninja::vortex_images`): the twister sim's five images, the
/// material's flow map, TileMap2 and roughness map, and the funnel mesh file.
pub(crate) struct Assets {
    pub simulation: [wgpu::TextureView; jka_ninja::VORTEX_SIM_IMAGES],
    pub material: [wgpu::TextureView; 3],
    pub mesh: Vec<u8>,
}

struct Mesh { vertices: wgpu::Buffer, indices: wgpu::Buffer, format: wgpu::IndexFormat, count: u32 }

/// `VortexImages::mesh` layout: b"VORT", u32 version 1, u32 vertex count, u32 index
/// count, 10 f32 per vertex, u16 indices (u32 past 65535 vertices).
fn upload_mesh(device: &wgpu::Device, bytes: &[u8]) -> Result<Mesh, String> {
    use wgpu::util::DeviceExt;
    let word = |at: usize| bytes.get(at..at + 4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    if bytes.get(..4) != Some(b"VORT".as_slice()) || word(4) != Some(1) {
        return Err("vortex funnel mesh: bad header".into());
    }
    let (vertices, indices) = (word(8).unwrap_or(0) as usize, word(12).unwrap_or(0) as usize);
    let wide = vertices > 65535;
    let vertex_bytes = vertices * VERTEX_STRIDE as usize;
    let index_bytes = indices * if wide { 4 } else { 2 };
    if vertices == 0 || indices == 0 || indices % 3 != 0 || bytes.len() != 16 + vertex_bytes + index_bytes {
        return Err(format!("vortex funnel mesh: {} bytes for {vertices} vertices, {indices} indices", bytes.len()));
    }
    let index_data = &bytes[16 + vertex_bytes..];
    let in_range = if wide {
        index_data.chunks_exact(4).all(|i| (u32::from_le_bytes([i[0], i[1], i[2], i[3]]) as usize) < vertices)
    } else {
        index_data.chunks_exact(2).all(|i| (u16::from_le_bytes([i[0], i[1]]) as usize) < vertices)
    };
    if !in_range { return Err("vortex funnel mesh: index out of range".into()); }
    // A u16 buffer's size must stay 4-byte aligned for the copy.
    let mut index_data = index_data.to_vec();
    index_data.resize(index_data.len().next_multiple_of(4), 0);
    Ok(Mesh {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ninja vortex funnel vertices"), contents: &bytes[16..16 + vertex_bytes],
            usage: wgpu::BufferUsages::VERTEX }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ninja vortex funnel indices"), contents: &index_data, usage: wgpu::BufferUsages::INDEX }),
        format: if wide { wgpu::IndexFormat::Uint32 } else { wgpu::IndexFormat::Uint16 },
        count: indices as u32,
    })
}

/// The funnel pipeline over one Ninja host (groups 0-4 the host surface's, 5 the funnel's).
pub(crate) struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Pipeline {
    pub fn new(device: &wgpu::Device, surface_groups: &[wgpu::BindGroupLayout; 5], coast: bool,
        (format, samples, steps, ssr): (wgpu::TextureFormat, u32, u32, bool)) -> Result<Self, String> {
        if device.limits().max_bind_groups < 6 {
            return Err("needs six render bind groups".into());
        }
        let vortex = jka_ninja::vortex_material_wgsl().ok_or("Fluid Ninja private provider not included")?;
        let slw = jka_water::river::slw::SHADER;
        let module = if coast {
            let material = jka_ninja::coast_material_wgsl().ok_or("Fluid Ninja private provider not included")?;
            shader_composer::ninja_coast_vortex_module(&material, vortex, slw, steps, ssr)?
        } else {
            let material = jka_ninja::ocean_material_wgsl().ok_or("Fluid Ninja private provider not included")?;
            shader_composer::ninja_ocean_vortex_module(&material, vortex, slw, steps, ssr)?
        };
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja vortex funnel"),
            entries: &[uniform(0, both), texture(1, both), texture(2, both), texture(3, both), texture(4, both), sampler(5, both)],
        });
        let [g0, g1, g2, g3, g4] = surface_groups;
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Ninja vortex funnel"),
            bind_group_layouts: &[Some(g0), Some(g1), Some(g2), Some(g3), Some(g4), Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ninja vortex funnel"),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Ninja vortex funnel"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("ninja_vortex_vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("ninja_vortex_fragment"),
                compilation_options: Default::default(),
                // The rim (0.85-1 R) blends over the sea drawn just before.
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // UE TwoSided.
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                // Reversed Z: toward the eye, so the rim wins where it lies on the sea.
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.0, clamp: 0.0 },
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None,
            cache: None,
        });
        let v = checked_scope(validation);
        let m = checked_scope(memory);
        v?;
        m?;
        Ok(Self { pipeline, layout })
    }
}

struct PoolDraw {
    params: wgpu::Buffer,
    group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    instances: u32,
}

/// Assets, the twister sim and per-pool draws; built on first use.
#[derive(Default)]
pub(crate) struct State {
    assets: Option<(Assets, Mesh)>,
    field: Option<jka_ninja::VortexField>,
    wrap: Option<wgpu::Sampler>,
    failed: bool,
    pools: [Option<PoolDraw>; OCEAN_MAX_SURFACES],
    last_time: Option<f32>,
}

impl State {
    /// Load the assets and create the sim once; false while unavailable.
    pub fn ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
        load: impl FnOnce() -> Result<Assets, String>) -> bool {
        if self.failed { return false; }
        if self.field.is_some() { return true; }
        let result = (|| {
            let assets = load()?;
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mesh = upload_mesh(device, &assets.mesh);
            checked_scope(scope)?;
            let mesh = mesh?;
            let field = jka_ninja::VortexField::new(device, queue, assets.simulation.each_ref())?;
            Ok::<_, String>((assets, mesh, field))
        })();
        match result {
            Ok((assets, mesh, field)) => {
                self.assets = Some((Assets { mesh: Vec::new(), ..assets }, mesh));
                self.field = Some(field);
                self.wrap = Some(device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("Ninja vortex wrap"),
                    address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default()
                }));
                true
            }
            Err(error) => {
                eprintln!("[OCEAN NINJA] whirlpools unavailable: {error}; switch material to retry");
                self.failed = true;
                false
            }
        }
    }

    /// Step the twister sim (only while a funnel is drawn). Returns false (and draws
    /// nothing more) if the sim failed.
    pub fn step(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, time: f32) -> bool {
        let Some(field) = self.field.as_mut() else { return false; };
        let delta = self.last_time.map_or(1.0 / 60.0, |last| f64::from(time - last));
        self.last_time = Some(time);
        // Map change, time reset or a long stall: hold the sim rather than leap.
        let delta = if delta.is_finite() && (0.0..=0.5).contains(&delta) { delta } else { 0.0 };
        if let Err(error) = field.encode(queue, encoder, delta) {
            eprintln!("[OCEAN NINJA] whirlpool sim stopped: {error}; switch material to retry");
            self.field = None;
            self.failed = true;
            return false;
        }
        true
    }

    /// Not drawn this frame: the next draw resumes the sim without a jump.
    pub fn idle(&mut self) { self.last_time = None; }

    /// Write pool `index`'s funnels (`items`: native centre x, z, radius m, sign).
    pub fn prepare_pool(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pipeline: &Pipeline, index: usize,
        items: &[[f32; 4]; MAX_PER_POOL], spacing: f32) {
        let (Some(field), Some((assets, _)), Some(wrap)) = (self.field.as_ref(), self.assets.as_ref(), self.wrap.as_ref()) else { return; };
        let instances = items.iter().take_while(|item| item[2] > 0.0).count() as u32;
        let pool = self.pools[index].get_or_insert_with(|| PoolDraw {
            params: buf(device, "Ninja vortex draw", 48, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
            group: None,
            instances: 0,
        });
        pool.instances = instances;
        if instances == 0 { return; }
        let widest = items.iter().map(|item| item[2]).fold(0.0f32, f32::max);
        let mut params = [[0.0f32; 4]; 3];
        params[..MAX_PER_POOL].copy_from_slice(items);
        params[2] = [spacing.max(2.0 * widest / MESH_CELLS), 0.0, 0.0, 0.0];
        queue.write_buffer(&pool.params, 0, bytemuck::cast_slice(&params));
        let tile = field.tile_view();
        if pool.group.as_ref().is_none_or(|(view, _)| view != tile) {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Ninja vortex funnel"),
                layout: &pipeline.layout,
                entries: &[b(0, &pool.params), t(1, tile), t(2, &assets.material[0]), t(3, &assets.material[1]),
                    t(4, &assets.material[2]), s(5, wrap)],
            });
            pool.group = Some((tile.clone(), group));
        }
    }

    /// Start of a frame: nothing drawn until `prepare_pool`.
    pub fn clear_pools(&mut self) {
        for pool in self.pools.iter_mut().flatten() { pool.instances = 0; }
    }

    /// Draw pool `index`'s funnels; the caller has bound groups 0-3 of the pool's surface,
    /// `host` is its Ninja material group (4).
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a Pipeline, host: &'a wgpu::BindGroup,
        index: usize) -> bool {
        let Some((_, mesh)) = self.assets.as_ref() else { return false; };
        let Some(pool) = self.pools[index].as_ref().filter(|pool| pool.instances > 0) else { return false; };
        let Some((_, group)) = pool.group.as_ref() else { return false; };
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(4, host, &[]);
        pass.set_bind_group(5, group, &[]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), mesh.format);
        pass.draw_indexed(0..mesh.count, 0, 0..pool.instances);
        true
    }
}

/// A drawn pool: index, plane height and render-space xz bounds (map units).
pub(crate) type PoolFootprint = (usize, f32, [f32; 2], [f32; 2]);

/// Pool each whirlpool belongs to: among pools whose water footprint holds its centre,
/// the one whose plane lies nearest its marker's centre height. (jaPRO's `ocean` key names a
/// sailing ocean, not a render pool.)
pub(crate) fn owners(vortices: &[jka_movement::SailingVortex], pools: &[PoolFootprint],
    masks: &super::OceanMasks) -> Vec<Option<usize>> {
    vortices.iter().map(|vortex| {
        let at = [vortex.origin[0], -vortex.origin[1]];
        pools.iter()
            .filter(|(index, _, lo, hi)| (0..2).all(|i| (lo[i]..=hi[i]).contains(&at[i])) && masks.contains(*index, at))
            .min_by(|a, b| (a.1 - vortex.origin[2]).abs().total_cmp(&(b.1 - vortex.origin[2]).abs()))
            .map(|(index, ..)| *index)
    }).collect()
}

/// Pool `index`'s funnels nearest the eye (native metres): centre x, z, radius, sign.
pub(crate) fn pool_items(vortices: &[jka_movement::SailingVortex], owners: &[Option<usize>], index: usize,
    eye: [f32; 2]) -> [[f32; 4]; MAX_PER_POOL] {
    let mut list: Vec<[f32; 4]> = vortices.iter().zip(owners).filter(|(_, owner)| **owner == Some(index))
        .map(|(vortex, _)| [vortex.origin[0] / OCEAN_UNITS_PER_METER, -vortex.origin[1] / OCEAN_UNITS_PER_METER,
            vortex.radius / OCEAN_UNITS_PER_METER, vortex.direction])
        .collect();
    let reach = |item: &[f32; 4]| (item[0] - eye[0]).hypot(item[1] - eye[1]) - item[2];
    list.sort_by(|a, b| reach(a).total_cmp(&reach(b)));
    let mut items = [[0.0; 4]; MAX_PER_POOL];
    for (slot, item) in items.iter_mut().zip(list) { *slot = item; }
    items
}

/// `SurfaceBoundary::vortex`: the sea's cut (centre, hole radius, sign).
pub(crate) fn holes(items: &[[f32; 4]; MAX_PER_POOL]) -> [[f32; 4]; MAX_PER_POOL] {
    items.map(|item| [item[0], item[1], item[2] * HOLE_FRACTION, item[3]])
}
