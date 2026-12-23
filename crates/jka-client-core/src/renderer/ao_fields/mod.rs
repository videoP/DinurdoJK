//! Cached, model-space AO fields. Reference: Nathan Reed, GDC 2012,
//! https://www.reedbeta.com/talks/ao-fields/ . No hardware RT required.
//! This initial integration uses scissored final-depth receiver reconstruction
//! and multiplicative scene-color blending, not a new deferred G-buffer.
pub mod bake;
pub mod reef_batch;
use crate::renderer::screen_slang;
use crate::renderer::static_ao::types::StaticAoRenderTriangle;
use crate::renderer::{
    DynamicModelAlphaMode, DynamicModelSurface, Ghoul2GpuBone, ModelGeometrySource,
    RayTracedRigidInstance,
};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use jka_assets::md3::Model;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
};

const MAX_FIELDS: usize = 512;
const MAX_INSTANCES: usize = 512;
pub(in crate::renderer) const MAX_REEF_CASTERS: usize = 128;
const STRENGTH: f32 = 0.8;
const GLM_STRENGTH: f32 = 0.9;
/// Distance LOD: a field has full strength out to `FADE_START` of its range, fades to nothing at the range,
/// and costs no pass work beyond it. Range follows r_lodscale (5 = the reference below, clamped 0.25x..2x).
const FADE_START: f32 = 0.6;
const MODEL_RANGE_UNITS: f32 = 2048.0;
pub(in crate::renderer) fn range_scale(lod_scale: f32) -> f32 {
    if lod_scale.is_finite() { (lod_scale / 5.0).clamp(0.25, 2.0) } else { 1.0 }
}
/// Model/mover field range in game units for the current r_lodscale.
pub(in crate::renderer) fn model_range_units(lod_scale: f32) -> f32 { MODEL_RANGE_UNITS * range_scale(lod_scale) }
/// 1 inside `FADE_START * range`, smoothly 0 at `range`.
pub(in crate::renderer) fn distance_fade(distance: f32, range: f32) -> f32 {
    let t = ((distance / range.max(1e-3) - FADE_START) / (1.0 - FADE_START)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum AssetId {
    Md3 {
        model: usize,
        frame: u32,
        surfaces: Vec<u32>,
    },
    // Immutable bind-space group identities, never pose or world transform.
    Glm {
        parts: Vec<usize>,
    },
    /// A reusable reef template, independent of the visible colony or LOD.
    Reef { triangles: usize },
    /// An inline BSP model's compiled opaque triangles (pointer identity).
    Inline {
        triangles: usize,
    },
}
#[derive(Hash, PartialEq, Eq)]
struct Md3InstanceId {
    model: usize,
    frame: u32,
    transform: [u32; 12],
}
type GlmTriangles = Arc<Vec<[[f32; 3]; 3]>>;
enum AssetSource {
    Md3(Arc<Model>),
    Glm(Vec<(Arc<str>, GlmTriangles)>),
    Inline(GlmTriangles),
}
/// One posed inline BSP model (`*N` mover) casting through its AO field.
pub(in crate::renderer) struct InlineAoCaster {
    /// Opaque compiled render-space triangles, shared with `InlineModelGpu`.
    pub(in crate::renderer) triangles: GlmTriangles,
    /// Row-major 3x4 compiled-to-posed render-space transform (`rt_transform`).
    pub(in crate::renderer) transform: [f32; 12],
}
pub(in crate::renderer) struct ReefAoCaster {
    pub triangles: GlmTriangles,
    pub matrix: Mat4,
    pub strength: f32,
}
impl ReefAoCaster {
    fn id(&self)->AssetId { AssetId::Reef { triangles: Arc::as_ptr(&self.triangles) as usize } }
}
struct Md3Instance {
    model: Arc<Model>,
    frame: u32,
    surfaces: Vec<u32>,
    matrix: Mat4,
}
struct GlmInstance {
    parts: Vec<(Arc<str>, GlmTriangles)>,
    matrix: Mat4,
}
struct Instance {
    id: AssetId,
    source: AssetSource,
    matrix: Mat4,
}
struct GpuField {
    field: bake::Field,
    _texture: wgpu::Texture,
    binding: wgpu::BindGroup,
}
// Hold source Arcs for the lifetime of the pointer-based resident identities.
struct Entry {
    _source: AssetSource,
    gpu: Option<GpuField>,
    seen: u64,
}
struct Pending {
    id: AssetId,
    source: AssetSource,
    rx: mpsc::Receiver<Result<bake::Field, String>>,
}
struct Pipeline {
    format: wgpu::TextureFormat,
    samples: u32,
    pipeline: wgpu::RenderPipeline,
    frame_layout: wgpu::BindGroupLayout,
    field_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    stride: u64,
    reef: Option<reef_batch::Batch>,
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Params {
    inverse_view: [[f32; 4]; 4],
    world_to_local: [[f32; 4]; 4],
    local_to_world: [[f32; 4]; 4],
    minimum: [f32; 4],
    extent: [f32; 4],
    dims_strength: [f32; 4],
    screen: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<Params>() == 256);

pub(super) struct AoFields {
    directory: PathBuf,
    pipeline: Option<Pipeline>,
    entries: HashMap<AssetId, Entry>,
    pending: Option<Pending>,
    generation: u64,
}

fn matrix(s: &RayTracedRigidInstance) -> Mat4 {
    row_major_matrix(s.transform)
}
fn row_major_matrix(m: [f32; 12]) -> Mat4 {
    Mat4::from_cols(
        Vec4::new(m[0], m[4], m[8], 0.),
        Vec4::new(m[1], m[5], m[9], 0.),
        Vec4::new(m[2], m[6], m[10], 0.),
        Vec4::new(m[3], m[7], m[11], 1.),
    )
}
fn valid_matrix(m: Mat4) -> bool {
    m.is_finite() && m.determinant().abs() >= 1e-8
}

fn glm_matrix(bone: &Ghoul2GpuBone, axis: [[f32; 3]; 3], origin: [f32; 3]) -> Mat4 {
    // Bind-space skin matrix -> posed JKA model space -> entity JKA space ->
    // render axes [x,z,-y]. Same order as CPU transform_model_point and GPU skinning.
    let [a, b, c] = [bone.row0, bone.row1, bone.row2];
    let skin = Mat4::from_cols(
        Vec4::new(a[0], b[0], c[0], 0.),
        Vec4::new(a[1], b[1], c[1], 0.),
        Vec4::new(a[2], b[2], c[2], 0.),
        Vec4::new(a[3], b[3], c[3], 1.),
    );
    let col = |v: [f32; 3], w| Vec3::from_array(crate::scene::render_position(v)).extend(w);
    let entity = Mat4::from_cols(
        col(axis[0], 0.),
        col(axis[1], 0.),
        col(axis[2], 0.),
        col(origin, 1.),
    );
    entity * skin
}

fn instances(surfaces: &[DynamicModelSurface], inline: &[InlineAoCaster]) -> Vec<Instance> {
    let mut md3 = Vec::<Md3Instance>::new();
    let mut md3_ids = HashMap::new();
    let mut glm = Vec::<GlmInstance>::new();
    let mut glm_ids = HashMap::new();
    for surface in surfaces {
        // Keep the original opaque-only policy, and reject synthetic stages.
        if surface.portal_only
            || surface.authored_glow
            || surface.alpha_mode != DynamicModelAlphaMode::Opaque
        {
            continue;
        }
        if surface.geometry_source == ModelGeometrySource::Md3 {
            let Some(s) = surface.rt_rigid.as_ref() else {
                continue;
            };
            if s.model.frames.len() != 1 {
                continue;
            }
            let m = matrix(s);
            if !valid_matrix(m) {
                continue;
            }
            let id = Md3InstanceId {
                model: Arc::as_ptr(&s.model) as usize,
                frame: s.frame,
                transform: s.transform.map(f32::to_bits),
            };
            let idx = *md3_ids.entry(id).or_insert_with(|| {
                let i = md3.len();
                md3.push(Md3Instance {
                    model: Arc::clone(&s.model),
                    frame: s.frame,
                    surfaces: Vec::new(),
                    matrix: m,
                });
                i
            });
            md3[idx].surfaces.push(s.surface_index);
        } else if surface.geometry_source == ModelGeometrySource::Ghoul2 {
            let Some(s) = surface.ao_glm.as_ref() else {
                continue;
            };
            if surface.cloth_gpu.is_some() {
                continue;
            }
            // GPU draws may have their transform adjusted after presentation;
            // read the final submitted transform and pose if available.
            let (bones, axis, origin) = surface
                .ghoul2_gpu
                .as_ref()
                .map_or((&s.bones, s.axis, s.origin), |gpu| {
                    (&gpu.bones, gpu.axis, gpu.origin)
                });
            for group in s.groups.iter() {
                let Some(bone) = bones.get(group.bone as usize) else {
                    continue;
                };
                let m = glm_matrix(bone, axis, origin);
                if !valid_matrix(m) {
                    continue;
                }
                // One field for all selected triangles assigned to one bone
                // of this submitted model instance (not a field per material).
                let id = (
                    Arc::as_ptr(bones) as usize,
                    group.bone,
                    m.to_cols_array().map(f32::to_bits),
                );
                let idx = *glm_ids.entry(id).or_insert_with(|| {
                    let i = glm.len();
                    glm.push(GlmInstance {
                        parts: Vec::new(),
                        matrix: m,
                    });
                    i
                });
                glm[idx]
                    .parts
                    .push((Arc::clone(&s.mesh_key), Arc::clone(&group.triangles)));
            }
        }
    }
    let mut result = Vec::with_capacity(md3.len() + glm.len() + inline.len());
    for caster in inline {
        let m = row_major_matrix(caster.transform);
        if !valid_matrix(m) {
            continue;
        }
        result.push(Instance {
            id: AssetId::Inline {
                triangles: Arc::as_ptr(&caster.triangles) as usize,
            },
            source: AssetSource::Inline(Arc::clone(&caster.triangles)),
            matrix: m,
        });
    }
    for mut i in md3 {
        i.surfaces.sort_unstable();
        i.surfaces.dedup();
        let id = AssetId::Md3 {
            model: Arc::as_ptr(&i.model) as usize,
            frame: i.frame,
            surfaces: i.surfaces,
        };
        result.push(Instance {
            id,
            source: AssetSource::Md3(i.model),
            matrix: i.matrix,
        });
    }
    for mut i in glm {
        // Stable authored mesh ordering for the disk content hash; pointer
        // identity is only a resident lookup accelerator, not disk identity.
        i.parts.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| (Arc::as_ptr(&a.1) as usize).cmp(&(Arc::as_ptr(&b.1) as usize)))
        });
        i.parts.dedup_by(|a, b| Arc::ptr_eq(&a.1, &b.1));
        let id = AssetId::Glm {
            parts: i
                .parts
                .iter()
                .map(|(_, p)| Arc::as_ptr(p) as usize)
                .collect(),
        };
        result.push(Instance {
            id,
            source: AssetSource::Glm(i.parts),
            matrix: i.matrix,
        });
    }
    result
}
fn triangles(model: &Model, frame: u32, surfaces: &[u32]) -> Vec<StaticAoRenderTriangle> {
    let mut tris = Vec::new();
    for &index in surfaces {
        let Some(s) = model.surfaces.get(index as usize) else {
            continue;
        };
        let Some(v) = s.frame_vertices(frame as usize) else {
            continue;
        };
        for t in s.indices.chunks_exact(3) {
            if tris.len() >= 250_000 {
                return Vec::new();
            }
            if let (Some(a), Some(b), Some(c)) = (
                v.get(t[0] as usize),
                v.get(t[1] as usize),
                v.get(t[2] as usize),
            ) {
                let area = (Vec3::from_array(b.position) - Vec3::from_array(a.position))
                    .cross(Vec3::from_array(c.position) - Vec3::from_array(a.position));
                if area.length_squared() > 1e-12 {
                    tris.push(StaticAoRenderTriangle {
                        positions: [a.position, b.position, c.position],
                    });
                }
            }
        }
    }
    tris
}
fn start(id: AssetId, source: AssetSource, directory: PathBuf) -> Option<Pending> {
    let (tx, rx) = mpsc::sync_channel(1);
    let worker_id = id.clone();
    let worker_source = match &source {
        AssetSource::Md3(model) => AssetSource::Md3(Arc::clone(model)),
        AssetSource::Glm(parts) => AssetSource::Glm(parts.clone()),
        AssetSource::Inline(triangles) => AssetSource::Inline(Arc::clone(triangles)),
    };
    thread::Builder::new()
        .name("ao-field-bake".into())
        .spawn(move || {
            let tris = match (&worker_id, &worker_source) {
                (
                    AssetId::Md3 {
                        frame, surfaces, ..
                    },
                    AssetSource::Md3(model),
                ) => triangles(model, *frame, surfaces),
                (AssetId::Glm { .. }, AssetSource::Glm(parts)) => {
                    let count = parts.iter().map(|(_, p)| p.len()).sum::<usize>();
                    if let Some((label, _)) = parts.first() {
                        rverbose!(2, "AO FIELDS: GLM {} ({} mesh parts, {} triangles)",
                            label,
                            parts.len(),
                            count
                        );
                    }
                    if count > 250_000 {
                        Vec::new()
                    } else {
                        parts
                            .iter()
                            .flat_map(|(_, p)| {
                                p.iter()
                                    .map(|&positions| StaticAoRenderTriangle { positions })
                            })
                            .collect()
                    }
                }
                (AssetId::Inline { .. } | AssetId::Reef { .. }, AssetSource::Inline(triangles)) => {
                    rverbose!(2, "AO FIELDS: {} ({} triangles)", if matches!(&worker_id, AssetId::Reef { .. }) { "reef template" } else { "inline BSP model" }, triangles.len());
                    triangles
                        .iter()
                        .map(|&positions| StaticAoRenderTriangle { positions })
                        .collect()
                }
                _ => unreachable!("AO source and asset identity must match"),
            };
            let profile = if matches!(&worker_id, AssetId::Glm { .. }) {
                bake::Profile::Glm
            } else {
                bake::Profile::Rigid
            };
            let key = bake::key(&tris, profile);
            let result = bake::load_or_bake(&directory, key, tris, profile);
            let _ = tx.send(result);
        })
        .ok()?;
    Some(Pending { id, source, rx })
}
fn rect(min: Vec3, max: Vec3, clip: Mat4, size: (u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut crosses_near = false;
    let mut outside = [true; 6];
    for n in 0..8 {
        let p = Vec3::new(
            if n & 1 == 0 { min.x } else { max.x },
            if n & 2 == 0 { min.y } else { max.y },
            if n & 4 == 0 { min.z } else { max.z },
        );
        let h = clip * p.extend(1.);
        for (all, out) in outside.iter_mut().zip([
            h.x < -h.w,
            h.x > h.w,
            h.y < -h.w,
            h.y > h.w,
            h.z < 0.,
            h.z > h.w,
        ]) {
            *all &= out;
        }
        if h.w <= 0.001 || h.z > h.w {
            crosses_near = true;
            continue;
        }
        let q = h.truncate() / h.w;
        lo = lo.min(q);
        hi = hi.max(q);
    }
    if outside.iter().any(|&out| out) {
        return None;
    }
    if crosses_near {
        return Some((0, 0, size.0, size.1));
    }
    if lo.x > 1. || hi.x < -1. || lo.y > 1. || hi.y < -1. || hi.z < 0. {
        return None;
    }
    let (w, h) = (size.0 as f32, size.1 as f32);
    let x0 = ((lo.x * 0.5 + 0.5) * w - 1.).floor().clamp(0., w) as u32;
    let x1 = ((hi.x * 0.5 + 0.5) * w + 1.).ceil().clamp(0., w) as u32;
    let y0 = ((0.5 - hi.y * 0.5) * h - 1.).floor().clamp(0., h) as u32;
    let y1 = ((0.5 - lo.y * 0.5) * h + 1.).ceil().clamp(0., h) as u32;
    (x1 > x0 && y1 > y0).then(|| (x0, y0, x1 - x0, y1 - y0))
}

impl Pipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        let uniform_size = std::num::NonZeroU64::new(std::mem::size_of::<Params>() as u64).unwrap();
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(1);
        let stride = uniform_size.get().div_ceil(alignment) * alignment;
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("AO fields instance uniforms"),
            size: stride * MAX_INSTANCES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO fields frame layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: Some(uniform_size),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: samples > 1,
                    },
                    count: None,
                },
            ],
        });
        let field_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO fields texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("AO field trilinear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let depth_decl = if samples > 1 {
            "@group(0) @binding(1) var depth_tex: texture_depth_multisampled_2d;"
        } else {
            "@group(0) @binding(1) var depth_tex: texture_depth_2d;"
        };
        let load = if samples > 1 {
            format!(
                "var d=0.; for(var i=0u;i<{samples}u;i++){{d=max(d,textureLoad(depth_tex,q,i32(i)));}} return d;"
            )
        } else {
            "return textureLoad(depth_tex,q,0);".into()
        };
        let source = include_str!("field.wgsl")
            .replace("// DEPTH_DECL", depth_decl)
            .replace("// DEPTH_LOAD", &load);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("AO fields shader"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("AO fields layout"),
            bind_group_layouts: &[Some(&frame_layout), Some(&field_layout)],
            immediate_size: 0,
        });
        let (slang, defines) = if samples > 1 {
            (screen_slang::ScreenShader::AoFieldMsaa, format!("#define DJK_SAMPLES {samples}u\n"))
        } else {
            (screen_slang::ScreenShader::AoField, String::new())
        };
        let pipeline = screen_slang::render_defined(device, slang, &defines, &wgpu::RenderPipelineDescriptor {
            label: Some("AO fields multiply"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Dst,
                            dst_factor: wgpu::BlendFactor::Zero,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        Self {
            format,
            samples,
            pipeline,
            frame_layout,
            field_layout,
            sampler,
            uniforms,
            stride,
            reef: None,
        }
    }
    fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue, field: bake::Field) -> GpuField {
        let [width, height, depth_or_array_layers] = field.dims;
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Cached model AO field"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &field.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AO field binding"),
            layout: &self.field_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        GpuField {
            field,
            _texture: texture,
            binding,
        }
    }
}

impl AoFields {
    pub(super) fn new(base: &Path) -> Self {
        Self {
            directory: jka_assets::pk3::dinurdojk_cache_directory(base).join("ao").join("models"),
            pipeline: None,
            entries: HashMap::new(),
            pending: None,
            generation: 0,
        }
    }

    pub(super) fn disable(&mut self) {
        // Do not detach a new worker on every rapid toggle. At most one bake
        // remains outstanding; it can finish to disk while AO is disabled.
        self.entries.clear();
        self.pipeline = None;
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_reef(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder,
        casters:&[ReefAoCaster], depth:&wgpu::TextureView, color:&wgpu::TextureView, resolve:Option<&wgpu::TextureView>,
        vp:Mat4, size:(u32,u32), format:wgpu::TextureFormat, samples:u32) {
        if casters.is_empty() || !casters.iter().any(|c|self.entries.get(&c.id()).is_some_and(|e|e.gpu.is_some())) { return; }
        // The normal late AO pass owns the cache, pipeline lifetime and worker.
        // A target change is picked up there before fields can be reused here.
        let Some(pipe)=self.pipeline.as_mut().filter(|p|p.format==format && p.samples==samples) else { return; };
        if pipe.reef.is_none() { pipe.reef=Some(reef_batch::Batch::new(device,&pipe.field_layout,format,samples)); }
        if let Some(batch)=pipe.reef.as_ref() {
            batch.draw(device,queue,encoder,&self.entries,casters,depth,color,resolve,vp,size);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        surfaces: &[DynamicModelSurface],
        inline: &[InlineAoCaster],
        reef: &[ReefAoCaster],
        depth: &wgpu::TextureView,
        color: &wgpu::TextureView,
        vp: Mat4,
        eye: Vec3,
        range: f32,
        water: (&[crate::ocean::WaterVolume], &crate::ocean::OceanMasks, f32),
        size: (u32, u32),
        format: wgpu::TextureFormat,
        samples: u32,
    ) {
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        let instances = instances(surfaces, inline);
        if instances.is_empty() && reef.is_empty() {
            return;
        }
        // A format/MSAA change rebuilds bind groups with the new layout.
        if self
            .pipeline
            .as_ref()
            .is_none_or(|p| p.samples != samples || p.format != format)
        {
            self.entries.clear();
            self.pipeline = Some(Pipeline::new(device, format, samples));
        }
        let pipe = self.pipeline.as_ref().unwrap();
        self.generation = self.generation.wrapping_add(1);
        if let Some(pending) = self.pending.take() {
            match pending.rx.try_recv() {
                Ok(result) => {
                    let gpu = match result {
                        Ok(field) => Some(pipe.upload(device, queue, field)),
                        Err(e) => {
                            eprintln!("AO FIELDS: {e}");
                            None
                        }
                    };
                    if self.entries.len() >= MAX_FIELDS {
                        if let Some(old) = self
                            .entries
                            .iter()
                            .min_by_key(|(_, e)| e.seen)
                            .map(|(k, _)| k.clone())
                        {
                            self.entries.remove(&old);
                        }
                    }
                    self.entries.insert(
                        pending.id,
                        Entry {
                            _source: pending.source,
                            gpu,
                            seen: self.generation,
                        },
                    );
                }
                Err(mpsc::TryRecvError::Empty) => self.pending = Some(pending),
                Err(mpsc::TryRecvError::Disconnected) => {
                    if self.entries.len() < MAX_FIELDS {
                        self.entries.insert(
                            pending.id,
                            Entry {
                                _source: pending.source,
                                gpu: None,
                                seen: self.generation,
                            },
                        );
                    }
                }
            }
        }
        let mut draws = Vec::new();
        let mut uniforms = Vec::new();
        let inv_vp = vp.inverse();
        if !inv_vp.is_finite() {
            return;
        }
        let mut missing: Option<(AssetId, AssetSource)> = None;
        for i in instances {
            let id = i.id;
            if let Some(entry) = self.entries.get_mut(&id) {
                entry.seen = self.generation;
                let Some(gpu) = entry.gpu.as_ref() else {
                    continue;
                };
                if draws.len() >= MAX_INSTANCES {
                    continue;
                }
                let f = &gpu.field;
                // Distance LOD: nearest point of the field's bounding sphere to the eye, plus the
                // water crossed on the way (clearer water adds less; air and beaches add none).
                let center = i.matrix.transform_point3((f.min + f.max) * 0.5);
                let radius = (f.max - f.min).length() * 0.5 * i.matrix.x_axis.truncate().length().max(1e-3);
                let in_water = crate::ocean::optics::water_path_length(eye.to_array(), center.to_array(), water.0, water.1);
                let distance = ((center - eye).length() - radius).max(0.0) + in_water * water.2;
                let fade = distance_fade(distance, range);
                if fade <= 0.0 {
                    continue;
                }
                let Some(scissor) = rect(f.min, f.max, vp * i.matrix, size) else {
                    continue;
                };
                let glm = matches!(&id, AssetId::Glm { .. });
                let uniform = Params {
                    inverse_view: inv_vp.to_cols_array_2d(),
                    world_to_local: i.matrix.inverse().to_cols_array_2d(),
                    local_to_world: i.matrix.to_cols_array_2d(),
                    minimum: f.min.extend(0.).to_array(),
                    extent: (f.max - f.min).extend(0.).to_array(),
                    dims_strength: [
                        f.dims[0] as f32,
                        f.dims[1] as f32,
                        f.dims[2] as f32,
                        (if glm { GLM_STRENGTH } else { STRENGTH }) * fade,
                    ],
                    // GLM: finer, less detached receiver bias. Rigid fields
                    // preserve the original half-voxel bias and shader behavior.
                    screen: [size.0 as f32, size.1 as f32, if glm { 0.35 } else { 0.5 }, 0.],
                };
                let offset = uniforms.len();
                uniforms.resize(offset + pipe.stride as usize, 0);
                uniforms[offset..offset + std::mem::size_of::<Params>()]
                    .copy_from_slice(bytemuck::bytes_of(&uniform));
                draws.push((id, scissor, offset as u32));
            } else if self.pending.is_none() {
                // Character fields are numerous and otherwise queue behind all
                // inline/MD3 props. Still only launch one background bake.
                let prefer_glm = matches!(&id, AssetId::Glm { .. })
                    && missing.as_ref().is_some_and(|(old, _)| !matches!(old, AssetId::Glm { .. }));
                if missing.is_none() || prefer_glm {
                    missing = Some((id, i.source));
                }
            }
        }
        // The reef's early pass uses the same resident fields; only schedule
        // missing templates after ordinary model/mover requests have priority.
        for caster in reef {
            let id=caster.id();
            if let Some(entry)=self.entries.get_mut(&id) { entry.seen=self.generation; }
            else if missing.is_none() && self.pending.is_none() {
                missing=Some((id,AssetSource::Inline(Arc::clone(&caster.triangles))));
            }
        }
        if let Some((id, source)) = missing {
            if self.entries.len() < MAX_FIELDS
                || self.entries.values().any(|e| e.seen != self.generation)
            {
                self.pending = start(id, source, self.directory.clone());
            }
        }
        if draws.is_empty() {
            return;
        }
        queue.write_buffer(&pipe.uniforms, 0, &uniforms);
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AO fields frame binding"),
            layout: &pipe.frame_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &pipe.uniforms,
                        offset: 0,
                        size: std::num::NonZeroU64::new(std::mem::size_of::<Params>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("JKA localized AO fields"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipe.pipeline);
        for (id, (x, y, w, h), offset) in draws {
            if let Some(gpu) = self.entries.get(&id).and_then(|e| e.gpu.as_ref()) {
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(0, &binding, &[offset]);
                pass.set_bind_group(1, &gpu.binding, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}
