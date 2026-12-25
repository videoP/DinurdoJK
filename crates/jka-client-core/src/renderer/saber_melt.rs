//! Draws the enhanced saber marks (`crate::saber_melt`).
//!
//! The simulation's tiles live in one small atlas; only tiles that changed are
//! uploaded. Each tile brings its own mesh, the drawn world triangles under it,
//! which is uploaded once. The same geometry is
//! drawn a second time into the `r_glow` source with its emission alone.
//! Pipelines are prepared on a worker as soon as the mode is on.
use super::ninja_fire::saber_sparks::SaberSparks;
use super::slang_source::{slang_file, SlangSource};
use super::{Camera, Renderer};
use crate::saber_melt::{MeltScene, MeltTile, ATLAS_TILES, MAX_TILES, TILE_NODES, TILE_VERTICES};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::{mpsc::{self, Receiver, TryRecvError}, Arc};

type Target = (wgpu::TextureFormat, u32, Option<wgpu::TextureFormat>);

const ATLAS_NODES: u32 = (ATLAS_TILES * TILE_NODES) as u32;
/// Copies from a buffer want rows of 256 bytes.
const ROW_BYTES: usize = 256;
const TILE_BYTES: usize = ROW_BYTES * TILE_NODES;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeltView {
    view_proj: [[f32; 4]; 4],
    eye_time: [f32; 4],
}

/// Render axes, map units. The w lanes: seed, tile corner (nodes), atlas slot.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeltInstance {
    origin_seed: [f32; 4],
    u_key: [f32; 4],
    v_key: [f32; 4],
    normal_slot: [f32; 4],
    albedo: [f32; 4],
    ambient: [f32; 4],
    directed: [f32; 4],
    direction: [f32; 4],
    sun_directed: [f32; 4],
    sun_direction: [f32; 4],
}

/// Render axes. `normal_cell`: snorm normal of the world triangle, cell / 127.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeltCorner {
    position: [f32; 3],
    local: [f32; 2],
    normal_cell: [i8; 4],
}

#[derive(Default)]
pub(in crate::renderer) struct SaberMeltState {
    scene: Option<Arc<MeltScene>>,
    /// Formats (post scene, direct output), samples and depth format prepared for.
    requested: Option<[Target; 2]>,
    warm: Option<Receiver<Result<MeltGpu, String>>>,
    gpu: Option<MeltGpu>,
    /// This frame's target, and per tile instance its vertices and whether it glows.
    target: Option<Target>,
    tiles: Vec<(std::ops::Range<u32>, bool)>,
}

struct MeltGpu {
    surfaces: Vec<(Target, wgpu::RenderPipeline)>,
    glows: Vec<(Target, wgpu::RenderPipeline)>,
    atlas: wgpu::Texture,
    view: wgpu::Buffer,
    instances: wgpu::Buffer,
    /// `TILE_VERTICES` corners per atlas slot.
    corners: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// Tile id and uploaded revision per atlas slot.
    slots: Vec<Option<(u64, u64)>>,
    /// Texels of this frame's changed tiles, one `TILE_BYTES` block each.
    upload: Vec<u16>,
    staging: wgpu::Buffer,
    sparks: Option<SaberSparks>,
}

impl SaberMeltState {
    /// The marks, or with `glow` their emission for the glow source. True when it bound its own groups.
    pub(in crate::renderer) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, glow: bool) -> bool {
        let (Some(gpu), Some(target)) = (self.gpu.as_ref(), self.target) else { return false };
        let pipelines = if glow { &gpu.glows } else { &gpu.surfaces };
        // The glow source shares the scene's format and sample count.
        if let Some((_, pipeline)) = pipelines.iter().find(|(t, _)| *t == target).filter(|_| !self.tiles.is_empty()) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &gpu.group, &[]);
            pass.set_vertex_buffer(0, gpu.instances.slice(..));
            pass.set_vertex_buffer(1, gpu.corners.slice(..));
            for (instance, (vertices, _)) in (0..).zip(&self.tiles).filter(|(_, (_, glows))| *glows || !glow) {
                pass.draw(vertices.clone(), instance..instance + 1);
            }
        }
        if let Some(sparks) = &gpu.sparks {
            sparks.draw(pass, target);
        }
        true
    }

    fn poll(&mut self) {
        let Some(result) = self.warm.as_ref().map(Receiver::try_recv) else { return };
        match result {
            Ok(Ok(gpu)) => {
                self.gpu = Some(gpu);
                self.warm = None;
                log::debug!("[SABER MARKS] pipelines ready");
            }
            Ok(Err(error)) => {
                log::warn!("[SABER MARKS] enhanced marks unavailable: {error}");
                self.warm = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.warm = None,
        }
    }
}

impl Renderer {
    pub(in crate::renderer) fn set_saber_melt_scene(&mut self, scene: Option<Arc<MeltScene>>) {
        self.saber_melt.scene = scene;
    }

    /// Uploads and spark simulation, before the colour passes. True when there is something to draw.
    pub(in crate::renderer) fn encode_saber_melt(
        &mut self, encoder: &mut wgpu::CommandEncoder, camera: &Camera, view_proj: Mat4, format: wgpu::TextureFormat, dt: f32,
    ) -> bool {
        self.saber_melt.tiles.clear();
        self.saber_melt.target = None;
        let Some(scene) = self.saber_melt.scene.clone() else { return false };
        let depth = Some(super::depth_format());
        let targets = [(self.scene_format(), self.msaa_samples, depth), (self.config.format, self.msaa_samples, depth)];
        if self.saber_melt.requested != Some(targets) {
            self.saber_melt.requested = Some(targets);
            let (device, queue) = (self.device.clone(), self.queue.clone());
            let (tx, rx) = mpsc::sync_channel(1);
            let spawned = std::thread::Builder::new().name("saber-melt-media".into()).spawn(move || {
                let _ = tx.send(MeltGpu::new(&device, &queue, &targets));
            });
            match spawned {
                Ok(_) => self.saber_melt.warm = Some(rx),
                Err(error) => log::warn!("[SABER MARKS] cannot start preparation: {error}"),
            }
        }
        self.saber_melt.poll();
        let relight = self.entity_sun_relight();
        let grid = self.world.as_ref().and_then(|w| w.entity_light_grid.as_ref());
        let Some(gpu) = self.saber_melt.gpu.as_mut() else { return false };
        if let Some(sparks) = gpu.sparks.as_mut() {
            sparks.encode(&self.device, &self.queue, encoder, &scene.contacts, view_proj, camera.position, dt);
        }
        if scene.tiles.is_empty() && !gpu.sparks.as_ref().is_some_and(SaberSparks::active) {
            return false;
        }
        let axes = |v: [f32; 3]| Vec3::from_array(crate::scene::render_position(v));
        let surfaces: Vec<MeltInstance> = scene.surfaces.iter().map(|s| {
            // One light sample for the whole plane: tiles must not show seams.
            let origin = std::array::from_fn(|i| s.origin[i] + s.normal[i] * 6.0);
            let light = grid.and_then(|g| super::sample_entity_classic_light(g, origin, relight)).unwrap_or_default();
            let rgb = |v: [f32; 3]| (Vec3::from_array(v) / 255.0).extend(0.0).to_array();
            MeltInstance {
                origin_seed: axes(s.origin).extend(s.seed).to_array(),
                u_key: axes(s.u).extend(0.0).to_array(),
                v_key: axes(s.v).extend(0.0).to_array(),
                normal_slot: axes(s.normal).extend(0.0).to_array(),
                albedo: Vec3::from_array(s.wall_color.unwrap_or([0.3; 3])).extend(0.0).to_array(),
                ambient: rgb(light.ambient),
                directed: rgb(light.directed),
                direction: Vec3::from_array(light.direction).normalize_or_zero().extend(0.0).to_array(),
                sun_directed: rgb(light.sun_directed),
                sun_direction: Vec3::from_array(light.sun_direction).normalize_or_zero().extend(0.0).to_array(),
            }
        }).collect();
        gpu.release_missing(&scene.tiles);
        let mut instances = Vec::with_capacity(scene.tiles.len());
        for tile in scene.tiles.iter().take(MAX_TILES) {
            if !in_view(view_proj, tile.bounds) {
                continue;
            }
            let Some(slot) = gpu.upload(&self.queue, encoder, tile) else { continue };
            let mut instance = surfaces[tile.surface];
            instance.u_key[3] = (tile.key.0 * crate::saber_melt::TILE_CELLS as i32) as f32;
            instance.v_key[3] = (tile.key.1 * crate::saber_melt::TILE_CELLS as i32) as f32;
            instance.normal_slot[3] = slot as f32;
            instances.push(instance);
            let start = (slot * TILE_VERTICES) as u32;
            self.saber_melt.tiles.push((start..start + tile.mesh.len().min(TILE_VERTICES) as u32, tile.texels.glows));
        }
        if !gpu.upload.is_empty() {
            self.queue.write_buffer(&gpu.staging, 0, bytemuck::cast_slice(&gpu.upload));
            gpu.upload.clear();
        }
        if !instances.is_empty() {
            self.queue.write_buffer(&gpu.instances, 0, bytemuck::cast_slice(&instances));
        }
        self.queue.write_buffer(&gpu.view, 0, bytemuck::bytes_of(&MeltView {
            view_proj: view_proj.to_cols_array_2d(),
            // Wrapped: the shader only needs a smooth clock.
            eye_time: camera.position.extend((scene.time_ms.rem_euclid(3_600_000)) as f32 * 0.001).to_array(),
        }));
        self.saber_melt.target = Some((format, self.msaa_samples, depth));
        true
    }
}

/// Whether a sphere (JKA axes, centre and radius) reaches into the view's sides.
fn in_view(view_proj: Mat4, bounds: [f32; 4]) -> bool {
    let centre = Vec3::from_array(crate::scene::render_position([bounds[0], bounds[1], bounds[2]])).extend(1.0);
    let w = view_proj.row(3);
    [w + view_proj.row(0), w - view_proj.row(0), w + view_proj.row(1), w - view_proj.row(1)].into_iter()
        .all(|plane| plane.dot(centre) >= -bounds[3] * plane.truncate().length())
}

/// Half floats for the small non-negative values of the fields, rounded to
/// even. What is too small for a normal half becomes zero.
fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let rounded = (bits + 0xfff + (bits >> 13 & 1)) >> 13;
    if bits < 113 << 23 { 0 } else { (rounded - (112 << 10)) as u16 }
}

impl MeltGpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, targets: &[Target; 2]) -> Result<Self, String> {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Saber melt"),
            entries: &[
                entry(0, both, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None,
                }),
                entry(1, both, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                }),
                entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Saber melt"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Saber melt fields"),
            size: wgpu::Extent3d { width: ATLAS_NODES, height: ATLAS_NODES, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let view = buffer("Saber melt view", std::mem::size_of::<MeltView>() as u64, wgpu::BufferUsages::UNIFORM);
        let instances = buffer("Saber melt tiles", (MAX_TILES * std::mem::size_of::<MeltInstance>()) as u64,
            wgpu::BufferUsages::VERTEX);
        let corners = buffer("Saber melt meshes", (MAX_TILES * TILE_VERTICES * std::mem::size_of::<MeltCorner>()) as u64,
            wgpu::BufferUsages::VERTEX);
        let staging = buffer("Saber melt upload", (MAX_TILES * TILE_BYTES) as u64, wgpu::BufferUsages::COPY_SRC);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Saber melt fields"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Saber melt"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(
                    &atlas.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let shader = SlangSource::new(slang_file!("effects/saber_melt"));
        let mut distinct = targets.to_vec();
        distinct.dedup();
        let build = |glow: bool| distinct.iter()
            .map(|&target| (target, melt_pipeline(device, &pipeline_layout, &shader, target, glow))).collect::<Vec<_>>();
        let (surfaces, glows) = (build(false), build(true));
        super::ninja_fire::resolve_scopes(memory, validation)?;
        let sparks = SaberSparks::new(device, queue, &distinct)
            .map_err(|error| log::info!("[SABER MARKS] stock sparks only: {error}")).ok();
        Ok(Self {
            surfaces, glows, atlas, view, instances, corners, group,
            slots: vec![None; MAX_TILES],
            upload: Vec::new(),
            staging,
            sparks,
        })
    }

    fn release_missing(&mut self, tiles: &[MeltTile]) {
        for slot in &mut self.slots {
            if slot.is_some_and(|(id, _)| !tiles.iter().any(|t| t.id == id)) {
                *slot = None;
            }
        }
    }

    /// The tile's atlas slot. Changed texels go to `self.upload`, which the
    /// caller writes to `staging` once for all tiles.
    fn upload(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, tile: &MeltTile) -> Option<usize> {
        let slot = self.slots.iter().position(|s| s.is_some_and(|(id, _)| id == tile.id))
            .or_else(|| self.slots.iter().position(Option::is_none))?;
        if self.slots[slot] == Some((tile.id, tile.revision)) {
            return Some(slot);
        }
        if self.slots[slot].is_none_or(|(id, _)| id != tile.id) {
            let corners: Vec<MeltCorner> = tile.mesh.iter().take(TILE_VERTICES).map(|p| {
                let [x, y, z] = crate::scene::render_position(p.normal).map(|v| (v.clamp(-1.0, 1.0) * 127.0).round() as i8);
                MeltCorner {
                    position: crate::scene::render_position(p.position), local: p.local, normal_cell: [x, y, z, p.cell as i8],
                }
            }).collect();
            let start = slot * TILE_VERTICES * std::mem::size_of::<MeltCorner>();
            queue.write_buffer(&self.corners, start as u64, bytemuck::cast_slice(&corners));
        }
        self.slots[slot] = Some((tile.id, tile.revision));
        let nodes = TILE_NODES as u32;
        let offset = self.upload.len() * 2;
        for row in tile.texels.field.chunks_exact(TILE_NODES) {
            self.upload.extend(row.iter().flatten().map(|&v| half(v)));
            self.upload.resize(self.upload.len().next_multiple_of(ROW_BYTES / 2), 0);
        }
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: offset as u64, bytes_per_row: Some(ROW_BYTES as u32), rows_per_image: Some(nodes),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas,
                mip_level: 0,
                origin: wgpu::Origin3d { x: (slot % ATLAS_TILES) as u32 * nodes, y: (slot / ATLAS_TILES) as u32 * nodes, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d { width: nodes, height: nodes, depth_or_array_layers: 1 },
        );
        Some(slot)
    }
}

fn melt_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &SlangSource, target: Target, glow: bool)
    -> wgpu::RenderPipeline
{
    let fragment = if glow { "saber_melt_glow_fragment" } else { "saber_melt_fragment" };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if glow { "Saber melt glow source" } else { "Saber melt" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader.vertex(device, "saber_melt_vertex"),
            entry_point: Some("saber_melt_vertex"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<MeltInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
                    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4],
            }), Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<MeltCorner>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![10 => Float32x3, 11 => Float32x2, 12 => Snorm8x4],
            })],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: target.2.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(false),
            depth_compare: Some(super::camera_depth_compare()),
            stencil: Default::default(),
            bias: super::polygon_offset_depth_bias(),
        }),
        multisample: wgpu::MultisampleState { count: target.1, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &shader.fragment(device, fragment),
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target.0,
                blend: Some(if glow {
                    wgpu::BlendState { color: ADD, alpha: ADD }
                } else {
                    wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

const ADD: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::One,
    operation: wgpu::BlendOperation::Add,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_match_the_full_conversion() {
        for i in 0..=20_000 {
            let value = i as f32 * 1.0e-4;
            let full = jka_river::river_slw::f32_to_f16(value);
            assert_eq!(half(value), if value < 6.2e-5 { 0 } else { full }, "{value}");
        }
    }

    #[test]
    fn tiles_beside_and_behind_the_view_are_dropped() {
        let to_render = |p: [f32; 3]| Vec3::from_array(crate::scene::render_position(p));
        let view = Mat4::perspective_rh(1.2, 1.6, 4.0, 4096.0)
            * Mat4::look_at_rh(Vec3::ZERO, to_render([1.0, 0.0, 0.0]), to_render([0.0, 0.0, 1.0]));
        assert!(in_view(view, [100.0, 0.0, 0.0, 8.0]));
        assert!(in_view(view, [4.0, 0.0, 0.0, 8.0]), "the camera is inside it");
        assert!(!in_view(view, [-100.0, 0.0, 0.0, 8.0]));
        assert!(!in_view(view, [100.0, 200.0, 0.0, 8.0]));
    }
}
