//! The authored reef fish: the pack import_reef_fish.py writes into dinurdo-assets.pk4, and its pipeline.
use super::super::world::reef::texture_array;
use super::{Frame, Instance};
use crate::slang_runtime::Stage;
use std::path::PathBuf;
use std::sync::mpsc;
use wgpu::util::DeviceExt;

pub(super) const FISH: usize = 24;
pub(super) const LODS: usize = 4;
/// Matrices per joint in one swim loop, and the loop's authored length in seconds.
pub(super) const FRAMES: usize = 160;
pub(super) const LOOP_SECONDS: f32 = 6.6667;
pub(super) const VERTEX: usize = 28;
pub(super) const MATRIX: usize = 24;
pub(super) const MESHES: &str = "models/fish/reef_fish.bin";
pub(super) const ALBEDO: (&str, image_dds::ImageFormat, wgpu::TextureFormat, [u8; 4]) = ("textures/fish/reef_albedo.dds",
    image_dds::ImageFormat::BC3RgbaUnormSrgb, wgpu::TextureFormat::Bc3RgbaUnormSrgb, [128, 128, 128, 255]);
pub(super) const NORMAL: (&str, image_dds::ImageFormat, wgpu::TextureFormat, [u8; 4]) = ("textures/fish/reef_normal.dds",
    image_dds::ImageFormat::BC5RgUnorm, wgpu::TextureFormat::Bc5RgUnorm, [128, 128, 0, 255]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lod { pub base_vertex: i32, pub first_index: u32, pub count: u32 }
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Rig { pub joints: u32, pub first_matrix: u32, pub lods: [Lod; LODS] }

/// The pack's tables and the byte ranges of its three arrays, all checked against the file.
#[derive(Debug)]
pub(super) struct Layout { pub fish: Vec<Rig>, pub vertices: std::ops::Range<usize>, pub indices: std::ops::Range<usize>, pub matrices: std::ops::Range<usize> }
impl Layout {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.get(..4) != Some(b"RFS1") { return Err("not a reef fish pack".into()); }
        let word = |i: usize| bytes.get(4 + i * 4..8 + i * 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "truncated header".to_owned());
        if [word(0)?, word(1)?, word(2)?] != [FISH as u32, LODS as u32, FRAMES as u32] {
            return Err(format!("{} fish, {} LODs, {} frames; rerun import_reef_fish.py", word(0)?, word(1)?, word(2)?));
        }
        let (nv, ni, nm) = (word(3)? as usize, word(4)? as usize, word(5)? as usize);
        let stride = 2 + LODS * 3;
        let start = 4 + (6 + FISH * stride) * 4;
        let vertices = start..start + nv * VERTEX;
        let indices = vertices.end..vertices.end + (ni * 2).next_multiple_of(4);
        let matrices = indices.end..indices.end + nm * MATRIX;
        if matrices.end != bytes.len() { return Err(format!("{} bytes, its header says {}", bytes.len(), matrices.end)); }
        let mut fish = Vec::with_capacity(FISH);
        for f in 0..FISH {
            let at = 6 + f * stride;
            let mut rig = Rig { joints: word(at)?, first_matrix: word(at + 1)?, lods: Default::default() };
            if rig.joints == 0 || rig.first_matrix as usize + rig.joints as usize * FRAMES > nm { return Err(format!("fish {f}: matrices out of range")); }
            for (l, lod) in rig.lods.iter_mut().enumerate() {
                *lod = Lod { base_vertex: word(at + 2 + l * 3)? as i32, first_index: word(at + 3 + l * 3)?, count: word(at + 4 + l * 3)? };
                if lod.base_vertex as usize >= nv || lod.first_index as usize + lod.count as usize > ni { return Err(format!("fish {f}: mesh out of range")); }
            }
            fish.push(rig);
        }
        Ok(Self { fish, vertices, indices, matrices })
    }
}

pub(super) fn read(assets: &mut crate::renderer::AssetSearchPath, qpath: &str) -> Result<Vec<u8>, String> {
    match assets.read(qpath, 96 * 1024 * 1024) {
        Ok(Some(asset)) => Ok(asset.bytes),
        Ok(None) => Err(format!("{qpath} missing (dinurdo-assets.pk4)")),
        Err(error) => Err(format!("{qpath}: {error}")),
    }
}

pub(super) struct Files { layout: Layout, meshes: Vec<u8>, albedo: Vec<u8>, normal: Vec<u8> }
/// Reads and checks the pack on a worker: about 50 MB inflated, freed once it is on the GPU.
pub(super) fn load(base: PathBuf, game: Option<PathBuf>) -> mpsc::Receiver<Result<Files, String>> {
    let (tx, rx) = mpsc::channel();
    let failed = tx.clone();
    let spawned = std::thread::Builder::new().name("reef-fish-assets".into()).spawn(move || {
        let read = || {
            let mut assets = crate::renderer::AssetSearchPath::open_game(&base, game.as_deref()).map_err(|e| e.to_string())?;
            let mut read = |qpath: &str| read(&mut assets, qpath);
            let meshes = read(MESHES)?;
            let layout = Layout::parse(&meshes).map_err(|e| format!("{MESHES}: {e}"))?;
            Ok(Files { layout, meshes, albedo: read(ALBEDO.0)?, normal: read(NORMAL.0)? })
        };
        let _ = tx.send(read());
    });
    if let Err(error) = spawned { let _ = failed.send(Err(error.to_string())); }
    rx
}

pub(super) struct Authored {
    pub fish: Vec<Rig>,
    vertices: wgpu::Buffer, indices: wgpu::Buffer, frame: wgpu::Buffer,
    bind: wgpu::BindGroup, layout: wgpu::PipelineLayout, vertex: wgpu::ShaderModule,
    pipeline: Option<(wgpu::TextureFormat, u32, wgpu::RenderPipeline)>, wire: Option<wgpu::RenderPipeline>,
}
impl Authored {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, files: Files) -> Self {
        let part = |label, range: &std::ops::Range<usize>, usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label), contents: &files.meshes[range.clone()], usage });
        let vertices = part("Reef fish vertices", &files.layout.vertices, wgpu::BufferUsages::VERTEX);
        let indices = part("Reef fish indices", &files.layout.indices, wgpu::BufferUsages::INDEX);
        let bones = part("Reef fish swim loops", &files.layout.matrices, wgpu::BufferUsages::STORAGE);
        let frame = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Reef fish frame"), size: std::mem::size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let albedo = texture_array(device, queue, Some(&files.albedo), ALBEDO);
        let normal = texture_array(device, queue, Some(&files.normal), NORMAL);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Reef fish maps"), mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 4, ..Default::default() });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let array = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
        let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Reef fish"), entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, buffer(wgpu::BufferBindingType::Uniform)),
            entry(1, wgpu::ShaderStages::VERTEX, buffer(wgpu::BufferBindingType::Storage { read_only: true })),
            entry(2, wgpu::ShaderStages::FRAGMENT, array),
            entry(3, wgpu::ShaderStages::FRAGMENT, array),
            entry(4, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ] });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Reef fish"), layout: &group, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: bones.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&albedo) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&normal) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&sampler) },
        ] });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Reef fish"),
            bind_group_layouts: &[Some(&group)], immediate_size: 0 });
        Self { fish: files.layout.fish, vertices, indices, frame, bind, layout, vertex: Self::shader(device, "vs", Stage::Vertex), pipeline: None, wire: None }
    }
    fn shader(device: &wgpu::Device, entry: &str, stage: Stage) -> wgpu::ShaderModule {
        crate::renderer::compile_host_slang(device, include_str!("reef_fish.slang"), entry, stage)
            .unwrap_or_else(|error| panic!("reef fish shader {entry}: {error}"))
    }
    /// Compiles what the frame's target needs and uploads the frame constants.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame, format: wgpu::TextureFormat, samples: u32, wire: bool) {
        if self.pipeline.as_ref().is_none_or(|(f, s, _)| (*f, *s) != (format, samples)) {
            self.pipeline = Some((format, samples, self.create(device, format, samples, false)));
            self.wire = None;
        }
        if wire && self.wire.is_none() && device.features().contains(wgpu::Features::POLYGON_MODE_LINE) {
            self.wire = Some(self.create(device, format, samples, true));
        }
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(frame));
    }
    fn create(&self, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32, wire: bool) -> wgpu::RenderPipeline {
        const VERTICES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm16x2, 3 => Uint8x4, 4 => Unorm8x4];
        const INSTANCES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let entry = if wire { "fs_wire" } else { "fs" };
        let fragment = Self::shader(device, entry, Stage::Fragment);
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Reef fish"), layout: Some(&self.layout),
            vertex: wgpu::VertexState { module: &self.vertex, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[
                Some(wgpu::VertexBufferLayout { array_stride: VERTEX as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTICES }),
                Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &INSTANCES }),
            ] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            primitive: wgpu::PrimitiveState { cull_mode: None, polygon_mode: if wire { wgpu::PolygonMode::Line } else { wgpu::PolygonMode::Fill }, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: crate::renderer::depth_format(), depth_write_enabled: Some(!wire),
                depth_compare: Some(if wire { wgpu::CompareFunction::Always } else { crate::renderer::camera_depth_compare() }),
                stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() }, multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        })
    }
    /// Draws (kind, first instance, end) with kind = fish * LODS + LOD; the instances are bound at slot 1.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, wire: bool, draws: impl Iterator<Item = (usize, u32, u32)> + Clone) {
        let Some((_, _, fill)) = &self.pipeline else { return };
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for pipeline in std::iter::once(fill).chain(self.wire.iter().filter(|_| wire)) {
            pass.set_pipeline(pipeline);
            for (kind, start, end) in draws.clone() {
                let m = self.fish[kind / LODS].lods[kind % LODS];
                pass.draw_indexed(m.first_index..m.first_index + m.count, m.base_vertex, start..end);
            }
        }
    }
}
