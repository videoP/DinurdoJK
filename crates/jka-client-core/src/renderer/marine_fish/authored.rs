//! The authored reef fish: the pack import_reef_fish.py writes into dinurdo-assets.pk4, and its pipeline.
use super::super::world::reef::texture_array;
use super::{Frame, Instance};
use crate::renderer::lighting::shadow_resources::TidewaterReceiverBinding;
use crate::slang_runtime::Stage;
use std::path::PathBuf;
use std::sync::mpsc;
use wgpu::util::DeviceExt;

pub(super) const ORIGINAL: usize = 23;
pub(super) const FISH: usize = ORIGINAL + 37;
pub(super) const TOTAL: usize = FISH + 21;
pub(super) const LODS: usize = 4;
/// Matrices per joint in one swim loop, and the loop's authored length in seconds.
pub(super) const FRAMES: usize = 160;
pub(super) const LOOP_SECONDS: f32 = 6.6667;
pub(super) const VERTEX: usize = 28;
pub(super) const MATRIX: usize = 24;
const MESHES: &str = "models/fish/reef_fish.bin";
pub(super) const ALBEDO: (&str, image_dds::ImageFormat, wgpu::TextureFormat, [u8; 4]) = ("textures/fish/reef_albedo.dds",
    image_dds::ImageFormat::BC3RgbaUnormSrgb, wgpu::TextureFormat::Bc3RgbaUnormSrgb, [128, 128, 128, 255]);
pub(super) const NORMAL: (&str, image_dds::ImageFormat, wgpu::TextureFormat, [u8; 4]) = ("textures/fish/reef_normal.dds",
    image_dds::ImageFormat::BC5RgUnorm, wgpu::TextureFormat::Bc5RgUnorm, [128, 128, 0, 255]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lod { pub base_vertex: i32, pub first_index: u32, pub count: u32 }
pub(super) const PACKS: [Pack;3] = [
    Pack { first:0, count:ORIGINAL, meshes:MESHES, color:ALBEDO.0, normal:NORMAL.0, glow:None },
    Pack { first:ORIGINAL, count:FISH-ORIGINAL, meshes:"models/fish/pelagic.bin", color:"textures/fish/pelagic_albedo.dds",
        normal:"textures/fish/pelagic_normal.dds", glow:Some("textures/fish/pelagic_glow.dds") },
    Pack { first:FISH, count:TOTAL-FISH, meshes:"models/fish/fauna.bin", color:"textures/fish/fauna_albedo.dds",
        normal:"textures/fish/fauna_normal.dds", glow:Some("textures/fish/fauna_glow.dds") },
];
#[derive(Clone,Copy)]
pub(super) struct Pack {
    pub first:usize, pub count:usize, pub meshes:&'static str, pub color:&'static str,
    pub normal:&'static str, pub glow:Option<&'static str>,
}
pub(super) fn pack_index(model:usize)->usize {
    usize::from(model>=ORIGINAL)+usize::from(model>=FISH)
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Clip { pub first_matrix:u32, pub frames:usize, pub seconds:f32, role:u32 }
#[derive(Debug)]
pub(super) struct Rig { pub joints: u32, pub clips: Vec<Clip>, pub lods: [Lod; LODS], pub body: Body }
/// The ellipsoid a fish is hit as, in body lengths: its middle and half its width, height and length (+Z is ahead).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Body { pub middle: glam::Vec3, pub half: glam::Vec3 }
#[derive(Clone, Copy, Default)]
pub(super) struct Steering {
    clip: u8,
    weight: f32,
}

impl Clip {
    // WLF1 stores the eight-sample, 24 Hz steering ramps alongside real loops.
    // Their forward reference is neutral and their last sample resets to frame zero.
    fn control(self) -> bool {
        self.frames == 8 && (self.seconds - 1.0 / 3.0).abs() < 0.001
    }
}

impl Rig {
    fn take(&self, role: u32, seed: f32) -> Option<usize> {
        let choices = self.clips.iter().enumerate().filter(|(_, c)| c.role == role);
        let i = (seed * choices.clone().count() as f32) as usize;
        choices.into_iter().nth(i).map(|(index, _)| index)
    }

    // Keep the swim clock running through every change of direction. Fade back
    // through the swim pose before switching the second skinning track.
    pub fn motion(&self, fish: &mut super::population::Fish, rise: f32, resting: bool, dt: f32) -> (Clip, Clip, f32) {
        let base = self.clips[0];
        if self.clips.len() == 1 { return (base, base, 0.0); }
        let main = self.clips[self.take(0, fish.seed).unwrap_or(0)];
        let rush = fish.rush.length() / (fish.length * super::U).max(0.01);
        let turn = fish.bend;
        let (role, amount) = if resting { (6, 1.0) }
            else if rush > 0.25 { (3, rush) }
            else if turn.abs() > 0.012 { (if turn < 0.0 { 1 } else { 2 }, turn.abs() * 7.0) }
            else if rise.abs() > 0.08 { (if rise < 0.0 { 4 } else { 5 }, rise.abs() * 2.0) }
            else { (0, 0.0) };
        let wanted = if role == 0 { None } else { self.take(role, fish.seed) };
        let state = &mut fish.steering;
        if state.weight == 0.0 {
            let Some(index) = wanted else { return (main, main, 0.0) };
            state.clip = index as u8; // Layout caps each rig at 256 clips.
        }
        let index = usize::from(state.clip);
        let target = if wanted == Some(index) { amount.min(1.0) } else { 0.0 };
        let step = dt.clamp(0.0, 0.05) * 4.0;
        state.weight += (target - state.weight).clamp(-step, step);
        let mut other = self.clips[index];
        let mut weight = state.weight;
        if other.control() {
            // Use a moderate bend from the ramp. A full bend would fold the
            // animal over and a full blend would stop the tail beat.
            other.first_matrix += 3 * self.joints;
            other.frames = 1;
            weight *= 0.3;
        }
        (main, other, weight)
    }
}

impl Body {
    /// From the second level of detail in four poses of the swim loop. The outermost 2 % of the vertices do not count,
    /// so that trailing fins and a ray's tail do not make a fish easier to hit.
    fn measure(vertices: &[u8], indices: &[u8], matrices: &[u8], rig: &Rig) -> Option<Self> {
        let (lod, clip) = (rig.lods[1], rig.clips[0]);
        let first = lod.first_index as usize * 2;
        let count = indices.get(first..first + lod.count as usize * 2)?.chunks_exact(2)
            .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])) + 1).max()?;
        let first = lod.base_vertex as usize * VERTEX;
        let vertices = vertices.get(first..first + count * VERTEX)?;
        let mut axes: [Vec<f32>; 3] = std::array::from_fn(|_| Vec::with_capacity(count * 4));
        for pose in 0..4 {
            let bones = clip.first_matrix as usize + clip.frames * pose / 4 * rig.joints as usize;
            for v in vertices.chunks_exact(VERTEX) {
                let f = |i: usize| f32::from_le_bytes([v[i], v[i + 1], v[i + 2], v[i + 3]]);
                let p = [f(0), f(4), f(8), 1.0];
                let mut at = [0.0_f32; 3];
                for k in 0..4 {
                    let weight = f32::from(v[24 + k]) / 255.0;
                    if weight == 0.0 { continue; }
                    let bone = (bones + usize::from(v[20 + k])) * MATRIX;
                    let bone = matrices.get(bone..bone + MATRIX)?;
                    for (row, at) in at.iter_mut().enumerate() {
                        for (column, p) in p.iter().enumerate() {
                            let i = (row * 4 + column) * 2;
                            *at += super::models::half(u16::from_le_bytes([bone[i], bone[i + 1]])) * p * weight;
                        }
                    }
                }
                for (axis, at) in axes.iter_mut().zip(at) { axis.push(at); }
            }
        }
        let ends = axes.map(|mut axis| {
            axis.sort_unstable_by(f32::total_cmp);
            let skip = axis.len() / 50;
            (axis[skip], axis[axis.len() - 1 - skip])
        });
        let body = Self { middle: ends.map(|(a, b)| (a + b) * 0.5).into(), half: ends.map(|(a, b)| (b - a) * 0.5).into() };
        (body.middle.is_finite() && body.half.is_finite()).then_some(body)
    }
}

/// The pack's tables and the byte ranges of its three arrays, all checked against the file.
#[derive(Debug)]
pub(super) struct Layout { pub fish: Vec<Rig>, pub vertices: std::ops::Range<usize>, pub indices: std::ops::Range<usize>, pub matrices: std::ops::Range<usize> }
impl Layout {
    pub fn parse(bytes: &[u8], pack: Pack) -> Result<Self, String> {
        let legacy=pack.first==0;
        let magic=if legacy {b"RFS1"}else{b"WLF1"};
        if !bytes.starts_with(magic) {return Err("wrong marine asset version".into());}
        let word = |i: usize| bytes.get(4 + i * 4..8 + i * 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "truncated header".to_owned());
        let count = pack.count;
        if word(0)? as usize != count
            || (legacy && (word(1)?!=4 || word(2)?!=FRAMES as u32)) {
            return Err("unexpected marine pack layout".into());
        }
        let tracks=if legacy {0}else{word(1)? as usize};
        let header=if legacy {6}else{5};
        let stride=if legacy {14}else{15};
        let table=header+count*stride;
        let start=4+(table+tracks*4)*4;
        let nv=word(header-3)? as usize;
        let ni=word(header-2)? as usize;
        let nm=word(header-1)? as usize;
        let vertices = start..start + nv * VERTEX;
        let indices = vertices.end..vertices.end + (ni * 2).next_multiple_of(4);
        let matrices = indices.end..indices.end + nm * MATRIX;
        if matrices.end != bytes.len() { return Err(format!("{} bytes, its header says {}", bytes.len(), matrices.end)); }
        let mut fish = Vec::with_capacity(count);
        for f in 0..count {
            let at=header+f*stride;
            let joints=word(at)?;
            let first=word(at+1)? as usize;
            let mut clips=Vec::new();
            if legacy {
                clips.push(Clip{first_matrix:first as u32,frames:FRAMES,seconds:LOOP_SECONDS,role:0});
            } else {
                let n=word(at+2)? as usize;
                if n==0 || n>256 || first+n>tracks {return Err(format!("fish {f}: invalid clips"));}
                for i in first..first+n {
                    let t=table+4*i;
                    clips.push(Clip{first_matrix:word(t)?,frames:word(t+1)? as usize,seconds:f32::from_bits(word(t+2)?),role:word(t+3)?});
                }
            }
            if joints==0 || joints>256 || clips.iter().any(|c| c.frames==0 || !c.seconds.is_finite() || c.seconds<=0.0 ||
                c.first_matrix as usize+joints as usize*c.frames>nm) {return Err(format!("fish {f}: invalid skin"));}
            // Both the fishing model and the ambient fallback use clips[0].
            clips.retain(|c| c.role != 0 || !c.control());
            let Some(swim) = clips.iter().position(|c| c.role == 0) else {
                return Err(format!("fish {f}: missing swim cycle"));
            };
            clips.swap(0, swim);
            let mut rig=Rig{joints,clips,lods:Default::default(),body:Default::default()};
            let at=at+usize::from(!legacy);
            for (l, lod) in rig.lods.iter_mut().enumerate() {
                *lod = Lod { base_vertex: word(at + 2 + l * 3)? as i32, first_index: word(at + 3 + l * 3)?, count: word(at + 4 + l * 3)? };
                if lod.base_vertex as usize >= nv || lod.first_index as usize + lod.count as usize > ni { return Err(format!("fish {f}: mesh out of range")); }
            }
            rig.body = Body::measure(&bytes[vertices.clone()], &bytes[indices.clone()], &bytes[matrices.clone()], &rig)
                .ok_or_else(|| format!("fish {f}: cannot be measured"))?;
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

pub(super) struct Files { layout: Layout, meshes: Vec<u8>, albedo: Vec<u8>, normal: Vec<u8>, glow: Option<Vec<u8>>, pub ink: Option<Vec<u8>>, pack: Pack }
/// Reads and checks the pack on a worker: one pack at a time, freed once it is on the GPU.
pub(super) fn load(pack: Pack, base: PathBuf, game: Option<PathBuf>) -> mpsc::Receiver<Result<Files, String>> {
    let (tx, rx) = mpsc::channel();
    let failed = tx.clone();
    let spawned = std::thread::Builder::new().name("reef-fish-assets".into()).spawn(move || {
        let read = || {
            let mut assets = crate::renderer::AssetSearchPath::open_game(&base, game.as_deref()).map_err(|e| e.to_string())?;
            let mut read = |qpath: &str| read(&mut assets, qpath);
            let meshes = read(pack.meshes)?;
            let layout = Layout::parse(&meshes,pack)?;
            // A missing optional effect must not suppress the entire fauna pack.
            let ink = if pack.first == FISH {
                read("textures/fish/ink.png").and_then(|bytes| {
                    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                        .map_err(|e| e.to_string())?;
                    if (image.width(), image.height()) != (2048, 2048) || !image.color().has_alpha() {
                        return Err("expected a 2048x2048 ink atlas with alpha".into());
                    }
                    Ok(image.into_rgba8().pixels().map(|p| p[3]).collect())
                }).inspect_err(|e| log::warn!("Marine ink unavailable: {e}")).ok()
            } else { None };
            Ok(Files { layout, meshes, ink, albedo: read(pack.color)?, normal: read(pack.normal)?, glow: pack.glow.map(read).transpose()?, pack })
        };
        let _ = tx.send(read());
    });
    if let Err(error) = spawned { let _ = failed.send(Err(error.to_string())); }
    rx
}

const VERTICES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm16x2, 3 => Uint8x4, 4 => Unorm8x4];
const INSTANCES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
const BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout { array_stride: VERTEX as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTICES }),
    Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &INSTANCES }),
];
pub(super) struct Authored {
    pub fish: Vec<Rig>,
    vertices: wgpu::Buffer, indices: wgpu::Buffer, frame: wgpu::Buffer,
    bind: wgpu::BindGroup, layout: wgpu::PipelineLayout,
    /// The shadow map's own frame constants; its pass must not bind the receiver, which reads the map.
    shadow_frame: wgpu::Buffer, shadow_bind: wgpu::BindGroup, shadow_layout: wgpu::PipelineLayout, shadow: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    vertex: wgpu::ShaderModule,
    /// Tidewater's underwater light and the dive lamps (set 1), by the binding's generation.
    receiver_layout: wgpu::BindGroupLayout, receiver: Option<(Option<u64>, wgpu::BindGroup)>,
    pipeline: Option<(wgpu::TextureFormat, u32, wgpu::RenderPipeline)>, wire: Option<wgpu::RenderPipeline>,
}
impl Authored {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, files: Files, picmip: u32) -> Self {
        let part = |label, range: &std::ops::Range<usize>, usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label), contents: &files.meshes[range.clone()], usage });
        let vertices = part("Reef fish vertices", &files.layout.vertices, wgpu::BufferUsages::VERTEX);
        let indices = part("Reef fish indices", &files.layout.indices, wgpu::BufferUsages::INDEX);
        let bones = part("Reef fish swim loops", &files.layout.matrices, wgpu::BufferUsages::STORAGE);
        let [frame, shadow_frame] = ["Reef fish frame", "Reef fish shadow frame"].map(|label| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: std::mem::size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        let albedo = texture_array(device, queue, Some(&files.albedo), ALBEDO, picmip);
        let normal = texture_array(device, queue, Some(&files.normal), NORMAL, picmip);
        let glow = texture_array(device,queue,files.glow.as_deref(),(files.pack.glow.unwrap_or("reef dark"),
            image_dds::ImageFormat::BC3RgbaUnorm,wgpu::TextureFormat::Bc3RgbaUnorm,[0,0,0,255]),picmip);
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
            entry(5, wgpu::ShaderStages::FRAGMENT, array),
            entry(4, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ] });
        let [bind, shadow_bind] = [&frame, &shadow_frame].map(|frame| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Reef fish"), layout: &group, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: bones.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&albedo) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&normal) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&glow) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&sampler) },
        ] }));
        let receiver_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Reef fish receiver"),
            entries: &TidewaterReceiverBinding::layout_entries(0, [11, 12]) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Reef fish"),
            bind_group_layouts: &[Some(&group), Some(&receiver_layout)], immediate_size: 0 });
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Reef fish shadow"),
            bind_group_layouts: &[Some(&group)], immediate_size: 0 });
        Self { shadow_frame, shadow_bind, shadow_layout, shadow: None, fish: files.layout.fish, vertices, indices, frame, bind, layout, receiver_layout, receiver: None, vertex: Self::shader(device, "vs", Stage::Vertex), pipeline: None, wire: None }
    }
    fn shader(device: &wgpu::Device, entry: &str, stage: Stage) -> wgpu::ShaderModule {
        crate::renderer::compile_host_slang(device, include_str!("reef_fish.slang"), entry, stage)
            .unwrap_or_else(|error| panic!("reef fish shader {entry}: {error}"))
    }
    /// Compiles what the frame's target needs and uploads the frame constants.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame, format: wgpu::TextureFormat, samples: u32, wire: bool,
        receiver: &TidewaterReceiverBinding) {
        if self.receiver.as_ref().is_none_or(|(generation, _)| *generation != receiver.generation()) {
            self.receiver = Some((receiver.generation(), device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Reef fish receiver"), layout: &self.receiver_layout, entries: &receiver.entries(0, [11, 12]) })));
        }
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
        let entry = if wire { "fs_wire" } else { "fs" };
        let fragment = Self::shader(device, entry, Stage::Fragment);
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Reef fish"), layout: Some(&self.layout),
            vertex: wgpu::VertexState { module: &self.vertex, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &BUFFERS },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            primitive: wgpu::PrimitiveState { cull_mode: None, polygon_mode: if wire { wgpu::PolygonMode::Line } else { wgpu::PolygonMode::Fill }, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: crate::renderer::depth_format(), depth_write_enabled: Some(!wire),
                depth_compare: Some(if wire { wgpu::CompareFunction::Always } else { crate::renderer::camera_depth_compare() }),
                stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() }, multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        })
    }
    /// Uploads where the shadow map lies: `Frame` as `vs_shadow` reads it.
    pub fn prepare_shadow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame, format: wgpu::TextureFormat) {
        queue.write_buffer(&self.shadow_frame, 0, bytemuck::bytes_of(frame));
        if self.shadow.as_ref().is_some_and(|(built, _)| *built == format) { return; }
        // The highest caster wins, in both channels.
        let max = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
        self.shadow = Some((format, device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Reef fish shadow"), layout: Some(&self.shadow_layout),
            vertex: wgpu::VertexState { module: &Self::shader(device, "vs_shadow", Stage::Vertex), entry_point: Some("vs_shadow"),
                compilation_options: Default::default(), buffers: &BUFFERS },
            fragment: Some(wgpu::FragmentState { module: &Self::shader(device, "fs_shadow", Stage::Fragment), entry_point: Some("fs_shadow"),
                compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format,
                    blend: Some(wgpu::BlendState { color: max, alpha: max }), write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        })));
    }
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, draws: impl Iterator<Item = (usize, u32, u32)>) {
        let Some((_, pipeline)) = &self.shadow else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.shadow_bind, &[]);
        self.draw_meshes(pass, draws);
    }
    fn draw_meshes(&self, pass: &mut wgpu::RenderPass<'_>, draws: impl Iterator<Item = (usize, u32, u32)>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for (kind, start, end) in draws {
            let m = self.fish[kind / LODS].lods[kind % LODS];
            pass.draw_indexed(m.first_index..m.first_index + m.count, m.base_vertex, start..end);
        }
    }
    /// Draws (kind, first instance, end) with kind = fish * LODS + LOD; the instances are bound at slot 1.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, wire: bool, draws: impl Iterator<Item = (usize, u32, u32)> + Clone) {
        let (Some((_, _, fill)), Some((_, receiver))) = (&self.pipeline, &self.receiver) else { return };
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_bind_group(1, receiver, &[]);
        for pipeline in std::iter::once(fill).chain(self.wire.iter().filter(|_| wire)) {
            pass.set_pipeline(pipeline);
            self.draw_meshes(pass, draws.clone());
        }
    }
}
